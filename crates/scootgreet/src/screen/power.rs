//! The login screen's power buttons: Suspend, Restart and Shut down in the
//! corner, through logind (`logind`) or a configured command
//! (`settings`), gated by what the system offers, with the auth kit's
//! inline confirm for Restart and Shut down (`control`).
//!
//! **Nothing here waits on greetd, and nothing in the login waits on this.**
//! The screen has one thread and one `poll`: greetd's socket, the system
//! bus and a command's pidfd are each one more descriptor in it, so a PAM
//! module that holds greetd (a fingerprint reader waiting for a finger)
//! leaves the buttons working, and a logind that never answers leaves the
//! login working. A call that is never answered keeps its button busy for
//! `logind::FLIGHT_TTL`, no longer.
//!
//! **When.** The bus is dialled once the first frame is on screen, so a
//! slow bus never delays the login screen. The dial itself is synchronous
//! (scoot-dbus's `Link`, as the bar's): a bus that accepts the connection
//! and then stalls its handshake holds the screen's loop, keys included,
//! for at most scoot-dbus's 2 s set-up bound, once, and again on a
//! reconnect. Until logind has answered, its actions are off; an action
//! with a command is on from the start.
//!
//! **What a refusal says.** The line under the row, in plain words, and the
//! D-Bus error on stderr. It stays until the next press.

use std::os::fd::BorrowedFd;
use std::time::Instant;

use rustix::event::PollFlags;
use scoot_dbus::link::{Addr, Link};
use scootui::auth_screen::input::KeyAction;
use scootui::entry::{ConfirmFocus, PickerKind, PowerAction, PowerActions, PowerCan, Stop};
use scootui::text::Text;

use command::{Ended, Running};
use control::{Control, Effect, Route};
use logind::{Done, Logind};
pub use pointer::PickPointer;
pub use present::Place;
pub use row::{CornerHit, Row};
use settings::Commands;

mod command;
pub mod control;
pub mod logind;
mod pointer;
mod present;
mod row;
pub mod settings;

#[cfg(test)]
mod fake_logind;
#[cfg(test)]
mod tests;

/// The most descriptors the row adds to the screen's `poll`: the bus link's
/// (its socket, or the wait's watch and timer) and a pidfd per action.
pub const MAX_FDS: usize = 5;

/// Which of the row's sources a descriptor is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The link's source by its number.
    Bus(usize),
    /// A command's end.
    Command(PowerAction),
}

/// Why an action did not happen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Why {
    /// An inhibitor holds it.
    Blocked,
    /// logind wants authentication the login screen cannot give.
    NotAllowed,
    /// Anything else: no logind, no answer, an error.
    Failed,
    /// The configured command could not start or failed.
    Command,
    /// The configured command did not end in time, and was killed.
    Hung,
}

/// What the row says when `action` did not happen.
fn refusal(action: PowerAction, why: Why) -> String {
    let verb = match action {
        PowerAction::Suspend => "suspend",
        PowerAction::Restart => "restart",
        PowerAction::ShutDown => "shut down",
    };
    match why {
        Why::Blocked => format!("Can't {verb} right now. Another session is blocking it."),
        Why::NotAllowed => format!("Can't {verb} from the login screen on this system."),
        Why::Failed => format!("Can't {verb} right now. Try again."),
        Why::Command => format!("Can't {verb}: its command failed."),
        Why::Hung => format!("Can't {verb}: its command did not finish."),
    }
}

/// What a logind error name means for the person at the screen.
fn why_refused(name: &str) -> Why {
    if name.contains("Inhibit") {
        Why::Blocked
    } else if name.ends_with(".InteractiveAuthorizationRequired")
        || name.ends_with(".AccessDenied")
        || name.ends_with(".AuthFailed")
    {
        Why::NotAllowed
    } else {
        Why::Failed
    }
}

