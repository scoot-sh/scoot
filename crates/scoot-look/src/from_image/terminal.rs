//! The sixteen terminal colors, harmonized toward the image's hues.
//!
//! The six hued slots (red, green, yellow, blue, magenta, cyan) start at
//! fixed OKLCH hues ([`HUES`]). A slot moves toward the nearest hue the
//! image holds (a cluster with chroma), when one lies within [`PULL`]
//! degrees, by at most [`BUDGET`] degrees: the palette leans toward the
//! picture, red stays red. Then, while two slots of the same row (normal
//! or bright) land within [`MIN_DELTA_E`] (OKLab ΔE) of each other, both
//! give back half their shift, down to none: the base hues, at least 55
//! degrees apart. Every hued color is walked to 3:1 on the background
//! first, so the distance is measured on the colors written.
//!
//! The neutral slots follow base16's terminal order, as `import-base16`
//! maps it: 0 the background lifted, 7 `dim`, 8 between the two, 15 the
//! foreground.

use super::cluster::Cluster;
use super::oklab::{Lch, delta_e, hue_delta, to_hex, wrap_hue};
use super::palette::{ACCENT_SOURCE_CHROMA, Roles, walk};
use crate::contrast::ratio;

/// Red, green, yellow, blue, magenta, cyan: ANSI slots 1 to 6 (and 9 to 14).
pub const HUES: [f64; 6] = [25.0, 145.0, 90.0, 255.0, 330.0, 200.0];
/// An image hue this close (degrees) pulls a slot.
pub const PULL: f64 = 50.0;
/// The most a slot's hue moves (degrees).
pub const BUDGET: f64 = 15.0;
/// The least OKLab distance between two hued slots of the same row.
pub const MIN_DELTA_E: f64 = 0.07;
/// Rounds of halving at most: 15° reaches 0 in six.
const ROUNDS: usize = 8;

fn hued(h: f64, bright: bool, dark: bool, background: &str) -> String {
    let start = match (dark, bright) {
        (true, false) => Lch {
            l: 0.72,
            c: 0.13,
            h,
        },
        (true, true) => Lch {
            l: 0.80,
            c: 0.14,
            h,
        },
        (false, false) => Lch {
            l: 0.52,
            c: 0.13,
            h,
        },
        (false, true) => Lch {
            l: 0.46,
            c: 0.14,
            h,
        },
    };
    let dir = if dark { 1.0 } else { -1.0 };
    walk(start, dir, |hex, _| ratio(hex, background) >= 3.0).0
}

/// How far slot hue `base` moves toward the image's nearest hue.
fn shift(base: f64, image_hues: &[(f64, u64)]) -> f64 {
    // The nearest hue; a tie goes to the heavier cluster, then the first.
    let mut best: Option<(f64, u64)> = None;
    for &(h, w) in image_hues {
        let d = hue_delta(base, h);
        let better =
            best.is_none_or(|(bd, bw)| d.abs() < bd.abs() || (d.abs() == bd.abs() && w > bw));
        if better {
            best = Some((d, w));
        }
    }
    match best {
        Some((d, _)) if d.abs() <= PULL => d.clamp(-BUDGET, BUDGET),
        _ => 0.0,
    }
}

/// The sixteen colors, ANSI order (foot's `regular0-7`, then `bright0-7`).
pub fn colors(clusters: &[Cluster], roles: &Roles, dark: bool) -> [String; 16] {
    let image_hues: Vec<(f64, u64)> = clusters
        .iter()
        .map(|c| (Lch::from_quantized(c.lab), c.weight))
        .filter(|(lch, _)| lch.c >= ACCENT_SOURCE_CHROMA)
        .map(|(lch, w)| (lch.h, w))
        .collect();
    let mut shifts = HUES.map(|base| shift(base, &image_hues));
    let place = |shifts: &[f64; 6]| {
        let mut rows: [[String; 6]; 2] = Default::default();
        for (i, (base, s)) in HUES.iter().zip(shifts).enumerate() {
            let h = wrap_hue(base + s);
            rows[0][i] = hued(h, false, dark, &roles.background);
            rows[1][i] = hued(h, true, dark, &roles.background);
        }
        rows
    };
    let mut rows = place(&shifts);
    for _ in 0..ROUNDS {
        let mut close = [false; 6];
        for row in &rows {
            for i in 0..6 {
                for j in i + 1..6 {
                    if delta_e(&row[i], &row[j]) < MIN_DELTA_E {
                        close[i] = true;
                        close[j] = true;
                    }
                }
            }
        }
        let movable = (0..6).any(|i| close[i] && shifts[i] != 0.0);
        if !movable {
            break;
        }
        for (s, &c) in shifts.iter_mut().zip(&close) {
            if c {
                *s = if s.abs() <= 1.0 { 0.0 } else { *s / 2.0 };
            }
        }
        rows = place(&shifts);
    }
    let [normal, bright] = rows;
    let bg = Lch::from_hex(&roles.background);
    let fg = Lch::from_hex(&roles.foreground);
    let dir = if dark { 1.0 } else { -1.0 };
    let black = to_hex(Lch {
        l: (bg.l + dir * 0.07).clamp(0.0, 1.0),
        ..bg
    })
    .0;
    let gray = walk(
        Lch {
            l: bg.l + (fg.l - bg.l) * 0.45,
            ..bg
        },
        dir,
        |hex, _| ratio(hex, &roles.background) >= 3.0,
    )
    .0;
    let mut out: [String; 16] = Default::default();
    out[0] = black;
    out[7] = roles.dim.clone();
    out[8] = gray;
    out[15] = roles.foreground.clone();
    for (i, (n, b)) in normal.into_iter().zip(bright).enumerate() {
        out[1 + i] = n;
        out[9 + i] = b;
    }
    out
}
