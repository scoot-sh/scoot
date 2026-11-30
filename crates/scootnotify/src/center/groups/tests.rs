//! Grouping: one group per app, newest group first, newest entry first.

use super::{Group, group, keep_order, label};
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

/// While the panel is open groups keep their places: the newest-first
/// order on a fresh open, a known group never moves (even when its newest
/// entry went and another group is now newer), a new app's group comes in
/// first, and a group gone from the ring drops out of the order.
#[test]
fn open_groups_keep_their_places() {
    let history = crate::center::test_support::sample();
    let mut order = Vec::new();
    let mut groups = group(&history);
    keep_order(&mut groups, &mut order);
    let apps = |groups: &[Group<'_>]| groups.iter().map(|g| g.app.to_owned()).collect::<Vec<_>>();
    assert_eq!(apps(&groups), vec!["Signal", "foot", "Calendar"]);
    assert_eq!(order, vec!["Signal", "foot", "Calendar"]);
    // Both Signal entries cleared but one, then Calendar renewed: by age
    // Calendar would lead; open, it stays where it was.
    let mut changed = history.clone();
    let _ = changed.remove(5);
    changed.push(
        crate::center::test_support::entry("Calendar", "Moved", false, &[], false),
        256,
        drop,
    );
    changed.push(
        crate::center::test_support::entry("Mail", "New", false, &[], false),
        256,
        drop,
    );
    let mut groups = group(&changed);
    assert_eq!(
        apps(&groups),
        vec!["Mail", "Calendar", "Signal", "foot"],
        "by age"
    );
    keep_order(&mut groups, &mut order);
    assert_eq!(
        apps(&groups),
        vec!["Mail", "Signal", "foot", "Calendar"],
        "kept, the new one first"
    );
    // foot cleared: it drops out of the order.
    let mut fewer = changed.clone();
    let _ = fewer.remove_app("foot", drop);
    let mut groups = group(&fewer);
    keep_order(&mut groups, &mut order);
    assert_eq!(order, vec!["Mail", "Signal", "Calendar"]);
}
