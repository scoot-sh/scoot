//! `[appearance] focus_ring_glow` on real frames: a live `State`, two
//! mapped client windows, read back from the framebuffer under whichever
//! renderer the suite runs on (`SCOOT_TEST_RENDERER=gpu` for GLES), so the
//! stretched edge strips are checked on both tiers.
//!
//! The model is written out here rather than imported: the glow's share at
//! a pixel center `d` pixels past the window's edge is a smoothstep across
//! 24 px centered 1 px out (`decorations/glow.rs`), times 0.55 and the
//! strength, of the focused ring's premultiplied color, over the frame's
//! background.

use scoot_ipc::{Action, Horizontal, Request, Response};

use super::*;
use crate::compositor::decorations::Color;

const RING: i32 = 3;
const RADIUS: i32 = 10;

fn appearance(glow: f32) -> Appearance {
    Appearance {
        corner_radius: RADIUS,
        focus_ring_width: RING,
        focus_ring_inactive_width: Some(0),
        focus_ring_glow: glow,
        ..Appearance::default()
    }
}

fn fixture(glow: f32) -> Fixture {
    let mut fixture = Harness::headless(appearance(glow), CANVAS);
    fixture.spawn(run_client);
    fixture.run(Step::Window { color: WINDOW_BGRA });
    fixture.run(Step::Window { color: WINDOW_BGRA });
    fixture
}

/// `(rect, is_focused)` for both windows, left to right.
fn windows(fixture: &mut Fixture) -> [(Rect, bool); 2] {
    fixture.settle();
    let arrangement = fixture.state.world.arrange();
    let mut windows: Vec<(Rect, bool)> = arrangement
        .placements
        .iter()
        .map(|p| (p.rect, arrangement.focused == Some(p.id)))
        .collect();
    windows.sort_by_key(|(rect, _)| rect.x);
    windows.try_into().expect("two windows")
}

/// The color as the framebuffer holds it: premultiplied BGRA bytes.
fn bgra(color: Color) -> [u8; 4] {
    color.to_argb8888()
}

/// The frame's background as the renderer cleared it (pixman truncates the
/// float clear color where `to_argb8888` rounds): the output's bottom-left
/// pixel, in the gap under the strip and far from any glow.
fn background(pixels: &[u8]) -> [u8; 4] {
    pixel(pixels, CANVAS, 0, CANVAS - 1)
}

/// What the frame shows `step` pixels past the focused window's edge, on a
/// straight side, over `background`.
fn model(step: i32, glow: f32, background: [u8; 4]) -> [u8; 4] {
    model_at(step, glow, background, 1.0)
}

/// [`model`] at an output `scale`: `step` physical pixels out, the spread
/// and blur scaled with the output.
fn model_at(step: i32, glow: f32, background: [u8; 4], scale: f64) -> [u8; 4] {
    let distance = f64::from(step) + 0.5;
    let x = ((distance - scale + 12.0 * scale) / (24.0 * scale)).clamp(0.0, 1.0);
    let share = 0.55 * f64::from(glow) * (1.0 - x * x * (3.0 - 2.0 * x));
    let tile = bgra(Appearance::default().focus_ring_active_color)
        .map(|c| (f64::from(c) * share).round() as u8);
    over(tile, background)
}

#[test]
fn the_focused_window_glows_into_the_gap_and_the_other_does_not() {
    let mut fixture = fixture(1.0);
    let [(left, left_focused), (right, right_focused)] = windows(&mut fixture);
    assert!(
        right_focused && !left_focused,
        "the newest window is focused"
    );
    let pixels = fixture.render();
    let background = background(&pixels);
    let my = right.y + right.h / 2;
    // The focused window's right side, out to the output's edge (the reach
    // past it is clipped), and its top: the model, step by step.
    for step in RING..(CANVAS - (right.x + right.w)).min(13) {
        assert_near(
            &pixels,
            right.x + right.w + step,
            my,
            model(step, 1.0, background),
            &format!("right side, {step} px out"),
        );
    }
    let mx = right.x + right.w / 2;
    for step in RING..right.y.min(13) {
        assert_near(
            &pixels,
            mx,
            right.y - 1 - step,
            model(step, 1.0, background),
            &format!("top side, {step} px out"),
        );
    }
    // Lit next to the ring: the glow is really there.
    assert_ne!(
        pixel(&pixels, CANVAS, right.x + right.w + RING, my),
        background
    );
    // The unfocused window has no ring and no glow: its outer side is the
    // plain background right up to its edge.
    for step in 0..left.x {
        assert_eq!(
            pixel(&pixels, CANVAS, left.x - 1 - step, my),
            background,
            "left of the unfocused window, {step} px out"
        );
    }
    // The glow never draws over a window: the unfocused neighbor's body,
    // right next to the gap, is its own color.
    assert_eq!(
        pixel(&pixels, CANVAS, left.x + left.w - 1, my),
        WINDOW_BGRA,
        "the neighbor's edge"
    );
}

#[test]
fn the_glow_follows_focus() {
    let mut fixture = fixture(0.6);
    let [(left, _), (right, _)] = windows(&mut fixture);
    let response = fixture
        .state
        .handle_request(Request::Action(Action::FocusColumn {
            direction: Horizontal::Left,
        }));
    assert!(matches!(response, Response::Ok { .. }), "{response:?}");
    let [(_, left_focused), _] = windows(&mut fixture);
    assert!(left_focused);
    let pixels = fixture.render();
    let background = background(&pixels);
    let my = left.y + left.h / 2;
    // The newly focused window glows on its outer side...
    for step in RING..left.x.min(13) {
        assert_near(
            &pixels,
            left.x - 1 - step,
            my,
            model(step, 0.6, background),
            &format!("left of the focused window, {step} px out"),
        );
    }
    // ...and the old one's outer side is background again.
    for step in 0..(CANVAS - (right.x + right.w)) {
        assert_eq!(
            pixel(&pixels, CANVAS, right.x + right.w + step, my),
            background,
            "right of the unfocused window, {step} px out"
        );
    }
}

#[test]
fn no_glow_leaves_the_frame_as_it_was() {
    let mut with = fixture(0.0);
    let pixels = with.render();
    let [_, (right, _)] = windows(&mut with);
    let background = background(&pixels);
    let my = right.y + right.h / 2;
    for step in RING..(CANVAS - (right.x + right.w)) {
        assert_eq!(
            pixel(&pixels, CANVAS, right.x + right.w + step, my),
            background,
            "{step} px out with the glow off"
        );
    }
}

#[test]
fn the_glow_reaches_twice_as_far_at_scale_two() {
    let mut fixture = Harness::headless_scaled(appearance(1.0), CANVAS, 2.0);
    fixture.spawn(run_client);
    fixture.run(Step::Window { color: WINDOW_BGRA });
    fixture.run(Step::Window { color: WINDOW_BGRA });
    let [_, (right, right_focused)] = windows(&mut fixture);
    assert!(right_focused);
    let pixels = fixture.render();
    let background = background(&pixels);
    // Physical pixels: the window's edge, the ring and the reach all double.
    let edge = (right.x + right.w) * 2;
    let my = (right.y + right.h / 2) * 2;
    for step in 2 * RING..(CANVAS - edge).min(26) {
        assert_near(
            &pixels,
            edge + step,
            my,
            model_at(step, 1.0, background, 2.0),
            &format!("right side at scale 2, {step} px out"),
        );
    }
    // Still lit 20 physical pixels out, where scale 1 is all but dark.
    assert_ne!(pixel(&pixels, CANVAS, edge + 20, my), background);
}
