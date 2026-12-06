//! The password field's slot glyphs (Caps Lock ⇪, the padlock, the
//! failure mark) and the busy arc, drawn as round-capped strokes from
//! their distance fields: the lab's `AuthGlyph` paths (a 24-unit viewbox,
//! `stroke-linecap` and `stroke-linejoin` round, the stroke a width in
//! pixels times the text scale whatever the glyph's size) and its
//! `Spinner`, with
//! no path parsing, no raster buffer and no allocation. A pixel's
//! coverage is how far its center sits inside half the stroke, clamped to
//! one pixel, as the canvas's corners are.

use crate::color::Color;
use crate::paint::{Canvas, Span};

/// The lab's glyph viewbox.
const VIEW: f32 = 24.0;

/// Which glyph the trailing slot shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Glyph {
    /// ⇪, Caps Lock (stroke 1.6 px).
    Caps,
    /// A padlock, the lockout (stroke 1.6 px).
    Lock,
    /// A ring with "!", the failure (stroke 1.7 px).
    Alert,
}

impl Glyph {
    /// The lab's stroke width, in pixels at scale 1 (`AuthGlyph`'s
    /// `stroke`, which it keeps at that many pixels times the text scale
    /// at any size).
    fn stroke(self) -> f32 {
        match self {
            Glyph::Alert => 1.7,
            Glyph::Caps | Glyph::Lock => 1.6,
        }
    }

    /// The distance from `(x, y)` (viewbox units) to the glyph's
    /// centerline.
    fn distance(self, x: f32, y: f32) -> f32 {
        match self {
            Glyph::Caps => {
                // M12 4.2 19.6 12.3H15.4V15.6H8.6V12.3H4.4Z, M8.6 19.4H15.4
                const ARROW: [(f32, f32); 7] = [
                    (12.0, 4.2),
                    (19.6, 12.3),
                    (15.4, 12.3),
                    (15.4, 15.6),
                    (8.6, 15.6),
                    (8.6, 12.3),
                    (4.4, 12.3),
                ];
                let mut d = segment(x, y, (8.6, 19.4), (15.4, 19.4));
                let mut from = ARROW[ARROW.len() - 1];
                for to in ARROW {
                    d = d.min(segment(x, y, from, to));
                    from = to;
                }
                d
            }
            Glyph::Lock => {
                // The shackle: two posts and the upper half of a 4.4 circle
                // about (12, 8); the body: a 13.2 x 9.2 box with 1-unit
                // corners.
                let posts = segment(x, y, (7.6, 10.6), (7.6, 8.0)).min(segment(
                    x,
                    y,
                    (16.4, 10.6),
                    (16.4, 8.0),
                ));
                let arc = if y <= 8.0 {
                    ((x - 12.0).hypot(y - 8.0) - 4.4).abs()
                } else {
                    f32::INFINITY
                };
                let body = rounded_box(x, y, (12.0, 15.2), (6.6, 4.6), 1.0).abs();
                posts.min(arc).min(body)
            }
            Glyph::Alert => {
                let ring = ((x - 12.0).hypot(y - 12.0) - 8.4).abs();
                ring.min(segment(x, y, (12.0, 7.8), (12.0, 12.9)))
                    .min(segment(x, y, (12.0, 16.1), (12.0, 16.3)))
            }
        }
    }
}

