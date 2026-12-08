//! The notification center's keyboard: one focused target, moved by keys.
//!
//! The panel is rows (the title row, a group header per app, an entry per
//! notification), each with one or more targets (the title row's Clear
//! all and do-not-disturb switch; a group's header and its clear button;
//! an entry's body and its action buttons). Pure: keys in, the focus moved
//! and a [`Command`] out, so every key is a unit test.
//!
//! | Key | Does |
//! |---|---|
//! | Down / Up | the next / previous row (its first target) |
//! | Tab / Shift+Tab | the next / previous target, row after row, wrapping |
//! | Right / Left | the next / previous target in the row |
//! | Home / End | the first / last row |
//! | Page Down / Page Up | five rows down / up |
//! | Enter, Space | activate the target |
//! | Delete, Backspace | clear the focused entry, or the focused group |
//! | Escape | close the panel |
//!
//! Nothing is focused when the panel opens (a pointer user sees no ring);
//! the first Down or Tab focuses the first notification, the first Up the
//! last. The focus is a target, not an index, so it survives the rows
//! changing under it; when its target goes away (cleared, collapsed) it
//! falls to the row that took its place.

/// One thing the keyboard (or the pointer) can act on.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Target {
    /// The title row's Clear all.
    ClearAll,
    /// The title row's do-not-disturb switch.
    Dnd,
    /// A group's header: activating it collapses or expands the group.
    Group(String),
    /// A group's clear button.
    GroupClear(String),
    /// An entry's body: activating it invokes `default` on an open entry
    /// that has one, else restores the entry as a card.
    Entry(u64),
    /// An open entry's action button (its key).
    Action(u64, String),
    /// An entry's dismiss button: clears the entry.
    Dismiss(u64),
}

impl Target {
    /// The history key this target belongs to: an entry's body, an action
    /// button in it, or its dismiss button. `None` for the title row and a
    /// group's header, which are not notifications.
    pub(crate) fn entry_key(&self) -> Option<u64> {
        match self {
            Self::Entry(key) | Self::Action(key, _) | Self::Dismiss(key) => Some(*key),
            Self::ClearAll | Self::Dnd | Self::Group(_) | Self::GroupClear(_) => None,
        }
    }

    /// The row-level target this one belongs to, for Delete: an entry's
    /// action clears the entry, a group's clear button the group.
    fn clearable(&self) -> Option<Target> {
        match self {
            Self::Entry(key) | Self::Action(key, _) | Self::Dismiss(key) => Some(Self::Entry(*key)),
            Self::Group(app) | Self::GroupClear(app) => Some(Self::Group(app.clone())),
            Self::ClearAll | Self::Dnd => None,
        }
    }
}

/// A navigation key, decoded from a keysym by the surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Down,
    Up,
    Left,
    Right,
    Tab,
    BackTab,
    Home,
    End,
    PageDown,
    PageUp,
    Activate,
    Clear,
    Escape,
}

impl Key {
    /// The key an evdev code means (`wl_keyboard.key`'s `key`), with Shift
    /// held or not. Navigation keys are read as physical keys, not through
    /// the keymap: arrows, Tab, Enter, Delete and Escape sit at the same
    /// codes on every layout, and reading them raw keeps the daemon free of
    /// libxkbcommon. The cost: an XKB remap of these keys (`caps:escape`)
    /// is not followed.
    pub fn from_evdev(code: u32, shift: bool) -> Option<Self> {
        Some(match code {
            108 => Self::Down,              // KEY_DOWN
            103 => Self::Up,                // KEY_UP
            105 => Self::Left,              // KEY_LEFT
            106 => Self::Right,             // KEY_RIGHT
            15 if shift => Self::BackTab,   // KEY_TAB with Shift
            15 => Self::Tab,                // KEY_TAB
            102 => Self::Home,              // KEY_HOME
            107 => Self::End,               // KEY_END
            109 => Self::PageDown,          // KEY_PAGEDOWN
            104 => Self::PageUp,            // KEY_PAGEUP
            28 | 96 | 57 => Self::Activate, // KEY_ENTER, KEY_KPENTER, KEY_SPACE
            111 | 14 => Self::Clear,        // KEY_DELETE, KEY_BACKSPACE
            1 => Self::Escape,              // KEY_ESC
            _ => return None,
        })
    }
}

/// What a key asks the panel to do past moving the focus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// The focus moved: redraw (and scroll it into view).
    Moved,
    /// Activate this target.
    Activate(Target),
    /// Clear this entry (`Target::Entry`) or group (`Target::Group`).
    Clear(Target),
    /// Close the panel.
    Close,
}

/// How far Page Down and Page Up move, in rows.
pub const PAGE_ROWS: usize = 5;

/// The focus.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Nav {
    focus: Option<Target>,
    /// The row the focus was last on: where a vanished target's focus
    /// falls back to.
    row: usize,
}

impl Nav {
    /// The focused target, if any.
    pub fn focus(&self) -> Option<&Target> {
        self.focus.as_ref()
    }

    /// Nothing focused: a fresh open.
    pub fn reset(&mut self) {
        self.focus = None;
        self.row = 0;
    }

