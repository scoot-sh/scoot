//! The palette roles from the clusters, every refusing pair held to its bar.
//!
//! Each role starts from the image (a cluster's lightness, chroma and hue)
//! and is then walked in OKLCH lightness, hue and chroma kept, one
//! [`STEP`] at a time away from the background until its pairs pass. The
//! pairs are the ones `crate::contrast::check` refuses a shipped look on,
//! plus the `[state]` ladder's (the generated look writes `[state]`, every
//! default): `foreground` on the hover and pressed tints, `accent` on the
//! selected and pressed tints, each tint the foreground mixed over the
//! background at the ladder's default alpha. The pairs `check` only reports
//! (`dim`, `border`, `urgent`) are walked to their bars too, so a generated
//! look validates without warnings.

use super::cluster::Cluster;
use super::oklab::{Lch, SCALE, hue_delta, to_hex};
use crate::contrast::ratio;
use crate::ladder::{DEFAULT_HOVER, DEFAULT_PRESSED, DEFAULT_SELECTED, mix};

/// One lightness step of a walk.
pub const STEP: f64 = 0.01;
/// The most steps a walk takes (the whole lightness range).
pub const MAX_STEPS: u32 = 100;

/// A dark look's background lightness, from the image's darkest
/// substantial cluster, kept in this range.
pub const DARK_BG: (f64, f64) = (0.20, 0.30);
/// A light look's, from its lightest.
pub const LIGHT_BG: (f64, f64) = (0.93, 0.975);
/// The most chroma the neutrals (background, surface) keep: a tint of
/// the image, never a color of its own.
pub const DARK_BG_CHROMA: f64 = 0.045;
pub const LIGHT_BG_CHROMA: f64 = 0.025;

/// A cluster below this chroma has no hue worth keeping.
pub const ACCENT_SOURCE_CHROMA: f64 = 0.04;
/// The chroma an accent starts at, the source's clamped into this range:
/// vivid, never neon.
pub const ACCENT_CHROMA: (f64, f64) = (0.11, 0.22);
/// The least chroma an accent may end with after gamut mapping: an accent
/// this gray is muddy, and the candidate is skipped.
pub const ACCENT_MIN_CHROMA: f64 = 0.08;
/// Where an accent's lightness starts, the source's clamped into this.
pub const DARK_ACCENT_L: (f64, f64) = (0.70, 0.88);
pub const LIGHT_ACCENT_L: (f64, f64) = (0.40, 0.58);
/// Fallback accent hues when no cluster can be one (a gray image): the
/// image's cast first when it has one ([`FAINT_CAST`]), then blue, green,
/// red.
pub const FALLBACK_HUES: [f64; 3] = [250.0, 145.0, 25.0];
/// The least cast chroma whose hue a gray image's accent follows: a photo
/// with no vivid cluster still leans warm or cool (a dark waterfall's brown
/// rock, a fog's blue), and an accent in that lean belongs to it; a fixed
/// blue does not. Under this the lean is noise (a neon street whose
/// colors cancel out measures 0.003).
pub const FAINT_CAST: f64 = 0.006;
/// A near-gray background borrows the cast of the clusters within this
/// OKLab lightness of its own: the sky's tint for a light look over a
/// pale sky, never the trees' green below it.
pub const NEAR_L: f64 = 0.25;
pub const FALLBACK_CHROMA: f64 = 0.14;

/// Urgent's hue: red, unless the accent is red; then the nearest of these
/// at least [`URGENT_SEPARATION`] degrees from the accent.
pub const URGENT_HUES: [f64; 4] = [25.0, 5.0, 45.0, 350.0];
pub const URGENT_SEPARATION: f64 = 30.0;

/// The ladder's default tints as mix amounts out of 255, as
/// `crate::ladder` turns its alphas into bytes (rounded).
fn byte(alpha: f64) -> u8 {
    (alpha * 255.0).round().clamp(0.0, 255.0) as u8
}

/// Where the accent came from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AccentSource {
    /// The cluster at this index (into the weight-sorted clusters).
    Cluster(usize),
    /// No cluster could be one: a hue chosen for the image.
    Hue(f64),
    /// Nothing passed (unreachable for any real background, kept so the
    /// generator is total): the foreground doubles as the accent.
    Foreground,
}

/// The roles a generated look writes.
#[derive(Debug, Clone, PartialEq)]
pub struct Roles {
    pub background: String,
    pub surface: String,
    pub foreground: String,
    pub dim: String,
    pub border: String,
    pub accent: String,
    pub accent_fg: String,
    pub urgent: String,
    pub accent_source: AccentSource,
}

