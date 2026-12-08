//! The motion state's tests: what enters, what leaves, what settles, and
//! that every step lands. Time is explicit (`Instant` plus an offset), so
//! nothing here sleeps.

use std::time::{Duration, Instant};

use scootui::motion::{Curve, DEFAULT_BOUNCE};
use scootui::paint::{Canvas, Pad};

use super::*;
use crate::config::Config;
use crate::look::MotionTokens;
use crate::model::store::Notification;
use crate::view::layout;
use crate::view::render::tests::{make_text, note};

const MS: u64 = 1;

fn at(t0: Instant, ms: u64) -> Instant {
    t0 + Duration::from_millis(ms * MS)
}

fn tokens(curve: Curve, enter: CardMotion) -> MotionTokens {
    MotionTokens {
        curve,
        duration_ms: 200,
        bounce: DEFAULT_BOUNCE,
        enter,
        exit: CardMotion::Fade,
    }
}

/// The laid-out stack for notifications `ids` (oldest first), padded for a
/// shadow as the popup does.
fn stack_of(ids: &[u32], pad: Pad) -> Stack {
    let notes: Vec<Notification> = ids
        .iter()
        .map(|&id| {
            note(
                id,
                &format!("Card {id}"),
                "A body that wraps around a few times",
            )
        })
        .collect();
    let live: Vec<&Notification> = notes.iter().collect();
    layout::inset(
        layout::layout(&live, &Config::default(), &make_text(), 13.0, 2_000),
        pad,
    )
}

fn empty() -> Stack {
    stack_of(&[], Pad::ZERO)
}

fn pose_dy(motion: &Motion, id: u32, now: Instant) -> Option<i32> {
    motion.pose(id, now).map(|pose| pose.dy)
}

#[test]
fn a_look_without_motion_builds_nothing() {
    let mut motion = Motion::new(&MotionTokens::default(), Anchor::TopRight);
    assert!(!motion.enabled());
    let t0 = Instant::now();
    motion.retarget(&empty(), &stack_of(&[1, 2], Pad::ZERO), t0);
    assert!(!motion.active());
    assert_eq!(motion.hold(), 0);
    assert!(motion.pool.is_empty() && motion.tracks.is_empty() && motion.ghosts.is_empty());
    assert_eq!(motion.pose(1, t0), None);
    assert!(!motion.settle(t0));
}

#[test]
fn zero_duration_is_no_motion() {
    let mut tokens = tokens(Curve::Spring, CardMotion::Slide);
    tokens.duration_ms = 0;
    let motion = Motion::new(&tokens, Anchor::TopRight);
    assert!(!motion.enabled());
}

#[test]
fn a_new_card_enters_and_lands_exactly() {
    for (style, check) in [
        (CardMotion::Fade, (0, 0, 1.0)),
        (CardMotion::Slide, (40, 0, 1.0)),
        (CardMotion::Drop, (0, -24, 1.0)),
        (CardMotion::Scale, (0, 0, SCALE_FROM)),
    ] {
        let mut motion = Motion::new(&tokens(Curve::EaseOut, style), Anchor::TopRight);
        let t0 = Instant::now();
        motion.retarget(&empty(), &stack_of(&[1], Pad::ZERO), t0);
        assert!(motion.active(), "{style:?}");
        let start = motion.pose(1, t0).expect("entering");
        assert_eq!(start.alpha, 0, "{style:?}");
        assert_eq!((start.dx, start.dy), (check.0, check.1), "{style:?}");
        assert!((start.scale - check.2).abs() < 1e-6, "{style:?}");
        let mid = motion.pose(1, at(t0, 100)).expect("still entering");
        assert!(mid.alpha > 0 && mid.alpha < 255, "{style:?} {mid:?}");
        assert!(motion.settle(at(t0, 5_000)));
        assert!(!motion.active() && motion.pose(1, at(t0, 5_000)).is_none());
        assert!(motion.pool.is_empty(), "an idle stack holds no layers");
        assert_eq!(motion.hold(), 0);
    }
}

#[test]
fn slide_comes_from_the_anchored_edge() {
    for (anchor, sign) in [
        (Anchor::TopRight, 1),
        (Anchor::BottomRight, 1),
        (Anchor::TopLeft, -1),
        (Anchor::BottomLeft, -1),
    ] {
        let mut motion = Motion::new(&tokens(Curve::EaseOut, CardMotion::Slide), anchor);
        let t0 = Instant::now();
        motion.retarget(&empty(), &stack_of(&[1], Pad::ZERO), t0);
        assert_eq!(motion.pose(1, t0).unwrap().dx, sign * 40, "{anchor:?}");
    }
}

#[test]
fn closing_a_middle_card_restacks_the_ones_behind_it() {
    let t0 = Instant::now();
    let before = stack_of(&[1, 2, 3], Pad::ZERO);
    let after = stack_of(&[1, 3], Pad::ZERO);
    // Newest first: 3, 2, 1. Closing 2 moves 1 up by 2's height and gap.
    let moved = before.cards[2].rect.y - after.cards[1].rect.y;
    assert!(moved > 0);
    let mut motion = Motion::new(&tokens(Curve::EaseOut, CardMotion::Fade), Anchor::TopRight);
    motion.retarget(&before, &after, t0);
    // Card 3 did not move; card 1 starts where it was seen.
    assert_eq!(motion.pose(3, t0), None);
    assert_eq!(pose_dy(&motion, 1, t0), Some(moved as i32));
    let mid = pose_dy(&motion, 1, at(t0, 100)).unwrap();
    assert!(mid > 0 && mid < moved as i32, "{mid}");
    assert_eq!(motion.ghosts.len(), 1);
    assert_eq!(motion.pose(2, t0), None);
    // The surface keeps the old height while it travels.
    assert!(motion.hold() >= before.height);
    assert!(motion.settle(at(t0, 1_000)));
    assert!(!motion.active());
    assert_eq!(motion.hold(), 0);
}

#[test]
fn a_bottom_anchor_keeps_the_card_beside_the_edge_still() {
    let t0 = Instant::now();
    let before = stack_of(&[1, 2, 3], Pad::ZERO);
    let after = stack_of(&[1, 3], Pad::ZERO);
    let mut motion = Motion::new(
        &tokens(Curve::EaseOut, CardMotion::Fade),
        Anchor::BottomRight,
    );
    motion.retarget(&before, &after, t0);
    // The oldest card sits at the bottom edge and does not move; the
    // newer one (above the closed card) drops into the gap.
    assert_eq!(motion.pose(1, t0), None);
    let gap = pose_dy(&motion, 3, t0).expect("moves");
    assert!(gap < 0, "{gap}");
    assert!(motion.hold() >= before.height);
}

