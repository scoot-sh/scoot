//! The controller without a compositor: closed it holds nothing, the
//! toggle grace, collapse bookkeeping, and what activating each target
//! asks the daemon for.

use super::{Action, Center, TOGGLE_GRACE};
use crate::center::nav::Target;
use crate::config::Config;
use crate::look::Look;

fn center() -> Center {
    Center::new(&Config::default(), &Look::default(), None)
}

#[test]
fn closed_it_holds_no_fd_and_reports_closed() {
    let mut center = center();
    assert!(!center.is_open());
    assert!(center.fd().is_none());
    assert!(center.prepare_read().is_none());
    assert!(!center.animating());
    assert!(!center.close(), "closing what is closed is nothing");
    let mut actions = Vec::new();
    center.dispatch(&mut actions);
    assert!(actions.is_empty());
    let view = center.view();
    assert!(!view.open && view.rows.is_empty() && view.size.is_none());
    assert!(
        !view.shown && !view.keyboard,
        "closed: neither shown nor typing"
    );
    assert_eq!(view.edge, "top");
    assert_eq!(view.side, "right");
}

#[test]
fn a_toggle_right_behind_a_dismissal_stays_closed() {
    let mut center = center();
    center.dismissed_at = Some(std::time::Instant::now());
    assert_eq!(center.toggle(None, None), Ok(false));
    assert!(center.dismissed_at.is_none(), "the grace is spent once");
    center.dismissed_at = Some(std::time::Instant::now() - TOGGLE_GRACE * 2);
    // Past the grace a toggle opens: without a compositor that is an error,
    // which is the point (it tried).
    assert!(center.toggle(None, None).is_err());
}

#[test]
fn groups_collapse_and_expand_and_the_list_stays_bounded() {
    let mut center = center();
    center.toggle_group("Signal");
    assert_eq!(center.collapsed, vec![String::from("Signal")]);
    center.toggle_group("Signal");
    assert!(center.collapsed.is_empty());
    for i in 0..300 {
        center.toggle_group(&format!("app {i}"));
    }
    assert_eq!(center.collapsed.len(), 256);
    assert_eq!(center.collapsed[0], "app 44", "the oldest names go first");
}

#[test]
fn activating_and_clearing_ask_the_daemon() {
    let mut center = center();
    center.activate(Target::ClearAll, None);
    center.activate(Target::Dnd, None);
    center.activate(Target::GroupClear("a".into()), None);
    center.activate(Target::Action(4, "reply".into()), Some(9));
    // Closed: the entry's open state is unknown, so its body restores.
    center.activate(Target::Entry(4), None);
    center.clear(&Target::Action(4, "reply".into()));
    center.clear(&Target::Group("b".into()));
    center.clear(&Target::Dnd);
    assert_eq!(
        std::mem::take(&mut center.actions),
        vec![
            Action::ClearAll,
            Action::ToggleDnd,
            Action::ClearApp("a".into()),
            Action::InvokeEntry {
                key: 4,
                action: "reply".into(),
                token: None,
            },
            Action::Restore(4),
            Action::ClearEntry(4),
            Action::ClearApp("b".into()),
        ]
    );
}

/// A turn's dispatch swaps the daemon's buffer with the center's, so once
/// both have grown a turn allocates nothing (the per-turn path while the
/// panel is open).
#[cfg(target_os = "linux")]
#[test]
fn a_dispatch_allocates_nothing_once_warm() {
    let mut center = center();
    let mut actions = Vec::new();
    let turn = |center: &mut Center, actions: &mut Vec<Action>| {
        center.activate(Target::ClearAll, None);
        center.activate(Target::Dnd, None);
        center.dispatch(actions);
        assert_eq!(actions.len(), 2);
    };
    for _ in 0..3 {
        turn(&mut center, &mut actions);
    }
    let ((), allocs) = scootbg_mem::count_allocations(|| turn(&mut center, &mut actions));
    assert_eq!(allocs, 0, "a warm dispatch allocates");
    // A turn with nothing to say allocates nothing either.
    let ((), allocs) = scootbg_mem::count_allocations(|| center.dispatch(&mut actions));
    assert_eq!(allocs, 0);
    assert!(actions.is_empty() && !center.has_actions());
}
