//! The focused window's ring in its app's color: `[appearance]
//! focus_ring_app_tint` turns the active ring color's OKLCH hue toward the
//! window's app hue (`scoot_look::app_color`, the hue its notification
//! cards, launcher tile and bar title dot carry), at the active color's own
//! lightness and chroma. Settled once per frame by
//! [`super::Decorations::refresh_focus_tint`], recomputed only when its
//! inputs change.

use scoot_core::WindowId;

use super::{Appearance, Color};

#[cfg(test)]
mod tests;

/// What a settled focus tint was computed from: any change recomputes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct FocusTintKey {
    pub(super) window: WindowId,
    /// The app id's hash: compared every frame without keeping (or
    /// allocating) a copy of the string.
    app: u64,
    base: [u8; 4],
    tint: u32,
}

/// A settled focus tint: `color` is `None` when the app id has no app
/// color (empty), so the ring keeps the plain active color.
#[derive(Debug, Clone, Copy)]
pub(super) struct FocusTint {
    pub(super) key: FocusTintKey,
    pub(super) color: Option<Color>,
}

impl FocusTintKey {
    pub(super) fn new(window: WindowId, app_id: &str, appearance: &Appearance) -> Self {
        Self {
            window,
            app: tint_hash(app_id),
            base: appearance.focus_ring_active_color.to_argb8888(),
            tint: appearance.focus_ring_app_tint.to_bits(),
        }
    }
}

/// FNV-1a over the app id's bytes: a cache key, not a security boundary.
/// A collision only matters when the focused window renames its app id to
/// another id with the same 64-bit hash: its ring then keeps the old app's
/// tint until some other part of the key changes (focus moves, or a reload
/// changes the tint or the active color). Nothing worse
/// than a ring color is at stake.
fn tint_hash(app_id: &str) -> u64 {
    app_id.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// `focus_ring_app_tint` brought into `0.0..=1.0`; NaN (which TOML can
/// spell, and which `clamp` would pass through) is no tint.
pub fn clamp_tint(tint: f32) -> f32 {
    if tint.is_nan() {
        0.0
    } else {
        tint.clamp(0.0, 1.0)
    }
}

/// The active ring color with its hue turned toward `app_id`'s app hue by
/// the tint, along the short arc, at the active color's own OKLCH lightness
/// and chroma (`scoot_look::app_color::rotate_toward_hue`; the lab's twin
/// is `rotateTowardHue`, the two pinned by one fixture). Never passes
/// through gray, so a hue opposite the accent turns the ring rather than
/// muddying it. Keeps the active color's alpha. `None` for an empty app
/// id, which has no hue to turn toward.
pub(crate) fn tinted_ring_color(appearance: &Appearance, app_id: &str) -> Option<Color> {
    tint_toward_app(
        appearance.focus_ring_active_color,
        appearance.focus_ring_app_tint,
        app_id,
    )
}

/// [`tinted_ring_color`] from an active color `base` and a `tint` given
/// apart from any [`Appearance`]: the switcher's cards name the look's
/// ring while a fade draws another (`chrome_fade.rs`).
pub(crate) fn tint_toward_app(base: Color, tint: f32, app_id: &str) -> Option<Color> {
    if app_id.trim().is_empty() {
        return None;
    }
    let byte = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    let from = [byte(base.r), byte(base.g), byte(base.b)];
    let hue = f64::from(scoot_look::app_color::app_hue(app_id));
    let tint = f64::from(tint);
    let [r, g, b] = scoot_look::app_color::rotate_toward_hue(from, hue, tint);
    let channel = |v: u8| f32::from(v) / 255.0;
    Some(Color::new(channel(r), channel(g), channel(b), base.a))
}
