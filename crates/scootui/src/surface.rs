//! The surface language every floating surface shares: the bar's popups,
//! the notification cards and center, the launcher, and the pickers and
//! toasts that come later. One set of tokens instead of per-component
//! numbers, so the desktop reads as one family out of the box.
//!
//! What lives here:
//!
//! - **The gap**: [`GAP`], the one space the whole desktop is laid out
//!   on (windows, the bar's inset, the notification stack's inset).
//! - **Spacing**: one [`STEP`] of 8 logical pixels. A surface read in a
//!   glance from the corner of the eye (a card, the center) pads by two
//!   ([`PAD`]); a compact surface (a bar popup, the dmenu panel) by one
//!   ([`PAD_COMPACT`]).
//! - **Radii**: the surface's own radius is the look's (`radius`), else
//!   [`RADIUS`]. Inside it, rows and focus fills take [`ROW_RADIUS`],
//!   buttons [`CONTROL_RADIUS`], each never past the surface's own; a
//!   shape nested `inset` pixels inside another takes [`inner_radius`].
//! - **The hover lift and the state ladder**: a hovered or keyboard-cursor
//!   row is the ladder's `hover` step over what it sits on
//!   ([`crate::theme::StateColors`]); a whole surface under the pointer
//!   (a card) lifts half a step ([`lift`]).
//! - **Depth**: the shadow presets are [`crate::effects::ShadowStyle`]
//!   (one definition for every app); the look picks one.
//! - **App identity**: the app's color washed across a surface's left
//!   ([`WASH_ALPHA`], fading to nothing [`WASH_REACH_PCT`] across, with
//!   [`wash_at`] for the strength at a point): a notification card, a
//!   center group, the launcher's selected row.
//! - **The frosted backdrop** ([`FROSTED`]): the blur and tint a surface
//!   frosts with when the look turns `backdrop = "frosted"` on without
//!   numbers of its own. The blur path is [`crate::frost`] (behind the
//!   `frost` feature): scootbg's small copy of the wallpaper, blurred once
//!   per change, under the surface's fill at the tint.
//!
//! - **The lock screen and the greeter** ([`auth`]): the password field,
//!   buttons, focus ring, avatars, clock and power row on top of this
//!   language.
//!
//! The design lab mirrors these numbers in `lab/src/tokens/surface.ts`,
//! and `lab/tests/surface.test.ts` reads this file to keep the two equal.

use crate::color::Color;
use crate::theme::StateColors;

pub mod auth;

#[cfg(test)]
mod tests;

/// The desktop's one gap, in logical pixels: between windows, from the
/// screen's edges to the windows, under the bar, and the bar's and the
/// notification stack's inset from the screen's edges. scoot-core's default
/// layout gap (`[layout] gap`), which a test pins equal. A bar or a
/// notification daemon set to follow the gap asks the compositor for its
/// real one and falls back to this only when there is no answer.
pub const GAP: u32 = 12;
/// The spacing step, in logical pixels.
pub const STEP: u32 = 8;
/// A floating surface's content pad, in logical pixels: two steps.
pub const PAD: u32 = 16;
/// A compact surface's content pad, in logical pixels: one step.
pub const PAD_COMPACT: u32 = 8;
/// A surface's corner radius when the look names none, in logical pixels.
pub const RADIUS: u32 = 8;
/// A row's or a focus fill's corner radius inside a surface, in logical
/// pixels (never past the surface's own).
pub const ROW_RADIUS: u32 = 8;
/// How far a row's fill reaches past the content it holds on each side,
/// in logical pixels.
pub const ROW_INSET: u32 = 6;
/// A button's corner radius, in logical pixels (never past the surface's
/// own).
pub const CONTROL_RADIUS: u32 = 7;

/// How much of an app's color washes a surface's left edge, out of 255.
/// Faint enough for many apps at once; says whose surface it is before
/// the tile is read.
pub const WASH_ALPHA: u8 = 56;
/// How far across the surface the wash reaches, in percent of its width.
pub const WASH_REACH_PCT: u32 = 58;

/// The wash's strength `x` pixels into a surface `width` wide: the linear
/// fade [`Canvas::fill_rounded_hfade`](crate::paint::Canvas::fill_rounded_hfade)
/// paints with [`wash_reach`].
pub fn wash_at(x: u32, width: u32) -> u8 {
    let reach = wash_reach(width).max(1);
    (u32::from(WASH_ALPHA) * reach.saturating_sub(x) / reach) as u8
}

/// How far the wash reaches into a surface `width` wide, in its pixels.
pub fn wash_reach(width: u32) -> u32 {
    // `width` is a surface's, far under u32::MAX / 100; saturate anyway.
    width.saturating_mul(WASH_REACH_PCT) / 100
}

/// The radius of a shape `inset` pixels inside one rounded by `outer`, so
/// the two curves run parallel (concentric corners).
pub fn inner_radius(outer: u32, inset: u32) -> u32 {
    outer.saturating_sub(inset)
}

/// A surface's fill under the pointer: half the ladder's `hover` step of
/// `ink` (the look's foreground) over `fill`. A whole card lifts this
/// much; a row inside a surface takes the full `hover` step.
pub fn lift(fill: Color, ink: Color, state: &StateColors) -> Color {
    fill.mix(ink, state.hover.alpha / 2)
}

/// A frosted backdrop: the wallpaper behind a surface, blurred, under the
/// surface's fill at `tint`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Backdrop {
    /// The blur radius, in logical pixels.
    pub blur: u32,
    /// The surface fill's alpha over the blurred backdrop, out of 255.
    pub tint: u8,
}

/// The frosted backdrop's default: a 30 px blur (the Gaussian's deviation,
/// in logical pixels) under the fill at 80 %, what `backdrop-blur` and
/// `backdrop-tint` take when a look leaves them unset.
pub const FROSTED: Backdrop = Backdrop {
    blur: 30,
    tint: 204,
};
