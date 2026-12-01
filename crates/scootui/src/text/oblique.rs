//! Synthetic italic: an upright glyph slanted, for an italic run in a
//! family with no italic face (what a browser does too, so the design lab
//! slants the same text).
//!
//! The slant is applied to the glyph's coverage when it is rasterized
//! into the cache, never per frame: each row is shifted right by its height
//! above the baseline times [`SLANT`] (Skia's fake-italic skew, about 14°,
//! the one Chromium draws), split between the two pixels it lands across so
//! an edge stays smooth. The advance does not change, as in a browser: the
//! slanted top of the last glyph leans into the space after it.

/// Pixels of rightward shift per pixel of height above the baseline.
pub(super) const SLANT: f32 = 0.25;

/// The shift of the row `y` pixels from the baseline (negative above it),
/// at the row's center.
fn shift(y: i32) -> f32 {
    -(y as f32 + 0.5) * SLANT
}

/// How a glyph's bounds grow when it is slanted: what its left edge moves
/// by and how much wider it gets, for a glyph whose top row is `top`
/// pixels from the baseline and that is `height` rows tall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Sheared {
    /// Added to the glyph's left offset (zero or negative: a descender
    /// leans left).
    pub(super) left: i32,
    /// Added to the glyph's width.
    pub(super) extra: u32,
}

impl Sheared {
    pub(super) fn of(top: i32, height: u32) -> Self {
        if height == 0 {
            return Self { left: 0, extra: 0 };
        }
        let bottom = top.saturating_add(height.min(i32::MAX as u32) as i32 - 1);
        // The top row shifts furthest right, the bottom row furthest left.
        let (low, high) = (shift(bottom), shift(top));
        let left = low.floor() as i32;
        // One more column for the fraction a row is split across.
        let extra = (high.ceil() as i32 - left + 1).max(0) as u32;
        Self { left, extra }
    }

    /// Where coverage `c` at column `gx` of row `gy` lands, for a glyph
    /// whose top row is `top`: the column and its share in that column (the
    /// rest goes one to the right).
    pub(super) fn place(self, top: i32, gx: u32, gy: u32) -> (u32, f32) {
        let s = shift(top.saturating_add(gy as i32)) - self.left as f32;
        let x = gx as f32 + s.max(0.0);
        let column = x.floor();
        (column as u32, 1.0 - (x - column))
    }

    /// The whole-pixel shift of row `gy` for a glyph too big to cache,
    /// drawn straight to the canvas without the split.
    pub(super) fn row(top: i32, gy: u32) -> i64 {
        shift(top.saturating_add(gy as i32)).round() as i64
    }
}

#[cfg(test)]
mod tests;
