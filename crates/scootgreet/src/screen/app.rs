//! The login screen's state on the Wayland side: the outputs and their
//! full-screen windows, the keyboard, the way to greetd, and what is drawn
//! from [`Flow`]. The `Dispatch` impls (`dispatch.rs`) and the loop
//! (`screen.rs`) call in here; nothing here blocks.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use scoot_rt::tz::tzif::Tz;
use scootui::auth_screen::clock::ClockText;
use scootui::auth_screen::drive::FieldDrive;
use scootui::auth_screen::input::{Input, KeyAction, KeyTarget};
use scootui::auth_screen::placement::{CardCandidate, card_output};
use scootui::auth_screen::surface::{FrameInputs, Owner, ScreenSurface, Size, Toplevel};
use scootui::auth_screen::view::{self, CardContent, Typed};
use scootui::entry::{
    Account, Avatar, FieldMotion, FieldView, KEY_BACKSPACE, KEY_DELETE, KEY_DOWN, KEY_END,
    KEY_HOME, KEY_KP_SPACE, KEY_PAGE_DOWN, KEY_PAGE_UP, KEY_SPACE, KEY_UP, MessageKind,
    MessageLine, PasswordFieldState, PickerKind, RowShare,
};
use scootui::text::Text;
use wayland_client::protocol::wl_compositor::WlCompositor;
use wayland_client::protocol::wl_keyboard::{self, WlKeyboard};
use wayland_client::protocol::wl_output::WlOutput;
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::protocol::wl_shm::WlShm;
use wayland_client::protocol::wl_subcompositor::WlSubcompositor;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Proxy, QueueHandle};
use wayland_protocols::wp::presentation_time::client::wp_presentation::WpPresentation;
use wayland_protocols::xdg::shell::client::xdg_wm_base::XdgWmBase;

use super::a11y::{A11y, Drawn};
use super::alive::Alive;
use super::config::Config;
use super::flow::{Broken, Field, Flow, Row, Wire};
use super::people::People;
use super::pick::users_row::UsersRow;
use super::power::control::Route;
use super::power::{Place, Power};
use super::wallpaper::Wallpaper;
use crate::greetd::answer_buf::AnswerBuf;
use crate::greetd::frame::Request;
use crate::greetd::link::Link;

const OWNER: Owner = Owner {
    name: "scootgreet",
    memfd: c"scootgreet",
    without: "the compositor",
};

/// How long a half-typed answer stays with no key: the lock screen's.
pub const FORGET: Duration = Duration::from_secs(10);
/// How soon a fading message row draws its next frame.
const FADE_FRAME: Duration = Duration::from_millis(16);
/// A window the compositor gives no size and whose output has none either.
const NO_SIZE: (u32, u32) = (1280, 720);

const HINT_USERNAME: &str = "Type your username to sign in";
const HINT_BACK: &str = "Press Escape to use another username";
const NUM_LOCK: &str = "Num Lock is on";

/// One `wl_output` and the window on it.
pub struct Output {
    pub global: u32,
    pub wl_output: WlOutput,
    pub name: Option<String>,
    pub scale: i32,
    /// The current mode's size, in pixels.
    pub mode: (i32, i32),
    pub screen: Option<ScreenSurface<Toplevel>>,
    /// The size of the window's next configure, logical px; 0 for none.
    pub asked: (i32, i32),
}

/// The connection to greetd and the buffer answers leave through.
pub struct Line {
    pub link: Option<Link>,
    frame: AnswerBuf,
}

impl Line {
    pub fn new() -> Self {
        Self {
            link: None,
            frame: AnswerBuf::new(),
        }
    }

    /// Passes on how a write went: one that failed ends the connection.
    fn after(&mut self, sent: Result<(), String>) -> Result<(), Broken> {
        sent.map_err(|error| {
            crate::say::warning(format_args!("scootgreet: {error}"));
            self.link = None;
            Broken
        })
    }
}

impl Wire for Line {
    fn send(&mut self, request: Request<'_>) -> Result<(), Broken> {
        let link = self.link.as_mut().ok_or(Broken)?;
        let sent = link.send(request).map_err(|error| error.to_string());
        self.after(sent)
    }

