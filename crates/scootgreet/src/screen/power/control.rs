//! Where keys and the pointer go now that the login screen has power
//! buttons, and what the row does with them. Pure: no Wayland, no clock, no
//! bus. The app feeds it and acts on [`Effect::perform`].
//!
//! The focus chain is the auth kit's (`scootui::entry::AuthChain`), in
//! the order the screen draws: the user row, the field, the session chip,
//! then Suspend, Restart and Shut down; in a top corner with the chip on
//! its own line under the buttons, the buttons, then the chip. The keys arrive already
//! decoded by the field's keyboard (`KeyAction`), so only the ones the row
//! needs are given to the chain, as the keysyms they came from:
//!
//! - **On the field**, Tab and Shift+Tab move in the visual order (WCAG
//!   2.4.3): Tab to the session chip or Suspend, whether the field is open
//!   or closed (PAM checking, a finger waited for, a lockout, greetd gone).
//!   Tab never submits a password. On the username step with a name typed,
//!   Tab enters it and moves on to the password, the next field. With
//!   nothing after the field (no chip, no power action) Tab stays the
//!   field's: the user row above it is no reason to leave. Shift+Tab is
//!   the reverse: on any step after the username it goes back to the
//!   username (the login's own, `Flow::back`), and on the username to the
//!   user row or round to Shut down; with nothing else offered it stays
//!   the field's.
//! - **A person picked on the user row** ([`Control::set_back_to_row`]):
//!   Shift+Tab and Escape from their password both go to the row, the
//!   person still picked, as a login screen's Back goes to its list.
//!   Every power action confirms, with Cancel focused, so a Tab then Enter
//!   (or Enter, Enter) from the field never powers anything off.
//! - **On the row**, Tab and Shift+Tab walk the buttons and back to the
//!   field; Enter and Space activate ([`Control::space`]: the app keeps a
//!   Space typed there out of the field); Escape goes back to the field.
//!   Any other key typed there goes back to the field, which takes it (UX
//!   brief §1.7), and an open confirm closes.
//! - **An open confirm** (any of the three) takes Tab and Shift+Tab
//!   between Cancel and the action, Enter on the focused one, Escape to
//!   close it. A Tab past either end closes it and moves on.
//! - **The pointer**: a button acts when it is pressed and released on
//!   the same thing. A press anywhere else on the screen closes an open
//!   confirm and gives focus back to the field.
//!
//! An action the system does not offer is disabled: skipped by Tab, its
//! presses ignored. One whose last call has not been answered yet is busy:
//! pressed again, it does nothing, so a second Enter never suspends twice.

use scootui::auth_screen::input::KeyAction;
use scootui::entry::{
    AuthChain, ChainOutcome, KEY_ESCAPE, KEY_ISO_LEFT_TAB, KEY_RETURN, KEY_SPACE, KEY_TAB, KeyMods,
    PickerKind, PowerAction, PowerActions, PowerCan, PowerHit, PowerOutcome, Stop, StopKind,
};

#[cfg(test)]
mod tests;

/// The chain in the screen's visual order: the user row above the field,
/// the field, then the corner: the session chip, then the buttons; or the
/// buttons, then the chip, where the chip has its own line under them (in
/// a top corner, [`Control::set_chip_last`]).
pub const USERS: usize = 0;
pub const FIELD: usize = 1;
/// The corner's first place: the chip's, or Suspend's when the chip is
/// last.
const CORNER: usize = 2;
/// The chip's place when it is last, after the three buttons.
const LAST: usize = CORNER + PowerAction::ALL.len();

/// What an input did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Effect {
    /// The row, or the field's focus, looks different.
    pub repaint: bool,
    /// Do this now.
    pub perform: Option<PowerAction>,
}

impl Effect {
    const NONE: Self = Self {
        repaint: false,
        perform: None,
    };
    const REPAINT: Self = Self {
        repaint: true,
        perform: None,
    };
}

/// Where a key went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// The field's: give it to the login.
    Field,
    /// The row took it.
    Taken(Effect),
    /// The focused picker's (`pick`): this key, as its keysym.
    Picker(PickerKind, u32),
}

