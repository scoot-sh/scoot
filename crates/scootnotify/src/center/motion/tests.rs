//! The rows' motion: a dismissal's ghost and the gap closing, a whole
//! group leaving as one, a collapse closing its gap without a ghost,
//! nothing moving when nothing moved, the ghosts' bound, reduced motion
//! (no timing: everything lands at once) and an allocation-free frame.

use std::time::{Duration, Instant};

use scootui::motion::{Curve, Timing};
use scootui::paint::Pad;

use super::*;
use crate::center::groups::group;
use crate::center::layout::{Input, RowKey, layout};
use crate::center::test_support::{entry, history, sample, text};
use crate::config::TimeStyle;
use crate::look::Look;
use crate::model::dnd::{Dnd, Source, Status};
use crate::model::history::History;
use crate::view::clock::Wall;

fn panel(history: &History, collapsed: &[String]) -> Panel {
    let groups = group(history);
    let input = Input {
        groups: &groups,
        collapsed,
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
        max_height: 0,
        min_height: 0,
        pad: Pad::ZERO,
        now_ms: 2_000,
        time_style: TimeStyle::Relative,
    };
    layout(&input, &text(), &Look::default(), &Wall::utc())
}

fn timing() -> Timing {
    Timing::new(Curve::EaseOut, 240, 0.0)
}

fn index_of(panel: &Panel, key: RowKey<'_>) -> usize {
    panel
        .rows
        .iter()
        .position(|row| row.key() == Some(key))
        .expect("the row")
}

#[test]
fn a_dismissed_row_slides_out_and_the_rows_under_it_close_the_gap() {
    let full = sample();
    let mut old = panel(&full, &[]);
    let gone_height = old.rows[index_of(&old, RowKey::Entry(5))].rect.height;
    let mut fewer = full.clone();
    let _ = fewer.remove(5);
    let new = panel(&fewer, &[]);
    let t = timing();
    let start = Instant::now();
    let mut motion = Motion::default();
    motion.retarget(&mut old, &new, &t, start, |key| key == RowKey::Entry(5));
    assert!(motion.moving());
    // The dismissed row is the one ghost, where it was, not yet moved.
    assert_eq!(motion.ghosts().len(), 1);
    let ghost = &motion.ghosts()[0];
    assert_eq!(ghost.rows.len(), 1);
    assert_eq!(ghost.rows[0].key(), Some(RowKey::Entry(5)));
    assert_eq!(ghost.dy, 0);
    assert_eq!(Motion::ghost_pose(ghost, &t, start, 1.0), (0, 255));
    // The entry under it starts where it was (a row lower) and settles.
    let next = index_of(&new, RowKey::Entry(4));
    assert_eq!(motion.row_dy(next, &t, start), gone_height as i32);
    // Its group's block starts at its old bottom; the head row above it
    // never moved.
    let head = index_of(&new, RowKey::Group("Signal"));
    assert_eq!(motion.row_dy(head, &t, start), 0);
    assert_eq!(motion.block_dy(head, &t, start), gone_height as i32);
    // The groups under it move up by the same.
    let foot = index_of(&new, RowKey::Group("foot"));
    assert_eq!(motion.row_dy(foot, &t, start), gone_height as i32);
    // Half-way out: the ghost is right of its place and fading; the rows
    // under it have not moved yet (the gap closes once it is half gone).
    let mid = start + Duration::from_millis(120);
    let (dx, alpha) = Motion::ghost_pose(&motion.ghosts()[0], &t, mid, 1.0);
    assert!(dx > 0 && dx < SLIDE_OUT as i32 + 1, "{dx}");
    assert!(alpha > 0 && alpha < 128, "{alpha}");
    assert_eq!(motion.row_dy(next, &t, mid), gone_height as i32);
    assert!(motion.step(&t, &t, mid));
    // Then they close it.
    let closing = start + Duration::from_millis(240);
    let half = motion.row_dy(next, &t, closing);
    assert!(half > 0 && half < gone_height as i32, "{half}");
    assert!(
        motion.step(&t, &t, closing),
        "the ghost is gone, the rows still move"
    );
    assert!(motion.ghosts().is_empty());
    // Landed: no ghost, no offsets, nothing held.
    let end = start + Duration::from_millis(360);
    assert!(!motion.step(&t, &t, end));
    assert!(!motion.moving());
    assert!(motion.ghosts().is_empty());
    assert_eq!(motion.row_dy(next, &t, end), 0);
}

#[test]
fn leaving_slides_toward_either_edge_and_fades() {
    assert_eq!(leaving(0.0, 1.0), (0, 255));
    assert_eq!(leaving(1.0, 1.0), (SLIDE_OUT as i32, 0));
    assert_eq!(leaving(1.0, -1.0), (-(SLIDE_OUT as i32), 0));
    assert_eq!(leaving(0.5, -1.0).0, -(SLIDE_OUT as i32) / 2);
    // Past either end clamps (an eased value never strays, but a late
    // frame is no reason to draw past the edge).
    assert_eq!(leaving(3.0, 1.0), leaving(1.0, 1.0));
    assert_eq!(leaving(-1.0, 1.0), (0, 255));
}

