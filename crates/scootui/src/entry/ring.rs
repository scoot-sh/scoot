//! The focus ring every auth control shares (the lab's `FocusRing`):
//! [`RING`]'s 2 px of the ring's tone at a 2 px offset outside the
//! control, the control's own fill in the gap, and a 1 px `background`
//! halo at 60 % outside it, so it holds 3:1 over any wallpaper. 3 px under
//! high contrast. Each layer is a stroke on the control's box grown by its
//! outer reach, with the control's radius plus that reach: concentric, as
//! the lab's box-shadow spreads are.
//!
//! Buttons and icon buttons draw it only after keyboard navigation
//! ([`AuthChain::ring_on`](super::AuthChain::ring_on)); the password field
//! draws it, faded in and out ([`FocusRing::paint_faded`]), whenever it is
//! active.

use super::field::FieldStyle;
use super::field_glyph::scale as scale_alpha;
use super::maths::grow;
use crate::color::Color;
use crate::paint::Canvas;
use crate::region::Rect;
use crate::surface::auth::{RING, RING_WIDTH_HIGH_CONTRAST};

/// A scale clamped to what the auth widgets draw at: 1 to 4 device pixels
/// per logical pixel (times the text scale), 1 when not finite.
pub(super) fn clamp_scale(scale: f32) -> f32 {
    if scale.is_finite() {
        scale.clamp(1.0, 4.0)
    } else {
        1.0
    }
}

/// `n` logical pixels at `scale`, rounded.
pub(super) fn px(n: u32, scale: f32) -> u32 {
    (n as f32 * scale).round() as u32
}

/// The ring's tone and the gap's fill for one control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusRing {
    /// The ring itself: `accent`, or `urgent` / `dim` on the field.
    pub tone: Color,
    /// The control's own fill, shown in the gap between it and the ring.
    pub gap: Color,
    /// The gap's alpha: opaque on a button (the lab's solid), the frosted
    /// tint on the field.
    pub gap_alpha: u8,
}

impl FocusRing {
    /// How far the ring and its halo reach past the control's edge at
    /// `scale`, in device pixels: the widest (high contrast) ring, so a
    /// damage rect holds either.
    pub fn reach(scale: f32) -> u32 {
        let scale = clamp_scale(scale);
        px(RING.offset, scale)
            + px(RING_WIDTH_HIGH_CONTRAST.max(RING.width), scale)
            + px(RING.halo, scale)
    }

    /// Draws the ring around `control` (rounded by `radius`), in `style`'s
    /// `background` halo and its high-contrast width, at `scale`. Clipped
    /// to the canvas; allocates nothing. [`Self::paint_faded`] at 255.
    ///
    /// Place `control` at least [`Self::reach`] from the canvas's top and
    /// left edges, as every auth layout does: nearer, each layer's box
    /// stops at the edge and that side of the ring flattens instead of
    /// clipping. Past the right and bottom edges it clips cleanly.
    pub fn paint(
        &self,
        canvas: &mut Canvas<'_>,
        control: Rect,
        radius: u32,
        style: &FieldStyle,
        scale: f32,
    ) {
        self.paint_faded(canvas, control, radius, style, scale, 255);
    }

    /// [`Self::paint`] with every layer's alpha scaled by `fade` (0 to
    /// 255): the password field's ring as it fades in and out. 0 draws
    /// nothing.
    pub fn paint_faded(
        &self,
        canvas: &mut Canvas<'_>,
        control: Rect,
        radius: u32,
        style: &FieldStyle,
        scale: f32,
        fade: u8,
    ) {
        if fade == 0 {
            return;
        }
        let scale = clamp_scale(scale);
        let width = px(
            if style.high_contrast {
                RING_WIDTH_HIGH_CONTRAST
            } else {
                RING.width
            },
            scale,
        );
        let (offset, halo) = (px(RING.offset, scale), px(RING.halo, scale));
        let gap = grow(control, offset);
        let gap_alpha = scale_alpha(self.gap_alpha, fade);
        canvas.stroke_rounded(gap, radius + offset, offset, self.gap, gap_alpha);
        let ring = grow(control, offset + width);
        canvas.stroke_rounded(ring, radius + offset + width, width, self.tone, fade);
        let outer = grow(control, offset + width + halo);
        canvas.stroke_rounded(
            outer,
            radius + offset + width + halo,
            halo,
            style.background,
            scale_alpha(RING.halo_alpha, fade),
        );
    }
}