#[test]
fn an_arrival_pushes_a_top_anchored_stack_down_and_leaves_a_bottom_one_alone() {
    let t0 = Instant::now();
    let before = stack_of(&[1, 2], Pad::ZERO);
    let after = stack_of(&[1, 2, 3], Pad::ZERO);
    let mut top = Motion::new(&tokens(Curve::EaseOut, CardMotion::Fade), Anchor::TopLeft);
    top.retarget(&before, &after, t0);
    assert!(pose_dy(&top, 2, t0).unwrap() < 0);
    assert!(pose_dy(&top, 1, t0).unwrap() < 0);
    let mut bottom = Motion::new(
        &tokens(Curve::EaseOut, CardMotion::Fade),
        Anchor::BottomLeft,
    );
    bottom.retarget(&before, &after, t0);
    assert_eq!(bottom.pose(2, t0), None);
    assert_eq!(bottom.pose(1, t0), None);
    assert!(bottom.pose(3, t0).is_some());
}

#[test]
fn a_new_target_mid_flight_continues_from_what_is_on_screen() {
    let t0 = Instant::now();
    let mut motion = Motion::new(&tokens(Curve::EaseOut, CardMotion::Fade), Anchor::TopRight);
    let a = stack_of(&[1, 2, 3, 4], Pad::ZERO);
    let b = stack_of(&[1, 2, 4], Pad::ZERO);
    let c = stack_of(&[1, 4], Pad::ZERO);
    motion.retarget(&a, &b, t0);
    let seen = pose_dy(&motion, 1, at(t0, 80)).unwrap();
    // A second close lands 80 ms in: card 1 is drawn where it was, then
    // heads for the new target.
    motion.retarget(&b, &c, at(t0, 80));
    let just_after = pose_dy(&motion, 1, at(t0, 80)).unwrap();
    let new_gap = b.cards[2].rect.y - c.cards[1].rect.y;
    let _ = new_gap;
    // The visual position is (target + offset): the target moved by the
    // second close, the offset absorbed exactly the difference.
    let moved_target =
        i32::try_from(b.cards[2].rect.y).unwrap() - i32::try_from(c.cards[1].rect.y).unwrap();
    assert_eq!(just_after, seen + moved_target);
    assert!(motion.settle(at(t0, 10_000)) && !motion.active());
}

#[test]
fn a_card_closed_mid_enter_leaves_from_the_alpha_it_had() {
    let t0 = Instant::now();
    let mut motion = Motion::new(&tokens(Curve::EaseOut, CardMotion::Fade), Anchor::TopRight);
    let one = stack_of(&[1], Pad::ZERO);
    motion.retarget(&empty(), &one, t0);
    let alpha_then = motion.pose(1, at(t0, 60)).unwrap().alpha;
    assert!(alpha_then > 0 && alpha_then < 255);
    motion.retarget(&one, &empty(), at(t0, 60));
    assert_eq!(motion.tracks.len(), 0, "a leaving card is not a live one");
    assert_eq!(motion.ghosts.len(), 1);
    let away = motion.ghosts[0].away0;
    let drawn = ((1.0 - away) * 255.0).round() as u8;
    assert_eq!(drawn, alpha_then);
    assert!(motion.active());
    assert!(motion.settle(at(t0, 10_000)));
    assert!(!motion.active());
}

#[test]
fn a_burst_of_arrivals_keeps_every_card_and_stays_bounded() {
    let t0 = Instant::now();
    let mut motion = Motion::new(&tokens(Curve::Spring, CardMotion::Slide), Anchor::TopRight);
    let mut old = empty();
    let mut ids = Vec::new();
    for n in 1..=40u32 {
        ids.push(n);
        // The stack shows the newest five, like `max_visible`.
        let shown: Vec<u32> = ids.iter().rev().take(5).rev().copied().collect();
        let next = stack_of(&shown, Pad::ZERO);
        motion.retarget(&old, &next, at(t0, u64::from(n) * 5));
        assert!(motion.tracks.len() <= 5, "{}", motion.tracks.len());
        assert!(motion.ghosts.len() <= MAX_GHOSTS);
        assert!(motion.pool.len() <= MAX_GHOSTS + 8);
        old = next;
    }
    assert!(motion.settle(at(t0, 60_000)));
    assert!(!motion.active());
}

#[test]
fn closing_everything_at_once_caps_the_ghosts() {
    let t0 = Instant::now();
    let mut motion = Motion::new(&tokens(Curve::EaseOut, CardMotion::Fade), Anchor::TopRight);
    let config = Config {
        max_visible: 20,
        ..Config::default()
    };
    let notes: Vec<Notification> = (1..=20)
        .map(|id| note(id, &format!("c{id}"), "body"))
        .collect();
    let live: Vec<&Notification> = notes.iter().collect();
    let many = layout::layout(&live, &config, &make_text(), 13.0, 2_000);
    assert_eq!(many.cards.len(), 20);
    motion.retarget(&many, &empty(), t0);
    assert_eq!(motion.ghosts.len(), MAX_GHOSTS);
    assert!(motion.settle(at(t0, 10_000)) && !motion.active());
}

#[test]
fn a_spring_overshoots_and_an_ease_out_does_not() {
    let t0 = Instant::now();
    let before = stack_of(&[1, 2, 3], Pad::ZERO);
    let after = stack_of(&[1, 3], Pad::ZERO);
    for (curve, overshoots) in [(Curve::Spring, true), (Curve::EaseOut, false)] {
        let mut motion = Motion::new(&tokens(curve, CardMotion::Fade), Anchor::TopRight);
        motion.retarget(&before, &after, t0);
        let lowest = (0..=200)
            .filter_map(|ms| pose_dy(&motion, 1, at(t0, ms)))
            .min()
            .unwrap();
        assert_eq!(lowest < 0, overshoots, "{curve:?}: {lowest}");
        // The hold covers the overshoot: the card never leaves the surface.
        let height = i64::from(after.cards[1].rect.y)
            + i64::from(lowest)
            + i64::from(after.cards[1].rect.height);
        assert!(height <= i64::from(motion.hold()));
    }
}