    fn answer(&mut self, answer: &[u8]) -> Result<(), Broken> {
        let link = self.link.as_mut().ok_or(Broken)?;
        let sent = match self.frame.encode(answer) {
            Ok(frame) => link.send_raw(frame).map_err(|error| error.to_string()),
            // Cannot be: what is typed is text no longer than an answer.
            Err(error) => Err(format!("an answer does not fit a frame: {error:?}")),
        };
        self.frame.wipe();
        self.after(sent)
    }
}

/// What the screen draws from.
pub struct Ui {
    pub config: Config,
    pub text: Option<Text>,
    pub clock: ClockText,
    pub tz: Tz,
    pub wallpaper: Wallpaper,
    /// What is wrong with the settings, for the message row.
    pub trouble: Option<String>,
    /// The keys that switch keyboard layouts.
    pub switch: Option<&'static str>,
    pub avatar: Avatar,
    /// Who `avatar` is of.
    pub avatar_of: String,
    pub row: MessageLine,
    /// The row's and the field's clock: milliseconds since this.
    pub epoch: Instant,
    pub field: FieldDrive,
    /// The field's state, and since when.
    pub state: (PasswordFieldState, Instant),
    /// Who is offered, and what is remembered.
    pub people: People,
}

pub struct App {
    pub qh: QueueHandle<App>,
    pub compositor: Option<WlCompositor>,
    pub subcompositor: Option<WlSubcompositor>,
    pub shm: Option<WlShm>,
    pub wm_base: Option<XdgWmBase>,
    pub presentation: Option<WpPresentation>,
    pub seat: Option<WlSeat>,
    pub keyboard: Option<WlKeyboard>,
    pub outputs: Vec<Output>,
    /// The output whose window has the keyboard.
    pub focus: Option<u32>,
    pub input: Input,
    pub flow: Flow,
    pub line: Line,
    pub greetd: PathBuf,
    pub ui: Ui,
    /// Suspend, Restart and Shut down.
    pub power: Power,
    pub alive: Alive,
    /// The message row is fading: draw the card again then.
    pub row_wake: Option<Instant>,
    /// The field is moving: draw the card again then.
    pub field_wake: Option<Instant>,
    /// What [`Self::arm`] said last.
    pub armed: Option<Instant>,
    /// The card's user row, while it lists people (`picking`).
    pub users_row: Option<UsersRow>,
    /// The user row looks different from what was drawn last.
    pub users_dirty: bool,
    /// The user row's focus ring as last drawn: a focus move redraws it.
    pub users_ring: bool,
    /// What a screen reader is told.
    pub a11y: A11y,
    /// The screen reader Super+Alt+S starts.
    pub reader: super::reader::Reader,
}

impl App {
    pub fn add_output(&mut self, global: u32, wl_output: WlOutput) {
        let mut output = Output {
            global,
            wl_output,
            name: None,
            scale: 1,
            mode: (0, 0),
            screen: None,
            asked: (0, 0),
        };
        self.cover(&mut output);
        self.outputs.push(output);
    }

    /// Gives `output` its window, once everything for one is bound.
    fn cover(&self, output: &mut Output) {
        if output.screen.is_some() {
            return;
        }
        let (Some(compositor), Some(subcompositor), Some(wm_base)) = (
            self.compositor.as_ref(),
            self.subcompositor.as_ref(),
            self.wm_base.as_ref(),
        ) else {
            return;
        };
        let global = output.global;
        let surface = compositor.create_surface(&self.qh, global);
        let xdg = wm_base.get_xdg_surface(&surface, &self.qh, global);
        let toplevel = xdg.get_toplevel(&self.qh, global);
        toplevel.set_title("scootgreet".to_owned());
        toplevel.set_app_id("scootgreet".to_owned());
        let band = || {
            let band = compositor.create_surface(&self.qh, global);
            let subsurface = subcompositor.get_subsurface(&band, &surface, &self.qh, ());
            (band, subsurface)
        };
        let bands = [band(), band()];
        // The commit that asks for the first configure.
        surface.commit();
        // Only after it: cage up to 0.2.1 aborts on a window that asks for
        // this before its first commit, and the text login would follow.
        toplevel.set_fullscreen(Some(&output.wl_output));
        output.screen = Some(ScreenSurface::new(
            OWNER,
            surface,
            Toplevel { xdg, toplevel },
            bands,
        ));
    }

