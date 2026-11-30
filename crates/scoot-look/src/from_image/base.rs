//! What a generated look takes from the designed look it extends
//! (`--base`), carried onto the image's palette by what each color *is*,
//! not by what its key is called.
//!
//! A key's name is not a reliable meaning: scootlaunch's `colors.focus`
//! is its panel border and scootnotify's a card's focus fill, while the
//! palette's `focus` is the window ring; afterglow sets both apps' to a
//! quiet raised gray (`#2c2f2d`) that is no palette color at all. So a
//! base's color is carried by its relation to the base's own palette:
//!
//! 1. A palette color (the image decides eight roles: background,
//!    surface, foreground, dim, border, accent, accent-fg, urgent) becomes
//!    the generated role it was; the key's own role name breaks a tie.
//! 2. A near-neutral the base placed between its background and its
//!    foreground keeps that place: the same fraction of the way, in OKLab
//!    lightness, between the generated background and foreground, tinted
//!    like the generated background. A quiet raised surface stays quiet.
//! 3. Any other color (a second accent, a muted tint) takes the role whose
//!    base color it is closest to (OKLab distance): a tint beside `dim`
//!    stays quiet, a second warm accent becomes the accent.
//!
//! A carried neutral keeps at least the contrast the base's had on its
//! background (up to 4.5:1), so an inactive label stays a label.
//!
//! The base's five derived roles (`hover`, `focus`, `selection`,
//! `selection-text`, `match`) are carried the same way, so a base whose
//! selected row is a quiet raised neutral (afterglow, linen) keeps one
//! instead of turning into a full accent fill.

use super::oklab::Lch;
use super::palette::{Roles, walk};
use crate::contrast::ratio;
use crate::resolved::Palette;

/// A color below this OKLCH chroma is a neutral: it is placed by
/// lightness, never matched to the accent.
pub const NEUTRAL_CHROMA: f64 = 0.04;
/// The most contrast a carried neutral is walked to keep.
pub const KEEP_CONTRAST_MAX: f64 = 4.5;

/// The thirteen palette roles a generated look writes.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    pub hover: String,
    pub focus: String,
    pub selection: String,
    pub selection_text: String,
    pub r#match: String,
}

impl Written {
    /// scoot's own defaults for the derived roles: the accent, and the text
    /// on it. What a complete look (no base) writes.
    pub fn defaults(r: &Roles) -> Self {
        Self {
            hover: r.accent.clone(),
            focus: r.accent.clone(),
            selection: r.accent.clone(),
            selection_text: r.accent_fg.clone(),
            r#match: r.accent.clone(),
        }
    }

    /// The base's derived roles carried onto the image's palette.
    pub fn from_base(base: &Palette, r: &Roles) -> Self {
        let carry = |name: &str, value: &str| carry(name, value, base, r);
        let selection = carry("selection", &base.selection);
        // The selected row's text must read on it: keep the carried color
        // when it does, else the foreground or the text on the accent.
        let selection_text = [
            carry("selection-text", &base.selection_text),
            r.foreground.clone(),
            r.accent_fg.clone(),
        ]
        .into_iter()
        .find(|ink| ratio(ink, &selection) >= 4.5)
        .unwrap_or_else(|| r.foreground.clone());
        Self {
            hover: carry("hover", &base.hover),
            focus: carry("focus", &base.focus),
            selection,
            selection_text,
            r#match: carry("match", &base.r#match),
        }
    }
}

/// The thirteen palette roles, in the format's order.
pub fn palette_roles<'a>(r: &'a Roles, w: &'a Written) -> [(&'static str, &'a str); 13] {
    [
        ("background", &r.background),
        ("foreground", &r.foreground),
        ("dim", &r.dim),
        ("accent", &r.accent),
        ("urgent", &r.urgent),
        ("surface", &r.surface),
        ("hover", &w.hover),
        ("focus", &w.focus),
        ("border", &r.border),
        ("accent-fg", &r.accent_fg),
        ("selection", &w.selection),
        ("selection-text", &w.selection_text),
        ("match", &w.r#match),
    ]
}

/// The eight roles the image decides, base and generated side by side.
fn image_roles<'a>(base: &'a Palette, r: &'a Roles) -> [(&'static str, &'a str, &'a str); 8] {
    [
        ("background", &base.background, &r.background),
        ("foreground", &base.foreground, &r.foreground),
        ("dim", &base.dim, &r.dim),
        ("accent", &base.accent, &r.accent),
        ("urgent", &base.urgent, &r.urgent),
        ("surface", &base.surface, &r.surface),
        ("border", &base.border, &r.border),
        ("accent-fg", &base.accent_fg, &r.accent_fg),
    ]
}

/// A base's color, named `name` (a role, or the last part of an app
/// key), carried onto the generated palette (the module doc's three
/// rules).
pub fn carry(name: &str, value: &str, base: &Palette, r: &Roles) -> String {
    let roles = image_roles(base, r);
    let same = |hex: &str| hex.eq_ignore_ascii_case(value);
    if let Some((_, _, new)) = roles
        .iter()
        .find(|(role, old, _)| *role == name && same(old))
        .or_else(|| roles.iter().find(|(_, old, _)| same(old)))
    {
        return (*new).to_owned();
    }
    let old = Lch::from_hex(value);
    if old.c >= NEUTRAL_CHROMA {
        // The first of equally close roles wins (palette order).
        let mut best = (f64::INFINITY, r.accent.as_str());
        for (_, old_role, new_role) in &roles {
            let d = super::oklab::delta_e(value, old_role);
            if d < best.0 {
                best = (d, new_role);
            }
        }
        return best.1.to_owned();
    }
    let (old_bg, old_fg) = (
        Lch::from_hex(&base.background),
        Lch::from_hex(&base.foreground),
    );
    let (new_bg, new_fg) = (Lch::from_hex(&r.background), Lch::from_hex(&r.foreground));
    let span = old_fg.l - old_bg.l;
    let t = if span.abs() < 1e-6 {
        0.0
    } else {
        ((old.l - old_bg.l) / span).clamp(-0.25, 1.0)
    };
    let start = Lch {
        l: (new_bg.l + t * (new_fg.l - new_bg.l)).clamp(0.0, 1.0),
        c: new_bg.c,
        h: new_bg.h,
    };
    let keep = ratio(value, &base.background).min(KEEP_CONTRAST_MAX);
    // Away from the background: toward the foreground's side.
    let dir = if new_fg.l >= new_bg.l { 1.0 } else { -1.0 };
    let dir = if t < 0.0 { -dir } else { dir };
    walk(start, dir, |hex, _| {
        ratio(hex, &r.background) >= keep - 1e-9
    })
    .0
}

/// `#rrggbb` (not a tint with alpha, not anything else).
pub fn is_hex6(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests;