#[test]
fn hit_testing_follows_the_card_where_it_is_seen() {
    let t0 = Instant::now();
    let mut motion = Motion::new(&tokens(Curve::EaseOut, CardMotion::Slide), Anchor::TopRight);
    let one = stack_of(&[1], Pad::ZERO);
    motion.retarget(&empty(), &one, t0);
    let card = &one.cards[0];
    let rect = card.rect;
    // At the start the card is drawn 40 px to the right: the point that
    // used to be its left edge is now outside it, and 40 px in is inside.
    let (x, _) = motion.unproject(card, i64::from(rect.x) + 45, i64::from(rect.y) + 5, 0, t0);
    assert_eq!(x, i64::from(rect.x) + 5);
    assert!(motion.settle(at(t0, 5_000)));
    let (x, y) = motion.unproject(card, 11, 12, 0, at(t0, 5_000));
    assert_eq!((x, y), (11, 12));
}

#[test]
fn a_scaled_card_is_hit_through_its_scale() {
    let t0 = Instant::now();
    let mut motion = Motion::new(&tokens(Curve::EaseOut, CardMotion::Scale), Anchor::TopRight);
    let one = stack_of(&[1], Pad::ZERO);
    motion.retarget(&empty(), &one, t0);
    let card = &one.cards[0];
    let rect = card.rect;
    // At the start the card is 88% of its size about its center: its own
    // center maps to its center, and a point 44% of the width right of
    // center is the edge.
    let (cx, cy) = (
        i64::from(rect.x) + i64::from(rect.width) / 2,
        i64::from(rect.y) + i64::from(rect.height) / 2,
    );
    assert_eq!(motion.unproject(card, cx, cy, 0, t0), (cx, cy));
    let edge = (f64::from(rect.width) * 0.44).round() as i64;
    let (x, _) = motion.unproject(card, cx + edge, cy, 0, t0);
    assert!((x - (cx + i64::from(rect.width) / 2)).abs() <= 1, "{x}");
}

/// The rectangles `push_input_rects` gives for one card.
fn shape_of(
    motion: &Motion,
    card: &Card,
    radius: u32,
    shift: u32,
    surface: (u32, u32),
    now: Instant,
) -> Vec<scootui::region::Rect> {
    let mut out = Vec::new();
    motion.push_input_rects(card, radius, shift, surface, now, &mut out);
    out
}

/// Whether the point is inside any of the rectangles.
fn covers(rects: &[scootui::region::Rect], x: u32, y: u32) -> bool {
    rects
        .iter()
        .any(|r| x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height)
}

#[test]
fn the_input_region_is_where_the_cards_are_seen_and_nothing_for_a_ghost() {
    let t0 = Instant::now();
    let before = stack_of(&[1, 2], Pad::ZERO);
    let after = stack_of(&[1], Pad::ZERO);
    let mut motion = Motion::new(&tokens(Curve::EaseOut, CardMotion::Slide), Anchor::TopRight);
    motion.retarget(&before, &after, t0);
    let surface = (after.width, after.height.max(motion.hold()));
    let card = &after.cards[0];
    // Card 1 is still drawn where it was (below its target).
    let seen = shape_of(&motion, card, 0, 0, surface, t0);
    assert_eq!(seen.len(), 1, "a square card is one rectangle: {seen:?}");
    assert_eq!(seen[0].y, before.cards[1].rect.y);
    // The ghost has no card in the stack, so no rectangle is asked for it.
    assert!(motion.ghosts.len() == 1 && motion.pose(2, t0).is_none());
    assert!(shape_of(&motion, card, 0, 10_000, surface, t0).is_empty());
    assert!(motion.settle(at(t0, 5_000)));
    let rest = shape_of(&motion, card, 0, 0, surface, at(t0, 5_000));
    let own = card.rect;
    assert_eq!(
        rest,
        [scootui::region::Rect {
            x: own.x,
            y: own.y,
            width: own.width,
            height: own.height
        }]
    );
}

#[test]
fn a_rounded_card_in_motion_leaves_its_cut_corner_to_the_desktop() {
    let t0 = Instant::now();
    let mut motion = Motion::new(&tokens(Curve::EaseOut, CardMotion::Scale), Anchor::TopRight);
    let one = stack_of(&[1], Pad::ZERO);
    motion.retarget(&empty(), &one, t0);
    let surface = (one.width, one.height.max(motion.hold()));
    let card = &one.cards[0];
    let pose = motion.pose(1, t0).unwrap();
    assert!(pose.scale < 1.0, "the card is mid-scale: {}", pose.scale);
    let radius = 20;
    let shape = shape_of(&motion, card, radius, 0, surface, t0);
    let square = shape_of(&motion, card, 0, 0, surface, t0);
    assert_eq!(square.len(), 1);
    let sq = square[0];
    // The pill-sized corner takes no click at the seen card's corner, and
    // does at its middle; the unrounded one takes both.
    assert!(!covers(&shape, sq.x, sq.y), "{shape:?}");
    assert!(covers(&square, sq.x, sq.y));
    assert!(covers(&shape, sq.x + sq.width / 2, sq.y + sq.height / 2));
    assert!(!covers(&shape, sq.x + sq.width - 1, sq.y + sq.height - 1));
    for r in &shape {
        assert!(r.width > 0 && r.height > 0, "{r:?}");
        assert!(r.x >= sq.x && r.x + r.width <= sq.x + sq.width, "{r:?}");
        assert!(r.y >= sq.y && r.y + r.height <= sq.y + sq.height, "{r:?}");
    }
}

#[test]
fn a_shape_clipped_by_the_surface_drops_the_rows_outside_it() {
    let t0 = Instant::now();
    let mut motion = Motion::new(&tokens(Curve::EaseOut, CardMotion::Slide), Anchor::TopRight);
    let one = stack_of(&[1], Pad::ZERO);
    motion.retarget(&empty(), &one, t0);
    let card = &one.cards[0];
    // A surface cut through the card's corner rows keeps only what is on
    // it; appending keeps what the list already held.
    let surface = (one.width, 6);
    let mut out = vec![scootui::region::Rect {
        x: 1,
        y: 2,
        width: 3,
        height: 4,
    }];
    motion.push_input_rects(card, 30, 0, surface, t0, &mut out);
    assert_eq!(out[0].x, 1);
    assert!(out.len() > 1);
    for r in &out[1..] {
        assert!(r.y + r.height <= 6 && r.x + r.width <= one.width, "{r:?}");
    }
}