pub struct Power {
    commands: Commands,
    control: Control,
    /// Where the system bus is, until [`Self::begin`] dials it.
    addr: Option<Addr>,
    link: Option<Link<Logind>>,
    running: [Option<Running>; 3],
    /// The last refusal, for the line under the row.
    refused: Option<String>,
    /// The drawn row, once the screen is up.
    row: Option<Row>,
    /// The row looks different from what was drawn last.
    dirty: bool,
    /// The chip's focus ring as last drawn: a focus move redraws it.
    chip_ring: bool,
    /// The confirm last drawn, and what in it had focus: said on stderr
    /// when it changes, so a journal (or a test) shows what was asked.
    told: Option<(PowerAction, ConfirmFocus)>,
    pointer: pointer::Pointer,
    /// Whether the row, and the chip, have room on the card's window
    /// (`Row::room`): without it they are left out of the focus chain.
    room: (bool, bool),
    /// The user row's and the chip's stops as the screen gave them.
    choices: Option<(Stop, Stop)>,
}

impl Power {
    /// The row with `commands` and the system bus at `addr`; nothing is
    /// dialled yet.
    pub fn new(commands: Commands, addr: Addr) -> Self {
        let mut power = Self {
            commands,
            control: Control::new(),
            addr: Some(addr),
            link: None,
            running: [None, None, None],
            refused: None,
            row: None,
            dirty: true,
            chip_ring: false,
            told: None,
            pointer: pointer::Pointer::default(),
            room: (true, true),
            choices: None,
        };
        power.control.set_can(power.can());
        power
    }

    /// The system bus's address from the environment
    /// (`DBUS_SYSTEM_BUS_ADDRESS`, else the standard socket).
    pub fn system_bus() -> Addr {
        Addr::Path(scoot_dbus::conn::system_bus_path())
    }

    /// Dials the bus, once: the first frame is up. The set-up runs on the
    /// screen's `poll`, so a bus that never answers holds up no frame and
    /// no key.
    pub fn begin(&mut self) {
        if let Some(addr) = self.addr.take() {
            self.link = Some(Link::start_dialing_on(
                "power",
                "system bus",
                addr,
                Logind::start,
            ));
            self.refresh();
        }
    }

    /// Whether [`Self::begin`] has run: the row shows from then on.
    pub fn begun(&self) -> bool {
        self.addr.is_none()
    }

    /// What is offered: an action with a command always, one without when
    /// logind said `yes` or `challenge`.
    pub fn can(&self) -> PowerCan {
        let logind = self.link.as_ref().and_then(Link::live);
        let offered = |action| {
            self.commands.get(action).is_some()
                || logind.and_then(|l| l.answer(action)).unwrap_or(false)
        };
        PowerCan {
            suspend: offered(PowerAction::Suspend),
            restart: offered(PowerAction::Restart),
            shut_down: offered(PowerAction::ShutDown),
        }
    }

    /// Whether a confirm is open.
    pub fn armed(&self) -> bool {
        self.control.widget().armed().is_some()
    }

    /// The row's state, for the tests.
    #[cfg(test)]
    pub fn control(&self) -> &Control {
        &self.control
    }

    /// The refusal under the row.
    pub fn refused(&self) -> Option<&str> {
        self.refused.as_deref()
    }

    /// The row button that has focus, if one does.
    pub fn focused_action(&self) -> Option<PowerAction> {
        self.control.focused_action()
    }

    /// What the row offers and which confirm is open.
    pub fn widget(&self) -> &scootui::entry::PowerActions {
        self.control.widget()
    }

    /// Whether the row is on screen: dialled, and with room.
    pub fn row_shown(&self) -> bool {
        self.begun() && self.room.0
    }

    /// Whether the session chip is on screen and in the focus chain.
    pub fn chip_shown(&self) -> bool {
        self.choices
            .is_some_and(|(_, sessions)| self.chip_stop(sessions).enabled)
    }