/// The distance from `(x, y)` to the segment `a`..`b`.
pub(super) fn segment(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((x - a.0) * dx + (y - a.1) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (x - a.0 - t * dx).hypot(y - a.1 - t * dy)
}

/// The signed distance from `(x, y)` to a box centered at `c` with half
/// sizes `half` and corners of `r` (negative inside).
fn rounded_box(x: f32, y: f32, c: (f32, f32), half: (f32, f32), r: f32) -> f32 {
    let qx = (x - c.0).abs() - half.0 + r;
    let qy = (y - c.1).abs() - half.1 + r;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// A stroke's coverage, 0 to 255, at distance `d` from its centerline,
/// `half` its half-width (both in pixels).
pub(super) fn coverage(d: f32, half: f32) -> u8 {
    ((half - d + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Draws `glyph` in `color` into the `side` x `side` square at `(x, y)`
/// at scale `at` (the field's: device pixels per logical pixel times the
/// text scale), clipped to the canvas, blended over what is there at
/// `alpha`.
pub(super) fn draw_glyph(
    canvas: &mut Canvas<'_>,
    glyph: Glyph,
    x: i64,
    y: i64,
    (side, at): (u32, f32),
    color: Color,
    alpha: u8,
) {
    if side == 0 {
        return;
    }
    let units = VIEW / side as f32;
    let half = glyph.stroke() * at / 2.0;
    let clip = Span {
        x: 0,
        width: canvas.width(),
    };
    for row in 0..side {
        for col in 0..side {
            let ux = (col as f32 + 0.5) * units;
            let uy = (row as f32 + 0.5) * units;
            let d = glyph.distance(ux, uy) / units;
            let c = scale(coverage(d, half), alpha);
            canvas.blend(x + i64::from(col), y + i64::from(row), c, color, clip);
        }
    }
}

/// Draws the busy arc into the `side` x `side` square at `(x, y)`: the
/// lab's `Spinner`, a `stroke`-wide arc of `sweep_deg` degrees on the
/// circle of radius `(side − stroke) / 2`, round-capped, starting at the
/// top and turned clockwise by `turn_deg`.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_arc(
    canvas: &mut Canvas<'_>,
    x: i64,
    y: i64,
    side: u32,
    stroke: u32,
    sweep_deg: u32,
    turn_deg: f32,
    color: Color,
) {
    if side == 0 || stroke == 0 || stroke >= side {
        return;
    }
    let c = side as f32 / 2.0;
    let r = (side - stroke) as f32 / 2.0;
    let half = stroke as f32 / 2.0;
    let sweep = (sweep_deg.min(360) as f32).to_radians();
    let turn = turn_deg.rem_euclid(360.0).to_radians();
    // The arc's two ends, for the round caps.
    let end = |angle: f32| (c + r * angle.sin(), c - r * angle.cos());
    let (start, stop) = (end(turn), end(turn + sweep));
    let clip = Span {
        x: 0,
        width: canvas.width(),
    };
    for row in 0..side {
        for col in 0..side {
            let (px, py) = (col as f32 + 0.5, row as f32 + 0.5);
            // Clockwise from the top, as SVG's rotate(-90) stroke runs.
            let angle = ((px - c).atan2(c - py) - turn).rem_euclid(std::f32::consts::TAU);
            let d = if angle <= sweep {
                ((px - c).hypot(py - c) - r).abs()
            } else {
                (px - start.0)
                    .hypot(py - start.1)
                    .min((px - stop.0).hypot(py - stop.1))
            };
            canvas.blend(
                x + i64::from(col),
                y + i64::from(row),
                coverage(d, half),
                color,
                clip,
            );
        }
    }
}

/// `coverage` times `alpha`, both out of 255.
pub(super) fn scale(coverage: u8, alpha: u8) -> u8 {
    ((u32::from(coverage) * u32::from(alpha) + 127) / 255) as u8
}

/// Draws a filled circle of radius `r` centered on `center` (pixel
/// coordinates: the pixel `(x, y)` spans `x..x + 1`), its coverage times
/// `alpha` and times `fade(px)` (0 to 255, per pixel column: the
/// overflowed dots' leading fade). A dot at full size is the box of its
/// diameter from a whole pixel; a scaled one stays centered in it.
pub(super) fn draw_disc(
    canvas: &mut Canvas<'_>,
    (cx, cy): (f32, f32),
    r: f32,
    color: Color,
    alpha: u8,
    fade: impl Fn(i64) -> u8,
) {
    if r.is_nan() || r <= 0.0 || !cx.is_finite() || !cy.is_finite() {
        return;
    }
    let clip = Span {
        x: 0,
        width: canvas.width(),
    };
    let (x0, x1) = ((cx - r).floor() as i64, (cx + r).ceil() as i64);
    let (y0, y1) = ((cy - r).floor() as i64, (cy + r).ceil() as i64);
    for py in y0..y1 {
        for px in x0..x1 {
            let d = (px as f32 + 0.5 - cx).hypot(py as f32 + 0.5 - cy);
            let cov = ((r - d + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
            let c = scale(scale(cov, alpha), fade(px));
            canvas.blend(px, py, c, color, clip);
        }
    }
}
