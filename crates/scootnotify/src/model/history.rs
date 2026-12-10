//! The in-memory history ring: closed cards and held ones, newest
//! last, capped by `history_max` (64 by default, at most 256).
//!
//! An entry holds app, summary, body (capped at parse), urgency,
//! category, time and an icon *name or path*, never `image-data`
//! pixels. An entry enters when its card closes for any reason, or
//! when it skips the screen (DND, a rule's `hide`, past the sender's
//! rate limit); `transient` notifications never enter. The unread count
//! is the entries not yet seen: held ones, and ones whose card expired
//! (an expiry is put away, not read), until the center shows them.
//!
//! **Open entries.** A card DND or a rule's `hide` held never closed: the
//! client was told its id and never got a `NotificationClosed`, so the
//! notification still exists as far as the client knows. Such an entry is
//! *open*: it keeps its id, sender and actions, its actions can be invoked
//! (`ActionInvoked` for an id the client still holds is what the spec
//! describes), the client can still close it (`CloseNotification`), and it
//! ends with a `NotificationClosed` whenever it stops being open: invoked
//! (reason 2, unless `resident`), cleared (2), evicted from a full ring
//! (4) or closed by the client (3). Every other entry is *closed*: its id
//! was invalidated by its `NotificationClosed` before it entered, so
//! nothing about it can be sent to the client again. A card past the
//! sender's rate limit is closed from the start: the flood row keeps its
//! history but earns no signals.
//!
//! Every entry has a `key`, unique for the daemon's run, that `msg
//! clear`, `msg restore` and `msg invoke --entry` name. Keys are never
//! reused (a u64 counter), so a stale key from an agent refers to nothing
//! rather than to a different entry.

use std::collections::VecDeque;

use crate::bus::hints::Urgency;
use crate::bus::notify::Action;
use crate::model::store::{Icon, Notification};

/// What one closed or held card leaves behind: everything `msg
/// history` shows, nothing that draws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    /// The entry's handle (see the module docs): assigned when the
    /// entry enters the ring, 0 before that.
    pub key: u64,
    /// The id the client was told.
    pub id: u32,
    /// Whether the id is still valid to the client (see the module
    /// docs): only then do `actions` and `sender` mean anything.
    pub open: bool,
    /// The unique sender at arrival: who may close an open entry.
    pub sender: String,
    /// An open entry's actions (`default` included): empty once closed.
    pub actions: Vec<Action>,
    /// `resident`: invoking an open entry's action leaves it open.
    pub resident: bool,
    pub app_name: String,
    pub summary: String,
    /// Markup stripped, as the JSON view shows it.
    pub body: String,
    pub urgency: Urgency,
    pub category: String,
    pub desktop_entry: String,
    /// A name or path, never pixels: `Icon::Data` reads as none.
    pub icon: Option<IconName>,
    /// The app's own icon, the card's tile (a card's `icon` slot, never
    /// its picture): what a group's tile in the notification center draws.
    /// `icon` above is the picture when the card had one, so it cannot
    /// say which icon was the app's.
    pub tile: Option<IconName>,
    /// The progress it showed (the `value` hint, 0 to 100), if any: the
    /// notification center draws it as the card did.
    pub value: Option<u8>,
    /// The sender's process ancestry ([`crate::origin::ancestry`]), as
    /// the card kept it: a click on the entry in the notification center
    /// focuses the window it came from. Empty when the bus never named the
    /// sender's process.
    pub origin: Vec<u32>,
    /// CLOCK_REALTIME ms at arrival.
    pub created_ms: u64,
    /// Whether the entry has been seen: shown in the open notification
    /// center, or its card was on screen and closed for a reason other
    /// than expiry. An expiry is put away unseen, so it stays counted
    /// until the center shows it.
    pub seen: bool,
}

/// The icon a history entry keeps: a theme name or a file path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IconName {
    Name(String),
    Path(String),
}

impl IconName {
    /// The icon slot a history entry keeps for `icon`: pixels never cross.
    pub fn of(icon: &Icon) -> Option<Self> {
        match icon {
            Icon::None | Icon::Data(_) => None,
            Icon::Name(name) => Some(Self::Name(name.clone())),
            Icon::Path(path) => Some(Self::Path(path.clone())),
        }
    }

    /// The store's icon for this slot (a restored card's).
    pub fn icon(&self) -> Icon {
        match self {
            Self::Name(name) => Icon::Name(name.clone()),
            Self::Path(path) => Icon::Path(path.clone()),
        }
    }
}

impl HistoryEntry {
    /// The entry a closed card leaves: `seen` says whether it was ever
    /// presented. Its id was invalidated by the close, so it is closed:
    /// no actions, no sender. Pixels never cross into history.
    pub fn of(note: &Notification, seen: bool) -> Self {
        Self {
            key: 0,
            id: note.id,
            open: false,
            sender: String::new(),
            actions: Vec::new(),
            resident: false,
            app_name: note.app_name.clone(),
            summary: note.summary.clone(),
            body: note.plain_body.clone(),
            urgency: note.urgency,
            category: note.category.clone(),
            desktop_entry: note.desktop_entry.clone(),
            icon: IconName::of(note.shown_icon()),
            tile: IconName::of(&note.icon),
            value: note.value,
            origin: note.origin.clone(),
            created_ms: note.created_ms,
            seen,
        }
    }

    /// Ends the entry's open life: the id is gone to the client (the
    /// caller signals it), so the actions and the sender go too.
    pub fn close(&mut self) {
        self.open = false;
        self.actions = Vec::new();
        self.sender = String::new();
    }
}

