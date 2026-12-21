//! What a screen reader is told about the lock screen: the card as a
//! small table of AT-SPI nodes (`scoot_dbus::atspi`, the layer the login
//! screen uses), rebuilt from what is drawn after each turn only while a
//! screen reader listens, and what the message row and the Caps Lock
//! warning say, spoken without moving focus.
//!
//! The screen reader is the session's own: the bridge reaches the
//! accessibility bus through the user's session bus, as any app in the
//! session does. It dials only after a lock surface has shown a frame
//! (`App::frame_shown`), and every step is worked on the locker's poll,
//! so no bus, however slow or silent, stands between the lock request and
//! the first frame, or between a key and the unlock.
//!
//! Never the password: the field's text is one mask character per
//! character typed, as GTK's password entry exposes it (its length, as
//! the dots on the screen show it), and each key is handed to the screen
//! reader as that mask, so it can echo it ([`A11y::key`]). Nothing here
//! can act on the lock either: the bridge answers questions and has no
//! Action interface.

use scoot_dbus::atspi::key::Held;
use scoot_dbus::atspi::tree::NO_PARENT;
use scoot_dbus::atspi::{Bridge, Key, NodeId, Politeness, Tree, role, state};
use scootui::auth_screen::input::KeyNote;
use scootui::entry::{MessageKind, MessageLine};

use crate::auth::policy::UiState;

/// The application.
pub const APP: NodeId = 0;
/// The lock screen's window.
pub const FRAME: NodeId = 1;
/// The clock, as the screen draws it: "10:42, Monday 21 December".
pub const CLOCK: NodeId = 2;
/// The user's name under the picture.
pub const NAME: NodeId = 3;
/// The password field.
pub const FIELD: NodeId = 4;
pub const CAPS_LOCK: NodeId = 5;
/// The active keyboard layout, shown when there is more than one.
pub const LAYOUT: NodeId = 6;
/// The message row.
pub const STATUS: NodeId = 7;
pub const NODES: usize = 8;

/// The window's name.
pub const WINDOW: &str = "Lock screen";
/// The field's name: scootlock asks for a password only.
pub const PASSWORD: &str = "Password";
/// What the Caps Lock warning says, as the field draws it.
pub const CAPS_LOCK_ON: &str = "Caps Lock is on";

/// What a turn drew, as the table is built from it.
pub struct Drawn<'a> {
    /// The policy's state for the field.
    pub state: UiState,
    /// Whether keys reach the field now.
    pub typing: bool,
    pub name: &'a str,
    pub time: &'a str,
    pub date: &'a str,
    pub row: &'a MessageLine,
    pub caps_lock: bool,
    /// The active layout's name, when there is more than one.
    pub layout: Option<&'a str>,
    /// The field's length in characters, its caret's place, and whether
    /// all of it is selected: what the screen reader is told of it.
    pub chars: usize,
    pub caret: usize,
    pub selected_all: bool,
}

/// The screen reader's side of the lock screen.
pub struct A11y {
    pub bridge: Bridge,
    /// A name, built in place.
    scratch: String,
    spoken: Spoken,
}

impl A11y {
    pub fn new(bridge: Bridge) -> Self {
        Self {
            bridge,
            scratch: String::new(),
            spoken: Spoken::default(),
        }
    }

    /// Tells the screen reader what `drawn` shows, and what changed in it
    /// since it was last told. Nothing at all while none listens.
    pub fn turn(&mut self, drawn: &Drawn<'_>) {
        if !self.bridge.wanted() {
            return;
        }
        build(self.bridge.tree_mut(), &mut self.scratch, drawn);
        let bridge = &mut self.bridge;
        self.spoken
            .update(drawn.row, drawn.caps_lock, &mut |from, text, politeness| {
                bridge.announce(from, text, politeness);
            });
        self.bridge.commit();
    }

    /// Hands the screen reader a key the field took, as its mask: every
    /// key on the lock screen goes to the password. Nothing while none
    /// listens.
    pub fn key(&mut self, note: KeyNote) {
        self.bridge.key(key_of(note), true);
    }
}

/// `note` as AT-SPI has a key: X's keycode, AT-SPI's modifier bits.
pub fn key_of(note: KeyNote) -> Key {
    let m = note.modifiers;
    let held = Held {
        shift: m.shift,
        caps_lock: m.caps_lock,
        ctrl: m.ctrl,
        alt: m.alt,
        logo: m.logo,
        num_lock: m.num_lock,
    };
    Key::from_evdev(note.pressed, note.keysym, note.evdev, held)
}

