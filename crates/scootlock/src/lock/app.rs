//! The locker's state and everything that changes it: the lock's phase,
//! the outputs and their surfaces, the field, the attempt policy and the
//! worker's results. The Wayland `Dispatch` impls (`dispatch.rs`) and the
//! poll loop (`mod.rs`) call in here; nothing here blocks.

use std::path::PathBuf;
use std::time::Instant;

use scoot_rt::tz::tzif::Tz;
use scootui::auth_screen::drive::FieldDrive;
use scootui::auth_screen::placement::{CardCandidate, card_output};
use scootui::entry::{Avatar, MessageLine, PasswordEntry, SecretBuf};
use scootui::text::Text;
use wayland_client::protocol::wl_compositor::WlCompositor;
use wayland_client::protocol::wl_keyboard::WlKeyboard;
use wayland_client::protocol::wl_output::WlOutput;
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::protocol::wl_shm::WlShm;
use wayland_client::protocol::wl_subcompositor::WlSubcompositor;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Proxy, QueueHandle};
use wayland_protocols::ext::session_lock::v1::client::ext_session_lock_manager_v1::ExtSessionLockManagerV1;
use wayland_protocols::ext::session_lock::v1::client::ext_session_lock_v1::ExtSessionLockV1;
use wayland_protocols::wp::presentation_time::client::wp_presentation::WpPresentation;
use wayland_protocols_wlr::output_power_management::v1::client::zwlr_output_power_manager_v1::ZwlrOutputPowerManagerV1;

use super::a11y::{A11y, Drawn};
use super::output::{FrameInputs, LockSurface, OWNER, Output, Size};
use super::ready::{self, Verdict};
use super::screen_reader::{self, Heard, Pressed, ScreenReader};
use crate::auth::policy::{Policy, UiState};
use crate::auth::worker::{Event, Gone, SubmitError, Worker};
use crate::auth::{AttemptNotes, Authenticated};
use crate::backdrop;
use crate::clock::ClockText;
use crate::input::{Input, KeyAction};
use crate::look::Look;
use crate::sys::ready::ReadyFd;
use crate::view::{self, CardContent};

/// Exit codes. Which side of the lock request a failure falls on decides
/// between [`NOT_LOCKED`](exit::NOT_LOCKED) and
/// [`LEFT_LOCKED`](exit::LEFT_LOCKED): once the request has gone out the
/// compositor may have accepted it, so from then on a stop says the
/// session stays locked, never that it was not locked.
pub mod exit {
    /// Unlocked after a successful authentication.
    pub const UNLOCKED: i32 = 0;
    /// Did not lock: stopped before asking the compositor for the lock
    /// (no account, no compositor, no lock protocol...). The session is as
    /// it was. Also `--help` or `--version` that could not print.
    pub const NOT_LOCKED: i32 = 1;
    /// Bad command line (including a `--ready-fd` that cannot be used).
    /// Nothing was locked.
    pub const USAGE: i32 = 2;
    /// The compositor refused the lock: another locker holds it.
    pub const REFUSED: i32 = 3;
    /// Stopped after asking for the lock, without unlocking: the auth
    /// thread died, the connection was lost, the compositor ended the
    /// lock, or the unlock could not be confirmed. The session stays
    /// locked (the compositor shows its abandoned-lock screen and accepts
    /// a new locker), unless the compositor itself ended the lock.
    pub const LEFT_LOCKED: i32 = 4;
}

/// How long a half-typed password stays in the field with no key.
pub const IDLE_CLEAR: std::time::Duration = std::time::Duration::from_secs(10);

#[cfg(test)]
mod idle_tests;

/// Where the lock stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Asked for, not yet confirmed.
    Requested,
    /// `locked` arrived: every output is blanked by the compositor.
    Locked,
    /// Unlocked by us, or ended: nothing more to do.
    Done,
}

/// What the screen draws from (look, font, clock, the user's name, the
/// status message).
pub struct Ui {
    pub look: Look,
    pub text: Option<Text>,
    pub clock: ClockText,
    pub tz: Tz,
    pub name: String,
    /// The user's avatar: their picture once `load_ui` read it, scaled
    /// for each output's diameter when that output's kit is built.
    pub avatar: Avatar,
    /// The authenticator's message (PAM's text, bounded on arrival), if
    /// any: what [`view::row_for`] shows in its place.
    pub message: Option<String>,
    /// The message row's line, with its fades and its clock.
    pub row: MessageLine,
    /// The row's and the field's clock: milliseconds since this.
    pub epoch: Instant,
    /// The field's tweens, spinner and shake.
    pub field: FieldDrive,
    /// scootbg's lockscreen directory, when there is a runtime dir.
    pub backdrops: Option<PathBuf>,
}

