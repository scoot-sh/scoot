//! The panel's geometry: rows and targets, the washed blocks on the one
//! gap, collapsing, the height cap, the held height and scrolling, hit
//! testing (go versus dismiss), relative times, progress and critical
//! rows, the status line, and the edges (empty, a full ring, a too-short
//! output, a narrow width).

use scootui::paint::Pad;

use super::*;
use crate::center::groups::group;
use crate::center::test_support::{entry, history, sample, text};
use crate::config::TimeStyle;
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
        min_height: 0,
        pad: Pad::ZERO,
        now_ms: 2_000,
        time_style: TimeStyle::Relative,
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
    assert_eq!(
        panel.rows[2]
            .targets
            .iter()
            .map(|(t, _)| t.clone())
            .collect::<Vec<_>>(),
        vec![
            Target::Entry(4),
            Target::Action(4, "reply".into()),
            Target::Action(4, "read".into()),
            Target::Dismiss(4),
        ],
        "the body, two buttons, the dismiss button last"
    );
    let RowKind::Entry(closed) = &panel.rows[4].kind else {
        panic!()
    };
    assert!(closed.buttons.is_empty());
    assert_eq!(
        panel
            .header_targets
            .iter()
            .map(|(t, _)| t.clone())
            .collect::<Vec<_>>(),
        vec![Target::ClearAll, Target::Dnd]
    );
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
    let last = panel.rows.last().unwrap().targets[0].0.clone();
    let scroll = panel.scroll_to(&last, 0);
    let row = panel.rows.last().unwrap();
    assert_eq!(scroll, row.rect.y + row.rect.height - panel.body.height);
    assert!(
        max - scroll <= BLOCK_PAD,
        "only the block's own pad is left below"
    );
    let first = panel.rows[1].targets[0].0.clone();
    assert_eq!(panel.scroll_to(&first, scroll), panel.rows[1].rect.y);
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
    let (rx, _) = center(row.rect);
    let buttons_end = row
        .targets
        .iter()
        .filter(|(t, _)| matches!(t, Target::Action(..)))
        .map(|(_, r)| r.x + r.width)
        .max()
        .unwrap();
    let past = i64::from(buttons_end) + 30;
    assert_eq!(
        panel.hit(past, at(by), 0),
        Some(Target::Entry(row_key(row)))
    );
    assert_eq!(panel.hit(-5, -5, 0), None);
    assert_eq!(
        panel.hit(i64::from(panel.width) + 10, at(i64::from(row.rect.y)), 0),
        None
    );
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

/// Each app's notifications are one block on the desktop's 12 px gap: a
/// gap in from the ring either side, a gap between blocks, the tile a
/// block's pad in, the head and every entry inside the block, and no
/// hairline anywhere (the panel carries no rule to draw).
#[test]
fn a_group_is_one_washed_block_on_the_gap() {
    let panel = panel(&sample(), &[], 0);
    let mut blocks = Vec::new();
    let mut current: Option<Rect> = None;
    for row in &panel.rows {
        match &row.kind {
            RowKind::Group(group) => {
                assert_eq!(
                    group.block.x,
                    panel.frame.x + 1 + GAP,
                    "a gap from the ring"
                );
                assert_eq!(
                    group.block.x + group.block.width,
                    panel.frame.x + panel.frame.width - 1 - GAP
                );
                assert_eq!(group.tile.x, group.block.x + BLOCK_PAD);
                assert_eq!(group.tile.y, group.block.y + BLOCK_PAD);
                assert_eq!((group.tile.width, group.tile.height), (TILE_PX, TILE_PX));
                assert!(group.wash.is_some(), "app accents wash the block");
                blocks.push(group.block);
                current = Some(group.block);
            }
            RowKind::Entry(_) => {
                let block = current.expect("an entry sits in a block");
                assert!(
                    row.rect.x >= block.x && row.rect.x + row.rect.width <= block.x + block.width
                );
                assert!(
                    row.rect.y >= block.y && row.rect.y + row.rect.height <= block.y + block.height
                );
                assert!(row.rect.x + FOCUS_INSET >= block.x + BLOCK_PAD + INDENT);
            }
            RowKind::Empty(_) => panic!("the sample is not empty"),
        }
    }
    assert_eq!(blocks.len(), 3);
    for pair in blocks.windows(2) {
        assert_eq!(
            pair[0].y + pair[0].height + GAP,
            pair[1].y,
            "a gap between blocks"
        );
    }
    assert_eq!(blocks[0].y, 0, "the body starts at the first block");
    assert_eq!(
        panel.body.y,
        panel.header.bottom + GAP,
        "a gap under the title area"
    );
    let last = blocks[blocks.len() - 1];
    assert_eq!(panel.content_h, last.y + last.height);
    // The block's radius follows the panel's, never under the row radius.
    assert_eq!(block_radius(12), FOCUS_RADIUS);
    assert_eq!(block_radius(24), 18);
    assert_eq!(block_radius(4), 4, "never past the panel's own");
}