    /// A window for every output that has none.
    pub fn cover_all(&mut self) {
        let mut outputs = std::mem::take(&mut self.outputs);
        for output in &mut outputs {
            self.cover(output);
        }
        self.outputs = outputs;
    }

    /// The output went, and its window with it. With the last one gone the
    /// login goes on unseen until another comes.
    pub fn remove_output(&mut self, global: u32) {
        let Some(at) = self.outputs.iter().position(|o| o.global == global) else {
            return;
        };
        let output = self.outputs.swap_remove(at);
        if let Some(screen) = output.screen {
            screen.destroy();
        }
        if output.wl_output.version() >= 3 {
            output.wl_output.release();
        }
        if self.focus == Some(global) {
            self.focus = None;
        }
        self.dirty_card();
    }

    pub fn output_mut(&mut self, global: u32) -> Option<&mut Output> {
        self.outputs.iter_mut().find(|o| o.global == global)
    }

    pub fn screen_mut(&mut self, global: u32) -> Option<&mut ScreenSurface<Toplevel>> {
        self.output_mut(global).and_then(|o| o.screen.as_mut())
    }

    /// The window on output `global` is to take the size it was last asked
    /// to.
    pub fn configure(&mut self, global: u32, serial: u32) {
        let Some(output) = self.output_mut(global) else {
            return;
        };
        let size = window_size(output.asked, output.mode, output.scale);
        if let Some(screen) = output.screen.as_mut() {
            screen.configure(serial, size.0, size.1);
        }
        // A first configure may bring the card here.
        self.dirty_card();
    }

    /// A frame of the screen is on some output.
    pub fn shown(&mut self, global: u32) {
        if let Some(screen) = self.screen_mut(global) {
            screen.shown = true;
            self.alive.shown(Instant::now());
            self.power.begin();
            self.a11y.bridge.begin();
            self.reader.begin();
        }
    }

    pub fn dirty_card(&mut self) {
        for screen in self.outputs.iter_mut().filter_map(|o| o.screen.as_mut()) {
            screen.repaint.card = true;
        }
    }

    pub fn dirty_clock(&mut self) {
        for screen in self.outputs.iter_mut().filter_map(|o| o.screen.as_mut()) {
            screen.repaint.clock = true;
        }
    }

    pub fn focus_surface(&mut self, surface: &WlSurface) {
        let global = self
            .outputs
            .iter()
            .find(|o| o.screen.as_ref().is_some_and(|s| &s.surface == surface))
            .map(|o| o.global);
        if global.is_some() && global != self.focus {
            self.focus = global;
            self.dirty_card();
        }
    }

    pub fn key_event(&mut self, event: wl_keyboard::Event) {
        // A key typed while a power button has focus is still the field's:
        // it goes in, and focus goes back there (`Control::key`). Space is
        // the button's: it activates it and never reaches the field.
        let row = self.power.has_focus();
        let picker = self.power.picker_focus();
        let type_ahead = self.ui.people.choice.pickers.users.is_open();
        let secret = self.flow.types_secret();
        let (field, open) = self.flow.target();
        let mut keys = RowKeys {
            field,
            open,
            row,
            picker,
            type_ahead,
            held: None,
            space: false,
            typed: false,
        };
        let mut action = self.input.on_event(event, &mut keys, open || row);
        if let Some(key) = self.input.take_key() {
            self.a11y.key(key, secret);
        }
        if action == KeyAction::ScreenReader {
            self.reader.toggle();
            return;
        }
        let space = keys.space;
        if let Some(held) = keys.held {
            self.held_key(held);
            return;
        }
        if row && !open && (keys.typed || action == KeyAction::Cleared) {
            // Typing on the row while the field takes none: focus goes back
            // to the field, and an open confirm closes (`Control::key`).
            // The field takes nothing.
            self.row_typed();
            return;
        }
        if action == KeyAction::Cleared && !open {
            // Ctrl+U while the field takes no typing.
            action = KeyAction::Ignored;
        } else if action == KeyAction::Cleared && row {
            // Ctrl+U typed on a button: it goes back to the field, cleared.
            self.flow.target().0.clear();
        }
        if space {
            let now = Instant::now();
            match self.power.space(now, self.ms(now)) {
                Route::Picker(kind, keysym) => self.picker_key(kind, keysym, " ", now),
                Route::Field | Route::Taken(_) => self.turned(),
            }
            return;
        }
        self.key_action(action);
    }