/// The row's state and the focus chain it shares with the field.
#[derive(Debug, Clone, Copy)]
pub struct Control {
    chain: AuthChain,
    widget: PowerActions,
    busy: [bool; 3],
    hover: Option<PowerHit>,
    pressed: Option<PowerHit>,
    /// Tab is the field's: a typed username, which Tab enters (moving on to
    /// the password).
    field_tab: bool,
    /// Shift+Tab is the field's: a step after the username, which it
    /// leaves for the username.
    field_back: bool,
    /// Shift+Tab and Escape from the field go to the user row: the person
    /// signing in was picked on it.
    back_to_row: bool,
    /// The chip comes after the buttons in the chain, as it is drawn
    /// under them.
    chip_last: bool,
}

impl Default for Control {
    fn default() -> Self {
        Self::new()
    }
}

impl Control {
    /// Focus on the field, and nothing offered yet.
    pub fn new() -> Self {
        let none = PowerCan {
            suspend: false,
            restart: false,
            shut_down: false,
        };
        let widget = PowerActions::new(none);
        let button = |action| widget.stop(action);
        // Nothing to pick until the screen says (`set_choices`).
        let off = |kind| Stop {
            enabled: false,
            ..Stop::new(kind)
        };
        let chain = AuthChain::new(&[
            off(StopKind::UserPicker),
            Stop::new(StopKind::Field),
            off(StopKind::SessionChip),
            button(PowerAction::Suspend),
            button(PowerAction::Restart),
            button(PowerAction::ShutDown),
        ]);
        Self {
            chain,
            widget,
            busy: [false; 3],
            field_tab: false,
            field_back: false,
            back_to_row: false,
            chip_last: false,
            hover: None,
            pressed: None,
        }
    }

    /// The row's state, for drawing.
    pub fn widget(&self) -> &PowerActions {
        &self.widget
    }

    /// The user row's and the session chip's stops: whether each is
    /// offered, and open. A stop withdrawn while focused gives focus to the
    /// field. Whether that moved focus.
    pub fn set_choices(&mut self, users: Stop, sessions: Stop) -> bool {
        self.chain.set_stop(USERS, users);
        self.chain.set_stop(self.sessions_at(), sessions);
        let parked = self.chain.focused().is_none();
        if parked {
            self.leave_row();
        }
        parked
    }

    /// The picker that has focus, if one does.
    pub fn picker_focus(&self) -> Option<PickerKind> {
        self.picker_at(self.chain.focused()?)
    }

    /// Whether `kind`'s picker draws the keyboard's focus ring.
    pub fn picker_ring(&self, kind: PickerKind) -> bool {
        self.chain.ring_on(self.stop_of_picker(kind))
    }

    /// A click on `kind`'s row or chip: focus moves there, with no ring,
    /// and an open confirm closes.
    pub fn pointer_picker(&mut self, kind: PickerKind) -> Effect {
        let armed = self.widget.armed().is_some();
        if armed {
            self.widget.cancel();
        }
        let out = self.chain.pointer_focus(self.stop_of_picker(kind));
        let moved = !matches!(out, ChainOutcome::Ignored);
        self.sync();
        if armed || moved {
            Effect::REPAINT
        } else {
            Effect::NONE
        }
    }

    /// A key the field's keyboard does not decode (Up, Down, a letter, as
    /// its keysym and text), typed while a picker has focus: the picker's
    /// when the chain says so. `Route::Field` off the pickers.
    pub fn picker_key(&mut self, keysym: u32, text: &str, now: u32) -> Route {
        if self.picker_focus().is_none() {
            return Route::Field;
        }
        self.row_key(keysym, KeyMods::default(), text, now)
    }

    /// Focus goes to the field: a person picked from the list, whose
    /// password is next. An open confirm closes.
    pub fn focus_field(&mut self) -> bool {
        let moved = self.has_focus();
        self.leave_row();
        self.sync();
        moved
    }

    /// Whether focus is off the field: on a picker, a button or a confirm.
    pub fn has_focus(&self) -> bool {
        self.chain.focused().is_some_and(|at| at != FIELD)
    }

    /// The row button that has focus, ring or not (a click focuses with
    /// none): what a screen reader is told has focus.
    pub fn focused_action(&self) -> Option<PowerAction> {
        self.action_at(self.chain.focused()?)
    }

    /// The row button that draws the keyboard's focus ring.
    pub fn ring(&self) -> Option<PowerAction> {
        let at = self.chain.focused()?;
        self.action_at(at).filter(|_| self.chain.ring_on(at))
    }

