//! What a screen reader is told about the login screen: the card as a
//! table of AT-SPI nodes (`scoot_dbus::atspi`), rebuilt from what is drawn
//! after each turn, only while a screen reader can be served, and what the
//! message row and the Caps Lock warning say, spoken without moving focus.
//!
//! The fields are named for what they ask, never for what is in them.
//! Their text is a screen reader's as GTK gives it: the username field's
//! as typed, the password field's as one mask character per character
//! typed and nothing more (its length, which the dots show). Each key is
//! handed on so the screen reader can say what it typed, a password
//! field's masked ([`scoot_dbus::atspi::key`]). A picked person is named
//! as the list shows them, which the screen already shows anyone at it.

use std::fmt::Write as _;

use scoot_dbus::atspi::key::modifier;
use scoot_dbus::atspi::tree::NO_PARENT;
use scoot_dbus::atspi::{Bridge, Key, NodeId, Politeness, Tree, role, state};
use scootui::auth_screen::input::KeyNote;
use scootui::entry::{ConfirmFocus, MessageKind, MessageLine, PickerKind, Pickers, PowerAction};

use super::flow::{Field, Flow};
use super::power::Power;

/// The application.
pub const APP: NodeId = 0;
/// The card's window.
pub const FRAME: NodeId = 1;
/// The card's title: "Sign in", or who is signing in.
pub const TITLE: NodeId = 2;
/// The user row, and its list while open.
pub const USERS: NodeId = 3;
pub const USER_LIST: NodeId = 4;
/// The field: a plain one (the username, a question PAM wants to see
/// answered) or a password one.
pub const FIELD_PLAIN: NodeId = 5;
pub const FIELD_HIDDEN: NodeId = 6;
pub const CAPS_LOCK: NodeId = 7;
/// The message row.
pub const STATUS: NodeId = 8;
/// The session chip, and its list while open.
pub const SESSIONS: NodeId = 9;
pub const SESSION_MENU: NodeId = 10;
/// Suspend, Restart and Shut down, in [`PowerAction::ALL`]'s order.
pub const BUTTONS: NodeId = 11;
pub const CONFIRM: NodeId = 14;
pub const CONFIRM_CANCEL: NodeId = 15;
pub const CONFIRM_ACTION: NodeId = 16;
/// The session list's entries.
pub const SESSION_ITEMS: NodeId = 17;
pub const MAX_SESSIONS: usize = 32;
/// The user list's entries, "Other…" last.
pub const USER_ITEMS: NodeId = SESSION_ITEMS + MAX_SESSIONS as NodeId;
pub const MAX_USERS: usize = 64;
pub const NODES: usize = USER_ITEMS as usize + MAX_USERS + 1;

/// What the Caps Lock warning says, as the card draws it.
pub const CAPS_LOCK_ON: &str = "Caps Lock is on";
/// The user list's last entry.
const OTHER: &str = "Other…";

/// The screen reader's side of the screen.
pub struct A11y {
    pub bridge: Bridge,
    /// A name, built in place.
    scratch: String,
    /// The message row as last spoken.
    row: String,
    lockout: bool,
    /// The power row's refusal as last spoken.
    refused: String,
    caps: bool,
}

/// What a turn drew, as the table is built from it.
pub struct Drawn<'a> {
    pub flow: &'a Flow,
    pub power: &'a Power,
    pub pickers: &'a Pickers,
    pub row: &'a MessageLine,
    pub caps_lock: bool,
    pub users_shown: bool,
    /// The card's title as drawn ("" when the user row names them).
    pub title: &'a str,
}

impl A11y {
    pub fn new(bridge: Bridge) -> Self {
        Self {
            bridge,
            scratch: String::new(),
            row: String::new(),
            lockout: false,
            refused: String::new(),
            caps: false,
        }
    }

    /// Tells the screen reader what `drawn` shows, and what changed in it
    /// since it was last told. Nothing at all while none can be served.
    pub fn turn(&mut self, drawn: &Drawn<'_>) {
        if !self.bridge.wanted() {
            return;
        }
        let tree = self.bridge.tree_mut();
        build(tree, &mut self.scratch, drawn);
        self.speak(drawn);
        self.bridge.commit();
    }