/// The whole locker.
pub struct App {
    pub qh: QueueHandle<App>,
    pub compositor: Option<WlCompositor>,
    /// Each lock surface's band is a subsurface (see `output.rs`).
    pub subcompositor: Option<WlSubcompositor>,
    pub shm: Option<WlShm>,
    pub manager: Option<ExtSessionLockManagerV1>,
    /// `wp_presentation`, when the compositor offers it: how an output's
    /// first frame is known to be on screen (else its frame callback).
    pub presentation: Option<WpPresentation>,
    /// `zwlr_output_power_manager_v1`, when offered: which panels are off
    /// (read only), so the card is never put on a dark one.
    pub output_power: Option<ZwlrOutputPowerManagerV1>,
    pub seat: Option<WlSeat>,
    pub keyboard: Option<WlKeyboard>,
    pub lock: Option<ExtSessionLock>,
    pub phase: Phase,
    /// When `locked` arrived.
    pub locked_at: Option<Instant>,
    /// `--ready-fd`, until the ready line is written (see `ready.rs`).
    pub ready: Option<ReadyFd>,
    pub outputs: Vec<Output>,
    /// The output whose lock surface has the keyboard.
    pub focus: Option<u32>,
    /// `--output NAME`: the output that shows the field while it is
    /// there, over the keyboard's ([`card_output`]).
    pub start_output: Option<String>,
    /// The field, typing into locked pages ([`crate::secret`]). While a
    /// check runs it keeps its bytes, disabled, so it draws its own dots;
    /// the answer wipes it.
    pub entry: PasswordEntry<SecretBuf>,
    /// The running (or last) attempt's PAM messages.
    pub notes: AttemptNotes,
    /// When the field was last edited: a half-typed password is wiped
    /// after [`IDLE_CLEAR`] with no key.
    pub last_key: Option<Instant>,
    /// How long that is: [`IDLE_CLEAR`], unless a test lengthened it.
    pub idle_clear: std::time::Duration,
    pub input: Input,
    pub policy: Policy,
    pub worker: Worker,
    pub ui: Ui,
    /// Set when the loop should stop, with the process's exit code.
    pub exit: Option<i32>,
    /// The message row is fading: draw the card again at this time.
    pub row_wake: Option<Instant>,
    /// The field is moving: draw the card again at this time.
    pub field_wake: Option<Instant>,
    /// The way to the session's screen reader, dialled once a lock
    /// surface has shown a frame ([`Self::frame_shown`]).
    pub a11y: A11y,
    /// The screen reader Super+Alt+S starts, when one is installed.
    pub screen_reader: ScreenReader,
}

/// How soon a fading message row draws its next frame.
const FADE_FRAME: std::time::Duration = std::time::Duration::from_millis(16);

/// The lock object, plus whether it has been destroyed.
pub struct ExtSessionLock {
    pub proxy: ExtSessionLockV1,
}

impl App {
    /// A fresh output: tracked, and covered at once if the lock exists.
    pub fn add_output(&mut self, global: u32, wl_output: WlOutput) {
        let mut output = Output {
            global,
            wl_output,
            name: None,
            scale: 1,
            lock: None,
            power: None,
            lit: true,
        };
        self.watch_power(&mut output);
        self.cover(&mut output);
        self.outputs.push(output);
    }

    /// Ask for `output`'s panel power, if the manager is bound and it has
    /// no power object yet. Its first `mode` event says the state now.
    fn watch_power(&self, output: &mut Output) {
        if output.power.is_none()
            && let Some(manager) = self.output_power.as_ref()
        {
            output.power =
                Some(manager.get_output_power(&output.wl_output, &self.qh, output.global));
        }
    }

    /// The power manager arrived (after some outputs, perhaps): watch
    /// every output.
    pub fn watch_all_power(&mut self) {
        let mut outputs = std::mem::take(&mut self.outputs);
        for output in &mut outputs {
            self.watch_power(output);
        }
        self.outputs = outputs;
    }

    /// `output`'s panel went on or off (`zwlr_output_power_v1.mode`), or
    /// its power object failed (`lit` true: nothing says it is off).
    pub fn set_lit(&mut self, global: u32, lit: bool) {
        let Some(output) = self.output_mut(global) else {
            return;
        };
        if output.lit != lit {
            output.lit = lit;
            // The card may move to (or off) it.
            self.dirty_card();
        }
    }

