//! Keyboard-only navigation for a lock or greeter screen: the lab auth
//! kit's `useFocusChain` (`lab/src/scene/auth/chain.ts`) over
//! [`FocusChain`].
//!
//! The screen lists its focus stops in order (the greeter's: user picker,
//! password field, session chip, Suspend, Restart, Shut down) and feeds
//! every key to [`AuthChain::key`], which says where it goes:
//!
//! - Tab and Shift+Tab (or `ISO_Left_Tab`) walk the enabled stops,
//!   wrapping both ways, and show the focus ring.
//! - On the password field or a visible text entry, every other key is
//!   that control's ([`ChainOutcome::Control`]): the field owns Enter
//!   (submit) and Escape (cancel).
//! - A stop with a popup or confirm open takes every other key, so its
//!   Escape closes it.
//! - Escape anywhere else backs out to the password field.
//! - Enter and Space activate a button; Up, Down, Enter and Space go to a
//!   user picker or session chip, and letters to the user picker (its
//!   type-ahead).
//! - Any other printable key moves focus to the password field and is
//!   typed there ([`ChainOutcome::TypeIntoField`]), when the field is
//!   enabled and the screen allows typing (the greeter: once a user is
//!   chosen), so nothing the user types is lost.
//!
//! Buttons show the ring only after keyboard navigation:
//! [`AuthChain::pointer_focus`] moves focus with no ring, and the next key
//! that moves focus shows it again ([`AuthChain::ring_on`]).
//!
//! The chain keeps no key's text: [`AuthChain::key`] reads the text only
//! to tell a printable key from the rest, and its outcome names a stop,
//! never a character, so neither it nor the chain's `Debug` can carry a
//! typed password character. It is fixed-capacity ([`MAX_STOPS`]) and
//! allocates nothing.

use super::focus::FocusChain;
use super::line::{KEY_DOWN, KEY_ESCAPE, KEY_KP_ENTER, KEY_RETURN, KEY_TAB, KEY_UP};

/// The most stops a chain holds; more are dropped at construction.
pub const MAX_STOPS: usize = 16;
/// Shift+Tab as XKB sends it with Shift held.
pub const KEY_ISO_LEFT_TAB: u32 = 0xfe20;
/// The space bar's keysym.
pub const KEY_SPACE: u32 = 0x20;

/// What a focus stop is: it decides which keys the stop takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopKind {
    /// The password field: the first one is where Escape and typing go.
    Field,
    /// A visible text entry (a typed username): takes its keys like the
    /// field, but typing elsewhere never moves to it.
    Entry,
    /// The user list or the chosen user's row: Up, Down, Enter, Space and
    /// type-ahead letters.
    UserPicker,
    /// The session chip: Up and Down cycle, Enter and Space open it.
    SessionChip,
    /// A button or icon button: Enter and Space activate it.
    Button,
}

/// One focus stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stop {
    pub kind: StopKind,
    /// Off (disabled, hidden, the field in a lockout): skipped by Tab and
    /// never focused.
    pub enabled: bool,
    /// A popup or confirm is open on it: it takes every key but Tab.
    pub open: bool,
}

impl Stop {
    /// An enabled stop of `kind` with nothing open.
    pub const fn new(kind: StopKind) -> Self {
        Self {
            kind,
            enabled: true,
            open: false,
        }
    }
}

/// The modifiers held with a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KeyMods {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    /// Super: like Ctrl and Alt, it makes a key a shortcut, never text.
    pub logo: bool,
}

/// Where a key goes. Each names a stop by its index in the chain, never
/// the key's text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainOutcome {
    /// Nothing to do with it.
    Ignored,
    /// Focus moved to this stop by the keyboard: its ring shows.
    Moved(usize),
    /// The focused stop handles the key itself (the field's edit or
    /// submit, a picker's Up and Down, an open popup's Escape).
    Control(usize),
    /// Enter or Space on this focused button.
    Activate(usize),
    /// Focus moved to the password field at this stop; type the key
    /// there.
    TypeIntoField(usize),
}

/// A screen's focus chain: its stops, the focused one and whether the
/// focus ring shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthChain {
    stops: [Stop; MAX_STOPS],
    len: usize,
    chain: FocusChain,
    focus_visible: bool,
    can_type: bool,
}

impl AuthChain {
    /// A chain over `stops` (the first [`MAX_STOPS`]), focused on the
    /// password field when it is enabled, else the first enabled stop,
    /// with no ring until a key moves focus. Typing off the field may
    /// move to it.
    pub fn new(stops: &[Stop]) -> Self {
        let mut chain = Self {
            stops: [Stop::new(StopKind::Button); MAX_STOPS],
            len: 0,
            chain: FocusChain::new(0),
            focus_visible: false,
            can_type: true,
        };
        for (slot, stop) in chain.stops.iter_mut().zip(stops) {
            *slot = *stop;
            chain.len += 1;
        }
        chain.chain.set_count(chain.len);
        let first = chain.field().or_else(|| chain.next_enabled(0, 1, true));
        if let Some(i) = first {
            chain.chain.set(i);
        }
        chain
    }

    /// How many stops the chain holds.
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Stop `index`, if there is one.
    pub fn stop(&self, index: usize) -> Option<Stop> {
        self.stops.get(..self.len)?.get(index).copied()
    }

