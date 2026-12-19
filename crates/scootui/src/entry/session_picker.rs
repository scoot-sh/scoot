//! The greeter's session picker: the lab auth kit's `SessionPicker`, its
//! state. [`SessionPickerPainter`](super::SessionPickerPainter) draws it.
//!
//! - Two or more sessions: a chip naming the current one with a chevron.
//!   While it is closed, Up and Down cycle the session (wrapping) and Enter
//!   or Space opens a popup of every session; in the popup Up and Down
//!   move, Enter or Space picks, Escape closes. The popup shows as many
//!   rows as the screen has room for ([`SessionPicker::set_rows_shown`])
//!   and scrolls the rest, the cursor always in view. Tab is the focus chain's,
//!   as for the user picker.
//! - One session: nothing to choose, so nothing drawn and no focus stop.
//! - None: a disabled chip saying "No sessions installed".
//!
//! Session names are untrusted (desktop files): bounded with
//! [`bound_text::NAME`](crate::bound_text::NAME) when the list arrives,
//! "Unnamed session" for one with nothing in it, at most
//! [`MAX_SESSIONS`] of them. [`Pickers`] keeps one
//! popup open at a time across this and the user picker.

use super::auth_chain::{KEY_KP_SPACE, KEY_SPACE, KeyMods, Stop, StopKind};
use super::line::{KEY_DOWN, KEY_ESCAPE, KEY_KP_ENTER, KEY_RETURN, KEY_UP};
use super::list::Selector;
use super::user_picker::{PickerOutcome, UserPicker};
use crate::bound_text::{NAME, bound_text};

/// The chip's text with no session installed.
pub const NO_SESSIONS: &str = "No sessions installed";
/// The most sessions offered; more are dropped (a desktop installs a
/// handful).
pub const MAX_SESSIONS: usize = 32;
/// A session whose name has nothing in it.
pub const UNNAMED_SESSION: &str = "Unnamed session";

/// The greeter's session picker.
#[derive(Debug, Clone)]
pub struct SessionPicker {
    names: Vec<String>,
    current: usize,
    popup: Selector,
}

impl Default for SessionPicker {
    fn default() -> Self {
        Self::new(std::iter::empty())
    }
}

impl SessionPicker {
    /// The installed sessions' names, in order, the first current.
    /// Untrusted: bounded here, once.
    pub fn new<'a>(names: impl IntoIterator<Item = &'a str>) -> Self {
        let names: Vec<String> = names
            .into_iter()
            .take(MAX_SESSIONS)
            .map(|n| {
                let shown = bound_text(n, &NAME);
                if shown.is_empty() {
                    UNNAMED_SESSION.to_owned()
                } else {
                    shown
                }
            })
            .collect();
        // Every session shows until the screen says how many fit.
        let mut popup = Selector::new(names.len().max(1));
        popup.list_mut().set_count(names.len());
        Self {
            names,
            current: 0,
            popup,
        }
    }

    /// The sessions' bounded names.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// The current session's index (0 with none installed).
    pub fn current(&self) -> usize {
        self.current
    }

    /// The current session's bounded name, or `None` with none installed.
    pub fn current_name(&self) -> Option<&str> {
        self.names.get(self.current).map(String::as_str)
    }

    /// Makes session `index` (clamped) the current one.
    pub fn set_current(&mut self, index: usize) {
        self.current = index.min(self.names.len().saturating_sub(1));
    }

    /// Something to draw: none installed (the disabled chip) or more than
    /// one. One session draws nothing.
    pub fn is_shown(&self) -> bool {
        self.names.len() != 1
    }

    /// Something to choose: more than one session.
    pub fn is_live(&self) -> bool {
        self.names.len() > 1
    }

    pub fn is_open(&self) -> bool {
        self.popup.is_expanded()
    }

    /// The most rows the open popup shows at once (at least one): past
    /// them it scrolls, the cursor kept in view.
    pub fn set_rows_shown(&mut self, rows: usize) {
        if rows.max(1) == self.popup.list().visible() {
            return;
        }
        self.popup.list_mut().set_visible(rows);
        if let Some(at) = self.popup.list().selected() {
            self.popup.list_mut().select(at);
        }
    }

    /// The rows the open popup shows.
    pub fn rows_shown(&self) -> usize {
        self.popup.list().visible().min(self.names.len())
    }

    /// The sessions the open popup shows, scrolled to keep its cursor in
    /// view.
    pub fn rows_range(&self) -> std::ops::Range<usize> {
        self.popup.list().visible_range()
    }

    /// The popup's cursor.
    pub fn cursor(&self) -> usize {
        self.popup.selected().unwrap_or(self.current)
    }

    /// Opens the popup on the current session. Whether it opened.
    pub fn open(&mut self) -> bool {
        if !self.is_live() || self.is_open() {
            return false;
        }
        self.popup.list_mut().select(self.current);
        self.popup.expand();
        true
    }

    /// Closes the popup without a pick. Whether it was open.
    pub fn close(&mut self) -> bool {
        let was = self.is_open();
        self.popup.collapse();
        was
    }

    /// Makes session `index` current and closes the popup: a click on a
    /// row.
    pub fn pick(&mut self, index: usize) -> PickerOutcome {
        if !self.is_live() {
            return PickerOutcome::Ignored;
        }
        self.set_current(index);
        self.popup.collapse();
        PickerOutcome::Chosen
    }

    /// Moves the open popup's cursor to `index` (the pointer over a row).
    pub fn hover(&mut self, index: usize) -> bool {
        if !self.is_open() || index >= self.names.len() || Some(index) == self.popup.selected() {
            return false;
        }
        self.popup.list_mut().select(index);
        true
    }

    /// Feeds one key the focus chain routed here.
    pub fn key(&mut self, keysym: u32, mods: KeyMods) -> PickerOutcome {
        if !self.is_live() {
            return PickerOutcome::Ignored;
        }
        let shortcut = mods.ctrl || mods.alt || mods.logo;
        let enter = keysym == KEY_RETURN || keysym == KEY_KP_ENTER;
        let space = (keysym == KEY_SPACE || keysym == KEY_KP_SPACE) && !shortcut;
        let n = self.names.len();
        if self.is_open() {
            return match keysym {
                KEY_DOWN => {
                    self.popup.list_mut().select_next();
                    PickerOutcome::Moved
                }
                KEY_UP => {
                    self.popup.list_mut().select_prev();
                    PickerOutcome::Moved
                }
                KEY_ESCAPE => {
                    self.close();
                    PickerOutcome::Closed
                }
                _ if enter || space => self.pick(self.cursor()),
                _ => PickerOutcome::Ignored,
            };
        }
        match keysym {
            KEY_DOWN => {
                self.current = (self.current + 1) % n;
                PickerOutcome::Selected
            }
            KEY_UP => {
                self.current = (self.current + n - 1) % n;
                PickerOutcome::Selected
            }
            _ if enter || space => {
                self.open();
                PickerOutcome::Opened
            }
            _ => PickerOutcome::Ignored,
        }
    }

    /// The chip's stop in the focus chain: off unless there is a choice.
    pub fn stop(&self) -> Stop {
        Stop {
            enabled: self.is_live(),
            open: self.is_open(),
            ..Stop::new(StopKind::SessionChip)
        }
    }
}