#[test]
fn a_card_too_large_to_move_just_snaps() {
    let t0 = Instant::now();
    let mut big = stack_of(&[1], Pad::ZERO);
    big.cards[0].rect.width = 5_000;
    big.cards[0].rect.height = 5_000;
    let mut motion = Motion::new(&tokens(Curve::EaseOut, CardMotion::Fade), Anchor::TopRight);
    motion.retarget(&empty(), &big, t0);
    assert!(!motion.active());
    motion.retarget(&big, &empty(), t0);
    assert!(!motion.active());
}

#[test]
fn reset_drops_everything() {
    let t0 = Instant::now();
    let mut motion = Motion::new(&tokens(Curve::EaseOut, CardMotion::Fade), Anchor::TopRight);
    motion.retarget(
        &stack_of(&[1, 2], Pad::ZERO),
        &stack_of(&[2], Pad::ZERO),
        t0,
    );
    assert!(motion.active());
    motion.reset();
    assert!(!motion.active());
    assert!(motion.pool.is_empty());
    assert_eq!(motion.hold(), 0);
}

#[test]
fn a_shadow_pad_travels_with_the_layer() {
    let pad = Pad {
        top: 8,
        right: 8,
        bottom: 16,
        left: 8,
    };
    let t0 = Instant::now();
    let stack = stack_of(&[1], pad);
    let mut motion = Motion::new(&tokens(Curve::EaseOut, CardMotion::Fade), Anchor::TopRight);
    motion.retarget(&empty(), &stack, t0);
    let picture = &motion.tracks[0].picture;
    assert_eq!(
        (picture.layer.width(), picture.layer.height()),
        (
            stack.cards[0].rect.width + 16,
            stack.cards[0].rect.height + 24
        )
    );
    // The card sits `pad` in from the layer's corner.
    assert_eq!((picture.local.rect.x, picture.local.rect.y), (8, 8));
}

#[test]
fn stepping_and_composing_allocate_nothing() {
    let t0 = Instant::now();
    let before = stack_of(&[1, 2, 3], Pad::ZERO);
    let after = stack_of(&[1, 3, 4], Pad::ZERO);
    let mut motion = Motion::new(
        &tokens(Curve::Spring, CardMotion::Scale),
        Anchor::BottomRight,
    );
    motion.retarget(&before, &after, t0);
    let (w, h) = (after.width, after.height.max(motion.hold()));
    let mut pixels = vec![0u8; w as usize * h as usize * 4];
    let mut canvas = Canvas::new(&mut pixels, w, h).unwrap();
    // Warm: the first compose touches nothing it has not already, and the
    // list has the room the rows take.
    motion.compose(&mut canvas, after.height, at(t0, 20));
    let mut out = Vec::with_capacity(128);
    let ((), allocations) = scootbg_mem::count_allocations(|| {
        for ms in (0..190).step_by(16) {
            let now = at(t0, ms);
            let _ = motion.pose(3, now);
            out.clear();
            motion.push_input_rects(&after.cards[0], 12, 0, (w, h), now, &mut out);
            let _ = motion.unproject(&after.cards[0], 5, 5, 0, now);
            motion.compose(&mut canvas, after.height, now);
        }
    });
    assert_eq!(allocations, 0);
}

#[test]
fn a_card_whose_place_changes_mid_flight_keeps_its_picture_at_its_corner() {
    // A second retarget moves the card's layout position: its picture is
    // refit to the new place, not left translated by the old one.
    let pad = Pad {
        top: 8,
        right: 8,
        bottom: 16,
        left: 8,
    };
    let t0 = Instant::now();
    let a = stack_of(&[1, 2, 3, 4], pad);
    let b = stack_of(&[1, 2, 4], pad);
    let c = stack_of(&[1, 4], pad);
    let mut motion = Motion::new(&tokens(Curve::EaseOut, CardMotion::Fade), Anchor::TopRight);
    motion.retarget(&a, &b, t0);
    motion.retarget(&b, &c, at(t0, 50));
    for track in &motion.tracks {
        let picture = &track.picture;
        // The card sits exactly the shadow's room in from its layer.
        assert_eq!((picture.local.rect.x, picture.local.rect.y), (8, 8));
        assert_eq!(picture.layer.height(), picture.local.rect.height + 24);
    }
    assert!(!motion.tracks.is_empty());
}

#[test]
fn a_replace_that_changes_a_moving_cards_height_resizes_its_layer() {
    let t0 = Instant::now();
    let before = stack_of(&[1, 2, 3], Pad::ZERO);
    let after = stack_of(&[1, 3], Pad::ZERO);
    let mut motion = Motion::new(&tokens(Curve::EaseOut, CardMotion::Fade), Anchor::TopRight);
    motion.retarget(&before, &after, t0);
    // Card 1 is mid-flight; its replacement is taller.
    let mut taller = after.clone();
    let last = taller.cards.len() - 1;
    taller.cards[last].rect.height += 30;
    motion.retarget(&after, &taller, at(t0, 40));
    let track = motion
        .tracks
        .iter()
        .find(|track| track.id == after.cards[last].id)
        .expect("still moving");
    assert_eq!(track.picture.layer.height(), taller.cards[last].rect.height);
    assert!(track.picture.stale);
}

#[test]
fn a_spring_never_carries_a_card_off_the_surface() {
    // Close the newest card (the stack's top moves) and the oldest (its
    // bottom does), under each anchor, with a spring that overshoots 9%.
    let t0 = Instant::now();
    let before = stack_of(&[1, 2, 3, 4, 5], Pad::ZERO);
    for (anchor, after) in [
        (Anchor::TopRight, stack_of(&[1, 2, 3, 4], Pad::ZERO)),
        (Anchor::TopRight, stack_of(&[2, 3, 4, 5], Pad::ZERO)),
        (Anchor::BottomRight, stack_of(&[1, 2, 3, 4], Pad::ZERO)),
        (Anchor::BottomRight, stack_of(&[2, 3, 4, 5], Pad::ZERO)),
    ] {
        let mut motion = Motion::new(&tokens(Curve::Spring, CardMotion::Fade), anchor);
        motion.retarget(&before, &after, t0);
        let surface = after.height.max(motion.hold());
        motion.fit(surface);
        let shift = motion.shift(surface, after.height);
        let mut clamped = false;
        for ms in 0..=200 {
            let now = at(t0, ms);
            for card in &after.cards {
                let Some(pose) = motion.pose(card.id, now) else {
                    continue;
                };
                let top = i64::from(card.rect.y) + i64::from(pose.dy) + i64::from(shift);
                let bottom = top + i64::from(card.rect.height);
                assert!(
                    top >= 0 && bottom <= i64::from(surface),
                    "{anchor:?} card {} at {ms} ms: {top}..{bottom} of {surface}",
                    card.id
                );
                clamped |= top == 0 || bottom == i64::from(surface);
            }
        }
        // Without `fit` the same spring may leave the surface.
        let mut loose = Motion::new(&tokens(Curve::Spring, CardMotion::Fade), anchor);
        loose.retarget(&before, &after, t0);
        let leaves = (0..=200).any(|ms| {
            after.cards.iter().any(|card| {
                loose.pose(card.id, at(t0, ms)).is_some_and(|pose| {
                    let top = i64::from(card.rect.y) + i64::from(pose.dy) + i64::from(shift);
                    top < 0 || top + i64::from(card.rect.height) > i64::from(surface)
                })
            })
        });
        // The limit engages exactly when the spring would have left.
        assert_eq!(clamped, leaves, "{anchor:?}");
    }
}

