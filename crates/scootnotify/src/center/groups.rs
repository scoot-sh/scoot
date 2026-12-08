//! History grouped by app, the way the notification center shows it.
//!
//! One group per app name (exactly as the client sent it; an empty name is
//! its own group), groups ordered by their newest entry, newest first, and
//! entries newest first inside each. Pure over the ring: rebuilt when its
//! revision moves, never per frame.
//!
//! While the panel is open its groups keep their places ([`keep_order`]):
//! a dismissal or a new notification never moves a group out from under
//! the pointer, and a new app's group comes in at the top. The next open
//! orders them by their newest entry again.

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
    /// Entries not yet seen: a card that expired or was held, which the
    /// center has not shown yet.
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

/// Puts `groups` in the order the open panel shows them: groups `order`
/// already holds keep their places, groups it does not (an app new to the
/// panel) come first, newest first; then `order` becomes the new order
/// (groups gone from the ring drop out of it). An empty `order` (a fresh
/// open) keeps the newest-first order. Allocates: content change only.
pub fn keep_order(groups: &mut [Group<'_>], order: &mut Vec<String>) {
    // A stable sort: new groups (0) ahead of known ones (1), each in the
    // order it had.
    groups.sort_by_key(|group| {
        order
            .iter()
            .position(|app| app == group.app)
            .map_or((0, 0), |at| (1, at))
    });
    order.clear();
    order.extend(groups.iter().map(|group| group.app.to_owned()));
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
