//! The app's side of the pickers (`pick`): keys and clicks on the user
//! row, the session chip and their popups, handed to the kit's pickers
//! and then to the login (`Flow::choose`, `Flow::choose_session`); and
//! the pickers kept to what the login says after every turn.
//!
//! One popup is open at a time, and only while its picker has focus: a
//! Tab away, a click elsewhere or a confirm arming closes it.

use std::time::Instant;

use scootui::entry::{KeyMods, PickerKind, PickerOutcome, UserPickerView};
use wayland_client::protocol::wl_surface::WlSurface;

use super::app::App;
use super::pick::users_row::{UserHit, UsersRow};
use super::power::{CornerHit, PickPointer};

/// Whether the field draws a label over it for `prompt`, which lifts the
/// card's avatar and name: the kit's own rule.
pub fn labelled(prompt: &str) -> bool {
    scootui::entry::FieldView {
        state: scootui::entry::PasswordFieldState::Idle,
        focused: true,
        caps_lock: false,
        layout: None,
        layout_name: None,
        layout_switch: None,
        prompt,
        elapsed_ms: 0,
        reduced_motion: false,
        compact: false,
        motion: scootui::entry::FieldMotion::SETTLED,
        row: scootui::entry::RowShare::None,
    }
    .label_text()
    .is_some()
}

impl App {
    /// The card's user row's surface, while it shows.
    pub fn users_surface(&self) -> Option<WlSurface> {
        self.users_row.as_ref().map(|row| row.surface().clone())
    }

    /// A key for `kind`'s picker (the chain's): a keysym, and its text.
    pub fn picker_key(&mut self, kind: PickerKind, keysym: u32, text: &str, now: Instant) {
        let pickers = &mut self.ui.people.choice.pickers;
        let outcome = pickers.key(kind, keysym, KeyMods::default(), text);
        self.picked(kind, outcome, now);
    }

    /// What a picker did.
    fn picked(&mut self, kind: PickerKind, outcome: PickerOutcome, now: Instant) {
        match (kind, outcome) {
            (_, PickerOutcome::Ignored) => return,
            (PickerKind::Users, PickerOutcome::Chosen | PickerOutcome::Selected) => {
                let choice = &self.ui.people.choice;
                let at = choice.pickers.users.chosen();
                if let Some(who) = choice.person(at) {
                    let who = who.map(str::to_owned);
                    self.flow.choose(&mut self.line, who.as_deref(), now);
                }
                if outcome == PickerOutcome::Chosen {
                    // Their password is next (UX brief §1.9).
                    self.power.focus_field();
                }
            }
            (PickerKind::Sessions, PickerOutcome::Chosen | PickerOutcome::Selected) => {
                let choice = &self.ui.people.choice;
                let at = choice.pickers.sessions.current();
                if let Some(command) = choice.session(at).cloned() {
                    // Refused once greetd is starting one: the chip goes back.
                    self.flow.choose_session(command);
                }
            }
            _ => {}
        }
        self.users_dirty = true;
        self.power.repaint();
        self.turned();
    }

    /// A pointer event for the pickers.
    pub fn pick_pointer(&mut self, pick: PickPointer, now: Instant) {
        let text = self.ui.text.as_ref();
        let pickers = &mut self.ui.people.choice.pickers;
        match pick {
            PickPointer::Users { at, press } => {
                let hit = match (self.users_row.as_ref(), text) {
                    (Some(row), Some(text)) => row.hit(text, &pickers.users, at.0, at.1),
                    _ => None,
                };
                match (hit, press) {
                    (Some(UserHit::Entry(i)), false) => {
                        if pickers.users.hover(i) {
                            self.users_dirty = true;
                        }
                    }
                    (_, false) => {}
                    (Some(UserHit::Row), true) => {
                        self.power.pointer_picker(PickerKind::Users, now);
                        let outcome = pickers.toggle(PickerKind::Users);
                        self.picked(PickerKind::Users, outcome, now);
                    }
                    (Some(UserHit::Entry(i)), true) => {
                        self.power.pointer_picker(PickerKind::Users, now);
                        let outcome = pickers.users.pick(i);
                        self.picked(PickerKind::Users, outcome, now);
                    }
                    (None, true) => self.press_away(now),
                }
            }
            PickPointer::Chip => {
                self.power.pointer_picker(PickerKind::Sessions, now);
                let outcome = pickers.toggle(PickerKind::Sessions);
                self.picked(PickerKind::Sessions, outcome, now);
            }
            PickPointer::Popup { at, press } => {
                let hit =
                    text.and_then(|text| self.power.popup_hit(text, &pickers.sessions, at.0, at.1));
                match (hit, press) {
                    (Some(CornerHit::Session(i)), false) => {
                        if pickers.sessions.hover(i) {
                            self.power.repaint();
                        }
                    }
                    (_, false) => {}
                    (Some(CornerHit::Session(i)), true) => {
                        let outcome = pickers.sessions.pick(i);
                        self.picked(PickerKind::Sessions, outcome, now);
                    }
                    (Some(CornerHit::Chip), true) => {
                        let outcome = pickers.toggle(PickerKind::Sessions);
                        self.picked(PickerKind::Sessions, outcome, now);
                    }
                    (_, true) => self.press_away(now),
                }
            }
            PickPointer::Away => self.press_away(now),
        }
    }

