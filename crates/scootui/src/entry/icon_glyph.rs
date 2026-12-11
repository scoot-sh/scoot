//! The icon buttons' and pickers' glyphs (suspend, restart, shut down,
//! switch user, back; the chevron, check and plus): the lab's `AuthGlyph`
//! paths (`lab/src/scene/auth/icons.ts`, a 24-unit viewbox, round caps and joins) as distance fields, drawn as the
//! password field's slot glyphs are (`field_glyph`): no path parsing, no
//! raster buffer, no allocation. Each SVG arc is kept as its circle's
//! center, radius and the clockwise span it covers.

use super::field_glyph::{coverage, scale, segment};
use crate::color::Color;
use crate::paint::{Canvas, Span};

/// The lab's glyph viewbox.
const VIEW: f32 = 24.0;

/// An icon button's glyph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthIcon {
    /// A crescent moon.
    Suspend,
    /// A circular arrow.
    Restart,
    /// The power symbol.
    ShutDown,
    /// Two people.
    SwitchUser,
    /// A chevron pointing left.
    Back,
    /// A chevron pointing down: a picker that opens (the lab's `chevron`).
    Chevron,
    /// The chevron turned half a turn, pointing up: an open user menu.
    ChevronUp,
    /// A check mark: the chosen row of a picker.
    Check,
    /// A plus: the user picker's "Other…".
    Plus,
}

/// The distance from `(x, y)` to the arc of the circle about `c` with
/// radius `r` that starts at `from` degrees and runs `span` degrees
/// clockwise (angles as `atan2(dy, dx)` in the y-down viewbox).
fn arc(x: f32, y: f32, c: (f32, f32), r: f32, from: f32, span: f32) -> f32 {
    let angle = (y - c.1).atan2(x - c.0).to_degrees();
    if (angle - from).rem_euclid(360.0) <= span {
        return ((x - c.0).hypot(y - c.1) - r).abs();
    }
    let end = |deg: f32| {
        let t = deg.to_radians();
        (c.0 + r * t.cos(), c.1 + r * t.sin())
    };
    let (a, b) = (end(from), end(from + span));
    (x - a.0).hypot(y - a.1).min((x - b.0).hypot(y - b.1))
}

/// The distance from `(x, y)` to the polyline through `points`.
fn polyline(x: f32, y: f32, points: &[(f32, f32)]) -> f32 {
    points
        .windows(2)
        .map(|w| segment(x, y, w[0], w[1]))
        .fold(f32::INFINITY, f32::min)
}

impl AuthIcon {
    /// The distance from `(x, y)` (viewbox units) to the glyph's
    /// centerline.
    fn distance(self, x: f32, y: f32) -> f32 {
        match self {
            // M19.6 14.6A8 8 0 1 1 9.4 4.4a6.4 6.4 0 0 0 10.2 10.2Z
            AuthIcon::Suspend => arc(x, y, (12.053, 11.947), 8.0, 19.36, 231.27).min(arc(
                x,
                y,
                (14.5, 9.5),
                7.212,
                45.0,
                180.0,
            )),
            // M19.4 12a7.4 7.4 0 1 1-2.2-5.3, M17.6 3.2v3.9h-3.9
            AuthIcon::Restart => arc(x, y, (12.0, 11.965), 7.4, 0.27, 314.37).min(polyline(
                x,
                y,
                &[(17.6, 3.2), (17.6, 7.1), (13.7, 7.1)],
            )),
            // M12 3.6v8, M7.3 6.3a7.4 7.4 0 1 0 9.4 0
            AuthIcon::ShutDown => segment(x, y, (12.0, 3.6), (12.0, 11.6)).min(arc(
                x,
                y,
                (12.0, 12.016),
                7.4,
                309.43,
                281.14,
            )),
            // A head and shoulders, and a second behind them.
            AuthIcon::SwitchUser => {
                let head = ((x - 9.6).hypot(y - 7.8) - 3.4).abs();
                let body = arc(x, y, (9.6, 19.6), 6.2, 180.0, 180.0);
                let back_head = arc(x, y, (14.451, 7.8), 3.4, 289.75, 140.5);
                let back_body = arc(x, y, (14.423, 19.064), 6.2, 305.23, 59.72);
                head.min(body).min(back_head).min(back_body)
            }
            // M14.6 6.4 9 12l5.6 5.6
            AuthIcon::Back => polyline(x, y, &[(14.6, 6.4), (9.0, 12.0), (14.6, 17.6)]),
            // M7.5 10 12 14.5 16.5 10
            AuthIcon::Chevron => polyline(x, y, &[(7.5, 10.0), (12.0, 14.5), (16.5, 10.0)]),
            // The same, rotated 180 degrees about the viewbox's centre.
            AuthIcon::ChevronUp => polyline(x, y, &[(16.5, 14.0), (12.0, 9.5), (7.5, 14.0)]),
            // M5.6 12.6 9.8 16.8 18.4 7.6
            AuthIcon::Check => polyline(x, y, &[(5.6, 12.6), (9.8, 16.8), (18.4, 7.6)]),
            // M12 5.6v12.8, M5.6 12h12.8
            AuthIcon::Plus => segment(x, y, (12.0, 5.6), (12.0, 18.4)).min(segment(
                x,
                y,
                (5.6, 12.0),
                (18.4, 12.0),
            )),
        }
    }
}

/// Draws `icon` in `color` into the `side` x `side` square at `(x, y)`
/// (device pixels, fractional allowed, so a scaled glyph stays centred)
/// with a `stroke`-pixel line, clipped to the canvas, blended over what is
/// there at `alpha`.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_icon(
    canvas: &mut Canvas<'_>,
    icon: AuthIcon,
    x: f32,
    y: f32,
    side: f32,
    stroke: f32,
    color: Color,
    alpha: u8,
) {
    if !(side.is_finite() && x.is_finite() && y.is_finite()) || side < 1.0 {
        return;
    }
    let units = VIEW / side;
    let half = stroke / 2.0;
    let clip = Span {
        x: 0,
        width: canvas.width(),
    };
    // Every device pixel the glyph's box touches, sampled at its centre in
    // the box's own (possibly fractional) frame.
    let (left, top) = (x.floor(), y.floor());
    let cols = (x + side).ceil() - left;
    let rows = (y + side).ceil() - top;
    for row in 0..rows as u32 {
        for col in 0..cols as u32 {
            let (px, py) = (left + col as f32, top + row as f32);
            let ux = (px + 0.5 - x) * units;
            let uy = (py + 0.5 - y) * units;
            let d = icon.distance(ux, uy) / units;
            let c = scale(coverage(d, half), alpha);
            canvas.blend(px as i64, py as i64, c, color, clip);
        }
    }
}