    pub fn hover(&self) -> Option<PowerHit> {
        self.hover
    }

    pub fn pressed(&self) -> Option<PowerHit> {
        self.pressed
    }

    /// Whether `action`'s last call is still unanswered.
    pub fn busy(&self, action: PowerAction) -> bool {
        self.busy.get(action.index()).copied().unwrap_or(false)
    }

    /// What the system offers now. Withdrawing the armed action closes its
    /// confirm; withdrawing the focused one gives focus to the field.
    pub fn set_can(&mut self, can: PowerCan) -> Effect {
        if self.widget.can() == can {
            return Effect::NONE;
        }
        self.widget.set_can(can);
        self.sync();
        if self.chain.focused().is_none() {
            self.leave_row();
        }
        Effect::REPAINT
    }

    /// `action`'s call went out (`true`) or was answered (`false`).
    /// Whether `action`'s call or command is out: a busy button takes no
    /// press. Whether that changed.
    pub fn set_busy(&mut self, action: PowerAction, busy: bool) -> bool {
        let Some(slot) = self.busy.get_mut(action.index()) else {
            return false;
        };
        if *slot == busy {
            return false;
        }
        *slot = busy;
        self.sync();
        true
    }

    /// Whether the field takes Tab itself (a typed username, which Tab
    /// enters), and Shift+Tab (any step after the username, which it leaves
    /// for the username). Otherwise each reaches the row from the field.
    pub fn set_field_keys(&mut self, field_tab: bool, field_back: bool) {
        self.field_tab = field_tab;
        self.field_back = field_back;
    }

    /// Whether Shift+Tab and Escape from the field go to the user row
    /// rather than back to the username: the person signing in was picked
    /// on the row, which is shown. Only while the row is offered.
    pub fn set_back_to_row(&mut self, back_to_row: bool) {
        self.back_to_row = back_to_row;
    }

    /// Whether the chip comes after the buttons: it is drawn on its own
    /// line under them (a top corner), so Tab goes from the field to
    /// Suspend, Restart and Shut down and then the chip. Focus, and an open
    /// popup or confirm, stay where they are. Whether that changed.
    pub fn set_chip_last(&mut self, last: bool) -> bool {
        if self.chip_last == last {
            return false;
        }
        let moved = if last {
            self.chain.move_stop(CORNER, LAST)
        } else {
            self.chain.move_stop(LAST, CORNER)
        };
        debug_assert!(moved, "the chain holds the chip and the buttons");
        self.chip_last = last;
        true
    }

    fn sessions_at(&self) -> usize {
        if self.chip_last { LAST } else { CORNER }
    }

    /// Suspend's place: the others follow it.
    fn buttons_at(&self) -> usize {
        if self.chip_last { CORNER } else { CORNER + 1 }
    }

    fn stop_of(&self, action: PowerAction) -> usize {
        self.buttons_at() + action.index()
    }

    fn action_at(&self, stop: usize) -> Option<PowerAction> {
        PowerAction::ALL
            .get(stop.checked_sub(self.buttons_at())?)
            .copied()
    }

    fn picker_at(&self, stop: usize) -> Option<PickerKind> {
        if stop == USERS {
            Some(PickerKind::Users)
        } else if stop == self.sessions_at() {
            Some(PickerKind::Sessions)
        } else {
            None
        }
    }

    fn stop_of_picker(&self, kind: PickerKind) -> usize {
        match kind {
            PickerKind::Users => USERS,
            PickerKind::Sessions => self.sessions_at(),
        }
    }

    /// A key at `now` (milliseconds on the app's clock).
    pub fn key(&mut self, action: KeyAction, now: u32) -> Route {
        if !self.has_focus() {
            return match action {
                // A typed username: Tab enters it, moving on to the password.
                KeyAction::Next if self.field_tab => Route::Field,
                // A person picked on the row: back to the row, as to a list.
                KeyAction::Previous | KeyAction::Cancel
                    if self.back_to_row && self.offered(USERS) =>
                {
                    self.field_tab_key(KeyAction::Previous, now)
                }
                // A step after the username: Shift+Tab goes back to it.
                KeyAction::Previous if self.field_back => Route::Field,
                KeyAction::Next if self.after_field() => self.field_tab_key(action, now),
                KeyAction::Previous if self.others() => self.field_tab_key(action, now),
                _ => Route::Field,
            };
        }
        let Some((keysym, mods)) = keysym(action) else {
            return match action {
                // Typing off the field goes back to the field, which takes
                // the key (UX brief §1.7): an open confirm closes.
                KeyAction::Edited | KeyAction::Cleared => {
                    self.leave_row();
                    self.sync();
                    Route::Field
                }
                // Caps Lock and the layout are the field's to show.
                KeyAction::Indicators => Route::Field,
                _ => Route::Taken(Effect::NONE),
            };
        };
        self.row_key(keysym, mods, "", now)
    }