/// A group with one entry draws no count or chevron (the paint reads
/// `entries`), and reports its count as any group does.
#[test]
fn a_single_entry_group_knows_it_is_one() {
    let panel = panel(&sample(), &[], 0);
    let counts: Vec<usize> = panel
        .rows
        .iter()
        .filter_map(|row| match &row.kind {
            RowKind::Group(group) => Some(group.entries),
            _ => None,
        })
        .collect();
    assert_eq!(counts, vec![2, 2, 1]);
}

/// The meta line says how long ago, in the cards' style, and the panel
/// says when the earliest label turns over; the absolute style never does.
#[test]
fn relative_times_label_each_entry_and_say_when_they_turn() {
    const MIN: u64 = 60_000;
    let now = 10 * 3_600_000;
    let at = |ms: u64, summary: &str| {
        let mut e = entry("foot", summary, false, &[], true);
        e.created_ms = ms;
        e
    };
    let history = history(vec![
        at(now - 3 * 3_600_000, "old"),
        at(now - 5 * MIN - 1_000, "five"),
        at(now - 30_000, "fresh"),
    ]);
    let groups = group(&history);
    let mut inp = input(&groups, &[], 0);
    inp.now_ms = now;
    let labels = |panel: &Panel| -> Vec<String> {
        panel
            .rows
            .iter()
            .filter_map(|row| match &row.kind {
                RowKind::Entry(e) => Some(e.time.runs.iter().map(|r| r.text.as_str()).collect()),
                _ => None,
            })
            .collect()
    };
    let panel = layout(&inp, &text(), &Look::default(), &Wall::utc());
    assert_eq!(labels(&panel), vec!["now", "5m", "07:00"]);
    // "now" turns into "1m" a minute after it arrived, the first turn on
    // the panel ("5m" turns 29 s later, its own wake).
    assert_eq!(panel.relabel_ms, Some(now - 30_000 + MIN));
    inp.time_style = TimeStyle::Absolute;
    let panel = layout(&inp, &text(), &Look::default(), &Wall::utc());
    assert_eq!(labels(&panel), vec!["09:59", "09:54", "07:00"]);
    assert_eq!(
        panel.relabel_ms, None,
        "a clock time never turns on its own"
    );
}

