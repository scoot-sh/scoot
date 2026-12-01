//! Where the panel opens across its edge: under the bar's bell.
//!
//! The bar reports its bell in the compositor's global logical pixels (its
//! `layout` reply, read by the feed, [`crate::feed::BellSpot`]). The panel is
//! anchored to its edge and one side; [`side_margin`] gives the distance
//! from that side that centers it under the bell on the panel's output,
//! held at least the configured margin from either side of the output.
//! A click on the bell says where it is itself ([`BellAt`]), and that
//! wins until the bar reports again.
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

/// Where a click on the bell says it is: its center from its output's
/// left edge, and the output's width, logical pixels (`msg center
/// --bell CENTER,WIDTH`, which the bar's bell passes). A click comes from
/// the bar's own edge, so no edge is checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BellAt {
    pub center: u32,
    pub width: u32,
}

impl BellAt {
    /// `CENTER,WIDTH`, a center no further than the width, which is not 0.
    pub fn parse(value: &str) -> Option<Self> {
        let (center, width) = value.split_once(',')?;
        Self::new(center.trim().parse().ok()?, width.trim().parse().ok()?)
    }

    /// A center no further than a width that is not 0.
    pub fn new(center: u32, width: u32) -> Option<Self> {
        (width > 0 && center <= width).then_some(Self { center, width })
    }
}

/// The variable the bar's bell sets on `msg center toggle`: `CENTER,WIDTH`
/// as for `--bell`, which wins over it. A variable rather than only the
/// flag, so a bar newer than this CLI never has its click refused.
pub const BELL_ENV: &str = "SCOOTNOTIFY_BELL";

impl BellAt {
    /// [`BELL_ENV`]'s value: `None` when it is unset, not UTF-8 or not
    /// `CENTER,WIDTH` (a stale or mistyped hint only costs asking the
    /// bar, so it is never an error).
    pub fn from_env(value: Option<&std::ffi::OsStr>) -> Option<Self> {
        Self::parse(value?.to_str()?)
    }
}

/// The distance from the panel's side that centers it under the bell a
/// click reported ([`BellAt`]), or none (an output too narrow to move on).
pub fn side_margin_at(bell: BellAt, at: &Place<'_>) -> Option<u32> {
    under(i64::from(bell.center), i64::from(bell.width), at)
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
    under(center, out_w, at)
}

/// The side distance that centers the panel on `center` of an `out_w`-wide
/// output, held the margin from both sides; none when it cannot move.
fn under(center: i64, out_w: i64, at: &Place<'_>) -> Option<u32> {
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
