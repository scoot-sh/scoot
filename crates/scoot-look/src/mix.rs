//! Mixing two colors in OKLab: what a look change's cross-fade shows at
//! each step, in the compositor's window chrome and the bar's palette.
//!
//! OKLab rather than sRGB because a straight sRGB mix of two saturated
//! colors dips through a dull, darker middle (an amber accent fading to a
//! blue one passes through gray-brown), while OKLab's lightness and
//! chroma move evenly, so the middle of the fade reads as a color of its
//! own. `L`, `a` and `b` lerp straight, and so does the alpha.
//!
//! # Ink
//!
//! A straight mix fails between looks of opposite polarity: the paper (the
//! background) and the ink on it (text, a ring) pass through the same
//! mid-gray together, and the ink vanishes mid-way (afterglow to linen at
//! the midpoint is about 1:1). So a color whose OKLab lightness moves
//! against the background's by more than [`INK_FLIP`] (both moving that
//! far, in opposite directions: [`is_ink`]) is not mixed: each step it is
//! whichever of its two ends reads better on the background mixed so far
//! ([`mix_on`]). Inks flip where the paper is near mid-gray, where either
//! end still holds about 3.5 to 4.6:1. The design lab's transition player
//! (`lab/src/transition/chrome.ts`) applies the same rule with the same
//! threshold, so the two agree.
//!
//! A [`Mixable`] converts its color once, when a fade starts; a frame pays
//! only the way back (one matrix, three cubes, three `powf`), with no
//! allocation. Both ends are exact: at `t <= 0` the mix is `from` and at
//! `t >= 1` it is `to`, bit for bit as given, so a fade lands on the color
//! a snap would have set.

use crate::from_image::oklab::{linear_to_oklab, oklab_to_linear};

#[cfg(test)]
mod tests;

/// A color ready to mix: its straight sRGB channels and alpha as given
/// (each `0.0..=1.0`), and its OKLab coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mixable {
    srgb: [f64; 3],
    alpha: f64,
    lab: [f64; 3],
}

impl Mixable {
    /// From straight sRGB channels and an alpha, each `0.0..=1.0` (clamped;
    /// NaN is `0`).
    pub fn from_srgb(rgb: [f64; 3], alpha: f64) -> Self {
        let srgb = rgb.map(unit);
        let [r, g, b] = srgb.map(decode);
        Self {
            srgb,
            alpha: unit(alpha),
            lab: linear_to_oklab(r, g, b),
        }
    }

    /// From sRGB bytes and an alpha byte.
    pub fn from_srgb8(rgb: [u8; 3], alpha: u8) -> Self {
        Self::from_srgb(rgb.map(|v| f64::from(v) / 255.0), f64::from(alpha) / 255.0)
    }

    /// The color as given: straight sRGB channels, then the alpha.
    pub fn srgb(&self) -> [f64; 4] {
        let [r, g, b] = self.srgb;
        [r, g, b, self.alpha]
    }

    /// Its OKLab lightness, `0` black to `1` white.
    pub fn lightness(&self) -> f64 {
        self.lab[0]
    }
}

/// How far, in OKLab lightness, a color and the background under it must
/// each move, in opposite directions, for the color to count as ink.
pub const INK_FLIP: f64 = 0.3;

/// Whether a color going `from` to `to` is ink on a background going
/// `paper_from` to `paper_to` (see the module doc).
pub fn is_ink(from: &Mixable, to: &Mixable, paper_from: &Mixable, paper_to: &Mixable) -> bool {
    let ink = to.lightness() - from.lightness();
    let paper = paper_to.lightness() - paper_from.lightness();
    ink.abs() > INK_FLIP && paper.abs() > INK_FLIP && ink.signum() != paper.signum()
}

/// [`mix`] for a color drawn on a background that fades too: an `ink`
/// ([`is_ink`]) is whichever end has more contrast on `paper` (the
/// background mixed so far, straight sRGB; a tie goes to `to`), anything
/// else is mixed. Both ends stay exact.
pub fn mix_on(from: &Mixable, to: &Mixable, t: f64, ink: bool, paper: [f64; 3]) -> [f64; 4] {
    let t = unit(t);
    if !ink || t <= 0.0 || t >= 1.0 {
        return mix(from, to, t);
    }
    let [r, g, b, _] = from.srgb();
    let [tr, tg, tb, _] = to.srgb();
    if contrast([tr, tg, tb], paper) >= contrast([r, g, b], paper) {
        to.srgb()
    } else {
        from.srgb()
    }
}

/// The WCAG contrast ratio of two sRGB colors (straight channels, `0..=1`):
/// `1` identical, `21` black on white.
pub fn contrast(a: [f64; 3], b: [f64; 3]) -> f64 {
    let luminance = |[r, g, b]: [f64; 3]| {
        0.2126 * decode(unit(r)) + 0.7152 * decode(unit(g)) + 0.0722 * decode(unit(b))
    };
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// `from` mixed toward `to` by `t` (`0` is `from`, `1` is `to`; clamped,
/// NaN is `0`) in OKLab, as straight sRGB channels and an alpha, each
/// `0.0..=1.0`.
pub fn mix(from: &Mixable, to: &Mixable, t: f64) -> [f64; 4] {
    let t = unit(t);
    if t <= 0.0 {
        return from.srgb();
    }
    if t >= 1.0 {
        return to.srgb();
    }
    let lerp = |a: f64, b: f64| a + (b - a) * t;
    let [l, a, b] = [0, 1, 2].map(|i| lerp(from.lab[i], to.lab[i]));
    let [r, g, b] = oklab_to_linear(l, a, b).map(encode);
    [r, g, b, lerp(from.alpha, to.alpha)]
}

/// [`mix`] as sRGB bytes and an alpha byte, rounded to nearest.
pub fn mix8(from: &Mixable, to: &Mixable, t: f64) -> [u8; 4] {
    mix(from, to, t).map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8)
}

/// `v` clamped to `0.0..=1.0`, NaN to `0`.
fn unit(v: f64) -> f64 {
    if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) }
}

/// One sRGB channel (`0.0..=1.0`) to linear light.
fn decode(v: f64) -> f64 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Linear light to one sRGB channel, clamped into gamut (a mix of two
/// in-gamut colors can land a hair outside it).
fn encode(v: f64) -> f64 {
    let v = unit(v);
    if v <= 0.003_130_8 {
        12.92 * v
    } else {
        (1.055 * v.powf(1.0 / 2.4) - 0.055).clamp(0.0, 1.0)
    }
}
