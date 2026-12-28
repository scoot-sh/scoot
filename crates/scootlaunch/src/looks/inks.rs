//! The picker's fill and quiet ink, measured rather than assumed. Its
//! backdrop is whatever wallpaper the output shows, so it is held to the
//! bar's rule (`scoot_look::contrast::wallpaper`): text reads at 4.5:1 over
//! any wallpaper there is.
//!
//! - **tint**: the frosted backdrop's tint ([`FROSTED`]), raised to the
//!   least opacity at which the foreground and `dim` both reach 4.5:1 over
//!   any wallpaper, the foreground on a focused column's lift too (it has
//!   nothing to step toward there, as `dim` has); where no opacity gets
//!   `dim` there (a look whose `dim` is under 4.5:1 on its own surface),
//!   the least that gets the foreground there.
//! - **quiet**: the ink of secondary text (descriptions, counts, hints, the
//!   filter's placeholder): `dim` where it reads at 4.5:1 on every ground
//!   the picker puts it on (the worst backdrop composite, the field, a
//!   focused column's lift), else `dim` stepped toward the foreground until
//!   it does, as the notification center's header ink steps.
//!
//! Measured once per look (an open, a live preview's re-theme), never per
//! frame. The design lab computes the same (`lab/src/scene/picker/inks.ts`).

use scootui::color::Color;
use scootui::surface::FROSTED;

#[cfg(test)]
mod tests;

/// The field's fill (the filter, the key chips), out of 255 of the way
/// from the surface to the foreground.
pub const FIELD_MIX: u8 = 24;
/// A selected wallpaper row's fill.
pub const SEL_MIX: u8 = 40;
/// The focused column's lift, as the foreground's alpha over the pane.
pub const LIFT_ALPHA: u8 = 18;
/// The hairline around the pane, as the foreground's alpha.
pub const HAIRLINE_ALPHA: u8 = 26;
/// The contrast every picker text holds.
pub const BAR: f64 = 4.5;
/// How far each step moves the quiet ink toward the foreground.
const QUIET_STEP: u8 = 8;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inks {
    /// The surface's alpha over the backdrop, out of 255.
    pub tint: u8,
    pub field: Color,
    pub sel: Color,
    pub quiet: Color,
}

fn hex(color: Color) -> String {
    color.to_string()
}

/// The worst composite `ink` meets on `surface` at `tint` over any
/// wallpaper, and the ratio there.
fn worst(ink: Color, surface: Color, tint: u8) -> Option<(f64, Color)> {
    let (ratio, ground) = scoot_look::contrast::wallpaper::worst_over_any_wallpaper(
        &hex(ink),
        &hex(surface),
        f64::from(tint) / 255.0,
    )?;
    Some((ratio, Color::parse(&ground).ok()?))
}

/// The picker's inks for a look's `surface`, `foreground` and `dim`.
pub fn inks(surface: Color, foreground: Color, dim: Color) -> Inks {
    let lifted = |ink: Color, ground: Color| ink.contrast_ratio(ground.mix(foreground, LIFT_ALPHA));
    let words_read = |tint: u8| {
        worst(foreground, surface, tint)
            .is_some_and(|(ratio, on)| ratio >= BAR && lifted(foreground, on) >= BAR)
    };
    let dim_reads = |tint: u8| worst(dim, surface, tint).is_some_and(|(ratio, _)| ratio >= BAR);
    let floor = (0..=u8::MAX)
        .find(|&tint| words_read(tint) && dim_reads(tint))
        .or_else(|| (0..=u8::MAX).find(|&tint| words_read(tint)))
        .unwrap_or(u8::MAX);
    let tint = floor.max(FROSTED.tint);
    let field = surface.mix(foreground, FIELD_MIX);
    let sel = surface.mix(foreground, SEL_MIX);
    let reads = |ink: Color| -> bool {
        let Some((ratio, ground)) = worst(ink, surface, tint) else {
            return false;
        };
        ratio >= BAR && ink.contrast_ratio(field) >= BAR && lifted(ink, ground) >= BAR
    };
    let mut quiet = dim;
    let mut step: u16 = 0;
    while !reads(quiet) && step <= 255 {
        step += u16::from(QUIET_STEP);
        quiet = dim.mix(foreground, step.min(255) as u8);
    }
    Inks {
        tint,
        field,
        sel,
        quiet,
    }
}
