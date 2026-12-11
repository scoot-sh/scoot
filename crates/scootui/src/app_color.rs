//! The color each app carries across the desktop, in scootui's [`Color`]:
//! [`scoot_look::app_color`] (the one source of truth: the hue table, the
//! name hash and the per-look contrast search) wrapped for the shell apps
//! that draw it.
//!
//! Where it is drawn: a notification's tile, halo, wash and first button
//! (scootnotify), the notification center's group tiles and wash, the
//! launcher's letter tiles and its selected row's wash (scootlaunch). An
//! app that colors many rows per paint builds a [`Palette`] once per look
//! and reads it, since every app hue is one of twelve steps.

use crate::color::Color;
use scoot_look::app_color as core;
pub use scoot_look::avatar_color::{AVATAR_HUES, avatar_hue};

pub use core::{
    ACCENT_CHROMA, ACCENT_CONTRAST, HUE_OFFSET, HUE_STEPS, KNOWN_HUES, TILE_CONTRAST, app_hue,
    app_key, name_hash,
};

#[cfg(test)]
mod tests;

/// An app's tile color and the ink drawn on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Accent {
    /// The tile, the halo and wash, the first button's tint.
    pub fill: Color,
    /// The letter on the tile: the look's foreground, or the surface (a
    /// letter cut out of the tile), whichever reads better on `fill`.
    pub ink: Color,
}

impl Accent {
    /// `fill` with the better of `fg` and `surface` as its ink.
    pub fn on(fill: Color, fg: Color, surface: Color) -> Self {
        core::AppAccent::on(rgb(fill), rgb(fg), rgb(surface)).into()
    }
}

impl From<core::AppAccent> for Accent {
    fn from(accent: core::AppAccent) -> Self {
        Self {
            fill: color(accent.fill),
            ink: color(accent.ink),
        }
    }
}

/// The color an app carries on a surface `surface` with foreground `fg`
/// ([`scoot_look::app_color::app_accent`]); `None` for a name with nothing
/// in it. Computed once per drawn item at layout, never per frame.
pub fn app_accent(app: &str, surface: Color, fg: Color) -> Option<Accent> {
    core::app_accent(app, rgb(surface), rgb(fg)).map(Accent::from)
}

/// [`app_accent`]'s search for one hue in degrees.
pub fn accent_for_hue(hue: u32, surface: Color, fg: Color) -> Accent {
    core::accent_for_hue(hue, rgb(surface), rgb(fg)).into()
}

/// A user's own color on a look (`dark`, its `background` and
/// `foreground`): the initials tile of an avatar on the lock screen and
/// the greeter ([`scoot_look::avatar_color::avatar_color`]: ten curated
/// hues, none in the yellow-olive band, the initials at 4.5:1). Keyed on
/// the login name; computed once per user, never per frame.
pub fn avatar_accent(login: &str, dark: bool, background: Color, foreground: Color) -> Accent {
    let c = scoot_look::avatar_color::avatar_color(login, dark, rgb(background), rgb(foreground));
    Accent {
        fill: color(c.fill),
        ink: color(c.ink),
    }
}

/// The ten avatar tiles of one look, built once when the look loads, so
/// painting a list of users reads a table ([`AvatarPalette::of_hue`])
/// with no search and no allocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AvatarPalette {
    tiles: [Accent; AVATAR_HUES.len()],
}

impl AvatarPalette {
    /// The tiles on a look (`dark`, its `background` and `foreground`).
    pub fn new(dark: bool, background: Color, foreground: Color) -> Self {
        Self {
            tiles: AVATAR_HUES.map(|hue| {
                let c = scoot_look::avatar_color::avatar_color_for_hue(
                    hue,
                    dark,
                    rgb(background),
                    rgb(foreground),
                );
                Accent {
                    fill: color(c.fill),
                    ink: color(c.ink),
                }
            }),
        }
    }

    /// The tile of a user whose hue is `hue` (from
    /// [`scoot_look::avatar_color::avatar_hue`]); a hue not in the table
    /// gets the first tile.
    pub fn of_hue(&self, hue: u32) -> Accent {
        AVATAR_HUES
            .iter()
            .position(|h| *h == hue)
            .and_then(|i| self.tiles.get(i))
            .copied()
            .unwrap_or(self.tiles[0])
    }
}

/// OKLCH (`l` 0 to 1, `c` chroma, `h` degrees) as a color, mapped into
/// gamut by chroma.
pub fn oklch(l: f64, c: f64, h: f64) -> Color {
    color(core::oklch(l, c, h))
}

/// The twelve app accents of one look, built once when the look loads:
/// every app's hue is a step ([`scoot_look::app_color::hue_step`]), so
/// [`Palette::of`] is a hash and a table read, with no search and no
/// allocation, for a painter that colors many rows per frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    steps: [Accent; HUE_STEPS as usize],
}

impl Palette {
    /// The accents for a look whose surface is `surface` and foreground
    /// `fg`.
    pub fn new(surface: Color, fg: Color) -> Self {
        Self {
            steps: std::array::from_fn(|index| accent_for_hue(core::step_hue(index), surface, fg)),
        }
    }

    /// The accent of an app whose hue is `hue` (from [`app_hue`]), for a
    /// reader that kept the hue rather than the name.
    pub fn of_hue(&self, hue: u32) -> Accent {
        let step = core::hue_step(hue);
        self.steps.get(step).copied().unwrap_or(self.steps[0])
    }

    /// The accent of `app`, exactly what [`app_accent`] computes; `None`
    /// for a name with nothing in it.
    pub fn of(&self, app: &str) -> Option<Accent> {
        if app.trim().is_empty() {
            return None;
        }
        self.steps.get(core::hue_step(app_hue(app))).copied()
    }
}

fn rgb(color: Color) -> core::Rgb {
    [color.r, color.g, color.b]
}

fn color([r, g, b]: core::Rgb) -> Color {
    Color { r, g, b }
}
