//! The numbers behind the look's `[effects] shadow` presets: one definition
//! for every surface that casts them. The shell apps read them through
//! `scootui::effects::ShadowStyle`; the compositor, which does not link
//! scootui, reads them here for the shadow under each window
//! (`appearance.window_shadow`). Sizes are logical pixels; a surface drawn
//! at another scale scales them.

/// One preset's geometry and strength.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShadowPreset {
    /// How far right the shadow sits from its shape (negative: left).
    pub offset_x: i32,
    /// How far down it sits (negative: up).
    pub offset_y: i32,
    /// The blur radius: how far the shadow reaches past its own edge.
    pub blur: u32,
    /// The strength at full coverage, 0 to 255.
    pub alpha: u8,
}

/// The preset a `shadow` value names: `None` for `none` and for any name
/// outside [`crate::allowlist::SHADOW_STYLES`].
///
/// - `soft`: a tight, low shadow that lifts a surface off what is behind it.
/// - `deep`: a wide, heavy shadow, a surface floating well above.
/// - `glow`: zero offset, meant to be tinted with an accent so it glows.
pub fn preset(name: &str) -> Option<ShadowPreset> {
    let (offset_y, blur, alpha) = match name {
        "soft" => (4, 12, 92),
        "deep" => (10, 28, 140),
        "glow" => (0, 16, 130),
        _ => return None,
    };
    Some(ShadowPreset {
        offset_x: 0,
        offset_y,
        blur,
        alpha,
    })
}

#[cfg(test)]
mod tests;