/// Why a card left decides how it goes: dismissed it slides out to the
/// anchored edge, expired it glides up toward the bar, closed by its app or
/// evicted it takes the look's exit.
#[test]
fn a_dismissed_card_slides_out_and_an_expired_one_glides_up() {
    use crate::model::store::CloseReason;
    let look = CardMotion::Fade;
    assert_eq!(
        exit_for(CloseReason::Dismissed, look),
        Exit::Style(CardMotion::Slide)
    );
    assert_eq!(exit_for(CloseReason::Expired, look), Exit::Stow);
    assert_eq!(exit_for(CloseReason::Closed, look), Exit::Style(look));
    assert_eq!(exit_for(CloseReason::Evicted, look), Exit::Style(look));
    let mut motion = Motion::new(&tokens(Curve::Spring, CardMotion::Fade), Anchor::TopRight);
    let t0 = Instant::now();
    let three = stack_of(&[1, 2, 3], Pad::ZERO);
    motion.retarget(&empty(), &three, t0);
    let t1 = at(t0, 400);
    motion.settle(t1);
    // 3 dismissed, 2 expired at once; 1 stays.
    motion.retarget_exits(
        &three,
        &stack_of(&[1], Pad::ZERO),
        t1,
        &[(3, Exit::Style(CardMotion::Slide)), (2, Exit::Stow)],
        None,
    );
    // No bell known: the stowed card glides up.
    let styles = motion.ghost_styles();
    assert_eq!(styles.len(), 2);
    assert!(styles.contains(&Away::Style(CardMotion::Slide)));
    assert!(styles.contains(&Away::Style(CardMotion::Drop)));
    let mid = at(t1, 100);
    let slide = Pose::of(CardMotion::Slide, 0.5, true);
    let glide = Pose::of(CardMotion::Drop, 0.5, true);
    assert!(slide.dx != 0 && slide.dy == 0, "{slide:?}");
    assert!(glide.dy < 0 && glide.dx == 0, "{glide:?}");
    assert!(motion.active());
    assert!(motion.settle(at(mid, 2_000)));
    assert!(!motion.active());
}

/// With reduced motion (`motion = "none"`) a closed card simply goes: no
/// ghost, no frame.
#[test]
fn reduced_motion_removes_a_dismissed_card_at_once() {
    let mut motion = Motion::new(&MotionTokens::default(), Anchor::TopRight);
    let t0 = Instant::now();
    motion.retarget_exits(
        &stack_of(&[1, 2], Pad::ZERO),
        &stack_of(&[1], Pad::ZERO),
        t0,
        &[(2, Exit::Style(CardMotion::Slide))],
        None,
    );
    assert!(!motion.active());
    assert!(motion.ghost_styles().is_empty());
}

/// With the bar's bell known, an expired card heads for it from its own
/// center, shrinking and fading as it goes, and lands like any exit.
#[test]
fn an_expired_card_is_stowed_into_the_bell() {
    let mut motion = Motion::new(&tokens(Curve::Spring, CardMotion::Fade), Anchor::TopRight);
    let t0 = Instant::now();
    let two = stack_of(&[1, 2], Pad::ZERO);
    motion.retarget(&empty(), &two, t0);
    let t1 = at(t0, 400);
    motion.settle(t1);
    let card = two.cards.iter().find(|card| card.id == 2).unwrap().rect;
    let bell = (card.x as f32 + card.width as f32 - 20.0, -14.0);
    motion.set_bell(Some(bell));
    motion.retarget_exits(
        &two,
        &stack_of(&[1], Pad::ZERO),
        t1,
        &[(2, Exit::Stow)],
        None,
    );
    let [Away::Toward { dx, dy }] = motion.ghost_styles()[..] else {
        panic!("stowed toward the bell: {:?}", motion.ghost_styles());
    };
    let cx = card.x as f32 + card.width as f32 / 2.0;
    let cy = card.y as f32 + card.height as f32 / 2.0;
    // The bell is above the surface: the card ends at the top edge, whole,
    // under the bell's x.
    let end_h = card.height as f32 * STOW_TO;
    let surface_h = two.height.max(1) as f32;
    let (tx, ty) = stow_target(
        bell,
        (card.width as f32, card.height as f32),
        (two.width as f32, surface_h),
    );
    assert!(
        (bell.0 - tx).abs() <= card.width as f32 * STOW_TO,
        "toward the bell's x"
    );
    assert_eq!(dx, tx - cx);
    assert_eq!(dy, ty - cy);
    assert_eq!(ty, end_h / 2.0, "to the top edge, not past it");
    let end_top = cy + dy - end_h / 2.0;
    assert!(end_top >= 0.0, "never clipped: ends at {end_top}");
    assert!(dx > 0.0 && dy < 0.0, "up and toward the bell's side");
    let half = Pose::toward(dx, dy, 0.5);
    assert!(half.dx > 0 && half.dy < 0, "{half:?}");
    assert!(half.scale < 1.0 && half.scale > STOW_TO, "{half:?}");
    assert!(half.alpha > 128, "it fades late: {half:?}");
    let end = Pose::toward(dx, dy, 1.0);
    assert_eq!((end.dx, end.dy), (dx.round() as i32, dy.round() as i32));
    assert_eq!(end.alpha, 0);
    assert!((end.scale - STOW_TO).abs() < 1e-6);
    assert!(motion.settle(at(t1, 3_000)));
    assert!(!motion.active());
}