    /// Give `output` its lock surface, if the lock exists and it has none.
    fn cover(&self, output: &mut Output) {
        if output.lock.is_some() || self.phase == Phase::Done {
            return;
        }
        let (Some(lock), Some(compositor), Some(subcompositor)) = (
            self.lock.as_ref(),
            self.compositor.as_ref(),
            self.subcompositor.as_ref(),
        ) else {
            return;
        };
        let surface = compositor.create_surface(&self.qh, output.global);
        let role =
            lock.proxy
                .get_lock_surface(&surface, &output.wl_output, &self.qh, output.global);
        // The bands (the clock's and the card's): synchronized (the
        // default), so their commits apply with the lock surface's and
        // every frame is whole.
        let band = || {
            let band = compositor.create_surface(&self.qh, output.global);
            let subsurface = subcompositor.get_subsurface(&band, &surface, &self.qh, output.global);
            (band, subsurface)
        };
        let bands = [band(), band()];
        output.lock = Some(LockSurface::new(OWNER, surface, role, bands));
    }

    /// Cover every output that has no lock surface yet (after the lock
    /// request goes out).
    pub fn cover_all(&mut self) {
        let mut outputs = std::mem::take(&mut self.outputs);
        for output in &mut outputs {
            self.cover(output);
        }
        self.outputs = outputs;
    }

    /// The output's global went away: its surface goes with it.
    pub fn remove_output(&mut self, global: u32) {
        let Some(at) = self.outputs.iter().position(|o| o.global == global) else {
            return;
        };
        let output = self.outputs.swap_remove(at);
        if let Some(lock) = output.lock {
            lock.destroy();
        }
        if let Some(power) = output.power {
            power.destroy();
        }
        if output.wl_output.version() >= 3 {
            output.wl_output.release();
        }
        if self.focus == Some(global) {
            self.focus = None;
        }
        // The card may move to another output now.
        self.dirty_card();
    }

    pub fn output_mut(&mut self, global: u32) -> Option<&mut Output> {
        self.outputs.iter_mut().find(|o| o.global == global)
    }

    /// The output that shows the card ([`card_output`]).
    pub fn card_output(&self) -> Option<u32> {
        card_output(
            self.focus,
            self.start_output.as_deref(),
            self.outputs.iter().map(|o| CardCandidate {
                global: o.global,
                name: o.name.as_deref(),
                configured: o.lock.as_ref().is_some_and(LockSurface::is_configured),
                lit: o.lit,
            }),
        )
    }

    /// The card's content changed: repaint it wherever it is.
    pub fn dirty_card(&mut self) {
        for output in &mut self.outputs {
            if let Some(lock) = output.lock.as_mut() {
                lock.repaint.card = true;
            }
        }
    }

    /// The clock's minute changed.
    pub fn dirty_clock(&mut self) {
        for output in &mut self.outputs {
            if let Some(lock) = output.lock.as_mut() {
                lock.repaint.clock = true;
            }
        }
    }

    /// A frame of the lock screen is on `global`'s output. The first one
    /// sets out for a screen reader: only now, so no bus can stand
    /// between the lock request and the lock screen.
    pub fn frame_shown(&mut self, global: u32) {
        if let Some(lock) = self.output_mut(global).and_then(|o| o.lock.as_mut()) {
            lock.shown = true;
            self.a11y.bridge.begin();
        }
    }

    /// Tells a screen reader what the turn drew, if one listens.
    pub fn tell_screen_reader(&mut self) {
        if !self.a11y.bridge.wanted() {
            return;
        }
        let now = Instant::now();
        let drawn = Drawn {
            state: self.policy.ui_state(now, self.entry.is_empty()),
            typing: self.policy.accepts_typing(),
            name: &self.ui.name,
            time: self.ui.clock.time(),
            date: self.ui.clock.date(),
            row: &self.ui.row,
            caps_lock: self.input.caps_lock(),
            layout: self.input.layout_name(),
            chars: self.entry.char_len(),
            caret: self.entry.caret_chars(),
            selected_all: self.entry.selected_all(),
        };
        self.a11y.turn(&drawn);
    }

