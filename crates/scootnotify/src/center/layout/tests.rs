//! The panel's geometry: rows and targets, collapsing, the height cap and
//! scrolling, hit testing, the status line, and the edges (empty, a full
//! ring, a too-short output, a narrow width).

use scootui::paint::Pad;

use super::*;
use crate::center::groups::group;
use crate::center::test_support::{entry, history, sample, text};
use crate::model::dnd::{Dnd, Source, Status};
use crate::model::schedule::Schedule;

fn off() -> Status {
    Status {
        dnd: Dnd::Off,
        source: Source::Default,
        until: None,
    }
}

fn input<'a>(groups: &'a [Group<'a>], collapsed: &'a [String], max_height: u32) -> Input<'a> {
    Input {
        groups,
        collapsed,
        fresh: &[],
        dnd: off(),
        schedule: None,
        width: 400,
        border: 1,
        radius: 12,
        max_height,
        pad: Pad::ZERO,
        now_ms: 2_000,
    }
}

fn panel(history: &crate::model::history::History, collapsed: &[String], max_height: u32) -> Panel {
    let groups = group(history);
    layout(
        &input(&groups, collapsed, max_height),
        &text(),
        &Look::default(),
        &Wall::utc(),
    )
}

#[test]
fn every_group_and_entry_is_a_row_with_its_targets() {
    let panel = panel(&sample(), &[], 0);
    let kinds: Vec<&str> = panel
        .rows
        .iter()
        .map(|row| match row.kind {
            RowKind::Group(_) => "group",
            RowKind::Entry(_) => "entry",
            RowKind::Empty(_) => "empty",
        })
        .collect();
    assert_eq!(
        kinds,
        vec![
            "group", "entry", "entry", "group", "entry", "entry", "group", "entry"
        ]
    );
    // An open entry's actions are buttons (`default` never is); a closed
    // entry has none.
    let RowKind::Entry(maya) = &panel.rows[2].kind else {
        panic!()
    };
    assert_eq!(
        maya.buttons
            .iter()
            .map(|b| b.key.as_str())
            .collect::<Vec<_>>(),
        vec!["reply", "read"]
    );
    assert_eq!(panel.rows[2].targets.len(), 3, "the body and two buttons");
    let RowKind::Entry(closed) = &panel.rows[4].kind else {
        panic!()
    };
    assert!(closed.buttons.is_empty());
    // The title row: Clear all and the switch.
    assert_eq!(
        panel
            .header_targets
            .iter()
            .map(|(t, _)| t.clone())
            .collect::<Vec<_>>(),
        vec![Target::ClearAll, Target::Dnd]
    );
    // Rows stack without overlap, inside the body's width.
    for pair in panel.rows.windows(2) {
        assert!(pair[0].rect.y + pair[0].rect.height <= pair[1].rect.y);
    }
    for row in &panel.rows {
        for (_, rect) in &row.targets {
            assert!(
                rect.x + rect.width <= panel.frame.x + panel.frame.width,
                "{rect:?}"
            );
        }
    }
    assert_eq!(panel.target_rows().len(), panel.rows.len() + 1);
}

#[test]
fn a_collapsed_group_shows_its_newest_summary_and_no_entries() {
    let collapsed = vec![String::from("Signal")];
    let panel = panel(&sample(), &collapsed, 0);
    let RowKind::Group(signal) = &panel.rows[0].kind else {
        panic!()
    };
    assert!(signal.collapsed);
    let peek: String = signal
        .peek
        .as_ref()
        .unwrap()
        .runs
        .iter()
        .map(|r| r.text.as_str())
        .collect();
    assert!(peek.starts_with("Maya again"), "{peek}");
    assert!(peek.contains("1 more"), "{peek}");
    assert!(
        matches!(panel.rows[1].kind, RowKind::Group(_)),
        "its entries are gone"
    );
}

#[test]
fn unread_entries_carry_a_dot_and_fresh_ones_keep_it() {
    let history = sample();
    let groups = group(&history);
    let mut inp = input(&groups, &[], 0);
    let dots = |panel: &Panel| {
        panel
            .rows
            .iter()
            .filter(|row| matches!(&row.kind, RowKind::Entry(e) if e.dot.is_some()))
            .count()
    };
    let panel = layout(&inp, &text(), &Look::default(), &Wall::utc());
    assert_eq!(dots(&panel), 3);
    let mut seen = history.clone();
    let _ = seen.mark_all_seen();
    let groups = group(&seen);
    inp.groups = &groups;
    assert_eq!(
        dots(&layout(&inp, &text(), &Look::default(), &Wall::utc())),
        0
    );
    let fresh = [3, 5];
    inp.fresh = &fresh;
    assert_eq!(
        dots(&layout(&inp, &text(), &Look::default(), &Wall::utc())),
        2
    );
}

#[test]
fn a_tall_history_is_capped_and_scrolls() {
    let entries = (0..40)
        .map(|i| entry("foot", &format!("build {i}"), false, &[], true))
        .collect();
    let panel = panel(&history(entries), &[], 500);
    assert_eq!(panel.height, 500, "capped at the room");
    assert!(panel.content_h > panel.body.height);
    let max = panel.max_scroll();
    assert_eq!(max, panel.content_h - panel.body.height);
    // Scrolling to the last entry shows it whole; to the first, back to 0.
    let last = panel.rows.last().unwrap().targets[0].0.clone();
    let scroll = panel.scroll_to(&last, 0);
    assert_eq!(scroll, max);
    let first = panel.rows[1].targets[0].0.clone();
    assert_eq!(panel.scroll_to(&first, scroll), panel.rows[1].rect.y);
    // A target in view keeps the scroll.
    assert_eq!(
        panel.scroll_to(&first, panel.rows[1].rect.y),
        panel.rows[1].rect.y
    );
}