/// The mirror of the stow: with the bell known, a new card starts shrunk
/// at the point an expired one lands on and grows into its place, at either
/// anchor.
#[test]
fn a_new_card_enters_from_the_bell() {
    for anchor in [
        Anchor::TopRight,
        Anchor::BottomRight,
        Anchor::TopLeft,
        Anchor::BottomLeft,
    ] {
        let mut motion = Motion::new(&tokens(Curve::EaseOut, CardMotion::Slide), anchor);
        if matches!(anchor, Anchor::BottomLeft) {
            // The pose is logical pixels and the same at any scale: the
            // device mapping happens in the blit, after it.
            motion.set_scale(scootui::density::Scale::Integer(2));
        }
        let t0 = Instant::now();
        let one = stack_of(&[1], Pad::ZERO);
        let card = one.cards[0].rect;
        let bell = (card.x as f32 + card.width as f32 - 12.0, 4.0);
        motion.retarget_exits(&empty(), &one, t0, &[], Some(bell));
        let start = motion.pose(1, t0).expect("entering");
        let (tx, ty) = stow_target(
            bell,
            (card.width as f32, card.height as f32),
            (one.width as f32, one.height as f32),
        );
        let cx = card.x as f32 + card.width as f32 / 2.0;
        let cy = card.y as f32 + card.height as f32 / 2.0;
        assert_eq!(
            (start.dx, start.dy),
            ((tx - cx).round() as i32, (ty - cy).round() as i32),
            "{anchor:?}"
        );
        assert!((start.scale - STOW_TO).abs() < 1e-6, "{anchor:?}");
        assert_eq!(start.alpha, 0, "{anchor:?}: it fades in");
        let mid = motion.pose(1, at(t0, 100)).expect("still entering");
        assert!(mid.scale > STOW_TO && mid.scale < 1.0, "{anchor:?} {mid:?}");
        assert!(mid.alpha > 0 && mid.alpha < 255, "{anchor:?} {mid:?}");
        assert!(motion.settle(at(t0, 5_000)));
        assert!(motion.pose(1, at(t0, 5_000)).is_none());
        assert!(motion.landed().is_empty(), "an entry is no receipt");
    }
}

/// A burst enters from the bell together: every card starts at the bell's
/// clamped point, not at its neighbor's place.
#[test]
fn a_burst_of_new_cards_enters_from_the_bell_together() {
    let mut motion = Motion::new(&tokens(Curve::EaseOut, CardMotion::Fade), Anchor::TopRight);
    let t0 = Instant::now();
    let three = stack_of(&[1, 2, 3], Pad::ZERO);
    let bell = (three.width as f32 - 4.0, 6.0);
    motion.retarget_exits(&empty(), &three, t0, &[], Some(bell));
    for card in &three.cards {
        let start = motion.pose(card.id, t0).expect("entering");
        assert!((start.scale - STOW_TO).abs() < 1e-6, "{start:?}");
        assert_eq!(start.alpha, 0);
        // Its own center plus the offset is the same point for every card.
        let cx = card.rect.x as f32 + card.rect.width as f32 / 2.0 + start.dx as f32;
        let cy = card.rect.y as f32 + card.rect.height as f32 / 2.0 + start.dy as f32;
        let (tx, ty) = stow_target(
            bell,
            (card.rect.width as f32, card.rect.height as f32),
            (three.width as f32, three.height as f32),
        );
        assert!((cx - tx).abs() < 1.0 && (cy - ty).abs() < 1.0, "{start:?}");
    }
    assert!(motion.settle(at(t0, 5_000)));
    assert!(motion.landed().is_empty());
}

#[test]
fn without_a_bell_a_new_card_enters_on_the_looks_style() {
    let mut motion = Motion::new(&tokens(Curve::EaseOut, CardMotion::Slide), Anchor::TopRight);
    let t0 = Instant::now();
    motion.retarget_exits(&empty(), &stack_of(&[1], Pad::ZERO), t0, &[], None);
    let start = motion.pose(1, t0).unwrap();
    assert_eq!((start.dx, start.dy), (SLIDE_PX as i32, 0));
    assert_eq!(start.scale, 1.0);
}

/// A card put away in the bell lands once, for the receipt; a dismissal
/// (or any exit that is not a stow) lands silently.
#[test]
fn only_a_stowed_card_lands_for_the_bell() {
    let mut motion = Motion::new(&tokens(Curve::Spring, CardMotion::Fade), Anchor::TopRight);
    let t0 = Instant::now();
    let two = stack_of(&[1, 2], Pad::ZERO);
    motion.retarget(&empty(), &two, t0);
    motion.settle(at(t0, 400));
    let t1 = at(t0, 400);
    motion.set_bell(Some((200.0, -14.0)));
    motion.retarget_exits(
        &two,
        &stack_of(&[1], Pad::ZERO),
        t1,
        &[(2, Exit::Stow)],
        None,
    );
    assert!(motion.landed().is_empty(), "still in flight");
    assert!(motion.settle(at(t1, 3_000)));
    assert_eq!(motion.landed(), [2]);
    motion.clear_landed();
    assert!(motion.landed().is_empty(), "drained");
    assert!(!motion.settle(at(t1, 4_000)), "nothing lands twice");

    // Dismissed: slides out and is gone, no receipt.
    let mut motion = Motion::new(&tokens(Curve::Spring, CardMotion::Fade), Anchor::TopRight);
    motion.retarget(&empty(), &two, t0);
    motion.settle(at(t0, 400));
    motion.retarget_exits(
        &two,
        &stack_of(&[1], Pad::ZERO),
        t1,
        &[(2, Exit::Style(CardMotion::Slide))],
        None,
    );
    assert!(motion.settle(at(t1, 3_000)));
    assert!(motion.landed().is_empty());
}

/// More stows than ghosts kept: the evicted ones still land, and every
/// card is receipted once.
#[test]
fn a_burst_of_stows_receipts_every_card_once() {
    let mut motion = Motion::new(&tokens(Curve::EaseOut, CardMotion::Fade), Anchor::TopRight);
    let t0 = Instant::now();
    let ids: Vec<u32> = (1..=MAX_GHOSTS as u32 + 2).collect();
    let notes: Vec<Notification> = ids
        .iter()
        .map(|&id| note(id, &format!("Card {id}"), "Body"))
        .collect();
    let live: Vec<&Notification> = notes.iter().collect();
    let many = layout::inset(
        layout::layout(
            &live,
            &Config {
                max_visible: 16,
                ..Config::default()
            },
            &make_text(),
            13.0,
            2_000,
        ),
        Pad::ZERO,
    );
    assert_eq!(many.cards.len(), ids.len(), "every card is in the stack");
    motion.retarget(&empty(), &many, t0);
    motion.settle(at(t0, 500));
    motion.set_bell(Some((200.0, -14.0)));
    let exits: Vec<(u32, Exit)> = ids.iter().map(|id| (*id, Exit::Stow)).collect();
    motion.retarget_exits(&many, &empty(), at(t0, 600), &exits, None);
    assert!(motion.settle(at(t0, 3_000)));
    let mut landed = motion.landed().to_vec();
    landed.sort_unstable();
    assert_eq!(landed, ids, "the evicted ones were noted when they went");
}

