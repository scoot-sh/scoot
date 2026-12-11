//! The greeter's user picker: the lab auth kit's `UserPicker`, its state.
//! [`UserPickerPainter`](super::UserPickerPainter) draws it.
//!
//! - [`PickerMode::Typed`] (the default, no list configured): the greeter
//!   names nobody; the user types a login into a plain [`Entry`] (drawn by
//!   [`FieldPainter::paint_echo`](super::FieldPainter::paint_echo) with the
//!   prompt "Username") and Enter chooses it.
//! - [`PickerMode::Menu`] (a configured list): the chosen user as the lock
//!   screen's row (avatar, name, a quiet chevron). Down, Enter or Space
//!   opens a menu of every user with "Other…" last; Up and Down move
//!   (wrapping), a letter jumps to the next user whose name starts with it,
//!   Enter or Space picks, Escape closes. While it is closed a letter
//!   chooses the next matching user without opening it. Tab is the focus
//!   chain's ([`AuthChain`](super::AuthChain) reports a Tab out of an open
//!   menu; the caller then calls [`UserPicker::close`]).
//!
//! The identity is the raw login, never the shown name: [`UserPicker::identity`]
//! returns the login, or [`OTHER_USER`] for "Other…", which no login can
//! be (a login cannot hold NUL). Every name is untrusted (GECOS): bounded
//! with [`bound_text::NAME`](crate::bound_text::NAME) when the list
//! arrives. Titles and logins share one look-alike check: when a row's
//! title or login folds ([`name_key`]) to another row's title or login,
//! or to "Other…", every row involved shows its login under the name, on
//! the menu row and on the closed row alike. That login line is
//! [`reveal`]ed, never stripped: an invisible, format, bidi or control
//! character in it draws as `‹U+XXXX›`.
//!
//! Built on [`Selector`]: its [`List`](super::List) holds the menu's cursor
//! and scroll. Setting the list allocates once per user (the bounded
//! name, its fold, the revealed login line, the avatar); a key and a
//! paint allocate nothing.

use std::collections::HashMap;

use super::auth_chain::{KEY_KP_SPACE, KEY_SPACE, KeyMods, Stop, StopKind};
use super::avatar::Avatar;
use super::line::{Entry, KEY_DOWN, KEY_ESCAPE, KEY_KP_ENTER, KEY_RETURN, KEY_UP};
use super::list::Selector;
use crate::bound_text::{NAME, bound_text, head, name_key, reveal};
use crate::surface::auth::USER_ROWS_SHOWN;

/// The "Other…" choice: never a login name (a login cannot hold NUL).
pub const OTHER_USER: &str = "\0other";
/// "Other…"'s title.
pub const OTHER_TITLE: &str = "Other…";
/// [`OTHER_TITLE`]'s [`name_key`]: a user whose title or login folds to
/// it shows their login.
const OTHER_KEY: &str = "other…";
/// How much of a login its clash key folds: the head [`bound_text`]
/// reads for a name. Two logins alike that far are cut alike on screen
/// too, so they are a clash.
const LOGIN_KEY_BYTES: usize = NAME.max_bytes * 8 + 64;
/// The typed name's capacity, in bytes: 32 characters of up to four.
pub const TYPED_NAME_BYTES: usize = 128;

/// How the picker offers users.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PickerMode {
    /// A typed login: no list, nobody named.
    #[default]
    Typed,
    /// The configured list: the chosen user's row and a menu of the rest.
    Menu,
}

/// One configured user, as the picker shows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickerUser {
    /// The raw login: the identity.
    login: String,
    /// The bounded full name, or the bounded login when the name has
    /// nothing in it.
    title: String,
    /// The login line under the title ([`reveal`]: every invisible drawn
    /// as `‹U+XXXX›`, bounded), or empty: shown when the title or the
    /// login looks like another row's title or login, or like "Other…".
    sub: String,
    /// The title lowercased, for type-ahead.
    fold: String,
    avatar: Avatar,
}

