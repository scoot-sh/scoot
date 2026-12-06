//! The slot glyphs' strokes: a width in pixels whatever the glyph's size,
//! as the lab's `AuthGlyph` keeps it, times the output scale.

use super::field_glyph::{Glyph, draw_glyph};
use crate::color::Color;
use crate::paint::Canvas;

const WHITE: Color = Color {
    r: 255,
    g: 255,
    b: 255,
};

/// How thick ⇪'s underline (the viewbox's `M8.6 19.4H15.4`) is drawn in a
/// `side` square at `scale`, in pixels: its coverage summed down the
/// middle column, below the arrow.
fn underline_width(side: u32, scale: f32) -> f32 {
    let mut pixels = vec![0u8; (side * side * 4) as usize];
    {
        let mut canvas = Canvas::new(&mut pixels, side, side).unwrap();
        draw_glyph(&mut canvas, Glyph::Caps, 0, 0, (side, scale), WHITE, 255);
    }
    let col = side / 2;
    // Below the arrow's foot (15.6) and its stroke: the underline only.
    let from = (17.6 / 24.0 * side as f32).ceil() as u32;
    let sum: u32 = (from..side)
        .map(|row| u32::from(pixels[((row * side + col) * 4) as usize]))
        .sum();
    sum as f32 / 255.0
}

#[test]
fn a_glyphs_stroke_is_its_width_in_pixels_times_the_scale() {
    for (side, scale) in [(16, 1.0f32), (24, 1.5), (32, 2.0), (36, 2.25)] {
        let width = underline_width(side, scale);
        let want = 1.6 * scale;
        assert!(
            (width - want).abs() < 0.15,
            "{side} px at {scale}: {width} px, want {want}"
        );
    }
}
