//! What the focused ring's glow (`[appearance] focus_ring_glow`,
//! `decorations/glow.rs`) costs per frame: the shipped looks' shape (a
//! 16 px radius, a 2 px focused ring, no inactive ring) on a 1920x1080
//! output at scale 1 and 2, three real client windows, glow off against
//! glow 0.35 (the shipped looks' value).
//!
//! Every frame here is a full redraw (headless renders at age 0), so the
//! glow's eight tiles are composited whole every frame: the ceiling of its
//! cost. A `--tty` frame with a real buffer age composites only what the
//! frame's damage reaches.
//!
//! Tiers alternate within each run and the table reports min/median per
//! tier plus the paired per-run delta, like `rounded_corners_cost`. Run by
//! hand, release:
//!
//! ```text
//! cargo test --release -p scoot --bin scoot ring_glow_cost -- --ignored --nocapture --test-threads=1
//! ```

use std::time::Duration;

use super::{
    ROUNDED_ROUNDS, ROUNDED_RUNS, ROUNDED_WARMUP, RoundedFixture, RoundedStep, render_frames,
    run_rounded_client,
};
use crate::compositor::decorations::Appearance;
use crate::compositor::test_support::test_renderer;

/// The shipped looks' window shape (afterglow: `radius = 16`,
/// `ring-width = 2`, `ring-inactive-width = 0`).
fn appearance() -> Appearance {
    Appearance {
        focus_ring_width: 2,
        focus_ring_inactive_width: Some(0),
        corner_radius: 16,
        ..Appearance::default()
    }
}

/// Three mapped clients on a 1920x1080 output at `scale`, each buffer the
/// size of its placement.
fn scene(scale: f64) -> RoundedFixture {
    let mut fixture = RoundedFixture::headless_sized(appearance(), 1920, 1080, scale);
    fixture.spawn(run_rounded_client);
    for _ in 0..3 {
        fixture.run(RoundedStep::Map);
    }
    let arrangement = fixture.state.world.arrange();
    assert_eq!(arrangement.placements.len(), 3, "every client is placed");
    for (index, placement) in arrangement.placements.iter().enumerate() {
        fixture.run(RoundedStep::Attach {
            index,
            w: placement.rect.w,
            h: placement.rect.h,
            color: [0x30, 0x30, 0x30, 0xFF],
        });
    }
    fixture
}

fn time_tier(fixture: &mut RoundedFixture, glow: f32) -> Duration {
    fixture.state.appearance.focus_ring_glow = glow;
    render_frames(fixture, ROUNDED_WARMUP);
    render_frames(fixture, ROUNDED_ROUNDS)
}

#[test]
#[ignore = "prints per-frame render timings for a human; asserts nothing"]
fn ring_glow_cost() {
    let renderer = test_renderer();
    for scale in [1.0, 2.0] {
        let mut fixture = scene(scale);
        assert!(
            fixture.state.world.arrange().focused.is_some(),
            "a window is focused, so the glow tier draws one"
        );
        let mut off: Vec<Duration> = Vec::new();
        let mut on: Vec<Duration> = Vec::new();
        let mut paired: Vec<f64> = Vec::new();
        for _ in 0..ROUNDED_RUNS {
            let off_total = time_tier(&mut fixture, 0.0) / ROUNDED_ROUNDS;
            let on_total = time_tier(&mut fixture, 0.35) / ROUNDED_ROUNDS;
            paired.push(on_total.as_nanos() as f64 - off_total.as_nanos() as f64);
            off.push(off_total);
            on.push(on_total);
        }
        off.sort();
        on.sort();
        paired.sort_by(|a, b| a.total_cmp(b));
        let median = |v: &[Duration]| v[v.len() / 2];
        println!(
            "ring glow [{renderer}], 1920x1080 scale {scale}, 3 windows: glow off min/median \
             {:?}/{:?} vs glow 0.35 {:?}/{:?} per frame ({ROUNDED_ROUNDS} frames x \
             {ROUNDED_RUNS} alternating runs); paired delta min/median/max \
             {:.1}/{:.1}/{:.1} us",
            off[0],
            median(&off),
            on[0],
            median(&on),
            paired[0] / 1000.0,
            paired[paired.len() / 2] / 1000.0,
            paired[paired.len() - 1] / 1000.0,
        );
    }
}