impl PickerUser {
    pub fn login(&self) -> &str {
        &self.login
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn sub(&self) -> &str {
        &self.sub
    }

    pub fn avatar(&self) -> &Avatar {
        &self.avatar
    }

    pub fn avatar_mut(&mut self) -> &mut Avatar {
        &mut self.avatar
    }
}

/// What a key did to the picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickerOutcome {
    /// Not the picker's key: route it on.
    Ignored,
    /// The menu's cursor moved or the typed name changed: repaint.
    Moved,
    /// The menu opened: repaint, and close any other popup.
    Opened,
    /// The menu closed without a pick.
    Closed,
    /// The chosen user changed (type-ahead on the closed row); nothing
    /// chosen to sign in as yet.
    Selected,
    /// The user chose [`UserPicker::identity`] (a pick in the menu, or
    /// Enter on a typed name): move on to the password.
    Chosen,
}

/// The greeter's user picker.
#[derive(Debug, Clone)]
pub struct UserPicker {
    mode: PickerMode,
    users: Vec<PickerUser>,
    /// The chosen entry: a user's index, or `users.len()` for "Other…".
    chosen: usize,
    menu: Selector,
    typed: Entry,
}

impl Default for UserPicker {
    fn default() -> Self {
        Self::typed()
    }
}

/// Whether `text` is one letter, the type-ahead key.
fn letter(text: &str) -> Option<char> {
    let mut chars = text.chars();
    let c = chars.next()?;
    (chars.next().is_none() && c.is_alphabetic()).then_some(c)
}

/// Whether `fold` starts with `c` lowercased (no allocation).
fn starts_with_folded(fold: &str, c: char) -> bool {
    let mut have = fold.chars();
    c.to_lowercase().all(|want| have.next() == Some(want))
}

/// Whether bounded text draws nothing but, at most, the ellipsis of a
/// cut: a long run of invisibles bounds to a lone `…`.
fn draws_nothing(bounded: &str) -> bool {
    name_key(bounded.trim_end_matches('\u{2026}')).is_empty()
}

impl UserPicker {
    /// A typed-name picker: nobody listed.
    pub fn typed() -> Self {
        Self {
            mode: PickerMode::Typed,
            users: Vec::new(),
            chosen: 0,
            menu: Selector::new(USER_ROWS_SHOWN as usize),
            typed: Entry::new(TYPED_NAME_BYTES),
        }
    }