    /// Tab or Shift+Tab from the field, into the chain.
    fn field_tab_key(&mut self, action: KeyAction, now: u32) -> Route {
        let (keysym, mods) = keysym(action).unwrap_or((KEY_TAB, KeyMods::default()));
        let out = self.chain.key(keysym, mods, "");
        let effect = self.after_chain(out, now);
        self.sync();
        Route::Taken(effect)
    }

    /// Space, typed while a power button (or the confirm, or a picker) has
    /// focus: it activates what has focus, as Enter does. Off the field's
    /// way it is the field's.
    pub fn space(&mut self, now: u32) -> Route {
        if !self.has_focus() {
            return Route::Field;
        }
        self.row_key(KEY_SPACE, KeyMods::default(), " ", now)
    }

    fn row_key(&mut self, keysym: u32, mods: KeyMods, text: &str, now: u32) -> Route {
        let route = if self.widget.armed().is_some() {
            match self.widget.key(keysym, mods, now) {
                PowerOutcome::Pass => {
                    let out = self.chain.key(keysym, mods, "");
                    Route::Taken(self.after_chain(out, now))
                }
                outcome => Route::Taken(self.after_widget(outcome)),
            }
        } else {
            match self.chain.key(keysym, mods, text) {
                // A picker's own key: Up, Down, Enter, Space, a letter on
                // the user row, anything while its popup is open.
                ChainOutcome::Control(at) if self.picker_at(at).is_some() => self
                    .picker_at(at)
                    .map_or(Route::Taken(Effect::NONE), |kind| {
                        Route::Picker(kind, keysym)
                    }),
                // A key that types, on the chip: focus is back on the field,
                // which takes it.
                ChainOutcome::TypeIntoField(_) => Route::Field,
                out => Route::Taken(self.after_chain(out, now)),
            }
        };
        self.sync();
        route
    }

    /// The pointer moved over the row (`Some`) or off its buttons.
    pub fn pointer_motion(&mut self, hit: Option<PowerHit>) -> bool {
        let changed = self.hover != hit;
        self.hover = hit;
        changed
    }

    /// The pointer left the row.
    pub fn pointer_leave(&mut self) -> bool {
        let changed = self.hover.is_some() || self.pressed.is_some();
        self.hover = None;
        self.pressed = None;
        changed
    }

    /// A button went down over `hit` in the row.
    pub fn pointer_down(&mut self, hit: Option<PowerHit>, now: u32) -> Effect {
        if let PowerOutcome::Disarmed(_) = self.widget.input(now) {
            // The confirm's wait ran out first: this press is spent on that.
            self.pressed = None;
            self.sync();
            return Effect::REPAINT;
        }
        match hit {
            None => self.pointer_off_row(),
            Some(PowerHit::Capsule) => Effect::NONE,
            Some(PowerHit::Row(action)) => {
                if self.widget.allows(action) {
                    let out = self.chain.pointer_focus(self.stop_of(action));
                    let _ = self.after_chain(out, now);
                    self.pressed = hit;
                }
                self.sync();
                Effect::REPAINT
            }
            Some(PowerHit::Cancel | PowerHit::Action) => {
                self.pressed = hit;
                Effect::REPAINT
            }
        }
    }

    /// The button came up over `hit`: what it went down on acts, if it is
    /// the same.
    pub fn pointer_up(&mut self, hit: Option<PowerHit>, now: u32) -> Effect {
        let Some(down) = self.pressed.take() else {
            return Effect::NONE;
        };
        if hit != Some(down) {
            return Effect::REPAINT;
        }
        let effect = match down {
            PowerHit::Row(action) => {
                let outcome = self.widget.press(action, now);
                self.after_widget(outcome)
            }
            PowerHit::Cancel => {
                let outcome = self.widget.cancel();
                self.after_widget(outcome)
            }
            PowerHit::Action => {
                let outcome = self.widget.confirm(now);
                self.after_widget(outcome)
            }
            PowerHit::Capsule => Effect::NONE,
        };
        self.sync();
        Effect {
            repaint: true,
            ..effect
        }
    }