    /// A key a picker with focus takes as it is (`RowKeys::held`).
    fn held_key(&mut self, (keysym, c): (u32, char)) {
        let now = Instant::now();
        let mut buf = [0; 4];
        let text: &str = if c == '\0' {
            ""
        } else {
            c.encode_utf8(&mut buf)
        };
        match self.power.picker_key(keysym, text, now, self.ms(now)) {
            Route::Picker(kind, keysym) => self.picker_key(kind, keysym, text, now),
            Route::Field | Route::Taken(_) => self.turned(),
        }
    }

    /// The repeat timer fired. A held Space on a power button does not
    /// activate it again.
    pub fn key_repeat(&mut self) {
        let row = self.power.has_focus();
        let picker = self.power.picker_focus();
        let type_ahead = self.ui.people.choice.pickers.users.is_open();
        let secret = self.flow.types_secret();
        let (field, open) = self.flow.target();
        let mut keys = RowKeys {
            field,
            open,
            row,
            picker,
            type_ahead,
            held: None,
            space: false,
            typed: false,
        };
        let action = self.input.on_repeat(&mut keys, open || row);
        if let Some(key) = self.input.take_key() {
            self.a11y.key(key, secret);
        }
        if let Some(held) = keys.held {
            self.held_key(held);
        } else if row && !open && (keys.typed || action == KeyAction::Cleared) {
            self.row_typed();
        } else if !keys.space && !(action == KeyAction::Cleared && !open) {
            self.key_action(action);
        }
    }

    /// A key that would type, typed on the power row while the field takes
    /// none: the row's, as an edit (focus back to the field, a confirm
    /// closed), and nothing for the login.
    fn row_typed(&mut self) {
        let now = Instant::now();
        self.power
            .key(KeyAction::Edited, now, self.ms(now), false, false, false);
        self.turned();
    }

    fn key_action(&mut self, action: KeyAction) {
        if action == KeyAction::Ignored {
            return;
        }
        let now = Instant::now();
        // greetd has stopped answering: Escape leaves for the text login
        // from the field, the user row, the chip or a power button alike
        // (the screen says so), never only moving focus. An open confirm
        // or popup is closed first, as Escape always does: the next leaves.
        let pickers = &self.ui.people.choice.pickers;
        let open = self.power.armed() || pickers.users.is_open() || pickers.sessions.is_open();
        let quiet = action == KeyAction::Cancel && self.flow.is_quiet(now);
        if quiet && !open {
            self.power.focus_field();
            self.flow.key(&mut self.line, action, now);
            self.turned();
            return;
        }
        let field_tab = self.flow.tab_submits();
        // Shift+Tab from a typed name's password goes back to the name.
        let field_back = self.flow.previous_goes_back();
        // From a picked person's, Shift+Tab and Escape go to the user row
        // above (visual order; back to the list), the person still picked.
        let to_row = self.users_shown() && self.flow.chosen_person().is_some();
        match self
            .power
            .key(action, now, self.ms(now), field_tab, field_back, to_row)
        {
            // An open confirm or popup takes the Escape that closes it
            // (`Route::Taken`, `Route::Picker`): it is not also the one
            // that leaves.
            Route::Field => self.flow.key(&mut self.line, action, now),
            Route::Picker(kind, keysym) => {
                self.picker_key(kind, keysym, "", now);
                return;
            }
            Route::Taken(_) => {}
        }
        self.turned();
    }

    /// `now` on the row's, the field's and the power row's clock.
    pub fn ms(&self, now: Instant) -> u32 {
        now.saturating_duration_since(self.ui.epoch).as_millis() as u32
    }