/// The ring: entries oldest first, capped at the config's
/// `history_max` (a 0 cap keeps none). Pure state, no I/O.
#[derive(Debug, Clone)]
pub struct History {
    entries: VecDeque<HistoryEntry>,
    /// The next entry's key: starts at 1 and only grows.
    next_key: u64,
    /// Bumped on every change (and every mutable borrow of an entry):
    /// the notification center lays out again only when this moved.
    revision: u64,
}

impl Default for History {
    fn default() -> Self {
        Self {
            entries: VecDeque::new(),
            next_key: 1,
            revision: 0,
        }
    }
}

impl History {
    /// The ring's revision: it differs whenever anything in it may have
    /// changed since it was last read.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    fn touch(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    /// Pushes `entry` with a fresh key, evicting the oldest past `cap`
    /// into `evicted` (the caller signals the open ones). A 0 cap keeps
    /// nothing: the entry itself goes to `evicted`. Returns the key.
    pub fn push(
        &mut self,
        mut entry: HistoryEntry,
        cap: u32,
        mut evicted: impl FnMut(HistoryEntry),
    ) -> u64 {
        self.touch();
        let key = self.next_key;
        self.next_key = self.next_key.saturating_add(1);
        entry.key = key;
        if cap == 0 {
            evicted(entry);
            return key;
        }
        while self.entries.len() >= cap as usize {
            match self.entries.pop_front() {
                Some(old) => evicted(old),
                None => break,
            }
        }
        self.entries.push_back(entry);
        key
    }

    /// Truncates to `cap`, keeping the newest (a reload's smaller cap
    /// never reorders, only drops the oldest), the dropped into
    /// `evicted`.
    pub fn truncate(&mut self, cap: u32, mut evicted: impl FnMut(HistoryEntry)) {
        if self.entries.len() > cap as usize {
            self.touch();
        }
        while self.entries.len() > cap as usize {
            match self.entries.pop_front() {
                Some(old) => evicted(old),
                None => break,
            }
        }
    }

    /// The newest entry, if any: what a bare `restore` re-shows.
    pub fn newest(&self) -> Option<&HistoryEntry> {
        self.entries.back()
    }

    /// The entry `key` names, if it is still kept.
    pub fn get(&self, key: u64) -> Option<&HistoryEntry> {
        self.entries.iter().find(|entry| entry.key == key)
    }

    /// The entry `key` names, to change in place.
    pub fn get_mut(&mut self, key: u64) -> Option<&mut HistoryEntry> {
        self.touch();
        self.entries.iter_mut().find(|entry| entry.key == key)
    }

    /// The open entry holding `id`, if any.
    pub fn open(&self, id: u32) -> Option<&HistoryEntry> {
        self.entries
            .iter()
            .find(|entry| entry.open && entry.id == id)
    }

    /// The open entry holding `id`, if any: the one a client's
    /// `CloseNotification` or `replaces_id` names.
    pub fn open_mut(&mut self, id: u32) -> Option<&mut HistoryEntry> {
        self.touch();
        self.entries
            .iter_mut()
            .find(|entry| entry.open && entry.id == id)
    }

    /// Whether an open entry holds `id`: such an id is still the
    /// client's, so it is never issued again while the entry is open.
    pub fn holds_open(&self, id: u32) -> bool {
        self.entries
            .iter()
            .any(|entry| entry.open && entry.id == id)
    }

    /// Removes the entry `key` names and returns it.
    pub fn remove(&mut self, key: u64) -> Option<HistoryEntry> {
        let at = self.entries.iter().position(|entry| entry.key == key)?;
        self.touch();
        self.entries.remove(at)
    }

    /// Removes every entry of `app` (by app name, exactly as the
    /// notification center groups them) into `removed`. Returns how
    /// many went.
    pub fn remove_app(&mut self, app: &str, mut removed: impl FnMut(HistoryEntry)) -> usize {
        self.touch();
        let before = self.entries.len();
        let mut kept = VecDeque::with_capacity(before);
        for entry in self.entries.drain(..) {
            if entry.app_name == app {
                removed(entry);
            } else {
                kept.push_back(entry);
            }
        }
        self.entries = kept;
        before - self.entries.len()
    }

    /// Removes every entry into `removed`. Returns how many went.
    pub fn clear(&mut self, mut removed: impl FnMut(HistoryEntry)) -> usize {
        self.touch();
        let count = self.entries.len();
        for entry in self.entries.drain(..) {
            removed(entry);
        }
        count
    }

    /// Marks the newest entry seen: it is on screen again.
    pub fn mark_newest_seen(&mut self) {
        if let Some(newest) = self.entries.back_mut() {
            newest.seen = true;
            self.touch();
        }
    }

    /// Marks every entry seen (the notification center showed them):
    /// whether any changed.
    pub fn mark_all_seen(&mut self) -> bool {
        let mut changed = false;
        for entry in &mut self.entries {
            changed |= !entry.seen;
            entry.seen = true;
        }
        if changed {
            self.touch();
        }
        changed
    }

    /// The entries not yet seen: held ones, and ones whose card expired
    /// without the center showing them.
    pub fn unread(&self) -> usize {
        self.entries.iter().filter(|entry| !entry.seen).count()
    }

    /// How many entries are kept.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the ring is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The entries oldest first: the JSON view reads this.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &HistoryEntry> {
        self.entries.iter()
    }
}

#[cfg(test)]
mod tests;