    /// Whether keys are the row's rather than the field's.
    pub fn has_focus(&self) -> bool {
        self.control.has_focus()
    }

    /// The row (and the chip) look different: draw them again.
    pub fn repaint(&mut self) {
        self.dirty = true;
    }

    /// The user row's and the chip's stops in the focus chain
    /// (`Control::set_choices`).
    pub fn set_choices(&mut self, users: Stop, sessions: Stop) {
        let before = self.has_focus();
        self.choices = Some((users, sessions));
        self.control.set_choices(users, self.chip_stop(sessions));
        if before != self.has_focus() {
            self.dirty = true;
        }
    }

    /// The picker that has focus, if one does.
    pub fn picker_focus(&self) -> Option<PickerKind> {
        self.control.picker_focus()
    }

    /// Whether `kind`'s picker draws the keyboard's focus ring.
    pub fn picker_ring(&self, kind: PickerKind) -> bool {
        self.control.picker_ring(kind)
    }

    /// A click on `kind`'s row or chip: focus moves there.
    pub fn pointer_picker(&mut self, kind: PickerKind, now: Instant) {
        let effect = self.control.pointer_picker(kind);
        self.act(effect, now);
    }

    /// Focus goes to the field.
    pub fn focus_field(&mut self) {
        self.dirty |= self.control.focus_field();
    }

    /// A key the field's keyboard does not decode, typed while a picker
    /// has focus (`Control::picker_key`).
    pub fn picker_key(&mut self, keysym: u32, text: &str, now: Instant, now_ms: u32) -> Route {
        let before = self.has_focus();
        let route = self.control.picker_key(keysym, text, now_ms);
        if before != self.has_focus() {
            self.dirty = true;
        }
        if let Route::Taken(effect) = route {
            self.act(effect, now);
        }
        route
    }

    /// Where the session popup's entry, or the chip, is under the pointer
    /// at `(x, y)` on the popup's surface.
    pub fn popup_hit(
        &self,
        text: &scootui::text::Text,
        picker: &scootui::entry::SessionPicker,
        x: f64,
        y: f64,
    ) -> Option<CornerHit> {
        self.row.as_ref()?.popup_hit(text, picker, x, y)
    }

    /// A key; `Route::Field` gives it to the login. `field_tab`: the
    /// field takes Tab itself (a typed username, which Tab enters);
    /// `field_back`: and Shift+Tab (a step after the username, which it
    /// leaves for the username); `to_row`: Shift+Tab and Escape go to the
    /// user row instead (a person picked on it).
    pub fn key(
        &mut self,
        action: KeyAction,
        now: Instant,
        now_ms: u32,
        field_tab: bool,
        field_back: bool,
        to_row: bool,
    ) -> Route {
        self.sync_busy(now);
        let before = self.has_focus();
        self.control.set_field_keys(field_tab, field_back);
        self.control.set_back_to_row(to_row);
        let route = self.control.key(action, now_ms);
        if !before && self.has_focus() {
            self.ask_if_stale(now);
        }
        if before != self.has_focus() {
            self.dirty = true;
        }
        if let Route::Taken(effect) = route {
            self.act(effect, now);
        }
        route
    }

    /// Space typed while a power button has focus: activates it.
    /// `Route::Field` when the row does not have focus.
    pub fn space(&mut self, now: Instant, now_ms: u32) -> Route {
        self.sync_busy(now);
        let before = self.has_focus();
        let route = self.control.space(now_ms);
        if before != self.has_focus() {
            self.dirty = true;
        }
        if let Route::Taken(effect) = route {
            self.act(effect, now);
        }
        route
    }

    /// The app's clock moved on.
    pub fn tick(&mut self, now: Instant, now_ms: u32) -> bool {
        let reaped = self.reap(now);
        self.dirty |= reaped;
        self.sync_busy(now);
        let effect = self.control.tick(now_ms);
        self.act(effect, now) || reaped
    }