/// Which picker a key or a click went to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickerKind {
    Users,
    Sessions,
}

/// The greeter's two pickers, keeping one popup open at a time: opening
/// either closes the other. Route keys and clicks through here rather
/// than to a picker directly.
#[derive(Debug, Clone, Default)]
pub struct Pickers {
    pub users: UserPicker,
    pub sessions: SessionPicker,
}

impl Pickers {
    pub fn new(users: UserPicker, sessions: SessionPicker) -> Self {
        Self { users, sessions }
    }

    /// Closes the other picker's popup when `which` just opened.
    fn settle(&mut self, which: PickerKind, outcome: PickerOutcome) -> PickerOutcome {
        if outcome == PickerOutcome::Opened {
            match which {
                PickerKind::Users => self.sessions.close(),
                PickerKind::Sessions => self.users.close(),
            };
        }
        outcome
    }

    /// A key for `which` (the focus chain's
    /// [`Control`](super::ChainOutcome::Control) on its stop).
    pub fn key(
        &mut self,
        which: PickerKind,
        keysym: u32,
        mods: KeyMods,
        text: &str,
    ) -> PickerOutcome {
        let outcome = match which {
            PickerKind::Users => self.users.key(keysym, mods, text),
            PickerKind::Sessions => self.sessions.key(keysym, mods),
        };
        self.settle(which, outcome)
    }

    /// A click on `which`'s row or chip: toggles its popup.
    pub fn toggle(&mut self, which: PickerKind) -> PickerOutcome {
        let outcome = match which {
            PickerKind::Users if self.users.is_open() => {
                self.users.close();
                PickerOutcome::Closed
            }
            PickerKind::Users if self.users.open() => PickerOutcome::Opened,
            PickerKind::Sessions if self.sessions.is_open() => {
                self.sessions.close();
                PickerOutcome::Closed
            }
            PickerKind::Sessions if self.sessions.open() => PickerOutcome::Opened,
            _ => PickerOutcome::Ignored,
        };
        self.settle(which, outcome)
    }

    /// Closes both popups (a power confirm arming, the screen blanking).
    pub fn close_all(&mut self) -> bool {
        let users = self.users.close();
        self.sessions.close() || users
    }
}