    /// Keyboard focus entered `surface`.
    pub fn focus_surface(&mut self, surface: &WlSurface) {
        let global = self
            .outputs
            .iter()
            .find(|o| o.lock.as_ref().is_some_and(|l| &l.surface == surface))
            .map(|o| o.global);
        if global.is_some() && global != self.focus {
            self.focus = global;
            self.dirty_card();
        }
    }

    /// The compositor confirmed the lock.
    pub fn locked(&mut self) {
        if self.phase == Phase::Requested {
            self.phase = Phase::Locked;
            self.locked_at = Some(Instant::now());
            self.policy.locked();
            self.dirty_card();
        }
    }

    /// `finished`: the compositor refused the lock (before `locked`) or
    /// ended it (after). Never an unlock by us: nothing is unlocked here.
    pub fn finished(&mut self) {
        let code = match self.phase {
            Phase::Requested => {
                scoot_rt::print::warn(format_args!(
                    "scootlock: the compositor refused the lock (another locker holds it)"
                ));
                exit::REFUSED
            }
            Phase::Locked => {
                scoot_rt::print::warn(format_args!("scootlock: the compositor ended the lock"));
                exit::LEFT_LOCKED
            }
            Phase::Done => return,
        };
        self.phase = Phase::Done;
        if let Some(lock) = self.lock.take() {
            lock.proxy.destroy();
        }
        self.exit = Some(code);
    }

    /// One keyboard event.
    pub fn key_event(&mut self, event: wayland_client::protocol::wl_keyboard::Event) {
        let accepts = self.policy.accepts_typing();
        let action = self.input.on_event(event, &mut self.entry, accepts);
        if let Some(key) = self.input.take_key() {
            self.a11y.key(key);
        }
        self.key_action(action);
    }

    /// The repeat timer fired.
    pub fn key_repeat(&mut self) {
        let accepts = self.policy.accepts_typing();
        let action = self.input.on_repeat(&mut self.entry, accepts);
        if let Some(key) = self.input.take_key() {
            self.a11y.key(key);
        }
        self.key_action(action);
    }

    fn key_action(&mut self, action: KeyAction) {
        match action {
            KeyAction::Submit => self.submit(Instant::now()),
            KeyAction::Cancel | KeyAction::Cleared | KeyAction::Edited => {
                self.last_key = Some(Instant::now());
                self.policy.edited();
                // The first key after a failure returns to typing; a
                // lockout's message stays until it ends, and a running
                // check's (a module speaking) until the check ends.
                if !matches!(
                    self.policy.ui_state(Instant::now(), true),
                    UiState::Lockout { .. } | UiState::Checking { .. }
                ) {
                    self.ui.message = None;
                }
                self.dirty_card();
            }
            KeyAction::Indicators => self.dirty_card(),
            KeyAction::ScreenReader => self.screen_reader_key(),
            KeyAction::Next | KeyAction::Previous | KeyAction::Ignored => {}
        }
    }

    /// Super+Alt+S: the screen reader on or off (`screen_reader.rs`).
    /// A screen reader that already listens is told so; one that cannot
    /// start is said on the message row, which a listening one hears.
    fn screen_reader_key(&mut self) {
        let listens = self.a11y.bridge.listening();
        let warn =
            |what: &str| scoot_rt::print::warn(format_args!("scootlock: screen reader: {what}"));
        match self.screen_reader.press(Instant::now(), listens) {
            Pressed::Starting => {}
            Pressed::Queued => warn("starting once the last one has ended"),
            Pressed::Stopped => warn("stopped"),
            Pressed::AlreadyRunning => {
                warn(
                    "one is already running (something listens on the accessibility bus); starting none",
                );
                self.a11y.bridge.announce(
                    super::a11y::FIELD,
                    screen_reader::ALREADY_RUNNING,
                    scoot_dbus::atspi::Politeness::Polite,
                );
            }
            Pressed::CannotStart => self.cannot_start_reader(),
        }
    }

    /// Descriptor `slot` of the screen reader's was ready.
    pub fn screen_reader_ready(&mut self, slot: usize) {
        if self.screen_reader.ready(slot, Instant::now()) == Heard::CannotStart {
            self.cannot_start_reader();
        }
    }

    /// The reader could not start: said on the message row, unless the row
    /// carries a check's or a lockout's own words now, which stay; then it
    /// is only told to the bus.
    fn cannot_start_reader(&mut self) {
        scoot_rt::print::warn(format_args!(
            "scootlock: screen reader: {}",
            screen_reader::CANNOT_START
        ));
        let busy = self.worker.in_flight()
            || matches!(
                self.policy.ui_state(Instant::now(), self.entry.is_empty()),
                UiState::Lockout { .. } | UiState::Checking { .. }
            );
        if busy {
            self.a11y.bridge.announce(
                super::a11y::STATUS,
                screen_reader::CANNOT_START,
                scoot_dbus::atspi::Politeness::Polite,
            );
            return;
        }
        self.ui.message = Some(screen_reader::CANNOT_START.to_owned());
        self.dirty_card();
    }