    /// Focuses `target` (a pointer press does, so the keyboard carries on
    /// from where the pointer acted). A target not in `rows` focuses
    /// nothing.
    pub fn set(&mut self, target: &Target, rows: &[Vec<Target>]) {
        if let Some((row, _)) = locate(rows, target) {
            self.row = row;
            self.focus = Some(target.clone());
        }
    }

    /// Keeps the focus valid after the rows changed: a target still
    /// present stays; a vanished one falls to the first target of the row
    /// now at its old place (the last row past the end); no rows, no
    /// focus.
    pub fn retain(&mut self, rows: &[Vec<Target>]) {
        let Some(focus) = &self.focus else {
            return;
        };
        if let Some((row, _)) = locate(rows, focus) {
            self.row = row;
            return;
        }
        if rows.is_empty() {
            self.reset();
            return;
        }
        let row = self.row.min(rows.len() - 1);
        self.row = row;
        self.focus = rows.get(row).and_then(|targets| targets.first()).cloned();
    }

    /// One key over `rows` (each row's targets, in order; the first row
    /// is the title row): moves the focus and answers what to do.
    pub fn key(&mut self, key: Key, rows: &[Vec<Target>]) -> Option<Command> {
        if key == Key::Escape {
            return Some(Command::Close);
        }
        if rows.iter().all(Vec::is_empty) {
            return None;
        }
        let here = self.focus.as_ref().and_then(|focus| locate(rows, focus));
        match key {
            Key::Activate => return self.focus.clone().map(Command::Activate),
            Key::Clear => {
                return self
                    .focus
                    .as_ref()
                    .and_then(Target::clearable)
                    .map(Command::Clear);
            }
            _ => {}
        }
        let moved = match (key, here) {
            // Nothing focused yet: the first notification (or the title
            // row when there is none), or the last for Up and End.
            (Key::Home, None) => first_row(rows, 0),
            (Key::Down | Key::Tab | Key::PageDown, None) => {
                first_row(rows, rows.len().min(1)).or_else(|| first_row(rows, 0))
            }
            (Key::Up | Key::BackTab | Key::End | Key::PageUp, None) => last_row(rows),
            (Key::Left | Key::Right, None) => first_row(rows, rows.len().min(1)),
            (Key::Down, Some((row, _))) => first_row(rows, row + 1).or(Some((row, 0))),
            (Key::Up, Some((row, _))) => (0..row).rev().find_map(|r| row_start(rows, r)),
            (Key::PageDown, Some((row, _))) => {
                first_row(rows, row + PAGE_ROWS).or_else(|| last_row(rows))
            }
            (Key::PageUp, Some((row, _))) => (0..=row.saturating_sub(PAGE_ROWS))
                .rev()
                .find_map(|r| row_start(rows, r)),
            (Key::Home, Some(_)) => first_row(rows, 0),
            (Key::End, Some(_)) => last_row(rows),
            (Key::Right, Some((row, at))) => Some((row, (at + 1).min(row_len(rows, row) - 1))),
            (Key::Left, Some((row, at))) => Some((row, at.saturating_sub(1))),
            (Key::Tab, Some((row, at))) => Some(step(rows, row, at, true)),
            (Key::BackTab, Some((row, at))) => Some(step(rows, row, at, false)),
            _ => None,
        };
        let (row, at) = moved?;
        let target = rows.get(row)?.get(at)?.clone();
        if self.focus.as_ref() == Some(&target) {
            return None;
        }
        self.row = row;
        self.focus = Some(target);
        Some(Command::Moved)
    }
}

/// Where `target` is: its row and place in the row.
fn locate(rows: &[Vec<Target>], target: &Target) -> Option<(usize, usize)> {
    rows.iter().enumerate().find_map(|(row, targets)| {
        targets
            .iter()
            .position(|candidate| candidate == target)
            .map(|at| (row, at))
    })
}

/// How many targets row `row` has (at least 1 for a row that exists).
fn row_len(rows: &[Vec<Target>], row: usize) -> usize {
    rows.get(row).map_or(1, |targets| targets.len().max(1))
}

/// The first target of row `row`, when it has one.
fn row_start(rows: &[Vec<Target>], row: usize) -> Option<(usize, usize)> {
    rows.get(row)
        .filter(|targets| !targets.is_empty())
        .map(|_| (row, 0))
}

/// The first non-empty row at or after `from`, at its first target.
fn first_row(rows: &[Vec<Target>], from: usize) -> Option<(usize, usize)> {
    (from..rows.len()).find_map(|row| row_start(rows, row))
}

/// The last non-empty row, at its first target.
fn last_row(rows: &[Vec<Target>]) -> Option<(usize, usize)> {
    (0..rows.len()).rev().find_map(|row| row_start(rows, row))
}

/// The next (`forward`) or previous target from `(row, at)`, across rows,
/// wrapping at either end.
fn step(rows: &[Vec<Target>], row: usize, at: usize, forward: bool) -> (usize, usize) {
    let total: usize = rows.iter().map(Vec::len).sum();
    let flat = rows[..row].iter().map(Vec::len).sum::<usize>() + at;
    let next = if forward {
        (flat + 1) % total.max(1)
    } else {
        (flat + total.max(1) - 1) % total.max(1)
    };
    let mut left = next;
    for (r, targets) in rows.iter().enumerate() {
        if left < targets.len() {
            return (r, left);
        }
        left -= targets.len();
    }
    (row, at)
}

#[cfg(test)]
mod tests;
