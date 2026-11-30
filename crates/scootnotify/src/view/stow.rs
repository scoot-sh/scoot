//! Where the bar's bell is from the card stack's surface: the point an
//! expired card is stowed toward ([`super::motion::Exit::Stow`]).
//!
//! The bar reports its bell in the compositor's global logical pixels
//! (its `layout` reply, read by the feed). The stack is a layer surface
//! anchored to a corner of the usable area, so its place on the output
//! follows from the output's size, the anchor, the margins and its own
//! size. The point is that of the bell's center, in the surface's logical
//! pixels from its top-left corner. Both are known only on one output: the
//! one the stack is told to use, or the only one there is. Anywhere else
//! (a compositor-chosen output among several, a bar on the other edge, an
//! older bar that does not report the output's size) there is no point,
//! and the card glides up instead.

use crate::config::Anchor;
use crate::feed::BellSpot;

#[cfg(test)]
mod tests;

/// Where the stack is.
#[derive(Debug, Clone, Copy)]
pub struct Placement<'a> {
    /// The output the stack is told to use, if any.
    pub output: Option<&'a str>,
    /// Whether the compositor has exactly one output.
    pub one_output: bool,
    pub anchor: Anchor,
    /// The surface's margins: top, right, bottom, left.
    pub margin: [u32; 4],
    /// The surface's logical size.
    pub surface: (u32, u32),
}

/// The bell's center in the surface's logical pixels, or `None` where it
/// cannot be known (see the module docs).
pub fn bell_point(spots: &[BellSpot], at: &Placement<'_>) -> Option<(f32, f32)> {
    let spot = match at.output {
        Some(name) => spots
            .iter()
            .find(|spot| spot.output.as_deref() == Some(name))?,
        None if at.one_output && spots.len() == 1 => spots.first()?,
        None => return None,
    };
    let (width, height) = spot.size?;
    let (width, height) = (f64::from(width), f64::from(height));
    let (ox, oy) = (f64::from(spot.origin.0), f64::from(spot.origin.1));
    let (_, bar_y, _, bar_h) = spot.bar;
    let bar_top = f64::from(bar_y) - oy;
    let bar_bottom = bar_top + f64::from(bar_h);
    // The bar's edge, from where it sits on the output.
    let bar_at_top = bar_top + f64::from(bar_h) / 2.0 < height / 2.0;
    let stack_at_top = matches!(at.anchor, Anchor::TopLeft | Anchor::TopRight);
    if bar_at_top != stack_at_top {
        return None;
    }
    let right = matches!(at.anchor, Anchor::TopRight | Anchor::BottomRight);
    let [top, margin_right, bottom, margin_left] = at.margin.map(f64::from);
    let (surface_w, surface_h) = (f64::from(at.surface.0), f64::from(at.surface.1));
    let left = if right {
        width - margin_right - surface_w
    } else {
        margin_left
    };
    // The usable area starts past the bar's exclusive zone.
    let surface_top = if stack_at_top {
        bar_bottom + top
    } else {
        bar_top - bottom - surface_h
    };
    let (bx, by, bw, bh) = spot.bell;
    let bell_x = f64::from(bx) - ox + f64::from(bw) / 2.0;
    let bell_y = f64::from(by) - oy + f64::from(bh) / 2.0;
    let point = (bell_x - left, bell_y - surface_top);
    // A bell outside the output is a stale or hostile report: no point.
    if !(point.0.is_finite() && point.1.is_finite())
        || bell_x < 0.0
        || bell_x > width
        || bell_y < 0.0
        || bell_y > height
    {
        return None;
    }
    Some((point.0 as f32, point.1 as f32))
}
