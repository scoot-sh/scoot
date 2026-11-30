//! Where the panel opens across its edge: under the bar's bell.
//!
//! The bar reports its bell in the compositor's global logical pixels (its
//! `layout` reply, read by the feed, [`crate::feed::BellSpot`]). The panel is
//! anchored to its edge and one side; [`side_margin`] gives the distance
//! from that side that centers it under the bell on the panel's output,
//! held at least the configured margin from either side of the output.
//! When there is no bell to open from (no bar, a bar without the bell
//! module, the bell on another output or on the other edge, an older bar
//! that does not report the output's size, another compositor) it says
//! none, and the panel sits in its configured corner. Pure: no I/O.

use crate::config::{Edge, Side};
use crate::feed::BellSpot;

#[cfg(test)]
mod tests;

/// Where the panel is.
#[derive(Debug, Clone, Copy)]
pub struct Place<'a> {
    /// The output the panel is on (the one asked for, else the one it
    /// entered), if known.
    pub output: Option<&'a str>,
    /// Whether the compositor has exactly one output.
    pub one_output: bool,
    pub edge: Edge,
    pub side: Side,
    /// The configured margin: the panel never sits nearer an output's side.
    pub margin: u32,
    /// The panel's own width (its shadow's room not included).
    pub width: u32,
}

/// The distance from the panel's side that centers it under the bell, or
/// none (see the module docs).
pub fn side_margin(spots: &[BellSpot], at: &Place<'_>) -> Option<u32> {
    let spot = match at.output {
        Some(name) => spots
            .iter()
            .find(|spot| spot.output.as_deref() == Some(name))?,
        None if at.one_output && spots.len() == 1 => spots.first()?,
        None => return None,
    };
    let (out_w, out_h) = spot.size?;
    let (out_w, out_h) = (i64::from(out_w), i64::from(out_h));
    let (ox, oy) = (i64::from(spot.origin.0), i64::from(spot.origin.1));
    // The bar's edge, from where it sits on the output: a bell on the
    // other edge is not the one this panel slides out under.
    let (_, bar_y, _, bar_h) = spot.bar;
    let bar_mid = i64::from(bar_y) - oy + i64::from(bar_h) / 2;
    let bar_at_top = bar_mid * 2 < out_h;
    if bar_at_top != matches!(at.edge, Edge::Top) {
        return None;
    }
    let (bx, _, bw, _) = spot.bell;
    let center = i64::from(bx) - ox + i64::from(bw) / 2;
    // A bell off its output is a stale or hostile report.
    if !(0..=out_w).contains(&center) {
        return None;
    }
    let margin = i64::from(at.margin);
    let width = i64::from(at.width);
    let room = out_w - 2 * margin - width;
    if room < 0 {
        // Too narrow to move: the configured corner.
        return None;
    }
    let left = (center - width / 2).clamp(margin, margin + room);
    let side = match at.side {
        Side::Left => left,
        Side::Right => out_w - left - width,
    };
    u32::try_from(side).ok()
}
