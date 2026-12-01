//! The synthetic slant's geometry: bounds that hold every shifted pixel.

use super::{SLANT, Sheared};

#[test]
fn a_glyph_above_the_baseline_leans_right_and_grows() {
    // Rows -40 to -1: the top row shifts 9.875 right, the bottom 0.125.
    let sheared = Sheared::of(-40, 40);
    assert_eq!(sheared.left, 0);
    assert_eq!(sheared.extra, 11);
    // The top row's first pixel lands 9.875 in: split 1/8 and 7/8.
    let (column, share) = sheared.place(-40, 0, 0);
    assert_eq!(column, 9);
    assert!((share - 0.125).abs() < 1e-4, "{share}");
    // The bottom row barely moves.
    let (column, share) = sheared.place(-40, 0, 39);
    assert_eq!(column, 0);
    assert!((share - 0.875).abs() < 1e-4, "{share}");
}

#[test]
fn a_descender_leans_left() {
    // Rows -30 to 9: the bottom row is 9.5 below the baseline.
    let sheared = Sheared::of(-30, 40);
    assert_eq!(sheared.left, -3);
    let (column, _) = sheared.place(-30, 0, 39);
    assert_eq!(column, 0, "the lowest row lands on the new left edge");
}

#[test]
fn every_pixel_lands_inside_the_grown_bounds() {
    for (top, height, width) in [
        (-40, 40, 30),
        (-30, 40, 1),
        (-1, 1, 5),
        (0, 3, 2),
        (-900, 1100, 700),
    ] {
        let sheared = Sheared::of(top, height);
        let row = width + sheared.extra;
        for gy in 0..height {
            for gx in 0..width {
                let (column, share) = sheared.place(top, gx, gy);
                assert!(
                    column + 1 < row || (column < row && share >= 1.0),
                    "{top} {height} {gx} {gy}"
                );
                assert!((0.0..=1.0).contains(&share));
            }
        }
    }
}

#[test]
fn an_empty_glyph_does_not_grow() {
    assert_eq!(Sheared::of(-10, 0), Sheared { left: 0, extra: 0 });
}

#[test]
fn the_uncached_row_shift_matches_the_slant() {
    assert_eq!(Sheared::row(-40, 0), (39.5 * SLANT).round() as i64);
    assert_eq!(Sheared::row(0, 0), 0);
    assert!(Sheared::row(0, 20) < 0);
}