    /// A press on the screen off the row: an open confirm closes, and the
    /// field has focus again.
    pub fn pointer_off_row(&mut self) -> Effect {
        let armed = self.widget.armed().is_some();
        self.pressed = None;
        if armed {
            self.widget.cancel();
        }
        let moved = self.has_focus();
        self.leave_row();
        self.sync();
        if armed || moved {
            Effect::REPAINT
        } else {
            Effect::NONE
        }
    }

    /// The app's clock reached `now`: an untouched confirm closes.
    pub fn tick(&mut self, now: u32) -> Effect {
        match self.widget.tick(now) {
            PowerOutcome::Disarmed(_) => {
                self.sync();
                Effect::REPAINT
            }
            _ => Effect::NONE,
        }
    }

    /// Milliseconds from `now` until [`Self::tick`] has something to do.
    pub fn next_wake(&self, now: u32) -> Option<u32> {
        self.widget.next_wake(now)
    }

    /// Whether anything besides the field takes focus: a button offered,
    /// or a picker.
    fn others(&self) -> bool {
        (0..self.chain.len())
            .filter(|&at| at != FIELD)
            .any(|at| self.offered(at))
    }

    /// Whether a stop after the field is offered: the session chip or a
    /// button. The user row sits before the field and is none.
    fn after_field(&self) -> bool {
        (FIELD + 1..self.chain.len()).any(|at| self.offered(at))
    }

    fn offered(&self, at: usize) -> bool {
        self.chain.stop(at).is_some_and(|stop| stop.enabled)
    }

    fn leave_row(&mut self) {
        let out = self.chain.pointer_focus(FIELD);
        if let ChainOutcome::LeftOpen { .. } = out {
            self.widget.cancel();
        }
    }

    fn after_chain(&mut self, out: ChainOutcome, now: u32) -> Effect {
        match out {
            ChainOutcome::Moved(_) => Effect::REPAINT,
            ChainOutcome::LeftOpen { .. } => {
                self.widget.cancel();
                Effect::REPAINT
            }
            ChainOutcome::Activate(at) => match self.action_at(at) {
                Some(action) => {
                    let outcome = self.widget.press(action, now);
                    self.after_widget(outcome)
                }
                None => Effect::NONE,
            },
            ChainOutcome::Control(_) | ChainOutcome::TypeIntoField(_) | ChainOutcome::Ignored => {
                Effect::NONE
            }
        }
    }

    fn after_widget(&mut self, outcome: PowerOutcome) -> Effect {
        match outcome {
            PowerOutcome::Armed(_) | PowerOutcome::Moved | PowerOutcome::Disarmed(_) => {
                Effect::REPAINT
            }
            PowerOutcome::Perform(action) if self.busy(action) => Effect::REPAINT,
            PowerOutcome::Perform(action) => Effect {
                repaint: true,
                perform: Some(action),
            },
            PowerOutcome::Ignored | PowerOutcome::Pass => Effect::NONE,
        }
    }

    /// The chain's stops from the row's state: enabled when offered, open
    /// while armed, busy while a call is out.
    fn sync(&mut self) {
        for action in PowerAction::ALL {
            let mut stop = self.widget.stop(action);
            stop.busy = self.busy(action);
            self.chain.set_stop(self.stop_of(action), stop);
        }
    }
}

/// The keysym (and Shift) a decoded key came from, for the keys the row
/// takes.
fn keysym(action: KeyAction) -> Option<(u32, KeyMods)> {
    let plain = KeyMods::default();
    match action {
        KeyAction::Submit => Some((KEY_RETURN, plain)),
        KeyAction::Cancel => Some((KEY_ESCAPE, plain)),
        KeyAction::Next => Some((KEY_TAB, plain)),
        KeyAction::Previous => Some((
            KEY_ISO_LEFT_TAB,
            KeyMods {
                shift: true,
                ..plain
            },
        )),
        KeyAction::Cleared
        | KeyAction::Edited
        | KeyAction::Indicators
        | KeyAction::ScreenReader
        | KeyAction::Ignored => None,
    }
}