    /// greetd's socket has something.
    pub fn greetd_ready(&mut self) {
        while let Some(link) = self.line.link.as_mut() {
            match link.recv() {
                Ok(Some(response)) => {
                    self.flow
                        .on_response(&mut self.line, &response, Instant::now());
                }
                Ok(None) => break,
                Err(error) => {
                    crate::say::warning(format_args!("scootgreet: {error}"));
                    self.line.link = None;
                    self.flow.offline(Instant::now());
                }
            }
            // A connection the flow gave up on is not read any further.
            self.turned();
        }
    }

    /// Reaches greetd, now or at the next try.
    pub fn connect(&mut self, now: Instant) {
        match Link::connect(&self.greetd) {
            Ok(link) => {
                self.line.link = Some(link);
                self.flow.connected(&mut self.line, now);
            }
            Err(error) => {
                crate::say::warning(format_args!(
                    "scootgreet: connecting to {}: {error}",
                    self.greetd.display()
                ));
                self.flow.offline(now);
            }
        }
        self.turned();
    }

    /// Time passed.
    pub fn tick(&mut self, now: Instant) {
        self.alive.tick(now);
        // The heartbeat alone draws nothing.
        if !self.armed.is_some_and(|due| now >= due) {
            return;
        }
        if self.flow.reconnect_at().is_some_and(|at| now >= at) {
            self.connect(now);
        }
        self.power.tick(now, self.ms(now));
        self.flow.tick(&mut self.line, now);
        self.flow.forget_if_idle(now, FORGET);
        self.turned();
    }

    /// When the screen next changes by itself; [`Self::tick`] is due then.
    pub fn arm(&mut self) -> Option<Instant> {
        let now = Instant::now();
        self.armed = [
            self.flow.deadline(now),
            self.flow.forget_at(FORGET),
            self.row_wake,
            self.field_wake,
            self.power
                .next_wake(now, self.ms(now))
                .map(|ms| now + Duration::from_millis(u64::from(ms))),
        ]
        .into_iter()
        .flatten()
        .min();
        self.armed
    }

    /// The flow may have moved on.
    pub(super) fn turned(&mut self) {
        if self.flow.reconnect_at().is_some() {
            self.line.link = None;
        }
        if self.flow.title() != self.ui.avatar_of {
            self.ui.avatar_of.clear();
            self.ui.avatar_of.push_str(self.flow.title());
            // Initials, whoever it is: a picture would say that there is
            // such an account.
            self.ui.avatar = Avatar::new(&self.ui.avatar_of, "");
        }
        self.sync_choice();
        self.dirty_card();
    }

    /// Tells a screen reader what the turn drew, if one can be told.
    pub fn tell_screen_reader(&mut self) {
        if !self.a11y.bridge.wanted() {
            return;
        }
        let users_shown = self.users_shown();
        let title = if users_shown {
            ""
        } else {
            self.ui
                .people
                .shown_title(&self.flow)
                .unwrap_or_else(|| self.flow.title())
        };
        let drawn = Drawn {
            flow: &self.flow,
            power: &self.power,
            pickers: &self.ui.people.choice.pickers,
            row: &self.ui.row,
            caps_lock: self.input.caps_lock(),
            users_shown,
            title,
        };
        self.a11y.turn(&drawn);
    }

    /// Makes the wallpaper for the windows that are up without it.
    pub fn hang_wallpaper(&mut self) {
        let waits = self.screens().any(|screen| {
            screen.shown && !screen.frame_pending && self.ui.wallpaper.owed(screen.frame_size())
        });
        if !waits {
            return;
        }
        let sizes: Vec<(u32, u32)> = self.screens().map(ScreenSurface::frame_size).collect();
        if let Err(why) = self.ui.wallpaper.make(&sizes) {
            crate::say::warning(format_args!("scootgreet: the wallpaper: {why}"));
            self.ui
                .trouble
                .get_or_insert_with(|| super::trouble(&format!("the wallpaper: {why}")));
            self.dirty_card();
            return;
        }
        for screen in self.outputs.iter_mut().filter_map(|o| o.screen.as_mut()) {
            if self.ui.wallpaper.of(screen.frame_size()).is_some() {
                screen.invalidate();
            }
        }
    }