    /// Replaces stop `index` (it was disabled, a popup opened). When the
    /// focused stop goes off, focus moves on to the next enabled one.
    /// False (and no change) past the last stop.
    pub fn set_stop(&mut self, index: usize, stop: Stop) -> bool {
        if index >= self.len {
            return false;
        }
        let Some(slot) = self.stops.get_mut(index) else {
            return false;
        };
        *slot = stop;
        if !stop.enabled && self.chain.focused() == Some(index) {
            if let Some(next) = self.next_enabled(index, 1, false) {
                self.chain.set(next);
            }
        } else if stop.enabled && self.focused().is_none() {
            // Every stop was off: the first to come back takes focus.
            self.chain.set(index);
        }
        true
    }

    /// Whether typing off the field may move to it (the greeter: only
    /// once a user is chosen).
    pub fn set_can_type(&mut self, can_type: bool) {
        self.can_type = can_type;
    }

    /// The focused stop: `None` when no stop is enabled.
    pub fn focused(&self) -> Option<usize> {
        let i = self.chain.focused()?;
        self.enabled(i).then_some(i)
    }

    /// Whether focus arrived by keyboard (the ring shows) rather than by
    /// the pointer.
    pub fn focus_visible(&self) -> bool {
        self.focus_visible
    }

    /// Whether stop `index` draws its focus ring: it is focused, by the
    /// keyboard. (The password field rings whenever it is focused and
    /// active; it reads [`Self::focused`].)
    pub fn ring_on(&self, index: usize) -> bool {
        self.focus_visible && self.focused() == Some(index)
    }

    /// The pointer focused stop `index` (a click): focus moves with no
    /// ring. False (and no move) for a stop that is off or not there.
    pub fn pointer_focus(&mut self, index: usize) -> bool {
        if !self.enabled(index) {
            return false;
        }
        self.chain.set(index);
        self.focus_visible = false;
        true
    }

    /// Routes the key `keysym` with `mods`; `text` is what it types (empty
    /// for a non-printing key), read only to tell printable keys apart and
    /// never kept.
    pub fn key(&mut self, keysym: u32, mods: KeyMods, text: &str) -> ChainOutcome {
        let Some(at) = self.focused() else {
            return ChainOutcome::Ignored;
        };
        let Some(stop) = self.stop(at) else {
            return ChainOutcome::Ignored;
        };
        let shortcut = mods.ctrl || mods.alt || mods.logo;
        let back = keysym == KEY_ISO_LEFT_TAB || (keysym == KEY_TAB && mods.shift);
        if (keysym == KEY_TAB || keysym == KEY_ISO_LEFT_TAB) && !shortcut {
            let to = self
                .next_enabled(at, if back { -1 } else { 1 }, false)
                .unwrap_or(at);
            return self.move_to(to);
        }
        if stop.open || matches!(stop.kind, StopKind::Field | StopKind::Entry) {
            return ChainOutcome::Control(at);
        }
        let enter = keysym == KEY_RETURN || keysym == KEY_KP_ENTER;
        let space = keysym == KEY_SPACE;
        match (stop.kind, keysym) {
            (_, KEY_ESCAPE) => match self.field() {
                Some(field) => self.move_to(field),
                None => ChainOutcome::Ignored,
            },
            (StopKind::Button, _) if (enter || space) && !shortcut => ChainOutcome::Activate(at),
            (StopKind::UserPicker | StopKind::SessionChip, KEY_UP | KEY_DOWN) => {
                ChainOutcome::Control(at)
            }
            (StopKind::UserPicker | StopKind::SessionChip, _) if (enter || space) && !shortcut => {
                ChainOutcome::Control(at)
            }
            _ if shortcut || space || !printable(text) => ChainOutcome::Ignored,
            // Letters on the user list are its type-ahead.
            (StopKind::UserPicker, _) => ChainOutcome::Control(at),
            _ => match self.field() {
                Some(field) if self.can_type => {
                    self.chain.set(field);
                    self.focus_visible = true;
                    ChainOutcome::TypeIntoField(field)
                }
                _ => ChainOutcome::Ignored,
            },
        }
    }

    fn move_to(&mut self, index: usize) -> ChainOutcome {
        self.chain.set(index);
        self.focus_visible = true;
        ChainOutcome::Moved(index)
    }

    fn enabled(&self, index: usize) -> bool {
        self.stop(index).is_some_and(|s| s.enabled)
    }

    /// The first password field, when it is enabled.
    fn field(&self) -> Option<usize> {
        let stops = self.stops.get(..self.len)?;
        let i = stops.iter().position(|s| s.kind == StopKind::Field)?;
        self.enabled(i).then_some(i)
    }

    /// The nearest enabled stop `step` (±1) from `from`, wrapping;
    /// `from` itself counts only when `inclusive` (or as the last resort
    /// when it is the only one).
    fn next_enabled(&self, from: usize, step: isize, inclusive: bool) -> Option<usize> {
        let n = self.len;
        if n == 0 {
            return None;
        }
        let start = if inclusive { 0 } else { 1 };
        (start..=n).find_map(|k| {
            let i = (from as isize + step * k as isize).rem_euclid(n as isize) as usize;
            self.enabled(i).then_some(i)
        })
    }
}

/// Whether `text` is a typed character rather than a control.
fn printable(text: &str) -> bool {
    text.chars().next().is_some_and(|c| !c.is_control())
}