    /// A press on nothing the pickers draw: an open popup closes, and the
    /// field has focus (the power row's own press already moved it).
    fn press_away(&mut self, _now: Instant) {
        if self.ui.people.choice.pickers.close_all() {
            self.users_dirty = true;
            self.power.repaint();
        }
        if self.power.picker_focus().is_some() {
            self.power.focus_field();
        }
        self.sync_choice();
    }

    /// The pickers follow the login, their stops follow the pickers, and a
    /// popup whose picker lost focus closes.
    pub fn sync_choice(&mut self) {
        let choice = &mut self.ui.people.choice;
        let mut changed = choice.follow(&self.flow);
        let focus = self.power.picker_focus();
        if focus != Some(PickerKind::Users) && choice.pickers.users.close() {
            changed = true;
        }
        if focus != Some(PickerKind::Sessions) && choice.pickers.sessions.close() {
            changed = true;
        }
        self.power.set_choices(
            choice.user_stop(self.flow.takes_choice()),
            choice.session_stop(self.flow.takes_session()),
        );
        // A stop withdrawn under focus gave it to the field: close again.
        let focus = self.power.picker_focus();
        if focus != Some(PickerKind::Users) && choice.pickers.users.close() {
            changed = true;
        }
        if focus != Some(PickerKind::Sessions) && choice.pickers.sessions.close() {
            changed = true;
        }
        if changed {
            self.users_dirty = true;
            self.power.repaint();
        }
    }

    /// Whether the card's row lists people: the card then leaves its own
    /// avatar and name out.
    pub fn users_shown(&self) -> bool {
        self.ui.people.choice.users_shown() && self.flow.takes_choice()
    }

    /// Puts the user row on the card's window, before the windows draw.
    pub fn prepare_users(&mut self, card: Option<u32>, labelled: bool) {
        let shown = self.users_shown();
        let wrong_parent = self
            .users_row
            .as_ref()
            .is_some_and(|row| Some(row.parent()) != card);
        if (!shown || wrong_parent)
            && let Some(row) = self.users_row.take()
        {
            row.destroy();
        }
        let (Some(card), Some(text), true) = (card, self.ui.text.as_ref(), shown) else {
            return;
        };
        let (Some(compositor), Some(subcompositor)) =
            (self.compositor.as_ref(), self.subcompositor.as_ref())
        else {
            return;
        };
        let Some(screen) = self
            .outputs
            .iter_mut()
            .find(|o| o.global == card)
            .and_then(|o| o.screen.as_mut())
        else {
            return;
        };
        let row = self.users_row.get_or_insert_with(|| {
            UsersRow::new(card, screen, compositor, subcompositor, &self.qh)
        });
        if row.place(
            screen,
            labelled,
            &self.ui.config.look,
            self.ui.config.text_scale,
            text,
            &mut self.ui.people.choice.pickers.users,
        ) {
            screen.repaint.card = true;
            self.users_dirty = true;
        }
    }

    /// Draws the user row when it is owed, after the windows drew.
    pub fn draw_users(&mut self) {
        let (Some(row), Some(text), Some(shm)) = (
            self.users_row.as_mut(),
            self.ui.text.as_mut(),
            self.shm.as_ref(),
        ) else {
            return;
        };
        let parent_done = self
            .outputs
            .iter()
            .find(|o| o.global == row.parent())
            .and_then(|o| o.screen.as_ref())
            .is_some_and(|screen| !screen.wants_frame());
        if parent_done {
            row.parent_committed();
        }
        if !self.users_dirty {
            return;
        }
        let view = UserPickerView {
            focus_visible: self.power.picker_ring(PickerKind::Users),
            reduced_motion: self.ui.config.look.reduced_motion(),
        };
        let picker = &self.ui.people.choice.pickers.users;
        if row.draw(shm, &self.qh, text, picker, &view, &self.ui.config.look) {
            self.users_dirty = false;
        }
    }
}