#[test]
fn a_too_short_output_still_leaves_a_body() {
    let panel = panel(&sample(), &[], 20);
    assert!(panel.body.height >= MIN_BODY_H.min(panel.content_h));
    assert!(panel.height >= panel.body.y + panel.body.height);
}

#[test]
fn hits_land_on_buttons_rows_and_the_title_row() {
    let panel = panel(&sample(), &[], 0);
    let center = |rect: Rect| {
        (
            i64::from(rect.x + rect.width / 2),
            i64::from(rect.y + rect.height / 2),
        )
    };
    let (x, y) = center(panel.header.switch);
    assert_eq!(panel.hit(x, y, 0), Some(Target::Dnd));
    let row = &panel.rows[2];
    let button = row.targets[1].1;
    let (bx, by) = center(button);
    let at = |cy: i64| cy + i64::from(panel.body.y);
    assert_eq!(panel.hit(bx, at(by), 0), Some(row.targets[1].0.clone()));
    // Past the buttons, still on the row: the row's own target.
    let (rx, _) = center(row.rect);
    assert_eq!(
        panel.hit(rx + 150, at(i64::from(row.rect.y) + 4), 0),
        Some(Target::Entry(row_key(row)))
    );
    assert_eq!(panel.hit(-5, -5, 0), None);
    assert_eq!(
        panel.hit(i64::from(panel.width) + 10, at(i64::from(row.rect.y)), 0),
        None
    );
    // Scrolled, the same point is another row.
    let scrolled = panel.hit(rx, at(i64::from(row.rect.y) + 4), row.rect.height + 10);
    assert_ne!(scrolled, Some(Target::Entry(row_key(row))));
}

fn row_key(row: &Row) -> u64 {
    match &row.kind {
        RowKind::Entry(entry) => entry.key,
        _ => panic!("an entry row"),
    }
}

#[test]
fn the_empty_ring_draws_one_empty_row_and_no_clear_all() {
    let panel = panel(&history(Vec::new()), &[], 0);
    assert_eq!(panel.rows.len(), 1);
    assert!(matches!(panel.rows[0].kind, RowKind::Empty(_)));
    assert!(panel.rows[0].targets.is_empty());
    assert!(panel.header.clear.is_none());
    assert_eq!(panel.header_targets.len(), 1, "the switch alone");
    assert_eq!(panel.content_h, EMPTY_H);
}

#[test]
fn a_full_ring_lays_out() {
    let entries = (0..256)
        .map(|i| {
            entry(
                &format!("app {}", i % 17),
                "s",
                i % 3 == 0,
                &["a", "b", "c", "d"],
                i % 2 == 0,
            )
        })
        .collect();
    let panel = panel(&history(entries), &[], 1000);
    assert_eq!(
        panel
            .rows
            .iter()
            .filter(|r| matches!(r.kind, RowKind::Entry(_)))
            .count(),
        256
    );
    assert_eq!(
        panel
            .rows
            .iter()
            .filter(|r| matches!(r.kind, RowKind::Group(_)))
            .count(),
        17
    );
    // At most three buttons each.
    for row in &panel.rows {
        if let RowKind::Entry(entry) = &row.kind {
            assert!(entry.buttons.len() <= MAX_BUTTONS);
        }
    }
}

#[test]
fn a_width_below_the_parts_is_widened_and_a_long_name_ellipsized() {
    let long = "a name far too long for any panel to show in one piece, so it ends in an ellipsis";
    let history = history(vec![entry(long, long, true, &["only"], false)]);
    let groups = group(&history);
    let mut inp = input(&groups, &[], 0);
    inp.width = 1;
    let panel = layout(&inp, &text(), &Look::default(), &Wall::utc());
    assert!(panel.width >= 2 * (PAD + 1) + 2 * ICON_BOX + INDENT);
    let RowKind::Group(group) = &panel.rows[0].kind else {
        panic!()
    };
    let name: String = group.name.runs.iter().map(|r| r.text.as_str()).collect();
    assert!(name.len() < long.len());
}

#[test]
fn the_status_line_says_what_holds_notifications() {
    let history = sample();
    let groups = group(&history);
    let mut inp = input(&groups, &[], 0);
    let status = |inp: &Input<'_>| {
        layout(inp, &text(), &Look::default(), &Wall::utc())
            .header
            .status
            .map(|(_, line)| line.runs.iter().map(|r| r.text.clone()).collect::<String>())
    };
    assert_eq!(status(&inp), None, "off, no quiet hours: no line");
    inp.schedule = Some(Schedule::parse("22:00", "07:00").unwrap());
    assert_eq!(status(&inp).as_deref(), Some("Quiet hours 22:00–07:00"));
    inp.dnd = Status {
        dnd: Dnd::On,
        source: Source::Schedule,
        until: Some(7 * 3600),
    };
    assert_eq!(status(&inp).as_deref(), Some("Quiet hours until 07:00"));
    inp.dnd = Status {
        dnd: Dnd::On,
        source: Source::Manual,
        until: None,
    };
    assert_eq!(status(&inp).as_deref(), Some("Do not disturb is on"));
    let panel = layout(&inp, &text(), &Look::default(), &Wall::utc());
    assert!(panel.header.on, "the switch reads on");
}
