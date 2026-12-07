//! The controller without a compositor: closed it holds nothing, the
//! toggle grace, collapse bookkeeping, and what activating each target
//! asks the daemon for.

use super::{Action, Center, SLIDE, TOGGLE_GRACE, body_build_due, entrance_pose};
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
    assert_eq!(center.toggle(None, None, None), Ok(false));
    assert!(center.dismissed_at.is_none(), "the grace is spent once");
    center.dismissed_at = Some(std::time::Instant::now() - TOGGLE_GRACE * 2);
    // Past the grace a toggle opens: without a compositor that is an error,
    // which is the point (it tried).
    assert!(center.toggle(None, None, None).is_err());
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
    // An entry's body goes to it; its dismiss button clears it.
    center.activate(Target::Entry(4), None);
    center.activate(Target::Dismiss(7), None);
    center.clear(&Target::Dismiss(8));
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
            Action::Go {
                key: 4,
                token: None
            },
            Action::ClearEntry(7),
            Action::ClearEntry(8),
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
    let ((), allocs) = scootbg_mem::count_allocations(|| center.dispatch(&mut actions));
    assert_eq!(allocs, 0);
    assert!(actions.is_empty() && !center.has_actions());
}

/// The entrance runs once per open: its first frame starts it, it lands
/// on time, and a redraw after it landed (a hover, a dismissal) draws the
/// panel at rest instead of sliding it in again. No timing: at rest from
/// the first frame.
#[test]
fn the_entrance_runs_once_per_open() {
    use scootui::motion::{Curve, Timing};
    use std::time::{Duration, Instant};
    let timing = Timing::new(Curve::EaseOut, 240, 0.0);
    let start = Instant::now();
    let mut entrance = None;
    assert_eq!(
        entrance_pose(&mut entrance, false, &timing, start),
        (-(SLIDE as i32), 0),
        "the first frame starts it, up and clear"
    );
    assert_eq!(entrance, Some(start));
    let (dy, alpha) = entrance_pose(
        &mut entrance,
        true,
        &timing,
        start + Duration::from_millis(120),
    );
    assert!(dy < 0 && dy > -(SLIDE as i32) && alpha > 0 && alpha < 255);
    assert_eq!(
        entrance_pose(
            &mut entrance,
            true,
            &timing,
            start + Duration::from_millis(240)
        ),
        (0, 255)
    );
    assert_eq!(entrance, None, "landed");
    // A hover a second later: at rest, and nothing starts again.
    assert_eq!(
        entrance_pose(&mut entrance, true, &timing, start + Duration::from_secs(1)),
        (0, 255)
    );
    assert_eq!(entrance, None);
    let mut none = None;
    assert_eq!(
        entrance_pose(&mut none, false, &Timing::NONE, start),
        (0, 255)
    );
    assert_eq!(none, None);
}

/// The bells are copied only when the feed's generation moves, so a turn
/// with no news allocates and copies nothing.
#[test]
fn bells_are_taken_once_per_generation() {
    let mut center = center();
    let spot = crate::feed::BellSpot {
        output: Some("DP-1".into()),
        origin: (0, 0),
        size: Some((1920, 1080)),
        bar: (12, 12, 1896, 28),
        bell: (900, 12, 36, 28),
    };
    center.set_bells((std::slice::from_ref(&spot), 1));
    assert_eq!(center.bells, vec![spot.clone()]);
    // The same generation: nothing taken, even with other contents.
    center.set_bells((&[], 1));
    assert_eq!(center.bells.len(), 1);
    // The bell gone (generation 2): none, and the panel goes to its corner.
    center.set_bells((&[], 2));
    assert!(center.bells.is_empty());
}

#[test]
fn entries_a_few_seconds_apart_relabel_together_once_a_minute_at_most() {
    use crate::center::groups::group;
    use crate::center::layout::{Input, layout};
    use crate::center::test_support::{entry, history, text};
    use crate::config::TimeStyle;
    use crate::model::dnd::{Dnd, Source, Status};
    use crate::view::clock::Wall;

    const MIN: u64 = 60_000;
    let t0 = 10 * 3_600_000;
    // Four entries 30 s apart, then one 20 s after: under the cards' 5 s
    // snap they would wake the panel several times a minute.
    let at = |ms: u64| {
        let mut e = entry("foot", "build", false, &[], true);
        e.created_ms = ms;
        e
    };
    let history = history(vec![
        at(t0),
        at(t0 + 30_000),
        at(t0 + 60_000),
        at(t0 + 90_000),
        at(t0 + 110_000),
    ]);
    let groups = group(&history);
    let lay = |now_ms: u64| {
        layout(
            &Input {
                groups: &groups,
                collapsed: &[],
                fresh: &[],
                dnd: Status {
                    dnd: Dnd::Off,
                    source: Source::Default,
                    until: None,
                },
                schedule: None,
                width: 400,
                border: 1,
                radius: 12,
                max_height: 4000,
                min_height: 0,
                pad: scootui::paint::Pad::ZERO,
                now_ms,
                time_style: TimeStyle::Relative,
            },
            &text(),
            &Look::default(),
            &Wall::utc(),
        )
    };
    // Opened as the last arrives; each wake lays out again, as the
    // daemon's timer does.
    let mut now = t0 + 110_000;
    let mut wakes = Vec::new();
    while now < t0 + 20 * MIN {
        let panel = lay(now);
        let Some(due) = super::relabel_due(panel.relabel_ms, now) else {
            break;
        };
        let first = panel.relabel_ms.expect("a turnover");
        assert!(due >= first, "never before a label turns");
        assert!(
            due - first < MIN,
            "a label lags its turnover by under a minute"
        );
        wakes.push(due);
        now = due + 100;
    }
    assert!(wakes.len() >= 10, "the labels keep turning: {wakes:?}");
    for pair in wakes.windows(2) {
        assert!(
            pair[1] - pair[0] >= MIN,
            "two wakes inside a minute: {wakes:?}"
        );
    }
    assert_eq!(
        super::relabel_due(None, now),
        None,
        "nothing turns: no wake"
    );
}

/// The body layer is built on the frame after a layout, or on the scroll
/// that needs it, never on the frame that lays out.
#[test]
fn the_body_layer_is_built_after_the_layout_or_on_a_scroll() {
    assert!(body_build_due(false, false), "a settled frame builds it");
    assert!(body_build_due(false, true), "a settled scroll builds it");
    assert!(body_build_due(true, true), "a scroll builds it at once");
    assert!(
        !body_build_due(true, false),
        "the first frame after a layout paints the blocks instead"
    );
}
