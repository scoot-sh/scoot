//! The shape gate's micro-bench: the repaint path of
//! [`super::bench::opacity_repaint_cost`], timed for `bar.shape` and
//! `bar.chrome` on the built-in default bar's style (radius 14, opacity
//! 0.86, the `soft` shadow a look like afterglow adds) at 1x and 2x:
//! `span` against three capsules (three fills, three shadows), one
//! capsule, chips, and the two shadowless rows. A measurement, not a check
//! (`#[ignore]`):
//!
//! ```sh
//! taskset -c 2 cargo test -p scootbar --release --bin scootbar -- --ignored --nocapture shape_repaint
//! ```

use std::time::{Duration, Instant};

use super::bench::{Rig, median_and_p5};
use crate::density::Scale;
use crate::render::{BarShape, Chrome, Record};
use scootui::effects::{FillStyle, ShadowStyle};

/// (label, shape, chrome, shadow). Every module of the rig sits at its
/// capsule's end, inside a corner square: with a shadow a capsule's tick
/// repaints its slice over the shadow cut to it; the shadowless rows time
/// the slice without one.
const COMBOS: &[(&str, BarShape, Chrome, ShadowStyle)] = &[
    ("span", BarShape::Span, Chrome::None, ShadowStyle::Soft),
    (
        "islands",
        BarShape::Islands,
        Chrome::None,
        ShadowStyle::Soft,
    ),
    ("island", BarShape::Island, Chrome::None, ShadowStyle::Soft),
    (
        "span-chips",
        BarShape::Span,
        Chrome::Chips,
        ShadowStyle::Soft,
    ),
    (
        "islands-chips",
        BarShape::Islands,
        Chrome::Chips,
        ShadowStyle::Soft,
    ),
    (
        "span-separators",
        BarShape::Span,
        Chrome::Separators,
        ShadowStyle::Soft,
    ),
    (
        "span-noshadow",
        BarShape::Span,
        Chrome::None,
        ShadowStyle::None,
    ),
    (
        "islands-noshadow",
        BarShape::Islands,
        Chrome::None,
        ShadowStyle::None,
    ),
];

#[test]
#[ignore = "a measurement: run it with --ignored only"]
fn shape_repaint_cost() {
    struct Cell {
        rig: Rig,
        pixels: Vec<u8>,
        span: Record,
        tick: bool,
    }
    let iters = 400usize;
    let per_round = 20usize;
    let rounds = iters / per_round;
    let passes = 3u32;
    println!("scenario scale combo surface-px median-us p5-us (best of {passes} passes)");
    for scale in [Scale::Integer(1), Scale::Integer(2)] {
        let tag = if scale == Scale::Integer(1) {
            "1x"
        } else {
            "2x"
        };
        let mut full_best = vec![None::<(Duration, Duration)>; COMBOS.len()];
        let mut span_best = vec![None::<(Duration, Duration)>; COMBOS.len()];
        let mut sizes = vec![0u64; COMBOS.len()];
        for _ in 0..passes {
            let mut cells: Vec<Cell> = COMBOS
                .iter()
                .enumerate()
                .map(|(slot, &(_, shape, chrome, shadow))| {
                    let mut rig = Rig::with_depth(scale, shadow, FillStyle::Solid);
                    rig.style.radius = 14;
                    rig.style.opacity = 219;
                    rig.style.shape = shape;
                    rig.style.chrome = chrome;
                    rig.update();
                    let (dw, dh) = rig.device;
                    sizes[slot] = u64::from(dw) * u64::from(dh);
                    let mut pixels = vec![0xaa; dw as usize * dh as usize * 4];
                    for _ in 0..5 {
                        rig.paint(&mut pixels, &mut Record::new(rig.placed.len()));
                    }
                    let mut span = Record::new(rig.placed.len());
                    rig.paint(&mut pixels, &mut span);
                    let mut tick = false;
                    for _ in 0..5 {
                        tick = !tick;
                        rig.tick(if tick { "12:35" } else { "12:34" });
                        rig.paint(&mut pixels, &mut span);
                    }
                    Cell {
                        rig,
                        pixels,
                        span,
                        tick,
                    }
                })
                .collect();
            let mut full: Vec<Vec<Duration>> =
                COMBOS.iter().map(|_| Vec::with_capacity(iters)).collect();
            let mut span: Vec<Vec<Duration>> =
                COMBOS.iter().map(|_| Vec::with_capacity(iters)).collect();
            for round in 0..rounds {
                for slot in 0..COMBOS.len() {
                    // Interleaved, the first rotating: a frequency swing
                    // lands on every combo alike.
                    let slot = (slot + round) % COMBOS.len();
                    let cell = &mut cells[slot];
                    for _ in 0..per_round {
                        let mut record = Record::new(cell.rig.placed.len());
                        let start = Instant::now();
                        cell.rig.paint(&mut cell.pixels, &mut record);
                        full[slot].push(start.elapsed());
                    }
                    for _ in 0..per_round {
                        cell.tick = !cell.tick;
                        cell.rig.tick(if cell.tick { "12:35" } else { "12:34" });
                        let start = Instant::now();
                        cell.rig.paint(&mut cell.pixels, &mut cell.span);
                        span[slot].push(start.elapsed());
                    }
                }
            }
            for slot in 0..COMBOS.len() {
                let f = median_and_p5(&mut full[slot]);
                let t = median_and_p5(&mut span[slot]);
                full_best[slot] =
                    Some(full_best[slot].map_or(f, |(m, p)| (m.min(f.0), p.min(f.1))));
                span_best[slot] =
                    Some(span_best[slot].map_or(t, |(m, p)| (m.min(t.0), p.min(t.1))));
            }
        }
        for (slot, &(label, ..)) in COMBOS.iter().enumerate() {
            for (kind, best) in [("full", full_best[slot]), ("tick", span_best[slot])] {
                let (median, p5) = best.expect("measured");
                println!(
                    "{kind} {tag} {label} {} {:.1} {:.1}",
                    sizes[slot],
                    median.as_secs_f64() * 1e6,
                    p5.as_secs_f64() * 1e6,
                );
            }
        }
    }
}