/// Walks `start`'s lightness `dir` (+1 lighter, -1 darker) one [`STEP`]
/// at a time until `pass` holds; the last color tried when nothing does.
pub fn walk(start: Lch, dir: f64, pass: impl Fn(&str, f64) -> bool) -> (String, bool) {
    let mut last = to_hex(start).0;
    for i in 0..=MAX_STEPS {
        let l = start.l + dir * f64::from(i) * STEP;
        if !(0.0..=1.0).contains(&l) {
            break;
        }
        let (hex, kept) = to_hex(Lch { l, ..start });
        if pass(&hex, kept) {
            return (hex, true);
        }
        last = hex;
    }
    (last, false)
}

/// The weighted mean `a`, `b` of the clusters as a hue and chroma.
pub fn cast(clusters: &[Cluster]) -> Lch {
    let mut a = 0.0;
    let mut b = 0.0;
    let mut total = 0.0;
    for c in clusters {
        let w = c.weight as f64;
        a += f64::from(c.lab[1]) * w;
        b += f64::from(c.lab[2]) * w;
        total += w;
    }
    if total <= 0.0 {
        return Lch {
            l: 0.0,
            c: 0.0,
            h: 0.0,
        };
    }
    Lch::from_lab(0.0, a / total / SCALE, b / total / SCALE)
}

/// [`cast`] over the clusters within [`NEAR_L`] of lightness `l`.
pub fn cast_near(clusters: &[Cluster], l: f64) -> Lch {
    let near: Vec<Cluster> = clusters
        .iter()
        .filter(|c| (Lch::from_quantized(c.lab).l - l).abs() <= NEAR_L)
        .cloned()
        .collect();
    cast(&near)
}

