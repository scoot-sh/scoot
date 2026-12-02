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

/// What compositing the glow's edge strips costs on pixman, stretched (a
/// one-texel image over the whole side, bilinear) against a 1:1 blit of an
/// image as long as the side, on a 1920x1080 framebuffer: four strips the
/// size of a half-width 1080p window's sides, full damage, at reach 13 and
/// 26 (scale 1 and 2). Prototype measurement for choosing the strip shape.
#[test]
#[ignore = "prints per-frame render timings for a human; asserts nothing"]
fn glow_strip_composite_cost() {
    use smithay::backend::allocator::Fourcc;
    use smithay::backend::renderer::damage::OutputDamageTracker;
    use smithay::backend::renderer::element::Id;
    use smithay::backend::renderer::element::memory::MemoryRenderBuffer;
    use smithay::backend::renderer::pixman::PixmanRenderer;
    use smithay::backend::renderer::utils::CommitCounter;
    use smithay::backend::renderer::{Bind, Offscreen};
    use smithay::utils::{Rectangle, Transform};
    use std::time::Instant;

    use crate::compositor::decorations::GlowTile;

    let mut renderer = PixmanRenderer::new().expect("a cpu renderer");
    let mut image = renderer
        .create_buffer(Fourcc::Argb8888, (1920, 1080).into())
        .expect("an image");
    for reach in [13, 26] {
        let (w, h) = (940 * reach / 13, 1030 * reach / 13);
        let (w, h) = (w.min(1800), h.min(1000));
        let rects = [
            Rectangle::new((60, 40).into(), (w, reach).into()),
            Rectangle::new((60, 40 + reach + h).into(), (w, reach).into()),
            Rectangle::new((40, 60).into(), (reach, h).into()),
            Rectangle::new((40 + reach + w, 60).into(), (reach, h).into()),
        ];
        let pixel = [40u8, 30, 90, 120];
        let make = |size: (i32, i32)| {
            let bytes: Vec<u8> = pixel
                .iter()
                .copied()
                .cycle()
                .take((size.0 * size.1 * 4) as usize)
                .collect();
            MemoryRenderBuffer::from_slice(
                &bytes,
                Fourcc::Argb8888,
                size,
                1,
                Transform::Normal,
                None,
            )
        };
        let short: Vec<_> = rects
            .iter()
            .map(|r| {
                if r.size.h == reach {
                    make((1, reach))
                } else {
                    make((reach, 1))
                }
            })
            .collect();
        let long: Vec<_> = rects.iter().map(|r| make((r.size.w, r.size.h))).collect();
        let ids: Vec<Id> = (0..4).map(|_| Id::new()).collect();
        let none: Vec<MemoryRenderBuffer> = Vec::new();
        for (label, images, stretched) in [
            ("clear only", &none, false),
            ("stretched", &short, true),
            ("1:1 long", &long, false),
            ("clear only", &none, false),
            ("stretched", &short, true),
            ("1:1 long", &long, false),
        ] {
            let mut best = Duration::MAX;
            for _ in 0..9 {
                let mut tracker = OutputDamageTracker::new((1920, 1080), 1.0, Transform::Normal);
                let started = Instant::now();
                for _ in 0..200 {
                    let elements: Vec<GlowTile<PixmanRenderer>> = rects
                        .iter()
                        .zip(images.iter())
                        .zip(&ids)
                        .map(|((rect, image), id)| {
                            let texels = if stretched {
                                if rect.size.h == reach {
                                    (1, reach)
                                } else {
                                    (reach, 1)
                                }
                            } else {
                                (rect.size.w, rect.size.h)
                            };
                            GlowTile::new(
                                &mut renderer,
                                image,
                                texels,
                                *rect,
                                id.clone(),
                                CommitCounter::default(),
                            )
                            .expect("an import")
                        })
                        .collect();
                    let mut framebuffer = renderer.bind(&mut image).expect("a framebuffer");
                    tracker
                        .render_output(
                            &mut renderer,
                            &mut framebuffer,
                            0,
                            &elements,
                            [0.0, 0.0, 0.0, 1.0],
                        )
                        .expect("a frame");
                }
                best = best.min(started.elapsed() / 200);
            }
            println!(
                "glow strips, reach {reach}, {label}: BEST {best:?} per frame (incl. a 1080p clear)"
            );
        }
    }
}