    /// Hands a screen reader `note`, a key the screen got, so it can say
    /// what the key typed: masked when typing goes into a password field
    /// (`secret`). Nothing while none listens.
    pub fn key(&mut self, note: KeyNote, secret: bool) {
        self.bridge.key(key_of(note), secret);
    }

    /// What the rows say that focus does not: the message row's line, the
    /// power row's refusal, Caps Lock turned on.
    fn speak(&mut self, drawn: &Drawn<'_>) {
        let focus = self.bridge.tree_mut().focused().unwrap_or(FRAME);
        // A hint describes the field instead: it is not news.
        let line = match drawn.row.kind() {
            Some(MessageKind::Hint) => None,
            _ => drawn.row.text(),
        };
        let lockout = drawn.row.is_lockout();
        match line {
            // A countdown's text changes each second: said once, as it
            // starts.
            Some(_) if lockout && self.lockout => {}
            Some(text) if text != self.row || lockout != self.lockout => {
                let politeness = match drawn.row.kind() {
                    Some(MessageKind::Error | MessageKind::Warning) | None => Politeness::Assertive,
                    Some(_) => Politeness::Polite,
                };
                self.bridge.announce(STATUS, text, politeness);
                self.row.clear();
                self.row.push_str(text);
            }
            Some(_) => {}
            None => self.row.clear(),
        }
        self.lockout = lockout && line.is_some();
        match drawn.power.refused() {
            Some(text) if text != self.refused => {
                self.bridge.announce(focus, text, Politeness::Assertive);
                self.refused.clear();
                self.refused.push_str(text);
            }
            Some(_) => {}
            None => self.refused.clear(),
        }
        if drawn.caps_lock && !self.caps {
            self.bridge
                .announce(CAPS_LOCK, CAPS_LOCK_ON, Politeness::Polite);
        }
        self.caps = drawn.caps_lock;
    }
}

/// `note` as AT-SPI has a key: X's keycode, AT-SPI's modifier bits.
pub fn key_of(note: KeyNote) -> Key {
    let m = note.modifiers;
    let bits = [
        (m.shift, modifier::SHIFT),
        (m.caps_lock, modifier::SHIFT_LOCK),
        (m.ctrl, modifier::CONTROL),
        (m.alt, modifier::ALT),
        (m.logo, modifier::META3),
        (m.num_lock, modifier::NUMLOCK),
    ];
    Key {
        pressed: note.pressed,
        keysym: note.keysym,
        keycode: note.evdev.saturating_add(8),
        modifiers: bits
            .into_iter()
            .filter(|(on, _)| *on)
            .fold(0, |all, (_, bit)| all | bit),
    }
}

/// A field's prompt as its name: PAM's "Password: " is "Password".
fn prompt_name(prompt: &str) -> &str {
    let trimmed = prompt.trim().trim_end_matches(':').trim_end();
    if trimmed.is_empty() {
        "Password"
    } else {
        trimmed
    }
}

const FOCUSABLE: u64 = state::FOCUSABLE | state::USABLE;

