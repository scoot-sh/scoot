//! Tabular digits: `0` to `9` laid out at one advance, the widest digit's,
//! so a number keeps its width when its digits change (a clock's minute,
//! a battery's percent).
//!
//! Which digit is widest, and in which font of the chain, is found once
//! per face when the [`Text`] is built ([`Text::with_fallbacks`],
//! [`Text::with_face`]). Advances scale linearly with the em, so the
//! widest digit at one size is the widest at every size: a draw or measure
//! only scales that one glyph's advance to its em, once per call. A digit
//! no font in the chain has draws the primary's `.notdef`, and that box's
//! advance counts toward the widest like any digit's, so a font missing a
//! digit still keeps every number's width.
//!
//! A tabular digit is drawn centered in the widest advance. In a font whose
//! digits are already tabular, the widest advance is every digit's own, the
//! same float, so the result is exactly the proportional one.

use ab_glyph::{Font, GlyphId, ScaleFont};

use super::{Face, Pick, Text};

#[cfg(test)]
mod tests;

/// How digits advance in a run of text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Digits {
    /// Each digit by its own advance, as the font sets it.
    #[default]
    Proportional,
    /// Every digit `0` to `9` by the widest digit's advance, centered in
    /// it.
    Tabular,
}

/// How a run of text is set: its em in device pixels, its face, and how
/// its digits advance. [`Run::new`] is the body face with proportional
/// digits, what [`Text::measure`] and [`Text::draw`] use.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Run {
    pub em: f32,
    pub face: Face,
    pub digits: Digits,
}

impl Run {
    pub const fn new(em: f32) -> Self {
        Self {
            em,
            face: Face::BODY,
            digits: Digits::Proportional,
        }
    }

    pub const fn with_face(self, face: Face) -> Self {
        Self { face, ..self }
    }

    pub const fn with_digits(self, digits: Digits) -> Self {
        Self { digits, ..self }
    }
}

/// The widest digit of a face: the font in the chain that draws it and its
/// glyph there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Widest {
    pub(super) font: usize,
    pub(super) id: GlyphId,
}

/// The em the digits are compared at. Any positive size gives the same
/// order; this one keeps a unit-per-em font's advances well above `f32`'s
/// noise.
const COMPARE_EM: f32 = 1000.0;

impl Text {
    /// The widest digit drawn from `pick`, resolved through the chain as a
    /// draw resolves it; `None` only if no digit has a finite advance (a
    /// broken font), which leaves that face's digits proportional.
    fn find_widest(&self, pick: Pick) -> Option<Widest> {
        let mut best: Option<(f32, Widest)> = None;
        for c in '0'..='9' {
            let resolved = self.resolve(c, COMPARE_EM, pick);
            if !resolved.advance.is_finite() {
                continue;
            }
            if best.is_none_or(|(advance, _)| resolved.advance > advance) {
                let widest = Widest {
                    font: resolved.font,
                    id: resolved.id,
                };
                best = Some((resolved.advance, widest));
            }
        }
        best.map(|(_, widest)| widest)
    }

    /// Recomputes the widest digit of every face: after the chain changes.
    pub(super) fn refresh_widest(&mut self) {
        let mut widest = [None; 1 + super::MAX_FACES];
        widest[0] = self.find_widest(Pick::PRIMARY);
        for (i, slot) in widest.iter_mut().skip(1).take(self.faces.len()).enumerate() {
            *slot = self.find_widest(Pick {
                font: super::FACE0 + i,
                oblique: false,
            });
        }
        self.widest = widest;
    }

    /// The advance every digit of `run` takes, in device pixels, when it
    /// draws from `pick`: `None` for proportional digits (or a face with no
    /// usable digit), when each digit takes its own.
    pub(super) fn digit_advance(&self, run: Run, pick: Pick) -> Option<f32> {
        if run.digits != Digits::Tabular {
            return None;
        }
        let widest = (*self.widest.get(pick.slot())?)?;
        let font = self.face(widest.font);
        let advance = font
            .as_scaled(Self::scale(font, run.em))
            .h_advance(widest.id);
        advance.is_finite().then_some(advance)
    }
}