    /// A menu of `users`, each `(login, full name)`, in order, choosing
    /// the first. An empty list is the typed picker. Logins and names are
    /// untrusted: bounded here, once.
    pub fn listed<'a>(users: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let mut picker = Self::typed();
        picker.set_users(users);
        picker
    }

    /// Replaces the list (keeping the chosen login when it is still
    /// there, else choosing the first). An empty list makes the picker
    /// typed; a non-empty one makes it a menu, closed.
    pub fn set_users<'a>(&mut self, users: impl IntoIterator<Item = (&'a str, &'a str)>) {
        let keep = self.identity_login().map(str::to_owned);
        self.users.clear();
        // Each row's keys: the fold of its title and of its login (a
        // bounded head of it). Titles and logins share one namespace, so
        // a name that reads as another user's login is caught whatever
        // that user's own name is.
        let mut keys: Vec<(String, String)> = Vec::new();
        for (login, name) in users {
            let shown = bound_text(name, &NAME);
            // The login line: every invisible revealed, never stripped.
            let revealed = reveal(login, NAME.max_bytes);
            // A name that draws nothing (empty, or only fillers and
            // invisibles) shows the cleaned login instead, and a login
            // that cleans to nothing shows its revealed form, so no row
            // is blank.
            let title = if !draws_nothing(&shown) {
                shown
            } else {
                let cleaned = bound_text(login, &NAME);
                if draws_nothing(&cleaned) {
                    revealed.clone()
                } else {
                    cleaned
                }
            };
            keys.push((name_key(&title), name_key(head(login, LOGIN_KEY_BYTES))));
            self.users.push(PickerUser {
                login: login.to_owned(),
                fold: title.to_lowercase(),
                title,
                sub: revealed,
                avatar: Avatar::new(login, name),
            });
        }
        // A key held by two owners (two rows, or a row and Other…) flags
        // every owner: each row counts its distinct keys once, so a user
        // named as their own login is no clash. Counted once, so a long
        // list stays linear.
        let mut counts: HashMap<&str, u32> = HashMap::with_capacity(2 * keys.len() + 1);
        *counts.entry(OTHER_KEY).or_default() += 1;
        for (title, login) in &keys {
            *counts.entry(title.as_str()).or_default() += 1;
            if login != title {
                *counts.entry(login.as_str()).or_default() += 1;
            }
        }
        let held = |key: &String| counts.get(key.as_str()).copied().unwrap_or(0) >= 2;
        for (user, (title, login)) in self.users.iter_mut().zip(&keys) {
            if !held(title) && !held(login) {
                user.sub.clear();
            }
        }
        self.mode = if self.users.is_empty() {
            PickerMode::Typed
        } else {
            PickerMode::Menu
        };
        self.chosen = keep
            .and_then(|login| self.users.iter().position(|u| u.login == login))
            .unwrap_or(0);
        self.menu.collapse();
        let entries = self.entries();
        self.menu.list_mut().set_count(entries);
        self.menu.list_mut().select(self.chosen);
    }

    pub fn mode(&self) -> PickerMode {
        self.mode
    }

    pub fn users(&self) -> &[PickerUser] {
        &self.users
    }

    pub fn users_mut(&mut self) -> &mut [PickerUser] {
        &mut self.users
    }

    /// The menu's entries: every user, then "Other…".
    pub fn entries(&self) -> usize {
        self.users.len() + 1
    }

    /// The chosen entry's index (`users().len()` is "Other…").
    pub fn chosen(&self) -> usize {
        self.chosen
    }

    /// The chosen user, or `None` for "Other…" or a typed picker.
    pub fn chosen_user(&self) -> Option<&PickerUser> {
        match self.mode {
            PickerMode::Typed => None,
            PickerMode::Menu => self.users.get(self.chosen),
        }
    }

    fn identity_login(&self) -> Option<&str> {
        self.chosen_user().map(PickerUser::login)
    }

    /// Who signs in: the chosen user's raw login, [`OTHER_USER`] for
    /// "Other…", or the typed name (trimmed; `None` while empty).
    pub fn identity(&self) -> Option<&str> {
        match self.mode {
            PickerMode::Typed => Some(self.typed.text().trim()).filter(|t| !t.is_empty()),
            PickerMode::Menu => Some(self.identity_login().unwrap_or(OTHER_USER)),
        }
    }

    /// The typed name's entry (what a typed picker edits and draws).
    pub fn typed_entry(&self) -> &Entry {
        &self.typed
    }

    pub fn typed_entry_mut(&mut self) -> &mut Entry {
        &mut self.typed
    }

    /// The menu is open.
    pub fn is_open(&self) -> bool {
        self.menu.is_expanded()
    }

    /// The menu's cursor (the row a pick would choose).
    pub fn cursor(&self) -> usize {
        self.menu.selected().unwrap_or(self.chosen)
    }

    /// The menu's first drawn row and how many it draws.
    pub fn window(&self) -> (usize, usize) {
        let range = self.menu.list().visible_range();
        (range.start, range.len())
    }

    /// Rows the open menu shows before it scrolls (at least 1).
    pub fn set_rows_shown(&mut self, rows: usize) {
        self.menu.list_mut().set_visible(rows);
    }

    pub fn rows_shown(&self) -> usize {
        self.menu.list().visible()
    }

    /// Opens the menu on the chosen row. Nothing for a typed picker.
    /// Whether it opened.
    pub fn open(&mut self) -> bool {
        if self.mode != PickerMode::Menu || self.is_open() {
            return false;
        }
        self.menu.list_mut().select(self.chosen);
        self.menu.expand();
        true
    }

    /// Closes the menu without a pick (Escape, a Tab out of it, another
    /// popup opening). Whether it was open.
    pub fn close(&mut self) -> bool {
        let was = self.is_open();
        self.menu.collapse();
        was
    }

    /// Chooses entry `index` (clamped; the last is "Other…") and closes
    /// the menu: a click on a row.
    pub fn pick(&mut self, index: usize) -> PickerOutcome {
        if self.mode != PickerMode::Menu {
            return PickerOutcome::Ignored;
        }
        self.chosen = index.min(self.users.len());
        self.menu.list_mut().select(self.chosen);
        self.menu.collapse();
        PickerOutcome::Chosen
    }

    /// Moves the open menu's cursor to `index` (the pointer over a row).
    pub fn hover(&mut self, index: usize) -> bool {
        if !self.is_open() || index >= self.entries() || Some(index) == self.menu.selected() {
            return false;
        }
        self.menu.list_mut().select(index);
        true
    }

    /// The next user after `from` whose name starts with `c`, wrapping;
    /// never "Other…".
    fn type_ahead(&self, c: char, from: usize) -> Option<usize> {
        let n = self.entries();
        (1..=n).map(|step| (from + step) % n).find(|&i| {
            self.users
                .get(i)
                .is_some_and(|u| starts_with_folded(&u.fold, c))
        })
    }

    /// Feeds one key the focus chain routed here
    /// ([`ChainOutcome::Control`](super::ChainOutcome::Control)): `text`
    /// is what it types, read for type-ahead and the typed name only.
    pub fn key(&mut self, keysym: u32, mods: KeyMods, text: &str) -> PickerOutcome {
        let shortcut = mods.ctrl || mods.alt || mods.logo;
        let enter = keysym == KEY_RETURN || keysym == KEY_KP_ENTER;
        let space = (keysym == KEY_SPACE || keysym == KEY_KP_SPACE) && !shortcut;
        match self.mode {
            PickerMode::Typed => {
                if enter {
                    return if self.identity().is_some() {
                        PickerOutcome::Chosen
                    } else {
                        PickerOutcome::Ignored
                    };
                }
                if self.typed.apply_key(keysym, mods.ctrl, text) {
                    PickerOutcome::Moved
                } else {
                    PickerOutcome::Ignored
                }
            }
            PickerMode::Menu if self.is_open() => match keysym {
                KEY_DOWN => {
                    self.menu.list_mut().select_next();
                    PickerOutcome::Moved
                }
                KEY_UP => {
                    self.menu.list_mut().select_prev();
                    PickerOutcome::Moved
                }
                KEY_ESCAPE => {
                    self.close();
                    PickerOutcome::Closed
                }
                _ if enter || space => self.pick(self.cursor()),
                _ => match letter(text).filter(|_| !shortcut) {
                    Some(c) => {
                        if let Some(i) = self.type_ahead(c, self.cursor()) {
                            self.menu.list_mut().select(i);
                        }
                        PickerOutcome::Moved
                    }
                    None => PickerOutcome::Ignored,
                },
            },
            PickerMode::Menu => {
                if keysym == KEY_DOWN || enter || space {
                    self.open();
                    return PickerOutcome::Opened;
                }
                match letter(text).filter(|_| !shortcut) {
                    Some(c) => match self.type_ahead(c, self.chosen) {
                        Some(i) => {
                            self.chosen = i;
                            self.menu.list_mut().select(i);
                            PickerOutcome::Selected
                        }
                        None => PickerOutcome::Ignored,
                    },
                    None => PickerOutcome::Ignored,
                }
            }
        }
    }

    /// The picker's stop in the screen's focus chain: a typed entry, or
    /// the user row with its menu's open state.
    pub fn stop(&self) -> Stop {
        match self.mode {
            PickerMode::Typed => Stop::new(StopKind::Entry),
            PickerMode::Menu => Stop {
                open: self.is_open(),
                ..Stop::new(StopKind::UserPicker)
            },
        }
    }
}
