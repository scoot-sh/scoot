//! The focused window's ring in its app's color: `[appearance]
//! focus_ring_app_tint` mixes the active ring color toward the window's app
//! color (`scoot_look::app_color`, the one color its notification cards,
//! launcher tile and bar title dot carry). Settled once per frame by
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
    background: [u8; 4],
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
            background: appearance.background_color.to_argb8888(),
            tint: appearance.focus_ring_app_tint.to_bits(),
        }
    }
}

/// FNV-1a over the app id's bytes: a cache key, not a security boundary.
/// A collision only matters when the focused window renames its app id to
/// another id with the same 64-bit hash: its ring then keeps the old app's
/// tint until some other part of the key changes (focus moves, or a reload
/// changes the tint, the active color or the background). Nothing worse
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

/// The active ring color mixed toward `app_id`'s app color by the tint:
/// the app color is searched against the look's background (the ring sits
/// in the gap, over what the background stands for) with the active color
/// as the ink candidate, exactly as `scoot_look::app_color::app_accent`
/// finds it for any surface (the lab's twin passes the same pair). Keeps
/// the active color's alpha. `None` for an app id with no app color.
pub(super) fn tinted_ring_color(appearance: &Appearance, app_id: &str) -> Option<Color> {
    let byte = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    let rgb = |color: Color| [byte(color.r), byte(color.g), byte(color.b)];
    let base = appearance.focus_ring_active_color;
    let from = rgb(base);
    let accent = scoot_look::app_color::app_accent(app_id, rgb(appearance.background_color), from)?;
    // The design lab's `mix` (lab/src/tokens/color.ts), byte for byte: the
    // tint as a weight out of 255, each channel rounded the same way.
    let k = (appearance.focus_ring_app_tint * 255.0)
        .round()
        .clamp(0.0, 255.0) as u32;
    let mix = |a: u8, b: u8| {
        let mixed = (u32::from(a) * (255 - k) + u32::from(b) * k + 127) / 255;
        mixed as f32 / 255.0
    };
    Some(Color::new(
        mix(from[0], accent.fill[0]),
        mix(from[1], accent.fill[1]),
        mix(from[2], accent.fill[2]),
        base.a,
    ))
}