    /// Enter: hand the field to the worker, if the policy allows a check
    /// now. While the check runs the field keeps its bytes, disabled (its
    /// dots stay on screen); the answer wipes it ([`Self::answered`]). A
    /// check that does not start wipes it at once.
    fn submit(&mut self, now: Instant) {
        if self.phase != Phase::Locked || !self.policy.may_submit(now, self.entry.is_empty()) {
            return;
        }
        match self.worker.submit(self.entry.secret_bytes()) {
            Ok(()) => {
                self.entry.set_disabled(true);
                self.policy.submitted(now);
                self.ui.message = None;
                self.notes.clear();
            }
            Err(SubmitError::Busy | SubmitError::TooLong) => self.entry.clear(),
            Err(SubmitError::Gone) => {
                self.entry.clear();
                self.worker_gone();
            }
        }
        self.dirty_card();
    }

    /// The check answered: the field's copy goes, whatever the verdict.
    fn answered(&mut self) {
        self.entry.clear();
        self.entry.set_disabled(false);
    }

    /// When a half-typed password is due to be wiped, if one is.
    pub fn idle_clear_deadline(&self) -> Option<Instant> {
        // While a check runs the field is held for its dots; the answer
        // wipes it.
        if self.entry.is_empty() || self.worker.in_flight() {
            return None;
        }
        self.last_key
            .and_then(|at| self.policy.idle_clear_at(at, self.idle_clear))
    }

    /// Wipe a half-typed password left [`App::idle_clear`] without a key: a
    /// password typed into the lock and walked away from does not sit in
    /// memory (or count dots on screen) indefinitely.
    pub fn clear_if_idle(&mut self, now: Instant) {
        if self.idle_clear_deadline().is_some_and(|due| now >= due) {
            self.entry.clear();
            self.last_key = None;
            self.dirty_card();
        }
    }

    /// The worker's eventfd is readable.
    pub fn worker_ready(&mut self) {
        let mut done = None;
        let mut noted = false;
        let notes = &mut self.notes;
        let polled = self.worker.poll(|event| match event {
            Event::Note(note) => {
                notes.push(note);
                noted = true;
            }
            Event::Done(result) => done = Some(result),
        });
        if noted {
            self.ui.message = self.notes.joined();
            self.dirty_card();
        }
        if let Some(result) = done {
            self.answered();
            match result {
                Ok(proof) => self.unlock(proof),
                Err(rejection) => {
                    self.policy
                        .rejected(Instant::now(), rejection.wrong_password);
                    self.ui.message = self.notes.message_for(&rejection);
                    self.dirty_card();
                }
            }
        }
        if polled == Err(Gone) && self.exit.is_none() {
            self.answered();
            self.worker_gone();
        }
    }

    /// The worker can never answer again: stop, leaving the session
    /// locked for a new locker to take over.
    fn worker_gone(&mut self) {
        scoot_rt::print::warn(format_args!(
            "scootlock: the authentication thread is gone; exiting with the session still \
             locked (run a locker again to unlock)"
        ));
        self.exit = Some(exit::LEFT_LOCKED);
    }

    /// Write the ready line if it is due (see `ready.rs`), and say when to
    /// look again if it is not: the loop's timer covers the grace.
    pub fn check_ready(&mut self, now: Instant) -> Option<Instant> {
        self.ready.as_ref()?;
        if self.phase != Phase::Locked {
            return None;
        }
        let all_shown = self
            .outputs
            .iter()
            .all(|o| o.lock.as_ref().is_some_and(|l| l.shown));
        let verdict = ready::verdict(self.locked_at, all_shown, now);
        if verdict == Verdict::Grace {
            for output in &self.outputs {
                if !output.lock.as_ref().is_some_and(|l| l.shown) {
                    scoot_rt::print::warn(format_args!(
                        "scootlock: ready before every output showed the lock screen: \
                         output {} has not (the compositor's own lock backdrop covers it)",
                        output.name.as_deref().unwrap_or("(unnamed)")
                    ));
                }
            }
        }
        match verdict {
            Verdict::Wait(due) => due,
            Verdict::Shown | Verdict::Grace => {
                if let Some(fd) = self.ready.take() {
                    fd.signal();
                }
                None
            }
        }
    }

