//! What the window edge costs per frame: afterglow's window chrome before
//! (`ring-inactive-width = 0`, the full-chroma focused ring) against after
//! (a 1 px edge of foreground at 14 % on every unfocused window,
//! `#f1efea24`, and the ring at 70 % chroma, `#e8997b`), both with the
//! 16 px radius and the 0.35 glow, three real client windows on a
//! 1920x1080 output at scale 1 and 2.
//!
//! Every frame here is a full redraw (headless renders at age 0), so the
//! two unfocused windows' edge strips, side bars and corner fringes are
//! composited whole every frame: the ceiling of the edge's cost. A
//! `--tty` frame with a real buffer age composites only what the frame's
//! damage reaches, and an idle desktop draws nothing.
//!
//! Tiers alternate within each run and the table reports min/median per
//! tier plus the paired per-run delta, like `ring_glow_cost`. Run by hand,
//! release:
//!
//! ```text
//! cargo test --release -p scoot --bin scoot window_edge_cost -- --ignored --nocapture --test-threads=1
//! ```

use std::time::Duration;

use super::{
    ROUNDED_ROUNDS, ROUNDED_RUNS, ROUNDED_WARMUP, RoundedFixture, RoundedStep, render_frames,
    run_rounded_client,
};
use crate::compositor::decorations::{Appearance, Color};
use crate::compositor::test_support::test_renderer;

fn rgba(hex: u32) -> Color {
    let byte = |shift: u32| f32::from(((hex >> shift) & 0xff) as u8) / 255.0;
    Color::new(byte(24), byte(16), byte(8), byte(0))
}

/// Afterglow's window chrome on `main` before the edge.
fn before() -> Appearance {
    Appearance {
        focus_ring_width: 2,
        focus_ring_inactive_width: Some(0),
        focus_ring_active_color: rgba(0xfd8c_60ff),
        focus_ring_inactive_color: rgba(0x2a2d_2bff),
        focus_ring_glow: 0.35,
        corner_radius: 16,
        ..Appearance::default()
    }
}

/// Afterglow's window chrome with the edge and the calmer ring.
fn after() -> Appearance {
    Appearance {
        focus_ring_inactive_width: Some(1),
        focus_ring_active_color: rgba(0xe899_7bff),
        focus_ring_inactive_color: rgba(0xf1ef_ea24),
        ..before()
    }
}

/// Three mapped clients on a 1920x1080 output at `scale`, each buffer the
/// size of its placement.
fn scene(scale: f64) -> RoundedFixture {
    let mut fixture = RoundedFixture::headless_sized(before(), 1920, 1080, scale);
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
            color: [0x1b, 0x1d, 0x1c, 0xFF],
        });
    }
    fixture
}

fn time_tier(fixture: &mut RoundedFixture, appearance: Appearance) -> Duration {
    fixture.state.appearance = appearance;
    render_frames(fixture, ROUNDED_WARMUP);
    render_frames(fixture, ROUNDED_ROUNDS)
}

#[test]
#[ignore = "prints per-frame render timings for a human; asserts nothing"]
fn window_edge_cost() {
    let renderer = test_renderer();
    for scale in [1.0, 2.0] {
        let mut fixture = scene(scale);
        let arrangement = fixture.state.world.arrange();
        assert!(
            arrangement.focused.is_some() && arrangement.placements.len() == 3,
            "one focused window and two unfocused ones, so the edge tier draws two edges"
        );
        let mut off: Vec<Duration> = Vec::new();
        let mut on: Vec<Duration> = Vec::new();
        let mut paired: Vec<f64> = Vec::new();
        for _ in 0..ROUNDED_RUNS {
            let off_total = time_tier(&mut fixture, before()) / ROUNDED_ROUNDS;
            let on_total = time_tier(&mut fixture, after()) / ROUNDED_ROUNDS;
            paired.push(on_total.as_nanos() as f64 - off_total.as_nanos() as f64);
            off.push(off_total);
            on.push(on_total);
        }
        off.sort();
        on.sort();
        paired.sort_by(|a, b| a.total_cmp(b));
        let median = |v: &[Duration]| v[v.len() / 2];
        println!(
            "window edge [{renderer}], 1920x1080 scale {scale}, 3 windows: before min/median \
             {:?}/{:?} vs edge {:?}/{:?} per frame ({ROUNDED_ROUNDS} frames x \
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