    /// When [`Self::tick`] has something to do, in ms from `now`
    /// (`now_ms` on the app's clock): the confirm's timers, or a command
    /// to kill.
    pub fn next_wake(&self, now: Instant, now_ms: u32) -> Option<u32> {
        let command = self
            .running
            .iter()
            .flatten()
            .filter_map(|running| running.wake(now))
            .map(|left| u32::try_from(left.as_millis()).unwrap_or(u32::MAX))
            .min();
        [self.control.next_wake(now_ms), command]
            .into_iter()
            .flatten()
            .min()
    }

    /// Hands `add` each descriptor to poll, with its source.
    pub fn watch<'a>(&'a self, add: &mut dyn FnMut(BorrowedFd<'a>, PollFlags, Source)) {
        if let Some(link) = &self.link {
            let mut at = 0;
            link.watch(&mut |fd, flags| {
                add(fd, flags, Source::Bus(at));
                at += 1;
            });
        }
        for action in PowerAction::ALL {
            if let Some(fd) = self
                .running
                .get(action.index())
                .and_then(Option::as_ref)
                .and_then(Running::fd)
            {
                add(fd, PollFlags::IN, Source::Command(action));
            }
        }
    }

    /// `source` is ready. Whether the row changed.
    pub fn on_ready(&mut self, source: Source, flags: PollFlags) -> bool {
        let mut changed = match source {
            Source::Bus(at) => match self.link.as_mut() {
                Some(link) => link.on_ready(at, flags, &mut |logind, event| logind.apply(event)),
                None => false,
            },
            Source::Command(_) => false,
        };
        changed |= self.reap(Instant::now());
        changed |= self.heard();
        self.dirty |= changed;
        self.sync_busy(Instant::now());
        changed
    }

    /// What logind said: the offers, and how calls ended.
    fn heard(&mut self) -> bool {
        let mut changed = false;
        if let Some(logind) = self.link.as_mut().and_then(Link::live_mut) {
            for action in PowerAction::ALL {
                match logind.take_done(action) {
                    None | Some(Done::Taken) => {}
                    Some(Done::Refused(name)) => {
                        crate::say::warning(format_args!(
                            "scootgreet: power: logind refused {}: {name}",
                            logind::do_member(action)
                        ));
                        self.refused = Some(refusal(action, why_refused(&name)));
                        changed = true;
                    }
                    Some(Done::Unreadable) => {
                        crate::say::warning(format_args!(
                            "scootgreet: power: logind gave no usable answer to {}",
                            logind::do_member(action)
                        ));
                        self.refused = Some(refusal(action, Why::Failed));
                        changed = true;
                    }
                }
            }
        }
        changed | self.refresh()
    }

    /// The offers again; whether they changed what shows.
    fn refresh(&mut self) -> bool {
        let can = self.offered();
        self.control.set_can(can).repaint
    }

    /// What the row offers: nothing while it has no room to show.
    fn offered(&self) -> PowerCan {
        if self.room.0 {
            self.can()
        } else {
            PowerCan {
                suspend: false,
                restart: false,
                shut_down: false,
            }
        }
    }

    /// The chip's stop, off while the chip has no room to show.
    fn chip_stop(&self, sessions: Stop) -> Stop {
        Stop {
            enabled: sessions.enabled && self.room.1,
            ..sessions
        }
    }

    /// Whether the session chip has room on the card's window: without
    /// it the chip and its popup are not shown.
    pub fn chip_has_room(&self) -> bool {
        self.room.1
    }

    /// The row was placed: what has room to show changed, the stops and
    /// the actions follow.
    fn roomed(&mut self, room: (bool, bool)) {
        if room == self.room {
            return;
        }
        self.room = room;
        self.control.set_can(self.offered());
        if let Some((users, sessions)) = self.choices {
            self.control.set_choices(users, self.chip_stop(sessions));
        }
        self.dirty = true;
    }