/// What has been spoken, so each line is said once, as it appears.
#[derive(Debug, Default)]
pub struct Spoken {
    /// The message row as last spoken.
    row: String,
    lockout: bool,
    caps: bool,
}

impl Spoken {
    /// Hands `say` what the rows say now that they did not before: the
    /// message row's new line (a hint is the field's description, not
    /// news; a lockout's countdown is said once, as it starts) and Caps
    /// Lock turned on.
    pub fn update(
        &mut self,
        row: &MessageLine,
        caps_lock: bool,
        say: &mut dyn FnMut(NodeId, &str, Politeness),
    ) {
        let line = match row.kind() {
            Some(MessageKind::Hint) => None,
            _ => row.text(),
        };
        let lockout = row.is_lockout();
        match line {
            Some(_) if lockout && self.lockout => {}
            Some(text) if text != self.row || lockout != self.lockout => {
                let politeness = match row.kind() {
                    // A failure, a warning and a lockout (no kind) are urgent.
                    Some(MessageKind::Error | MessageKind::Warning) | None => Politeness::Assertive,
                    Some(_) => Politeness::Polite,
                };
                say(STATUS, text, politeness);
                self.row.clear();
                self.row.push_str(text);
            }
            Some(_) => {}
            None => self.row.clear(),
        }
        self.lockout = lockout && line.is_some();
        if caps_lock && !self.caps {
            say(CAPS_LOCK, CAPS_LOCK_ON, Politeness::Polite);
        }
        self.caps = caps_lock;
    }
}

/// `tree` as `drawn` shows the lock screen. Focus is always on the
/// field: the lock screen has nothing else to focus, and the field takes
/// every key wherever it is drawn.
pub fn build(tree: &mut Tree, scratch: &mut String, drawn: &Drawn<'_>) {
    tree.put(APP, role::APPLICATION, NO_PARENT, true, 0);
    tree.set_name(APP, "scootlock");
    tree.put(FRAME, role::FRAME, APP, true, state::ACTIVE | state::USABLE);
    tree.set_name(FRAME, WINDOW);

    // The lab's clock label: "HH:MM, date".
    scratch.clear();
    scratch.push_str(drawn.time);
    if !drawn.date.is_empty() {
        scratch.push_str(", ");
        scratch.push_str(drawn.date);
    }
    tree.put(
        CLOCK,
        role::LABEL,
        FRAME,
        !drawn.time.is_empty(),
        state::USABLE,
    );
    tree.set_name(CLOCK, scratch);

    tree.put(
        NAME,
        role::HEADING,
        FRAME,
        !drawn.name.is_empty(),
        state::USABLE,
    );
    tree.set_name(NAME, drawn.name);

    let mut field = state::FOCUSABLE | state::FOCUSED | state::SINGLE_LINE | state::USABLE;
    if drawn.typing {
        field |= state::EDITABLE;
    }
    // No INVALID_ENTRY after a refusal: Orca would say "invalid entry"
    // on top of the spoken refusal, then "Entry valid." at the next key,
    // which sounds like the password was taken. The refusal is said once,
    // as an announcement (gnome-shell's prompt does the same).
    if let UiState::Checking { .. } = drawn.state {
        field |= state::BUSY;
    }
    tree.put(FIELD, role::PASSWORD_TEXT, FRAME, true, field);
    tree.set_name(FIELD, PASSWORD);
    tree.set_masked(FIELD, drawn.chars, drawn.caret, drawn.selected_all);
    // A hint under the field is what the field is for.
    let hint = match drawn.row.kind() {
        Some(MessageKind::Hint) => drawn.row.text().unwrap_or(""),
        _ => "",
    };
    tree.set_description(FIELD, hint);

    tree.put(
        CAPS_LOCK,
        role::LABEL,
        FRAME,
        drawn.caps_lock,
        state::USABLE,
    );
    tree.set_name(CAPS_LOCK, CAPS_LOCK_ON);

    scratch.clear();
    if let Some(layout) = drawn.layout {
        scratch.push_str("Keyboard layout ");
        scratch.push_str(layout);
    }
    tree.put(
        LAYOUT,
        role::LABEL,
        FRAME,
        drawn.layout.is_some(),
        state::USABLE,
    );
    tree.set_name(LAYOUT, scratch);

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
}
