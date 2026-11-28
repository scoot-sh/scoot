//! sRGB, OKLab and OKLCH (Björn Ottosson's OKLab), written so the design
//! lab's port (`lab/src/tokens/from-image.ts`) computes the same numbers.
//!
//! Every expression here has a twin in that file, with the same operations
//! in the same order: `h * PI / 180.0` rather than `to_radians` (which
//! multiplies by a different rounded constant), `(x + 0.5).floor()` rather
//! than `round` (JavaScript rounds a negative half the other way). Pixel
//! colors are quantized to integers on the way in ([`quantize`]), so the
//! clustering after it is exact integer arithmetic in both languages and a
//! last-bit difference between two `cbrt` implementations cannot reach it.

use std::f64::consts::PI;

/// The integer scale of a quantized OKLab component: `L` 0 to 10000, `a`
/// and `b` about -4000 to 4000.
pub const SCALE: f64 = 10000.0;

/// `(x + 0.5).floor()`: rounds half up, as JavaScript's `Math.round` does.
pub fn round_half_up(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// One sRGB byte to linear light.
pub fn srgb_to_linear(byte: u8) -> f64 {
    let v = f64::from(byte) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Linear light (clamped to 0..1) to the nearest sRGB byte.
pub fn linear_to_srgb_byte(v: f64) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let encoded = if v <= 0.0031308 {
        12.92 * v
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    // `encoded` is 0..=1 up to rounding, so the cast is in range; the clamp
    // makes that hold for the last bit too.
    round_half_up(encoded * 255.0).clamp(0.0, 255.0) as u8
}

/// Linear sRGB to OKLab `[L, a, b]`.
pub fn linear_to_oklab(r: f64, g: f64, b: f64) -> [f64; 3] {
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    [
        0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
    ]
}

/// OKLab to linear sRGB (possibly out of gamut).
pub fn oklab_to_linear(l: f64, a: f64, b: f64) -> [f64; 3] {
    let l_ = l + 0.3963377774 * a + 0.2158037573 * b;
    let m_ = l - 0.1055613458 * a - 0.0638541728 * b;
    let s_ = l - 0.0894841775 * a - 1.291485548 * b;
    let (l3, m3, s3) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    [
        4.0767416621 * l3 - 3.3077115913 * m3 + 0.2309699292 * s3,
        -1.2684380046 * l3 + 2.6097574011 * m3 - 0.3413193965 * s3,
        -0.0041960863 * l3 - 0.7034186147 * m3 + 1.707614701 * s3,
    ]
}

/// An sRGB pixel to quantized OKLab: each component times [`SCALE`],
/// rounded half up. `L` lands in 0..=10000.
pub fn quantize(r: u8, g: u8, b: u8) -> [i32; 3] {
    let lab = linear_to_oklab(srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b));
    // |a|, |b| < 1 and 0 <= L <= 1 for any sRGB color, so each product
    // fits an i32 with room to spare.
    lab.map(|v| round_half_up(v * SCALE) as i32)
}

/// A color in OKLCH: lightness 0..1, chroma 0.., hue in degrees 0..360.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lch {
    pub l: f64,
    pub c: f64,
    pub h: f64,
}

impl Lch {
    /// From a quantized OKLab triple.
    pub fn from_quantized(q: [i32; 3]) -> Self {
        let (l, a, b) = (
            f64::from(q[0]) / SCALE,
            f64::from(q[1]) / SCALE,
            f64::from(q[2]) / SCALE,
        );
        Self::from_lab(l, a, b)
    }

    pub fn from_lab(l: f64, a: f64, b: f64) -> Self {
        let c = (a * a + b * b).sqrt();
        let mut h = b.atan2(a) * 180.0 / PI;
        if h < 0.0 {
            h += 360.0;
        }
        Self { l, c, h }
    }

    /// From `#rrggbb` (a malformed color reads as black: every caller
    /// passes colors this module wrote).
    pub fn from_hex(hex: &str) -> Self {
        let [r, g, b] = crate::ladder::rgb(hex).unwrap_or([0, 0, 0]);
        let lab = linear_to_oklab(srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b));
        Self::from_lab(lab[0], lab[1], lab[2])
    }
}

fn in_gamut(rgb: [f64; 3]) -> bool {
    rgb.iter().all(|v| (-1e-9..=1.0 + 1e-9).contains(v))
}

/// The color as `#rrggbb`, gamut-mapped by lowering chroma at fixed
/// lightness and hue (24 bisection steps), plus the chroma it kept.
pub fn to_hex(lch: Lch) -> (String, f64) {
    let l = lch.l.clamp(0.0, 1.0);
    let c = lch.c.max(0.0);
    let rad = lch.h * PI / 180.0;
    let (ca, sa) = (rad.cos(), rad.sin());
    let at = |chroma: f64| oklab_to_linear(l, chroma * ca, chroma * sa);
    let mut kept = c;
    let mut rgb = at(c);
    if !in_gamut(rgb) {
        let (mut lo, mut hi) = (0.0, c);
        for _ in 0..24 {
            let mid = (lo + hi) / 2.0;
            if in_gamut(at(mid)) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        kept = lo;
        rgb = at(lo);
    }
    let [r, g, b] = rgb.map(linear_to_srgb_byte);
    (format!("#{r:02x}{g:02x}{b:02x}"), kept)
}

/// The shortest signed angle from `from` to `to`, in degrees (-180..180].
pub fn hue_delta(from: f64, to: f64) -> f64 {
    let d = (to - from) % 360.0;
    if d > 180.0 {
        d - 360.0
    } else if d <= -180.0 {
        d + 360.0
    } else {
        d
    }
}

/// A hue wrapped into 0..360.
pub fn wrap_hue(h: f64) -> f64 {
    let w = h % 360.0;
    if w < 0.0 { w + 360.0 } else { w }
}

/// Euclidean OKLab distance between two `#rrggbb` colors (ΔEok).
pub fn delta_e(x: &str, y: &str) -> f64 {
    let lab = |hex: &str| {
        let [r, g, b] = crate::ladder::rgb(hex).unwrap_or([0, 0, 0]);
        linear_to_oklab(srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b))
    };
    let (p, q) = (lab(x), lab(y));
    let (dl, da, db) = (p[0] - q[0], p[1] - q[1], p[2] - q[2]);
    (dl * dl + da * da + db * db).sqrt()
}