/// Under the pointer an entry's text means "go" and its dismiss button
/// means "dismiss", each with its own hit box; the tile's column under
/// the head line is neither.
#[test]
fn hover_hit_testing_tells_go_from_dismiss() {
    let panel = panel(&sample(), &[], 0);
    let at = |cy: u32| i64::from(cy) + i64::from(panel.body.y);
    let row = &panel.rows[1];
    let RowKind::Entry(e) = &row.kind else {
        panic!("an entry")
    };
    let key = e.key;
    let text_x = i64::from(row.rect.x + FOCUS_INSET + 10);
    assert_eq!(
        panel.hit(text_x, at(row.rect.y + 12), 0),
        Some(Target::Entry(key))
    );
    let d = e.dismiss;
    assert!(d.x + d.width <= row.rect.x + row.rect.width);
    assert!(d.y >= row.rect.y && d.y + d.height <= row.rect.y + row.rect.height);
    let (dx, dy) = (i64::from(d.x + d.width / 2), at(d.y + d.height / 2));
    assert_eq!(panel.hit(dx, dy, 0), Some(Target::Dismiss(key)));
    // The summary never runs under it, measured as it draws.
    let summary_end = drawn_end(&text(), &Look::default(), &e.summary);
    assert!(summary_end <= i64::from(d.x), "{summary_end} past {d:?}");
    let RowKind::Group(group) = &panel.rows[0].kind else {
        panic!()
    };
    let below_tile = group.tile.y + group.tile.height + 4;
    assert_eq!(
        panel.hit(i64::from(group.tile.x + 4), at(below_tile), 0),
        None
    );
    let head = &panel.rows[0];
    assert_eq!(
        panel.hit(i64::from(head.rect.x + 8), at(head.rect.y + 8), 0),
        Some(Target::Group("Signal".into()))
    );
    let c = group.clear;
    assert_eq!(
        panel.hit(i64::from(c.x + c.width / 2), at(c.y + c.height / 2), 0),
        Some(Target::GroupClear("Signal".into()))
    );
}

/// A progress row carries its bar (the value clamped to 100) under its
/// text; a critical row carries the urgent badge in place of the unread
/// dot, and its group's inks are checked under the urgent tint.
#[test]
fn progress_and_critical_rows() {
    let mut build = entry("foot", "Compiling", false, &[], false);
    build.value = Some(63);
    let mut over = entry("foot", "Over", false, &[], false);
    over.value = Some(250);
    let mut low = entry("Power", "Battery low", false, &[], false);
    low.urgency = crate::bus::hints::Urgency::Critical;
    let history = history(vec![build, over, low]);
    let panel = panel(&history, &[], 0);
    let entries: Vec<&EntryRow> = panel
        .rows
        .iter()
        .filter_map(|row| match &row.kind {
            RowKind::Entry(e) => Some(e.as_ref()),
            _ => None,
        })
        .collect();
    let critical = entries[0];
    assert!(critical.critical);
    assert!(
        critical.badge.is_some() && critical.dot.is_none(),
        "the badge, not the dot"
    );
    assert!(critical.progress.is_none());
    let (bar, value) = entries[1].progress.expect("a bar");
    assert_eq!(value, 100, "clamped");
    assert_eq!(bar.height, PROGRESS_H);
    assert_eq!(entries[2].progress.map(|(_, v)| v), Some(63));
    assert!(entries[2].dot.is_some() && entries[2].badge.is_none());
    let row = panel
        .rows
        .iter()
        .find(|row| matches!(&row.kind, RowKind::Entry(e) if e.key == entries[1].key))
        .unwrap();
    assert!(bar.y > entries[1].summary.baseline as u32);
    assert!(bar.y + bar.height < entries[1].time.baseline as u32);
    assert!(bar.y + bar.height <= row.rect.y + row.rect.height);
    // Every quiet line reads on every fill of its group, the urgent tint
    // included for the critical group.
    let look = Look::default();
    for (row, critical) in [(&panel.rows[0], true), (&panel.rows[2], false)] {
        let RowKind::Group(group) = &row.kind else {
            panic!()
        };
        let bases = group_bases(
            &look,
            group.wash,
            BLOCK_PAD + INDENT,
            group.block.width,
            critical,
        );
        for base in bases {
            assert!(group.quiet.contrast_ratio(base) >= 4.5);
            assert!(group.body.contrast_ratio(base) >= 4.5);
        }
    }
}