/// A flight cut short still lands: a change of scale or a reset drops the
/// picture but keeps the receipt, or the bell would miss a card it did
/// receive.
#[test]
fn a_stow_cut_short_still_lands() {
    let t0 = Instant::now();
    let two = stack_of(&[1, 2], Pad::ZERO);
    let start_stow = |motion: &mut Motion| {
        motion.retarget(&empty(), &two, t0);
        motion.settle(at(t0, 400));
        motion.set_bell(Some((200.0, -14.0)));
        motion.retarget_exits(
            &two,
            &stack_of(&[1], Pad::ZERO),
            at(t0, 400),
            &[(2, Exit::Stow)],
            None,
        );
        assert!(motion.active(), "the stow is in flight");
        assert!(motion.landed().is_empty(), "not landed yet");
    };

    let mut scaled = Motion::new(&tokens(Curve::Spring, CardMotion::Fade), Anchor::TopRight);
    start_stow(&mut scaled);
    scaled.set_scale(scootui::density::Scale::Integer(2));
    assert_eq!(scaled.landed(), [2]);
    assert!(scaled.ghosts.is_empty());

    let mut reset = Motion::new(&tokens(Curve::Spring, CardMotion::Fade), Anchor::TopRight);
    start_stow(&mut reset);
    reset.reset();
    assert_eq!(reset.landed(), [2]);
    assert!(reset.ghosts.is_empty());
}

#[test]
fn a_stow_target_stays_inside_the_surface() {
    let card = (360.0, 100.0);
    let surface = (380.0, 300.0);
    // Above and to the right of the surface: held at the top right, the
    // shrunk card whole.
    assert_eq!(
        stow_target((500.0, -20.0), card, surface),
        (380.0 - 36.0, 10.0)
    );
    assert_eq!(stow_target((200.0, 150.0), card, surface), (200.0, 150.0));
    // A surface narrower than the shrunk card: its middle.
    assert_eq!(stow_target((500.0, -20.0), card, (40.0, 300.0)).0, 20.0);
}

/// The pill and the result card it becomes, laid out alone.
fn pill_and_card() -> (Stack, Stack) {
    let mut build = note(1, "cargo build --release", "Compiling 212 of 336");
    let layout_one = |build: &Notification| {
        layout::inset(
            layout::layout(&[build], &Config::default(), &make_text(), 13.0, 2_000),
            Pad::ZERO,
        )
    };
    build.value = Some(63);
    let pill = layout_one(&build);
    build.value = None;
    (pill, layout_one(&build))
}

/// A look whose exit is not a fade, so the pill's ghost has to ask for one.
fn sliding() -> MotionTokens {
    MotionTokens {
        exit: CardMotion::Slide,
        ..tokens(Curve::EaseOut, CardMotion::Slide)
    }
}

/// Where card `1` is seen at `now`: its input region's bounds (square
/// corners), on a surface `surface` tall.
fn seen(motion: &Motion, stack: &Stack, surface: u32, now: Instant) -> (u32, u32, u32, u32) {
    let mut rows = Vec::new();
    let shift = motion.shift(surface, stack.height);
    motion.push_input_rects(
        &stack.cards[0],
        0,
        shift,
        (stack.width, surface),
        now,
        &mut rows,
    );
    let left = rows.iter().map(|r| r.x).min().expect("seen");
    let top = rows.iter().map(|r| r.y).min().expect("seen");
    let right = rows.iter().map(|r| r.x + r.width).max().expect("seen");
    let bottom = rows.iter().map(|r| r.y + r.height).max().expect("seen");
    (left, top, right - left, bottom - top)
}

#[test]
fn a_capsule_grows_into_its_card_from_the_pills_bounds() {
    let (old, new) = pill_and_card();
    let (pill, card) = (old.cards[0].rect, new.cards[0].rect);
    assert!(
        pill.height < card.height,
        "the card is taller than its pill"
    );

    for anchor in [Anchor::TopRight, Anchor::BottomRight] {
        let bottom = anchor == Anchor::BottomRight;
        let t0 = Instant::now();
        let mut motion = Motion::new(&sliding(), anchor);
        motion.retarget(&old, &new, t0);
        let surface = new.height.max(motion.hold());
        motion.fit(surface);
        assert!(motion.moving(1), "{anchor:?}: the card is the grow");
        // The pill is a ghost, fading (not the look's exit), never hit.
        assert_eq!(
            motion.ghost_styles(),
            [Away::Style(CardMotion::Fade)],
            "{anchor:?}: a fading pill"
        );
        // The first frame is the pill's own rectangle: full width, the
        // pill's height, on the anchored edge.
        let pill_top = if bottom { surface - pill.height } else { 0 };
        assert_eq!(
            seen(&motion, &new, surface, t0),
            (pill.x, pill_top, pill.width, pill.height),
            "{anchor:?}"
        );
        let start = motion.pose(1, t0).expect("entering");
        assert_eq!((start.alpha, start.scale, start.dx), (0, 1.0, 0));
        // Halfway: still full width, taller, the same edge held.
        let (_, y, w, h) = seen(&motion, &new, surface, at(t0, 100));
        assert_eq!(w, card.width, "{anchor:?}");
        assert!(h > pill.height && h < card.height, "{anchor:?}: {h}");
        assert_eq!(
            if bottom { y + h } else { y },
            if bottom { surface } else { 0 }
        );
        let mid = motion.pose(1, at(t0, 100)).expect("still entering");
        assert!(mid.alpha > 0 && mid.alpha < 255, "{anchor:?}");
        assert!(motion.settle(at(t0, 5_000)), "{anchor:?}");
        assert!(!motion.active() && motion.pose(1, at(t0, 5_000)).is_none());
        assert!(
            motion.pool.is_empty(),
            "{anchor:?}: an idle stack holds no layers"
        );
    }
}