    fn screens(&self) -> impl Iterator<Item = &ScreenSurface<Toplevel>> {
        self.outputs.iter().filter_map(|o| o.screen.as_ref())
    }

    /// Draws whatever each output is owed.
    pub fn present_all(&mut self) {
        let Some(shm) = self.shm.clone() else {
            return;
        };
        let card_global = card_output(
            self.focus,
            self.ui.config.output.as_deref(),
            self.outputs.iter().map(|o| CardCandidate {
                global: o.global,
                name: o.name.as_deref(),
                configured: o.screen.as_ref().is_some_and(ScreenSurface::is_configured),
                lit: true,
            }),
        );
        let sessions = &self.ui.people.choice.pickers.sessions;
        self.power.prepare(
            &mut self.outputs,
            card_global,
            &Place {
                compositor: self.compositor.as_ref(),
                subcompositor: self.subcompositor.as_ref(),
                qh: &self.qh,
                look: &self.ui.config.look,
                text: self.ui.text.as_ref(),
                text_scale: self.ui.config.text_scale,
                sessions: Some(sessions),
            },
        );
        if let Some(rows) = self.power.popup_rows() {
            self.ui.people.choice.pickers.sessions.set_rows_shown(rows);
        }
        // The chip lost its room (the output's scale changed, or it was
        // unplugged for a smaller one) with its popup open: the popup
        // closes and the field has focus, as Escape would leave it.
        if !self.power.chip_has_room() && self.ui.people.choice.pickers.sessions.close() {
            self.power.focus_field();
        }
        let users_shown = self.users_shown();
        self.prepare_users(card_global, super::picking::labelled(self.flow.prompt()));
        let now = Instant::now();
        let ui = &mut self.ui;
        let now_ms = now.saturating_duration_since(ui.epoch).as_millis() as u32;
        let layout = self.input.layout_name();
        let content = self.flow.field();
        let empty = match content {
            Field::Plain(entry) => entry.is_empty(),
            Field::Hidden(entry) => entry.is_empty(),
        };
        // A power refusal the row has no room to say under itself.
        let refused = ui
            .text
            .as_ref()
            .and_then(|text| self.power.refusal_on_card(text));
        let quiet = if !self.flow.at_rest() {
            Row::Empty
        } else if let Some(said) = refused {
            Row::Line(MessageKind::Error, said)
        } else if let Some(trouble) = &ui.trouble {
            Row::Line(MessageKind::Warning, trouble)
        } else if self.input.num_lock() {
            Row::Line(MessageKind::Hint, NUM_LOCK)
        } else if !empty || layout.is_some() {
            // The field names its keyboard layout there.
            Row::Empty
        } else if users_shown && self.flow.chosen_person().is_some() {
            // The user row above the field is how to pick someone else.
            Row::Empty
        } else if self.flow.can_go_back() {
            Row::Line(MessageKind::Hint, HINT_BACK)
        } else {
            Row::Line(MessageKind::Hint, HINT_USERNAME)
        };
        match self.flow.row(now) {
            Row::Countdown { left_ms } => {
                ui.row.set_lockout(now_ms, left_ms, Account::Typed, None);
            }
            Row::Line(kind, text) => ui.row.set(now_ms, kind, text),
            Row::Empty => match quiet {
                Row::Line(kind, text) => ui.row.set(now_ms, kind, text),
                _ => ui.row.clear(now_ms),
            },
        }
        let frame = ui.row.observe(now_ms);
        let field_due = self.field_wake.is_some_and(|at| now >= at);
        if field_due {
            self.field_wake = None;
        }
        for output in &mut self.outputs {
            if let Some(screen) = output.screen.as_mut()
                && (frame.changed || (field_due && card_global == Some(output.global)))
            {
                screen.repaint.card = true;
            }
        }
        self.row_wake = (frame.wake_ms == Some(0)).then(|| now + FADE_FRAME);
        let state = self.flow.state();
        if ui.state.0 != state {
            ui.state = (state, now);
        }
        ui.field.begin(now_ms);
        let view = FieldView {
            state,
            focused: !self.power.has_focus(),
            caps_lock: self.input.caps_lock(),
            layout: layout.map(view::short_layout),
            layout_name: layout,
            layout_switch: ui.switch,
            prompt: self.flow.prompt(),
            elapsed_ms: now.saturating_duration_since(ui.state.1).as_millis() as u32,
            reduced_motion: ui.config.look.reduced_motion(),
            compact: false,
            motion: FieldMotion::SETTLED,
            row: RowShare::None,
        };
        let look = &ui.config.look;
        // The picked person as the list shows them; anyone typed by what was
        // typed.
        let (name, avatar) = match ui.people.shown(&self.flow) {
            // The row names them: the card leaves its own name out.
            _ if users_shown => ("", &mut ui.avatar),
            Some((title, avatar)) => (title, avatar),
            None => (self.flow.title(), &mut ui.avatar),
        };
        let mut stage = Stage {
            known: self.flow.names_someone() && !users_shown,
            name,
            view,
            card_global,
            size: Size::Fitted(ui.config.text_scale),
            look,
            text: ui.text.as_mut(),
            wallpaper: &ui.wallpaper,
            clock: &ui.clock,
            row: &ui.row,
            avatar,
            field: &mut ui.field,
            shm: &shm,
            presentation: self.presentation.as_ref(),
            qh: &self.qh,
        };
        for output in &mut self.outputs {
            match content {
                Field::Plain(entry) => stage.present(output, entry),
                Field::Hidden(entry) => stage.present(output, entry),
            }
        }
        self.field_wake = ui.field.wake(now, self.field_wake);
        self.power.draw(
            &self.outputs,
            &shm,
            &self.qh,
            self.ui.text.as_mut(),
            &self.ui.config.look,
            Some(&self.ui.people.choice.pickers.sessions),
        );
        self.draw_users();
    }
}