    /// End the lock. The only call to `unlock_and_destroy` in scootlock,
    /// and it takes the proof only a successful check produces.
    fn unlock(&mut self, proof: Authenticated) {
        // `unlock_and_destroy` before `locked` is a protocol error, and
        // no check can start before `locked` (`submit`): this cannot be
        // reached otherwise, and refusing here keeps the session locked.
        if self.phase != Phase::Locked {
            return;
        }
        let Some(lock) = self.lock.take() else {
            return;
        };
        // The proof is spent here: taking it by value is the point.
        let _spent: Authenticated = proof;
        lock.proxy.unlock_and_destroy();
        self.phase = Phase::Done;
        self.exit = Some(exit::UNLOCKED);
    }

    /// Draw whatever each output is owed.
    pub fn present_all(&mut self) {
        let Some(shm) = self.shm.clone() else {
            return;
        };
        let card_global = self.card_output();
        let now = Instant::now();
        let state = self.policy.ui_state(now, self.entry.is_empty());
        let elapsed_ms = self.policy.elapsed_ms(now);
        let caps_lock = self.input.caps_lock();
        let Ui {
            look,
            text,
            clock,
            name,
            avatar,
            message,
            row,
            epoch,
            field,
            backdrops,
            ..
        } = &mut self.ui;
        // The row's line for this frame, on its own millisecond clock
        // (wrapping, as the kit's clocks do).
        let now_ms = now.saturating_duration_since(*epoch).as_millis() as u32;
        let shown = view::row_for(state, self.policy.lockout_over(now), message.as_deref());
        view::show_row(row, now_ms, shown);
        let frame = row.observe(now_ms);
        // The field's next frame is due: the card owes it.
        let field_due = self.field_wake.is_some_and(|at| now >= at);
        if field_due {
            self.field_wake = None;
        }
        for output in &mut self.outputs {
            let owes = frame.changed || (field_due && card_global == Some(output.global));
            if let Some(lock) = output.lock.as_mut().filter(|_| owes) {
                lock.repaint.card = true;
            }
        }
        self.row_wake = (frame.wake_ms == Some(0)).then(|| now + FADE_FRAME);
        field.begin(now_ms);
        let reduced_motion = look.reduced_motion();
        let layout = self.input.layout_name().map(crate::view::short_layout);
        for output in &mut self.outputs {
            let Some(lock) = output.lock.as_mut() else {
                continue;
            };
            // The backdrop picture is read only for a rebuild, and dropped
            // after it.
            let picture = if lock.needs_rebuild(output.scale) {
                picture_for(backdrops.as_deref(), output.name.as_deref())
            } else {
                None
            };
            let has_card = card_global == Some(output.global);
            let card = has_card.then(|| CardContent {
                name,
                entry: &self.entry,
                field: scootui::entry::FieldView {
                    elapsed_ms,
                    reduced_motion,
                    ..view::field_view(state, caps_lock, layout)
                },
                message: row,
            });
            let mut inputs = FrameInputs {
                look,
                side: look.side,
                size: Size::Fixed,
                known: true,
                text: text.as_mut(),
                picture: picture.as_ref(),
                clock,
                card,
                avatar,
                field: has_card.then_some(&mut *field),
            };
            lock.present(
                output.scale,
                &mut inputs,
                &shm,
                self.presentation.as_ref(),
                &self.qh,
                output.global,
            );
        }
        self.field_wake = field.wake(now, self.field_wake);
    }
}

/// The backdrop picture scootbg made for the output named `name`, if
/// there is one that passes every check.
fn picture_for(dir: Option<&std::path::Path>, name: Option<&str>) -> Option<backdrop::Picture> {
    let (dir, name) = (dir?, name?);
    let entries = match backdrop::read_index(dir) {
        Ok(entries) => entries,
        Err(error) => {
            scoot_rt::print::warn(format_args!(
                "scootlock: the backdrop index: {error}; using the look's color"
            ));
            return None;
        }
    };
    let entry = entries.into_iter().find(|e| e.output == name)?;
    match backdrop::load_picture(&entry.file) {
        Ok(picture) => Some(picture),
        Err(error) => {
            scoot_rt::print::warn(format_args!(
                "scootlock: the backdrop for {name}: {error}; using the look's color"
            ));
            None
        }
    }
}