    /// A refusal the row has no room to say: the card says it instead.
    pub fn refusal_on_card(&self, text: &Text) -> Option<&str> {
        let said = self.refused.as_deref()?;
        let row = self.row.as_ref()?;
        (!row.says_under(text, said)).then_some(said)
    }

    fn ask_if_stale(&mut self, now: Instant) {
        if let Some(logind) = self.link.as_mut().and_then(Link::live_mut) {
            logind.ask_if_stale(now);
        }
    }

    /// Reaps the commands that have ended, and kills those past their
    /// time. Whether one had.
    fn reap(&mut self, now: Instant) -> bool {
        let mut changed = false;
        for action in PowerAction::ALL {
            let Some(slot) = self.running.get_mut(action.index()) else {
                continue;
            };
            let Some(ended) = slot.as_mut().and_then(|running| running.reap(now)) else {
                continue;
            };
            *slot = None;
            changed = true;
            let key = settings::KEYS[action.index()];
            match ended {
                Ended::Done => {}
                Ended::Failed(why) => {
                    crate::say::warning(format_args!(
                        "scootgreet: power: the {key} command: {why}"
                    ));
                    self.refused = Some(refusal(action, Why::Command));
                }
                Ended::Killed => {
                    crate::say::warning(format_args!(
                        "scootgreet: power: the {key} command ran past {} s and was killed",
                        command::COMMAND_TTL.as_secs()
                    ));
                    self.refused = Some(refusal(action, Why::Hung));
                }
            }
        }
        changed
    }

    fn sync_busy(&mut self, now: Instant) {
        let logind = self.link.as_ref().and_then(Link::live);
        for action in PowerAction::ALL {
            let busy = self
                .running
                .get(action.index())
                .is_some_and(Option::is_some)
                || logind.is_some_and(|l| l.busy(action, now));
            self.dirty |= self.control.set_busy(action, busy);
        }
    }

    /// Carries out what an input did. Whether the row changed.
    fn act(&mut self, effect: Effect, now: Instant) -> bool {
        if let Some(action) = effect.perform {
            self.perform(action, now);
        }
        let changed = effect.repaint || effect.perform.is_some();
        self.dirty |= changed;
        changed
    }

    fn perform(&mut self, action: PowerAction, now: Instant) {
        self.refused = None;
        if let Some(argv) = self.commands.get(action) {
            let Some(slot) = self.running.get_mut(action.index()) else {
                return;
            };
            if slot.is_some() {
                return;
            }
            match Running::spawn(argv, now) {
                Ok(running) => *slot = Some(running),
                Err(why) => {
                    crate::say::warning(format_args!(
                        "scootgreet: power: the {} command: {why}",
                        settings::KEYS[action.index()]
                    ));
                    self.refused = Some(refusal(action, Why::Command));
                }
            }
        } else {
            let sent = self
                .link
                .as_mut()
                .and_then(Link::live_mut)
                .is_some_and(|logind| logind.perform(action, now));
            if !sent {
                crate::say::warning(format_args!(
                    "scootgreet: power: no logind to call {} on",
                    logind::do_member(action)
                ));
                self.refused = Some(refusal(action, Why::Failed));
            }
        }
        self.sync_busy(now);
    }
}

/// Says on stderr when the confirm `widget` draws opens, moves its focus
/// or closes; `told` is what was said last.
fn tell(told: &mut Option<(PowerAction, ConfirmFocus)>, widget: &PowerActions) {
    let now = widget.armed().zip(widget.confirm_focus());
    if now == *told {
        return;
    }
    *told = now;
    match now {
        Some((action, focus)) => crate::say::info(format_args!(
            "scootgreet: power: confirm \"{}\" open, focus on {}",
            action.question(),
            match focus {
                ConfirmFocus::Cancel => "Cancel",
                ConfirmFocus::Action => action.label(),
            }
        )),
        None => crate::say::info(format_args!("scootgreet: power: confirm closed")),
    }
}
