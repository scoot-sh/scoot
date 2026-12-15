//! What window shadows (`[appearance] window_shadow`,
//! `decorations/shadow.rs`) cost per frame: the shipped looks' shape (a
//! 16 px radius, a 2 px focused ring, no inactive ring) on a 1920x1080
//! output at scale 1 and 2, three real client windows, shadow `none`
//! against `soft` (the shipped looks' value) and `deep` (the heaviest).
//!
//! Three scenes per tier, each one frame per step:
//!
//! - **steady**: nothing changes between frames.
//! - **focus**: `FocusColumn` left and right on alternate frames, so the
//!   glow color, ring and focus move every frame.
//! - **scroll**: `ScrollViewToColumn` 0 and 2 on alternate frames, so the
//!   strip and every shadow move every frame.
//!
//! Every frame here is a full redraw (headless renders at age 0), so the
//! shadows' tiles are composited whole every frame: the ceiling of their
//! cost. A `--tty` frame with a real buffer age composites only what the
//! frame's damage reaches (`decorations/shadow_damage.rs` checks that
//! damage on pixman).
//!
//! Tiers alternate within each run and the table reports min/median per
//! tier, like `ring_glow_cost`. Run by hand, release:
//!
//! ```text
//! cargo test --release -p scoot --bin scoot window_shadow_cost -- --ignored --nocapture --test-threads=1
//! ```

use std::time::{Duration, Instant};

use scoot_core::{Action, Horizontal};

use super::{
    ROUNDED_ROUNDS, ROUNDED_RUNS, ROUNDED_WARMUP, RoundedFixture, RoundedStep, render_frames,
    run_rounded_client,
};
use crate::compositor::decorations::{Appearance, WindowShadow};
use crate::compositor::test_support::test_renderer;

/// The shipped looks' window shape (afterglow: `radius = 16`,
/// `ring-width = 2`, `ring-inactive-width = 0`, glow 0.35).
fn appearance() -> Appearance {
    Appearance {
        focus_ring_width: 2,
        focus_ring_inactive_width: Some(0),
        focus_ring_glow: 0.35,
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

#[derive(Clone, Copy)]
enum Motion {
    Steady,
    Focus,
    Scroll,
}

impl Motion {
    fn name(self) -> &'static str {
        match self {
            Self::Steady => "steady",
            Self::Focus => "focus",
            Self::Scroll => "scroll",
        }
    }
}

/// `rounds` frames, each after one step of `motion`.
fn frames(fixture: &mut RoundedFixture, motion: Motion, rounds: u32) -> Duration {
    if let Motion::Steady = motion {
        return render_frames(fixture, rounds);
    }
    let started = Instant::now();
    for i in 0..rounds {
        let action = match motion {
            Motion::Focus if i % 2 == 0 => Action::FocusColumn(Horizontal::Left),
            Motion::Focus => Action::FocusColumn(Horizontal::Right),
            _ => Action::ScrollViewToColumn(if i % 2 == 0 { 0 } else { 2 }),
        };
        fixture.state.act(action);
        fixture.state.request_render();
        fixture.state.render();
    }
    started.elapsed()
}

fn time_tier(fixture: &mut RoundedFixture, shadow: WindowShadow, motion: Motion) -> Duration {
    fixture.state.appearance.window_shadow = shadow;
    frames(fixture, motion, ROUNDED_WARMUP);
    frames(fixture, motion, ROUNDED_ROUNDS) / ROUNDED_ROUNDS
}

#[test]
#[ignore = "prints per-frame render timings for a human; asserts nothing"]
fn window_shadow_cost() {
    let renderer = test_renderer();
    let tiers = [WindowShadow::None, WindowShadow::Soft, WindowShadow::Deep];
    for scale in [1.0, 2.0] {
        let mut fixture = scene(scale);
        for motion in [Motion::Steady, Motion::Focus, Motion::Scroll] {
            let mut runs: [Vec<Duration>; 3] = Default::default();
            for _ in 0..ROUNDED_RUNS {
                for (tier, shadow) in tiers.iter().enumerate() {
                    runs[tier].push(time_tier(&mut fixture, *shadow, motion));
                }
            }
            let line: Vec<String> = tiers
                .iter()
                .zip(runs.iter_mut())
                .map(|(shadow, times)| {
                    times.sort();
                    format!(
                        "{} {:?}/{:?}",
                        shadow.name(),
                        times[0],
                        times[times.len() / 2]
                    )
                })
                .collect();
            println!(
                "window shadow [{renderer}], 1920x1080 scale {scale}, 3 windows, {}: min/median \
                 per frame {} ({ROUNDED_ROUNDS} frames x {ROUNDED_RUNS} alternating runs)",
                motion.name(),
                line.join(", "),
            );
        }
    }
}