/// A dismissal holds the panel's height while the rows close the gap: a
/// held layout is as tall as asked, never past the output's room, and its
/// rows sit where the unheld layout puts them.
#[test]
fn a_held_height_keeps_the_panel_and_moves_no_row() {
    let history = sample();
    let groups = group(&history);
    let mut inp = input(&groups, &[], 0);
    let free = layout(&inp, &text(), &Look::default(), &Wall::utc());
    inp.min_height = free.height + 120;
    let held = layout(&inp, &text(), &Look::default(), &Wall::utc());
    assert_eq!(held.height, free.height + 120);
    assert_eq!(held.rows, free.rows, "the rows stay put");
    assert_eq!(held.content_h, free.content_h);
    inp.max_height = free.height + 40;
    let capped = layout(&inp, &text(), &Look::default(), &Wall::utc());
    assert_eq!(capped.height, free.height + 40, "never past the room");
}

/// Where `line`, one summary run, ends as the center draws it: in the
/// look's title face, every character stepped its tracking.
fn drawn_end(text: &Text, look: &Look, line: &Line) -> i64 {
    let run = &line.runs[0].text;
    let width = text.measure_face(None, run, look.font_size_px, look.title_face()) as f32
        + Text::tracking_extra(run, look.title_tracking());
    line.x + width.round() as i64
}

/// A family whose 700 and 900 faces are wider than its regular (700 and
/// 1,000 units against 600), holding `x` and the "…", so a summary
/// measured in the wrong face ends in the wrong place.
fn heavy_family() -> Text {
    let face = |advance| {
        ab_glyph::FontArc::new(
            ab_glyph::FontVec::try_from_vec(scootui::testfont::build_symbols_advance(
                ['x', '…'],
                advance,
            ))
            .expect("a face"),
        )
    };
    text()
        .with_face(scootui::text::face::BOLD, false, face(700))
        .with_face(900, false, face(1_000))
}

/// A long summary is cut to end before the dismiss button in the face and
/// tracking it draws in: a 900 title in a family with a Black face (wider
/// than its bold), a 400 one (narrower), and a tracked one.
#[test]
fn a_summary_is_cut_in_the_face_it_draws_in() {
    let text = heavy_family();
    let long = "x".repeat(80);
    let history = history(vec![entry("foot", &long, false, &[], true)]);
    let groups = group(&history);
    let inp = input(&groups, &[], 0);
    for (weight, spacing) in [(900, 0), (800, 0), (400, 0), (600, 3), (900, -2)] {
        let look = Look {
            title_weight: weight,
            title_spacing: spacing,
            ..Look::default()
        };
        let panel = layout(&inp, &text, &look, &Wall::utc());
        let Some(e) = panel.rows.iter().find_map(|row| match &row.kind {
            RowKind::Entry(e) => Some(e),
            _ => None,
        }) else {
            panic!("an entry row")
        };
        let summary = &e.summary.runs[0].text;
        assert!(summary.ends_with('…'), "{weight}/{spacing}: {summary}");
        let end = drawn_end(&text, &look, &e.summary);
        assert!(
            end <= i64::from(e.dismiss.x),
            "{weight}/{spacing}: the summary ends at {end}, past {:?}",
            e.dismiss
        );
        // And it is not cut early: one more character would not fit in
        // the room (to the dismiss button's 4 px overhang), give or take
        // the rounding and an untracked "…" reservation.
        let room = (e.dismiss.x - 4) as f32;
        let one_more =
            text.advance_face('x', look.font_size_px, look.title_face()) + look.title_tracking();
        assert!(
            end as f32 + one_more + 3.0 > room,
            "{weight}/{spacing}: cut early at {end}, room to {:?}",
            e.dismiss
        );
    }
}

fn line_text(line: &Line) -> String {
    line.runs.iter().map(|run| run.text.as_str()).collect()
}

#[test]
fn an_entrys_body_breaks_at_its_newlines() {
    let mut entry = entry("foot", "build", false, &[], true);
    entry.body = String::from("a\n\nb");
    let panel = panel(&history(vec![entry]), &[], 0);
    let RowKind::Entry(row) = &panel.rows[1].kind else {
        panic!()
    };
    assert_eq!(
        row.body.iter().map(line_text).collect::<Vec<_>>(),
        ["a", "b"]
    );
}