/// One turn's frame, before it is known what is typed into.
struct Stage<'a> {
    /// The card shows an avatar: someone is named, and no user row names
    /// them instead.
    known: bool,
    /// The card's title.
    name: &'a str,
    view: FieldView<'a>,
    card_global: Option<u32>,
    size: Size,
    look: &'a scootui::auth_screen::look::Look,
    text: Option<&'a mut Text>,
    wallpaper: &'a Wallpaper,
    clock: &'a ClockText,
    row: &'a MessageLine,
    avatar: &'a mut Avatar,
    field: &'a mut FieldDrive,
    shm: &'a WlShm,
    presentation: Option<&'a WpPresentation>,
    qh: &'a QueueHandle<App>,
}

impl Stage<'_> {
    fn present<T: Typed>(&mut self, output: &mut Output, entry: &T) {
        let Some(screen) = output.screen.as_mut() else {
            return;
        };
        let has_card = self.card_global == Some(output.global);
        let size = screen.next_size(output.scale);
        let mut inputs = FrameInputs {
            look: self.look,
            side: self.look.side,
            size: self.size,
            known: self.known,
            text: self.text.as_deref_mut(),
            picture: size.and_then(|size| self.wallpaper.of(size)),
            clock: self.clock,
            card: has_card.then_some(CardContent {
                name: self.name,
                entry,
                field: self.view,
                message: self.row,
            }),
            avatar: self.avatar,
            field: has_card.then_some(&mut *self.field),
        };
        screen.present(
            output.scale,
            &mut inputs,
            self.shm,
            self.presentation,
            self.qh,
            output.global,
        );
    }
}

/// The size of a window asked to be `asked`, where 0 leaves it to the
/// window: its output's, at the output's scale.
fn window_size(asked: (i32, i32), mode: (i32, i32), scale: i32) -> (u32, u32) {
    let side = |asked: i32, mode: i32, otherwise: u32| {
        u32::try_from(asked)
            .ok()
            .filter(|&side| side > 0)
            .or_else(|| u32::try_from(mode / scale.max(1)).ok().filter(|&s| s > 0))
            .unwrap_or(otherwise)
    };
    (
        side(asked.0, mode.0, NO_SIZE.0),
        side(asked.1, mode.1, NO_SIZE.1),
    )
}