/// `tree` as `drawn` shows the screen.
pub fn build(tree: &mut Tree, scratch: &mut String, drawn: &Drawn<'_>) {
    let power = drawn.power;
    let widget = power.widget();
    let armed = widget.armed();
    let users = &drawn.pickers.users;
    let sessions = &drawn.pickers.sessions;
    let focus = focus(drawn);
    let on = |id: NodeId, states: u64| {
        if focus == Some(id) {
            states | state::FOCUSED
        } else {
            states
        }
    };

    tree.put(APP, role::APPLICATION, NO_PARENT, true, 0);
    tree.set_name(APP, "scootgreet");
    // The lab's names throughout (lab/src/scene/auth): the region "Login".
    tree.put(FRAME, role::FRAME, APP, true, state::ACTIVE | state::USABLE);
    tree.set_name(FRAME, "Login");

    tree.put(
        TITLE,
        role::HEADING,
        FRAME,
        !drawn.title.is_empty(),
        state::USABLE,
    );
    tree.set_name(TITLE, drawn.title);

    // The user row: a combo box naming who is picked.
    let open = users.is_open();
    let listed = users.users();
    let chosen = users.chosen();
    scratch.clear();
    match listed.get(chosen) {
        Some(user) if !user.sub().is_empty() => {
            let _ = write!(scratch, "User {} ({})", user.title(), user.sub());
        }
        Some(user) => {
            let _ = write!(scratch, "User {}", user.title());
        }
        None => {
            let _ = write!(scratch, "User {OTHER}");
        }
    }
    let mut combo = FOCUSABLE | state::EXPANDABLE | state::HAS_POPUP;
    combo |= if open {
        state::EXPANDED
    } else {
        state::COLLAPSED
    };
    tree.put(
        USERS,
        role::COMBO_BOX,
        FRAME,
        drawn.users_shown,
        on(USERS, combo),
    );
    tree.set_name(USERS, scratch);
    tree.put(USER_LIST, role::LIST_BOX, USERS, open, state::USABLE);
    tree.set_name(USER_LIST, "Users");
    let cursor = users.cursor();
    for at in 0..=MAX_USERS {
        let id = USER_ITEMS + at as NodeId;
        scratch.clear();
        let listed_here = match listed.get(at) {
            // A look-alike shows its login under its name: said too.
            Some(user) if !user.sub().is_empty() => {
                let _ = write!(scratch, "{} ({})", user.title(), user.sub());
                true
            }
            Some(user) => {
                scratch.push_str(user.title());
                true
            }
            None if at == listed.len() => {
                scratch.push_str(OTHER);
                true
            }
            None => false,
        };
        let mut states = FOCUSABLE | state::SELECTABLE;
        if at == cursor {
            states |= state::SELECTED;
        }
        tree.put(id, role::LIST_ITEM, USER_LIST, listed_here, on(id, states));
        tree.set_name(id, scratch);
    }

    // The field: named for what it asks, never for what is in it.
    let typing = drawn.flow.takes_typing();
    let mut field = FOCUSABLE | state::SINGLE_LINE;
    if typing {
        field |= state::EDITABLE;
    }
    let (plain, hidden) = match drawn.flow.field() {
        Field::Plain(_) => (true, false),
        Field::Hidden(_) => (false, true),
    };
    let prompt = prompt_name(drawn.flow.prompt());
    tree.put(
        FIELD_PLAIN,
        role::ENTRY,
        FRAME,
        plain,
        on(FIELD_PLAIN, field),
    );
    tree.put(
        FIELD_HIDDEN,
        role::PASSWORD_TEXT,
        FRAME,
        hidden,
        on(FIELD_HIDDEN, field),
    );
    let field_id = if plain { FIELD_PLAIN } else { FIELD_HIDDEN };
    tree.set_name(field_id, prompt);
    // Its text, as GTK's entries give theirs: a password only as many
    // mask characters as the dots draw.
    match drawn.flow.field() {
        Field::Plain(entry) => {
            let text = entry.text();
            let caret = text.get(..entry.caret()).map_or(0, |s| s.chars().count());
            tree.set_text(FIELD_PLAIN, text, caret, entry.selected_all());
            tree.set_no_text(FIELD_HIDDEN);
        }
        Field::Hidden(entry) => {
            tree.set_masked(
                FIELD_HIDDEN,
                entry.char_len(),
                entry.caret_chars(),
                entry.selected_all(),
            );
            tree.set_no_text(FIELD_PLAIN);
        }
    }
    // A hint under the field is what the field is for.
    let hint = match drawn.row.kind() {
        Some(MessageKind::Hint) => drawn.row.text().unwrap_or(""),
        _ => "",
    };
    tree.set_description(field_id, hint);

    tree.put(
        CAPS_LOCK,
        role::LABEL,
        FRAME,
        drawn.caps_lock,
        state::USABLE,
    );
    tree.set_name(CAPS_LOCK, CAPS_LOCK_ON);

    let line = match drawn.row.kind() {
        Some(MessageKind::Hint) => "",
        _ => drawn.row.text().unwrap_or(""),
    };
    tree.put(
        STATUS,
        role::STATUS_BAR,
        FRAME,
        !line.is_empty(),
        state::USABLE,
    );
    tree.set_name(STATUS, line);

    // The session chip: a combo box naming the session.
    let open = sessions.is_open();
    let names = sessions.names();
    scratch.clear();
    match sessions.current_name() {
        Some(name) if !names.is_empty() => {
            let _ = write!(scratch, "Session {name}");
        }
        _ => scratch.push_str("No sessions installed"),
    }
    let mut combo = FOCUSABLE | state::EXPANDABLE | state::HAS_POPUP;
    combo |= if open {
        state::EXPANDED
    } else {
        state::COLLAPSED
    };
    let chip = power.chip_shown() && armed.is_none();
    tree.put(SESSIONS, role::COMBO_BOX, FRAME, chip, on(SESSIONS, combo));
    tree.set_name(SESSIONS, scratch);
    tree.put(SESSION_MENU, role::LIST_BOX, SESSIONS, open, state::USABLE);
    tree.set_name(SESSION_MENU, "Sessions");
    let cursor = sessions.cursor();
    for at in 0..MAX_SESSIONS {
        let id = SESSION_ITEMS + at as NodeId;
        let name = names.get(at);
        let mut states = FOCUSABLE | state::SELECTABLE;
        if at == cursor {
            states |= state::SELECTED;
        }
        tree.put(
            id,
            role::LIST_ITEM,
            SESSION_MENU,
            name.is_some(),
            on(id, states),
        );
        tree.set_name(id, name.map_or("", String::as_str));
    }

    // The power row, or the confirm that takes its place.
    let row = power.row_shown();
    for (at, action) in PowerAction::ALL.into_iter().enumerate() {
        let id = BUTTONS + at as NodeId;
        let mut states = state::FOCUSABLE;
        if widget.allows(action) {
            states |= state::USABLE;
        }
        tree.put(
            id,
            role::PUSH_BUTTON,
            FRAME,
            row && armed.is_none(),
            on(id, states),
        );
        tree.set_name(id, action.label());
    }
    tree.put(
        CONFIRM,
        role::DIALOG,
        FRAME,
        row && armed.is_some(),
        state::MODAL | state::USABLE,
    );
    tree.set_name(CONFIRM, armed.map_or("", PowerAction::question));
    tree.put(
        CONFIRM_CANCEL,
        role::PUSH_BUTTON,
        CONFIRM,
        true,
        on(CONFIRM_CANCEL, FOCUSABLE),
    );
    tree.set_name(CONFIRM_CANCEL, "Cancel");
    tree.put(
        CONFIRM_ACTION,
        role::PUSH_BUTTON,
        CONFIRM,
        true,
        on(CONFIRM_ACTION, FOCUSABLE),
    );
    tree.set_name(CONFIRM_ACTION, armed.map_or("", PowerAction::label));
}

/// The node that has focus, as the screen's focus chain has it.
fn focus(drawn: &Drawn<'_>) -> Option<NodeId> {
    let power = drawn.power;
    let widget = power.widget();
    if widget.armed().is_some() {
        return Some(match widget.confirm_focus() {
            Some(ConfirmFocus::Action) => CONFIRM_ACTION,
            _ => CONFIRM_CANCEL,
        });
    }
    match power.picker_focus() {
        Some(PickerKind::Users) => {
            let users = &drawn.pickers.users;
            return Some(if users.is_open() {
                USER_ITEMS + users.cursor().min(MAX_USERS) as NodeId
            } else {
                USERS
            });
        }
        Some(PickerKind::Sessions) => {
            let sessions = &drawn.pickers.sessions;
            return Some(if sessions.is_open() && sessions.cursor() < MAX_SESSIONS {
                SESSION_ITEMS + sessions.cursor() as NodeId
            } else {
                SESSIONS
            });
        }
        None => {}
    }
    if let Some(action) = power.focused_action() {
        return Some(BUTTONS + action.index() as NodeId);
    }
    Some(match drawn.flow.field() {
        Field::Plain(_) => FIELD_PLAIN,
        Field::Hidden(_) => FIELD_HIDDEN,
    })
}