#[test]
fn a_newline_in_a_summary_is_a_space_in_the_center() {
    let history = history(vec![entry("foot", "one\ntwo", false, &[], true)]);
    let open = panel(&history, &[], 0);
    let RowKind::Entry(row) = &open.rows[1].kind else {
        panic!()
    };
    assert_eq!(line_text(&row.summary), "one two");
    let collapsed = panel(&history, &[String::from("foot")], 0);
    let RowKind::Group(group) = &collapsed.rows[0].kind else {
        panic!()
    };
    assert_eq!(line_text(group.peek.as_ref().unwrap()), "one two");
}

/// YAC-1178: every line-break control in a body breaks it, in a summary
/// reads as a space, in the open entry and the collapsed peek.
#[test]
fn a_break_control_acts_as_a_newline_in_the_center() {
    for c in ['\r', '\x0b', '\x0c', '\u{85}'] {
        let mut entry = entry("foot", &format!("one{c}two"), false, &[], true);
        entry.body = format!("a{c}b");
        let history = history(vec![entry]);
        let open = panel(&history, &[], 0);
        let RowKind::Entry(row) = &open.rows[1].kind else {
            panic!()
        };
        assert_eq!(line_text(&row.summary), "one two", "{c:?}");
        assert_eq!(
            row.body.iter().map(line_text).collect::<Vec<_>>(),
            ["a", "b"],
            "{c:?}"
        );
        let collapsed = panel(&history, &[String::from("foot")], 0);
        let RowKind::Group(group) = &collapsed.rows[0].kind else {
            panic!()
        };
        assert_eq!(line_text(group.peek.as_ref().unwrap()), "one two", "{c:?}");
    }
}

/// The daemon's own card for a refused config, as the notification center
/// keeps it: the markup read as the history stores it.
fn refused_entry(asked: Option<&str>, error: &str) -> crate::model::history::HistoryEntry {
    let path = std::path::Path::new("/home/u/.config/scoot/notify.toml");
    let card = crate::refused::notification(path, asked, error);
    let mut own = entry(&card.app_name, &card.summary, true, &[], false);
    own.body = crate::markup::plain(&crate::markup::parse(&card.body));
    own.sender = card.sender;
    own
}

fn said_lines(lines: &[Line]) -> String {
    lines
        .iter()
        .map(|line| {
            line.runs
                .iter()
                .map(|run| run.text.as_str())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_refused_configs_check_command_stays_in_the_two_body_lines() {
    let long_error = format!(
        "TOML parse error at line 1, column 1\n  |\n1 | x\n  | ^\n{}",
        "e".repeat(4000)
    );
    let long_path = format!("/home/u/{}/notify.toml", "d".repeat(300));
    for width in [280, 400, 720] {
        for (asked, error) in [
            (None, long_error.as_str()),
            (Some(long_path.as_str()), long_error.as_str()),
            (Some(long_path.as_str()), "config is not UTF-8"),
        ] {
            let history = history(vec![refused_entry(asked, error)]);
            let groups = group(&history);
            let mut at = input(&groups, &[], 0);
            at.width = width;
            let panel = layout(&at, &text(), &Look::default(), &Wall::utc());
            let RowKind::Entry(card) = &panel.rows[1].kind else {
                panic!()
            };
            assert!(card.body.len() <= BODY_LINES, "{width}");
            let said = said_lines(&card.body);
            assert!(
                said.replace('\n', " ")
                    .contains("scootnotify daemon --check"),
                "width {width}: {said}"
            );
        }
    }
}

#[test]
fn the_daemons_own_card_has_no_go_label_under_the_pointer() {
    let go_is_time = |entry| {
        let panel = panel(&history(vec![entry]), &[], 0);
        let RowKind::Entry(card) = &panel.rows[1].kind else {
            panic!()
        };
        card.go == card.time
    };
    assert!(go_is_time(refused_entry(None, "config is not UTF-8")));
    assert!(!go_is_time(entry("foot", "cargo build", true, &[], false)));
    // A card that merely closed keeps the rule: it is still the daemon's.
    let mut closed = refused_entry(None, "config is not UTF-8");
    closed.open = false;
    assert!(go_is_time(closed));
}
