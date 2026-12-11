//! Faces: a weight and a slant, and how a request picks among the faces a
//! [`Text`](super::Text) has.
//!
//! A [`Face`] asks for a weight (1 to 1000, CSS's scale: 400 regular, 500
//! medium, 600 semibold, 700 bold) or for the text's body weight, upright or
//! italic. The faces themselves are loaded once, at start or on a reload
//! (`crate::font`); a draw only picks among them, with [`nearest`]: CSS
//! Fonts 4's weight-matching rule (§5.2), the one a browser applies, so the
//! design lab and the native apps pick the same face from the same files.
//!
//! The rule, for a wanted weight `w`:
//!
//! - `w` from 400 to 500: the faces from `w` up to 500, lightest first;
//!   then those below `w`, heaviest first; then those above 500, lightest
//!   first.
//! - `w` under 400: those at or below `w`, heaviest first; then those above,
//!   lightest first.
//! - `w` over 500: those at or above `w`, lightest first; then those below,
//!   heaviest first.
//!
//! So a missing weight is the nearest face there is, never a failure: 500
//! with only regular and bold faces draws regular, 600 draws bold.

/// Regular, the weight of a font file with no weight in its name.
pub const REGULAR: u16 = 400;
/// Bold.
pub const BOLD: u16 = 700;
/// The lightest weight a request can name; lighter is clamped to it.
pub const MIN_WEIGHT: u16 = 1;
/// The heaviest weight a request can name; heavier is clamped to it.
pub const MAX_WEIGHT: u16 = 1000;

/// The weight a [`Face`] asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Weight {
    /// The text's body weight ([`Text::with_body_weight`](super::Text::with_body_weight):
    /// the look's `fonts.ui-weight` for the bar and the launcher, regular
    /// otherwise).
    #[default]
    Body,
    /// This weight, clamped to [`MIN_WEIGHT`]..=[`MAX_WEIGHT`].
    Exact(u16),
}

/// Which face of the family a run is drawn in: a weight, upright or
/// italic, at the text or the display optical size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Face {
    pub weight: Weight,
    /// The italic face if the text has one, else the upright face slanted.
    pub italic: bool,
    /// The family's display optical size (Inter Display: tighter spacing
    /// and finer details for large sizes) if the text has a display face
    /// ([`Text::with_display_face`](super::Text::with_display_face)), else
    /// the text face. Upright only: an italic run ignores it.
    pub display: bool,
}

impl Face {
    /// The body weight, upright: what [`Text::draw`](super::Text::draw)
    /// and [`Text::measure`](super::Text::measure) use.
    pub const BODY: Self = Self {
        weight: Weight::Body,
        italic: false,
        display: false,
    };
    /// Bold (700), upright.
    pub const BOLD: Self = Self::weight(BOLD);

    /// `weight`, upright.
    pub const fn weight(weight: u16) -> Self {
        Self {
            weight: Weight::Exact(weight),
            italic: false,
            display: false,
        }
    }

    /// This face, italic or upright.
    pub const fn with_italic(self, italic: bool) -> Self {
        Self { italic, ..self }
    }

    /// This face at the display optical size, or the text size.
    pub const fn with_display(self, display: bool) -> Self {
        Self { display, ..self }
    }
}

/// `weight` within [`MIN_WEIGHT`]..=[`MAX_WEIGHT`].
pub const fn clamp(weight: u16) -> u16 {
    if weight < MIN_WEIGHT {
        MIN_WEIGHT
    } else if weight > MAX_WEIGHT {
        MAX_WEIGHT
    } else {
        weight
    }
}

/// How well a face of weight `have` serves a request for `want`, as CSS's
/// rule orders them (see the module docs): lower is better, and no two
/// different weights rank equal.
fn rank(want: u16, have: u16) -> (u8, u16) {
    let (want, have) = (clamp(want), clamp(have));
    if (REGULAR..=500).contains(&want) {
        if (want..=500).contains(&have) {
            (0, have - want)
        } else if have < want {
            (1, want - have)
        } else {
            (2, have - want)
        }
    } else if want < REGULAR {
        if have <= want {
            (0, want - have)
        } else {
            (1, have - want)
        }
    } else if have >= want {
        (0, have - want)
    } else {
        (1, want - have)
    }
}

/// The index of the weight in `weights` that best serves `want` (CSS's
/// rule, see the module docs); the first of equal weights. `None` only for
/// no weights at all. Allocates nothing.
pub fn nearest(want: u16, weights: impl IntoIterator<Item = u16>) -> Option<usize> {
    let mut best: Option<(usize, (u8, u16))> = None;
    for (index, have) in weights.into_iter().enumerate() {
        let score = rank(want, have);
        if best.is_none_or(|(_, top)| score < top) {
            best = Some((index, score));
        }
    }
    best.map(|(index, _)| index)
}

#[cfg(test)]
mod tests;