#[test]
fn a_cleared_group_leaves_as_one_ghost() {
    let full = sample();
    let mut old = panel(&full, &[]);
    let mut fewer = full.clone();
    let _ = fewer.remove_app("Signal", drop);
    let new = panel(&fewer, &[]);
    let t = timing();
    let start = Instant::now();
    let mut motion = Motion::default();
    motion.retarget(&mut old, &new, &t, start, |key| {
        matches!(
            key,
            RowKey::Group("Signal") | RowKey::Entry(4) | RowKey::Entry(5)
        )
    });
    assert_eq!(motion.ghosts().len(), 1, "head and rows together");
    let keys: Vec<_> = motion.ghosts()[0]
        .rows
        .iter()
        .map(|row| row.key())
        .collect();
    assert_eq!(
        keys,
        vec![
            Some(RowKey::Group("Signal")),
            Some(RowKey::Entry(5)),
            Some(RowKey::Entry(4))
        ]
    );
    let foot = index_of(&new, RowKey::Group("foot"));
    assert!(
        motion.row_dy(foot, &t, start) > 0,
        "the next group closes the gap"
    );
}

#[test]
fn a_collapse_closes_its_gap_without_a_ghost() {
    let full = sample();
    let mut old = panel(&full, &[]);
    let collapsed = vec![String::from("Signal")];
    let new = panel(&full, &collapsed);
    let t = timing();
    let mut motion = Motion::default();
    // Nothing left the ring: a folded row is not gone.
    motion.retarget(&mut old, &new, &t, Instant::now(), |_| false);
    assert!(motion.ghosts().is_empty());
    assert!(motion.moving(), "the groups under it glide up");
}

#[test]
fn nothing_moves_when_nothing_moved() {
    let full = sample();
    let mut old = panel(&full, &[]);
    let new = panel(&full, &[]);
    let mut motion = Motion::default();
    motion.retarget(&mut old, &new, &timing(), Instant::now(), |_| false);
    assert!(!motion.moving(), "no offsets, no ghosts: nothing held");
}

#[test]
fn an_arrival_appears_in_place() {
    let full = sample();
    let mut old = panel(&full, &[]);
    let mut more = full.clone();
    more.push(entry("Mail", "New mail", false, &[], false), 256, drop);
    let new = panel(&more, &[]);
    let t = timing();
    let now = Instant::now();
    let mut motion = Motion::default();
    motion.retarget(&mut old, &new, &t, now, |_| false);
    let mail = index_of(&new, RowKey::Group("Mail"));
    assert_eq!(mail, 0, "the newest group leads");
    assert_eq!(motion.row_dy(mail, &t, now), 0);
    // The groups under it are pushed down and glide there.
    let signal = index_of(&new, RowKey::Group("Signal"));
    assert!(motion.row_dy(signal, &t, now) < 0);
    assert!(motion.ghosts().is_empty());
}

#[test]
fn ghosts_are_bounded() {
    let entries = (0..(MAX_GHOSTS * 2 + 1))
        .map(|i| entry(&format!("app {i}"), "s", false, &[], true))
        .collect();
    let full = history(entries);
    let t = timing();
    let now = Instant::now();
    let mut motion = Motion::default();
    let mut current = full.clone();
    let mut shown = panel(&current, &[]);
    // Every other group dismissed, one by one, faster than any lands.
    for key in (1..=(MAX_GHOSTS as u64 * 2 + 1)).step_by(2) {
        let _ = current.remove(key);
        let next = panel(&current, &[]);
        motion.retarget(&mut shown, &next, &t, now, |k| match k {
            RowKey::Entry(k) => k == key,
            RowKey::Group(app) => app == format!("app {}", key - 1),
        });
        shown = next;
    }
    assert_eq!(motion.ghosts().len(), MAX_GHOSTS);
}

/// Reduced motion: a look with no timing lands everything at the first
/// step, so the next frame draws the rows at their place and no ghost.
#[test]
fn without_timing_everything_lands_at_once() {
    let full = sample();
    let mut old = panel(&full, &[]);
    let mut fewer = full.clone();
    let _ = fewer.remove(5);
    let new = panel(&fewer, &[]);
    let none = Timing::NONE;
    let now = Instant::now();
    let mut motion = Motion::default();
    motion.retarget(&mut old, &new, &none, now, |key| key == RowKey::Entry(5));
    let next = index_of(&new, RowKey::Entry(4));
    assert_eq!(motion.row_dy(next, &none, now), 0, "already at its place");
    assert_eq!(
        Motion::ghost_pose(&motion.ghosts()[0], &none, now, 1.0).1,
        0,
        "already gone"
    );
    assert!(!motion.step(&none, &none, now));
}

/// What a frame calls while rows move allocates nothing: the offsets,
/// the poses and a step that drops nothing.
#[cfg(target_os = "linux")]
#[test]
fn a_frame_allocates_nothing() {
    let full = sample();
    let mut old = panel(&full, &[]);
    let mut fewer = full.clone();
    let _ = fewer.remove(5);
    let new = panel(&fewer, &[]);
    let t = timing();
    let start = Instant::now();
    let mut motion = Motion::default();
    motion.retarget(&mut old, &new, &t, start, |key| key == RowKey::Entry(5));
    let mid = start + Duration::from_millis(100);
    let ((), allocs) = scootbg_mem::count_allocations(|| {
        let mut sum = 0i64;
        for index in 0..new.rows.len() {
            sum += i64::from(motion.row_dy(index, &t, mid));
            sum += i64::from(motion.block_dy(index, &t, mid));
        }
        for ghost in motion.ghosts() {
            sum += i64::from(Motion::ghost_pose(ghost, &t, mid, 1.0).0);
        }
        assert!(motion.step(&t, &t, mid));
        std::hint::black_box(sum);
    });
    assert_eq!(allocs, 0);
}
