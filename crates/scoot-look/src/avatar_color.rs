//! A user's own color, for the initials tile of an avatar on the lock
//! screen and the greeter: "one app, one color" becomes "one user, one
//! color", on a curated hue set.
//!
//! [`app_color`](crate::app_color)'s twelve steps include a yellow and an
//! olive (OKLCH 75 and 105) that read as mustard or mud on both default
//! looks once searched for contrast, and a face-sized tile shows that more
//! than a letter tile does. So a user's hue is the login name's
//! [`name_hash`] over [`AVATAR_HUES`], ten hues none in the yellow-olive
//! band, and its lightness is searched per look so the initials read at
//! [`AVATAR_CONTRAST`]: a light tile with the look's dark background as ink
//! on a dark look, a deeper tile with its paper background as ink on a
//! light one.
//!
//! The one table: the design lab's `lab/src/scene/auth/avatar-color.ts` is
//! the twin, and `lab/tests/auth-kit.test.ts` reads this file to keep the
//! hues and chroma equal and pins the same colors as the tests here. Pure
//! and allocation-free apart from the login's lowercase fold, which runs
//! once per user, never per frame.

use crate::app_color::{Rgb, name_hash, oklch, ratio};

#[cfg(test)]
mod tests;

/// OKLCH hues, in degrees: coral, amber, green, teal, cyan, azure, blue,
/// indigo, violet, rose. None in the yellow-olive band (65 to 135).
pub const AVATAR_HUES: [u32; 10] = [28, 55, 150, 178, 205, 232, 258, 282, 310, 345];
/// The tile's OKLCH chroma.
pub const AVATAR_CHROMA: f64 = 0.12;
/// The contrast the initials reach on the tile (WCAG AA, normal text).
pub const AVATAR_CONTRAST: f64 = 4.5;
/// The lightness the search starts from: a light tile on a dark look.
const TARGET_DARK: f64 = 0.76;
/// The lightness the search starts from: a deep tile on a light look.
const TARGET_LIGHT: f64 = 0.5;

/// A user's tile and the ink drawn on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AvatarColor {
    pub fill: Rgb,
    pub ink: Rgb,
    /// The hue, one of [`AVATAR_HUES`].
    pub hue: u32,
}

/// The hue of the login name `user`: its trimmed, lowercased form's
/// [`name_hash`] over [`AVATAR_HUES`] ("?" for a name with nothing in it).
pub fn avatar_hue(user: &str) -> u32 {
    let key = user.trim().to_lowercase();
    let key = if key.is_empty() { "?" } else { key.as_str() };
    AVATAR_HUES[(name_hash(key) % AVATAR_HUES.len() as u32) as usize]
}

/// The login name `user`'s tile and ink on a look (`dark`, its
/// `background` and `foreground`): `oklch(L, AVATAR_CHROMA, hue)` with the
/// look's background as ink, `L` the first lightness from 0.76 (dark) or
/// 0.50 (light) outward, darker first on a dark look and lighter first on
/// a light one, in 0.01 steps within 0.30 to 0.92, at which the ink reads
/// [`AVATAR_CONTRAST`]. A look whose background reaches that on no tile
/// gets the first candidate with the better of its background and
/// foreground as ink.
pub fn avatar_color(user: &str, dark: bool, background: Rgb, foreground: Rgb) -> AvatarColor {
    avatar_color_for_hue(avatar_hue(user), dark, background, foreground)
}

/// [`avatar_color`]'s search for one hue (any number of degrees), for a
/// painter that keeps a user's hue and builds the ten tiles once per look.
pub fn avatar_color_for_hue(hue: u32, dark: bool, background: Rgb, foreground: Rgb) -> AvatarColor {
    let ink = background;
    let target = if dark { TARGET_DARK } else { TARGET_LIGHT };
    let mut fallback: Option<Rgb> = None;
    for step in 0..=40i32 {
        // ceil(step / 2), alternating sides, away from the ink first.
        let k = (step + 1) / 2 * if step % 2 == 1 { -1 } else { 1 } * if dark { -1 } else { 1 };
        let l = target + f64::from(k) / 100.0;
        if !(0.3..=0.92).contains(&l) {
            continue;
        }
        let fill = oklch(l, AVATAR_CHROMA, f64::from(hue));
        fallback.get_or_insert(fill);
        if ratio(ink, fill) >= AVATAR_CONTRAST {
            return AvatarColor { fill, ink, hue };
        }
    }
    match fallback {
        Some(fill) => {
            let ink = if ratio(foreground, fill) > ratio(background, fill) {
                foreground
            } else {
                background
            };
            AvatarColor { fill, ink, hue }
        }
        // Step 0 is always in range; kept for totality.
        None => AvatarColor {
            fill: foreground,
            ink: background,
            hue,
        },
    }
}
