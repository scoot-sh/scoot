//! States, as bits at `AtspiStateType`'s numbers: a node's states are one
//! `u64`, sent as the two words of an `au`.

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
