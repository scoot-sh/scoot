//! History grouped by app, the way the notification center shows it.
//!
//! One group per app name (exactly as the client sent it; an empty name is
//! its own group), groups ordered by their newest entry, newest first, and
//! entries newest first inside each. Pure over the ring: rebuilt when its
//! revision moves, never per frame.

use crate::model::history::{History, HistoryEntry};

/// One app's entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group<'h> {
    /// The app name the entries share.
    pub app: &'h str,
    /// Newest first.
    pub entries: Vec<&'h HistoryEntry>,
}

impl Group<'_> {
    /// Entries not yet seen.
    pub fn unread(&self) -> usize {
        self.entries.iter().filter(|entry| !entry.seen).count()
    }
}

/// The ring as groups (see the module docs).
pub fn group(history: &History) -> Vec<Group<'_>> {
    let mut groups: Vec<Group<'_>> = Vec::new();
    // Newest first: a group's place is where its newest entry falls.
    for entry in history.iter().rev() {
        match groups.iter_mut().find(|group| group.app == entry.app_name) {
            Some(group) => group.entries.push(entry),
            None => groups.push(Group {
                app: &entry.app_name,
                entries: vec![entry],
            }),
        }
    }
    groups
}

/// The name a group is shown under: the app name, or "Notification" for a
/// client that sent none.
pub fn label(app: &str) -> &str {
    if app.trim().is_empty() {
        "Notification"
    } else {
        app
    }
}

#[cfg(test)]
mod tests;
