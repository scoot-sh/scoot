//! The slot glyphs' strokes: a width in pixels whatever the glyph's size,
//! as the lab's `AuthGlyph` keeps it, times the field's scale (device
//! pixels per logical pixel times the text scale; the lab multiplies the
//! stroke by its text scale too).

use super::field_glyph::{Glyph, draw_glyph};
use crate::color::Color;
use crate::paint::Canvas;

const WHITE: Color = Color {
    r: 255,
    g: 255,
    b: 255,
};

/// How thick `glyph`'s lowest stroke is drawn in a `side` square at
/// `scale`, in pixels: its coverage summed down the middle column from
/// `from` (viewbox units), below every other stroke. ⇪'s underline
/// (`M8.6 19.4H15.4`), the padlock body's bottom edge (y 19.8), the
/// alert ring's foot (y 20.4).
fn lowest_stroke(glyph: Glyph, from: f32, side: u32, scale: f32) -> f32 {
    let mut pixels = vec![0u8; (side * side * 4) as usize];
    {
        let mut canvas = Canvas::new(&mut pixels, side, side).unwrap();
        draw_glyph(&mut canvas, glyph, 0, 0, (side, scale), WHITE, 255);
    }
    let col = side / 2;
    let from = (from / 24.0 * side as f32).ceil() as u32;
    let sum: u32 = (from..side)
        .map(|row| u32::from(pixels[((row * side + col) * 4) as usize]))
        .sum();
    sum as f32 / 255.0
}

#[test]
fn a_glyphs_stroke_is_its_width_in_pixels_times_the_scale() {
    // (glyph, its stroke at 1x, where its lowest stroke's search starts)
    let glyphs = [
        (Glyph::Caps, 1.6, 17.6),
        (Glyph::Lock, 1.6, 17.0),
        (Glyph::Alert, 1.7, 18.0),
    ];
    // Scale 3 is a 2x output at text scale 1.5: the slot is 48 px.
    for (side, scale) in [(16, 1.0f32), (24, 1.5), (32, 2.0), (36, 2.25), (48, 3.0)] {
        for (glyph, stroke, from) in glyphs {
            let width = lowest_stroke(glyph, from, side, scale);
            let want = stroke * scale;
            assert!(
                (width - want).abs() < 0.15,
                "{glyph:?} {side} px at {scale}: {width} px, want {want}"
            );
        }
    }
}