/// Mid-growth, the pointer lands on what is drawn: the top rows as they
/// are, the bottom rows moved up with the cut.
#[test]
fn the_pointer_maps_through_a_growth() {
    let (old, new) = pill_and_card();
    let card = &new.cards[0];
    let t0 = Instant::now();
    let mut motion = Motion::new(&sliding(), Anchor::TopRight);
    motion.retarget(&old, &new, t0);
    let now = at(t0, 100);
    let pose = motion.pose(1, now).expect("growing");
    assert!(pose.trim > 0 && pose.cap > 0);
    assert_eq!(motion.unproject(card, 20, 5, 0, now), (20, 5));
    let last = i64::from(card.rect.height - pose.trim) - 1;
    assert_eq!(
        motion.unproject(card, 20, last, 0, now),
        (20, i64::from(card.rect.height) - 1)
    );
}

/// The value returning while the card is still growing calls the growth off:
/// the capsule is drawn at rest, with nothing of the growth or the old pill's
/// ghost left.
#[test]
fn a_value_returning_mid_growth_snaps_to_the_capsule() {
    let (pill, card) = pill_and_card();
    for anchor in [Anchor::TopRight, Anchor::BottomRight] {
        let t0 = Instant::now();
        let mut motion = Motion::new(&sliding(), anchor);
        motion.retarget(&pill, &card, t0);
        motion.retarget(&card, &pill, at(t0, 60));
        assert_eq!(motion.pose(1, at(t0, 60)), None, "{anchor:?}");
        assert!(!motion.active() && motion.ghosts.is_empty(), "{anchor:?}");
        assert!(motion.pool.is_empty(), "{anchor:?}");
        assert_eq!(motion.hold(), 0);
    }
}

/// The result landing while the capsule is still entering starts the growth
/// on the anchored edge, with no leftover travel, and the pill's ghost fades
/// from as faint as the pill was.
#[test]
fn a_result_mid_entrance_grows_from_the_anchored_edge() {
    let (pill, card) = pill_and_card();
    for anchor in [Anchor::TopRight, Anchor::BottomRight] {
        let bottom = anchor == Anchor::BottomRight;
        let t0 = Instant::now();
        let mut motion = Motion::new(&sliding(), anchor);
        motion.retarget(&empty(), &pill, t0);
        let now = at(t0, 60);
        let pill_alpha = motion.pose(1, now).expect("entering").alpha;
        assert!(pill_alpha < 255);
        motion.retarget(&pill, &card, now);
        let surface = card.height.max(motion.hold());
        motion.fit(surface);
        let (_, y, w, h) = seen(&motion, &card, surface, now);
        assert_eq!(
            (w, h),
            (card.cards[0].rect.width, pill.cards[0].rect.height)
        );
        let top = if bottom { surface - h } else { 0 };
        assert_eq!(y, top, "{anchor:?}");
        let ghost = &motion.ghosts[0];
        let ghost_alpha = Pose::of(CardMotion::Fade, ghost.away0, true).alpha;
        assert!(ghost_alpha.abs_diff(pill_alpha) <= 1, "{anchor:?}");
    }
}

/// A taller result replacing the card mid-growth keeps growing on the same
/// edge: a bottom anchor must not drop it below.
#[test]
fn a_replace_mid_growth_keeps_the_anchored_edge() {
    let (pill, card) = pill_and_card();
    let note = note(
        1,
        "Build finished",
        "A much longer body that has to wrap onto a second line and then a third one",
    );
    let taller = layout::layout(&[&note], &Config::default(), &make_text(), 13.0, 2_000);
    assert!(taller.height > card.height);
    let t0 = Instant::now();
    let mut motion = Motion::new(&sliding(), Anchor::BottomRight);
    motion.retarget(&pill, &card, t0);
    let now = at(t0, 60);
    motion.retarget(&card, &taller, now);
    let surface = taller.height.max(motion.hold());
    motion.fit(surface);
    let (_, y, _, h) = seen(&motion, &taller, surface, now);
    assert_eq!(y + h, surface);
}

/// Without motion the value drop snaps: no track, no ghost, no layer.
#[test]
fn a_capsule_without_motion_snaps_to_its_card() {
    let mut build = note(1, "cargo build --release", "Compiling");
    build.value = Some(40);
    let old = layout::layout(&[&build], &Config::default(), &make_text(), 13.0, 2_000);
    build.value = None;
    let new = layout::layout(&[&build], &Config::default(), &make_text(), 13.0, 2_000);
    let mut motion = Motion::new(&MotionTokens::default(), Anchor::TopRight);
    motion.retarget(&old, &new, Instant::now());
    assert!(!motion.active());
    assert!(!motion.moving(1));
    assert!(motion.tracks.is_empty() && motion.ghosts.is_empty());
}

/// A progress update inside the capsule changes no shape: no track, no
/// ghost, so a burst of values never animates.
#[test]
fn a_progress_update_inside_the_capsule_does_not_move() {
    let mut build = note(1, "cargo build --release", "Compiling");
    build.value = Some(10);
    let old = layout::layout(&[&build], &Config::default(), &make_text(), 13.0, 2_000);
    build.value = Some(20);
    let new = layout::layout(&[&build], &Config::default(), &make_text(), 13.0, 2_000);
    let mut motion = Motion::new(&tokens(Curve::EaseOut, CardMotion::Slide), Anchor::TopRight);
    motion.retarget(&old, &new, Instant::now());
    assert!(!motion.moving(1));
    assert!(motion.ghosts.is_empty());
}

/// A card that gains a value shrinks into its capsule at rest, on either
/// anchor: it is a new shape, not a card the stack moved.
#[test]
fn a_card_gaining_a_value_snaps_to_its_capsule() {
    let mut build = note(1, "cargo build --release", "Compiling");
    let old = layout::layout(&[&build], &Config::default(), &make_text(), 13.0, 2_000);
    build.value = Some(40);
    let new = layout::layout(&[&build], &Config::default(), &make_text(), 13.0, 2_000);
    for anchor in [Anchor::TopRight, Anchor::BottomRight] {
        let mut motion = Motion::new(&tokens(Curve::EaseOut, CardMotion::Slide), anchor);
        motion.retarget(&old, &new, Instant::now());
        assert!(!motion.active(), "{anchor:?}: the capsule just appears");
        assert!(!motion.moving(1) && motion.ghosts.is_empty(), "{anchor:?}");
    }
}
