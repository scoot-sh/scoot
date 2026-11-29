//! Grouping: one group per app, newest group first, newest entry first.

use super::{group, label};
use crate::center::test_support::{entry, history, sample};

#[test]
fn groups_follow_their_newest_entry_and_hold_entries_newest_first() {
    let history = sample();
    let groups = group(&history);
    let apps: Vec<&str> = groups.iter().map(|g| g.app).collect();
    assert_eq!(apps, vec!["Signal", "foot", "Calendar"]);
    let signal: Vec<&str> = groups[0]
        .entries
        .iter()
        .map(|e| e.summary.as_str())
        .collect();
    assert_eq!(signal, vec!["Maya again", "Maya"]);
    assert_eq!(groups[0].unread(), 2);
    assert_eq!(groups[1].unread(), 1);
    assert_eq!(groups[2].unread(), 0);
}

#[test]
fn an_empty_ring_has_no_groups_and_names_compare_exactly() {
    assert!(group(&history(Vec::new())).is_empty());
    let history = history(vec![
        entry("foot", "a", false, &[], true),
        entry("Foot", "b", false, &[], true),
        entry("", "c", false, &[], true),
    ]);
    let groups = group(&history);
    assert_eq!(groups.len(), 3, "case and empty names are their own groups");
    assert_eq!(label(""), "Notification");
    assert_eq!(label("  "), "Notification");
    assert_eq!(label("foot"), "foot");
}