/// The field as the keyboard sees it while the power row may have focus:
/// with the row focused, Space is kept out of the field (`space`) for the
/// button, and other keys reach the field only while it takes typing. A key
/// that would type, typed on the row while the field takes none, is
/// `typed`: it still takes focus back to the field and closes a confirm,
/// and the field drops its text.
struct RowKeys<'a> {
    field: &'a mut dyn KeyTarget,
    open: bool,
    row: bool,
    /// The picker with focus: it takes Up, Down, Home, End, Page Up and
    /// Page Down as they are (`held`), and the user row's open menu a
    /// letter, its type-ahead. None reach the field.
    picker: Option<PickerKind>,
    /// The user row's menu is open: a letter is its type-ahead. On the
    /// closed row a letter is typed, as on any control.
    type_ahead: bool,
    held: Option<(u32, char)>,
    space: bool,
    typed: bool,
}

impl KeyTarget for RowKeys<'_> {
    fn clear(&mut self) {
        // Escape on a power button goes back to the field and keeps what is
        // in it; Ctrl+U there is cleared by `App::key_event` once it is
        // known to be one.
        if self.open && !self.row {
            self.field.clear();
        }
    }

    fn apply_key(&mut self, keysym: u32, ctrl: bool, text: &str) -> bool {
        if let Some(kind) = self.picker
            && !ctrl
        {
            let moves = matches!(
                keysym,
                KEY_UP | KEY_DOWN | KEY_HOME | KEY_END | KEY_PAGE_UP | KEY_PAGE_DOWN
            );
            let mut chars = text.chars();
            let letter = match (chars.next(), chars.next()) {
                (Some(c), None)
                    if kind == PickerKind::Users && self.type_ahead && c.is_alphabetic() =>
                {
                    Some(c)
                }
                _ => None,
            };
            if moves || letter.is_some() {
                self.held = Some((keysym, letter.unwrap_or('\0')));
                return false;
            }
        }
        if self.row && !ctrl && (keysym == KEY_SPACE || keysym == KEY_KP_SPACE) {
            self.space = true;
            return false;
        }
        if self.row && !self.open {
            // Text, or an edit of it (Backspace, Delete): what the field
            // would take if it were open.
            self.typed = !ctrl
                && (text.chars().any(|c| !c.is_control())
                    || keysym == KEY_BACKSPACE
                    || keysym == KEY_DELETE);
            return false;
        }
        self.open && self.field.apply_key(keysym, ctrl, text)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;
    use std::os::unix::net::UnixListener;

    use super::{AnswerBuf, Line, Link, NO_SIZE, Wire as _, window_size};

    #[test]
    fn a_sent_answer_leaves_nothing_in_the_frame_it_left_in() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("greetd");
        let greetd = UnixListener::bind(&path).unwrap();
        let zeros = |frame: &AnswerBuf| frame.raw().iter().all(|&byte| byte == 0);
        let mut line = Line::new();
        line.link = Some(Link::connect(&path).unwrap());
        line.answer(b"correct horse").unwrap();
        assert!(zeros(&line.frame), "after a write that went out");
        let mut sent = [0; 4];
        let (mut theirs, _) = greetd.accept().unwrap();
        theirs.read_exact(&mut sent).unwrap();
        let mut body = vec![0; u32::from_ne_bytes(sent) as usize];
        theirs.read_exact(&mut body).unwrap();
        assert!(String::from_utf8(body).unwrap().contains("correct horse"));
        scoot_rt::test_support::hang_up(theirs);
        assert!(line.answer(b"correct horse").is_err());
        assert!(zeros(&line.frame), "after one that did not");
    }

    #[test]
    fn a_window_takes_the_size_asked_for_then_its_outputs_then_any() {
        assert_eq!(window_size((800, 600), (1920, 1080), 1), (800, 600));
        assert_eq!(window_size((0, 0), (3840, 2160), 2), (1920, 1080));
        assert_eq!(window_size((800, 0), (1920, 1080), 1), (800, 1080));
        assert_eq!(window_size((0, 0), (0, 0), 0), NO_SIZE);
        assert_eq!(window_size((-5, i32::MIN), (0, 0), 1), NO_SIZE);
    }
}