/// Picks every role. `clusters` is weight-sorted and non-empty for a real
/// image; empty, the roles still come out (from a mid gray).
pub fn roles(clusters: &[Cluster], dark: bool) -> Roles {
    let dir = if dark { 1.0 } else { -1.0 };
    let total: u64 = clusters.iter().map(|c| c.weight).sum();

    // Background: the darkest (dark) or lightest (light) cluster holding at
    // least a tenth of the weight, else the heaviest.
    // The first such cluster wins a tie (both ports scan in order).
    let mut pick: Option<&Cluster> = None;
    for c in clusters {
        if c.weight.saturating_mul(10) < total {
            continue;
        }
        let better = pick.is_none_or(|p| {
            if dark {
                c.lab[0] < p.lab[0]
            } else {
                c.lab[0] > p.lab[0]
            }
        });
        if better {
            pick = Some(c);
        }
    }
    let pick = pick.or(clusters.first());
    let base = pick.map_or(
        Lch {
            l: 0.5,
            c: 0.0,
            h: 0.0,
        },
        |c| Lch::from_quantized(c.lab),
    );
    let (range, max_c) = if dark {
        (DARK_BG, DARK_BG_CHROMA)
    } else {
        (LIGHT_BG, LIGHT_BG_CHROMA)
    };
    // A near-gray darkest (or lightest) cluster borrows the cast of the
    // clusters near it in lightness, so a night sky over black silhouettes
    // still gives a navy background, and a pale sky over green trees a
    // sky-tinted one, not a green one.
    let tone = cast(clusters);
    let near = cast_near(clusters, base.l);
    let (c, h) = if base.c >= 0.02 {
        (base.c, base.h)
    } else {
        (base.c.max(near.c * 0.5), near.h)
    };
    let bg_lch = Lch {
        l: base.l.clamp(range.0, range.1),
        c: c.min(max_c),
        h,
    };
    let background = to_hex(bg_lch).0;
    let surface_lch = Lch {
        l: (bg_lch.l + if dark { 0.045 } else { 0.025 }).clamp(0.0, 1.0),
        ..bg_lch
    };
    let surface = to_hex(surface_lch).0;

    // The ladder's tints over the background, as the bar paints them.
    let tint = |fg: &str, alpha: f64| mix(&background, fg, byte(alpha)).unwrap_or_default();

    // Foreground: near white (or near black), walked until it reads at 7:1
    // on the background and at 4.5:1 on the hover and pressed tints.
    let fg_start = Lch {
        l: if dark { 0.93 } else { 0.24 },
        c: bg_lch.c.min(0.015),
        h: bg_lch.h,
    };
    let (foreground, _) = walk(fg_start, dir, |hex, _| {
        ratio(hex, &background) >= 7.0
            && ratio(hex, &tint(hex, DEFAULT_HOVER)) >= 4.5
            && ratio(hex, &tint(hex, DEFAULT_PRESSED)) >= 4.5
    });
    let fg_lch = Lch::from_hex(&foreground);
    let selected = tint(&foreground, DEFAULT_SELECTED);
    let pressed = tint(&foreground, DEFAULT_PRESSED);

    // Dim: most of the way to the foreground, 4.5:1 on the surface.
    let dim_start = Lch {
        l: bg_lch.l + (fg_lch.l - bg_lch.l) * 0.60,
        c: (bg_lch.c * 1.2).min(0.03),
        h: bg_lch.h,
    };
    let (dim, _) = walk(dim_start, dir, |hex, _| {
        ratio(hex, &surface) >= 4.5 && ratio(hex, &background) >= 3.0
    });

    // Accent: the clusters by chroma × weight, each tried at its own hue.
    let accent_pass = |hex: &str, kept: f64| {
        kept >= ACCENT_MIN_CHROMA
            && ratio(hex, &background) >= 3.0
            && ratio(hex, &selected) >= 3.0
            && ratio(hex, &pressed) >= 3.0
    };
    let accent_l = if dark { DARK_ACCENT_L } else { LIGHT_ACCENT_L };
    let mut candidates: Vec<(usize, Lch, f64)> = clusters
        .iter()
        .enumerate()
        .map(|(i, c)| (i, Lch::from_quantized(c.lab), c.weight as f64))
        .filter(|(_, lch, _)| lch.c >= ACCENT_SOURCE_CHROMA)
        .map(|(i, lch, w)| (i, lch, lch.c * w))
        .collect();
    // Highest score first; equal scores keep cluster order.
    candidates.sort_by(|x, y| y.2.total_cmp(&x.2).then(x.0.cmp(&y.0)));
    let mut accent = None;
    for (i, lch, _) in &candidates {
        let start = Lch {
            l: lch.l.clamp(accent_l.0, accent_l.1),
            c: lch.c.clamp(ACCENT_CHROMA.0, ACCENT_CHROMA.1),
            h: lch.h,
        };
        if let (hex, true) = walk(start, dir, accent_pass) {
            accent = Some((hex, AccentSource::Cluster(*i)));
            break;
        }
    }
    if accent.is_none() {
        let hues = (tone.c >= FAINT_CAST)
            .then_some(tone.h)
            .into_iter()
            .chain(FALLBACK_HUES);
        for h in hues {
            let start = Lch {
                l: if dark { 0.75 } else { 0.50 },
                c: FALLBACK_CHROMA,
                h,
            };
            if let (hex, true) = walk(start, dir, accent_pass) {
                accent = Some((hex, AccentSource::Hue(h)));
                break;
            }
        }
    }
    let (accent, accent_source) =
        accent.unwrap_or_else(|| (foreground.clone(), AccentSource::Foreground));
    let accent_lch = Lch::from_hex(&accent);

    // Text on the accent: the background when it reads, else black or
    // white (one of the two always reaches 4.58:1).
    let order: [&str; 3] = if dark {
        [&background, "#000000", "#ffffff"]
    } else {
        [&background, "#ffffff", "#000000"]
    };
    let accent_fg = order
        .iter()
        .find(|c| ratio(c, &accent) >= 4.5)
        .map(|c| (*c).to_owned())
        .unwrap_or_else(|| {
            if ratio("#000000", &accent) >= ratio("#ffffff", &accent) {
                "#000000".to_owned()
            } else {
                "#ffffff".to_owned()
            }
        });

    // Border (the inactive ring): a muted accent between the background
    // and the foreground, 3:1 on the background.
    let border_start = Lch {
        l: bg_lch.l + (fg_lch.l - bg_lch.l) * 0.40,
        c: (accent_lch.c * 0.3).min(0.05),
        h: accent_lch.h,
    };
    let (border, _) = walk(border_start, dir, |hex, _| ratio(hex, &background) >= 3.0);

    // Urgent: red, kept apart from a red accent.
    let urgent_h = URGENT_HUES
        .iter()
        .copied()
        .find(|h| {
            accent_lch.c < ACCENT_SOURCE_CHROMA
                || hue_delta(accent_lch.h, *h).abs() >= URGENT_SEPARATION
        })
        .unwrap_or(URGENT_HUES[0]);
    let urgent_start = Lch {
        l: if dark { 0.70 } else { 0.52 },
        c: 0.17,
        h: urgent_h,
    };
    let (urgent, _) = walk(urgent_start, dir, |hex, _| ratio(hex, &background) >= 3.0);

    Roles {
        background,
        surface,
        foreground,
        dim,
        border,
        accent,
        accent_fg,
        urgent,
        accent_source,
    }
}
