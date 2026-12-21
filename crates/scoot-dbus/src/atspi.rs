//! An AT-SPI2 server: what lets a screen reader (Orca) see a screen that
//! draws its own pixels. scootgreet's login screen is the first user; the
//! lock screen is meant to be the next.
//!
//! AT-SPI2 is D-Bus on a bus of its own, the accessibility bus. Its
//! address comes from `org.a11y.Bus.GetAddress` on the session bus, whose
//! service (at-spi-bus-launcher) starts it on demand. On it the app
//! registers its root with the registry (`Socket.Embed`), answers the
//! screen reader's calls on one object per control and says what changed
//! in signals (`Event.Object`, `Event.Window`). This module is that, on
//! this crate's own client, for a small, fixed table of controls:
//!
//! - [`tree`] is the table and what changed between two of them: pure,
//!   no bus. The app writes the controls it shows into
//!   [`Bridge::tree_mut`] (each turn, into buffers kept from the last),
//!   and [`Bridge::commit`] says the difference.
//! - [`wire`] is the replies and signals as bytes: pure.
//! - [`bridge`] is the lifecycle: the session bus, the address, the
//!   accessibility bus, the registration, who listens, then serving. Each
//!   connection is set up on the app's `poll`, never blocking it.
//!
//! The interfaces answered are `Accessible`, `Application` (the root),
//! `Component`, `Properties` and, on a field, `Text`, and nothing else:
//! no `Action` (a control is used with the screen's own keys), no
//! `Selection` (a list's rows are read as focus reaches each one) and no
//! `EditableText` (only the screen's keys type).
//!
//! - [`key`] is the keys handed to the screen reader ([`Bridge::key`]),
//!   so it can say what each one typed: pure.
//!
//! Hand-rolled rather than AccessKit's adapter: that one measured 2.4 MB
//! of stripped release binary and 112 crates (zbus, an async executor, a
//! thread of its own), past the login screen's whole size budget and
//! against its one-thread, one-`poll` loop.
//!
//! What is never here: a password. A password field's text is held as
//! how many characters it has and answered and signalled as that many
//! mask characters, as GTK's password entry does: the length reaches the
//! screen reader, as the dots on the screen show it, and nothing else.
//! Its keys are handed on masked ([`key::handed_on`]). A plain field
//! (a username) says its text, as any GTK entry does.

pub mod bridge;
pub mod key;
pub mod tree;
pub mod wire;

pub use bridge::{Bridge, Politeness};
pub use key::Key;
pub use tree::{Node, NodeId, TextKind, Tree};

#[cfg(test)]
mod tests;
#[cfg(test)]
mod text_tests;

/// Roles, as `AtspiRole` numbers them (`atspi-constants.h`): the ones a
/// login or lock screen has.
pub mod role {
    pub const ALERT: u32 = 2;
    pub const COMBO_BOX: u32 = 11;
    pub const DIALOG: u32 = 16;
    pub const FRAME: u32 = 23;
    pub const LABEL: u32 = 29;
    pub const LIST: u32 = 31;
    pub const LIST_ITEM: u32 = 32;
    pub const MENU: u32 = 33;
    pub const MENU_ITEM: u32 = 35;
    pub const PANEL: u32 = 39;
    pub const PASSWORD_TEXT: u32 = 40;
    pub const PUSH_BUTTON: u32 = 43;
    pub const STATUS_BAR: u32 = 54;
    pub const HEADING: u32 = 83;
    pub const APPLICATION: u32 = 75;
    pub const ENTRY: u32 = 79;
    pub const LIST_BOX: u32 = 98;
    pub const NOTIFICATION: u32 = 101;

    /// The role's name as `atspi_role_get_name` gives it.
    pub fn name(role: u32) -> &'static str {
        match role {
            ALERT => "alert",
            COMBO_BOX => "combo box",
            DIALOG => "dialog",
            FRAME => "frame",
            LABEL => "label",
            LIST => "list",
            LIST_ITEM => "list item",
            MENU => "menu",
            MENU_ITEM => "menu item",
            PANEL => "panel",
            PASSWORD_TEXT => "password text",
            PUSH_BUTTON => "push button",
            STATUS_BAR => "status bar",
            HEADING => "heading",
            APPLICATION => "application",
            ENTRY => "entry",
            LIST_BOX => "list box",
            NOTIFICATION => "notification",
            _ => "unknown",
        }
    }
}

/// States, as bits at `AtspiStateType`'s numbers: a node's states are one
/// `u64`, sent as the two words of an `au`.
pub mod state {
    pub const ACTIVE: u64 = 1 << 1;
    pub const BUSY: u64 = 1 << 3;
    pub const COLLAPSED: u64 = 1 << 5;
    pub const EDITABLE: u64 = 1 << 7;
    pub const ENABLED: u64 = 1 << 8;
    pub const EXPANDABLE: u64 = 1 << 9;
    pub const EXPANDED: u64 = 1 << 10;
    pub const FOCUSABLE: u64 = 1 << 11;
    pub const FOCUSED: u64 = 1 << 12;
    pub const MODAL: u64 = 1 << 16;
    pub const SELECTABLE: u64 = 1 << 22;
    pub const SELECTED: u64 = 1 << 23;
    pub const SENSITIVE: u64 = 1 << 24;
    pub const SHOWING: u64 = 1 << 25;
    pub const SINGLE_LINE: u64 = 1 << 26;
    pub const VISIBLE: u64 = 1 << 30;
    pub const INVALID_ENTRY: u64 = 1 << 36;
    pub const HAS_POPUP: u64 = 1 << 42;

    /// What any control that can be used has.
    pub const USABLE: u64 = ENABLED | SENSITIVE;

    /// The states whose changes are signalled, each with the name
    /// `object:state-changed:NAME` carries; the order focus is given in
    /// last ([`super::tree::changes`]).
    pub const SIGNALLED: [(u64, &str); 16] = [
        (ACTIVE, "active"),
        (BUSY, "busy"),
        (COLLAPSED, "collapsed"),
        (EDITABLE, "editable"),
        (ENABLED, "enabled"),
        (EXPANDABLE, "expandable"),
        (EXPANDED, "expanded"),
        (FOCUSABLE, "focusable"),
        (MODAL, "modal"),
        (SELECTED, "selected"),
        (SENSITIVE, "sensitive"),
        (SHOWING, "showing"),
        (VISIBLE, "visible"),
        (INVALID_ENTRY, "invalid-entry"),
        (HAS_POPUP, "has-popup"),
        (FOCUSED, "focused"),
    ];
}
