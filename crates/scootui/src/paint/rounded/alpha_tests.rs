//! Alpha strokes, the alpha accent edge and the lit top edge
//! ([`Canvas::edge_light`]).

use super::*;

const RED: Color = Color { r: 200, g: 0, b: 0 };
const WHITE: Color = Color {
    r: 255,
    g: 255,
    b: 255,
};
const SURFACE: Color = Color {
    r: 0x1e,
    g: 0x1e,
    b: 0x2e,
};

fn rect(x: u32, y: u32, width: u32, height: u32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

fn pixel(pixels: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let at = (y as usize * width as usize + x as usize) * 4;
    [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]]
}

fn opaque(color: Color) -> [u8; 4] {
    [color.b, color.g, color.r, 255]
}

fn fnv(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// A premultiplied canvas that is not flat: every pixel differs, so a
/// blend that rounds differently shows.
fn patterned(w: u32, h: u32) -> Vec<u8> {
    let mut v = vec![0u8; (w * h * 4) as usize];
    for (i, px) in v.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let a = (i * 37 % 256) as u8;
        let s = |k: usize| ((i * k % 256) as u32 * u32::from(a) / 255) as u8;
        px.copy_from_slice(&[s(13), s(29), s(53), a]);
    }
    v
}

/// A canvas `w` × `h` filled opaque with `color`.
fn flat(w: u32, h: u32, color: Color) -> Vec<u8> {
    opaque(color).repeat((w * h) as usize)
}

#[test]
fn an_opaque_stroke_and_edge_paint_the_bytes_main_did() {
    // Fingerprints recorded on `main` at 2542a060e (before `alpha`
    // existed) with this exact loop over a patterned canvas: at 255 the
    // new parameter changes no byte.
    let mut stroke = 0u64;
    let mut edge = 0u64;
    for radius in [0, 1, 3, 8, 10, 30] {
        for width in [1, 2, 3, 9] {
            let mut p = patterned(32, 22);
            Canvas::new(&mut p, 32, 22).unwrap().stroke_rounded(
                rect(1, 1, 30, 20),
                radius,
                width,
                RED,
                255,
            );
            stroke = stroke.wrapping_mul(31).wrapping_add(fnv(&p));
            let mut p = patterned(32, 22);
            Canvas::new(&mut p, 32, 22).unwrap().fill_rounded_edge(
                rect(1, 1, 30, 20),
                radius,
                width,
                RED,
                255,
            );
            edge = edge.wrapping_mul(31).wrapping_add(fnv(&p));
        }
    }
    assert_eq!(stroke, 0x9414_ee17_9ee3_8f11, "stroke_rounded at 255");
    assert_eq!(edge, 0x723c_c264_bec4_574e, "fill_rounded_edge at 255");
}

#[test]
fn a_hairline_over_an_opaque_fill_is_the_premixed_color() {
    // The stroke's blend at paint time and `Color::mix` (what contrast
    // and the corner restore compute) are the same bytes on an opaque
    // surface.
    for alpha in [1u8, 20, 26, 46, 128, 254] {
        let mut pixels = flat(40, 24, SURFACE);
        Canvas::new(&mut pixels, 40, 24).unwrap().stroke_rounded(
            rect(2, 2, 36, 20),
            8,
            1,
            WHITE,
            alpha,
        );
        let want = opaque(SURFACE.mix(WHITE, alpha));
        assert_eq!(pixel(&pixels, 40, 20, 2), want, "top side at {alpha}");
        assert_eq!(pixel(&pixels, 40, 2, 12), want, "left side at {alpha}");
        assert_eq!(pixel(&pixels, 40, 37, 12), want, "right side at {alpha}");
        assert_eq!(pixel(&pixels, 40, 20, 21), want, "bottom side at {alpha}");
        assert_eq!(pixel(&pixels, 40, 20, 12), opaque(SURFACE), "inside");
    }
}

#[test]
fn a_translucent_stroke_scales_the_opaque_ones_coverage() {
    // Over a transparent canvas the alpha each pixel ends with is the
    // opaque ring's coverage times the stroke's alpha, rounded.
    let r = rect(1, 1, 30, 20);
    for radius in [0, 3, 10] {
        for width in [1, 2] {
            let mut full = vec![0u8; 32 * 22 * 4];
            Canvas::new(&mut full, 32, 22)
                .unwrap()
                .stroke_rounded(r, radius, width, RED, 255);
            let mut faint = vec![0u8; 32 * 22 * 4];
            Canvas::new(&mut faint, 32, 22)
                .unwrap()
                .stroke_rounded(r, radius, width, RED, 26);
            for y in 0..22 {
                for x in 0..32 {
                    let coverage = u32::from(pixel(&full, 32, x, y)[3]);
                    let want = ((26 * coverage + 127) / 255) as u8;
                    assert_eq!(
                        pixel(&faint, 32, x, y)[3],
                        want,
                        "r{radius} w{width} ({x}, {y})"
                    );
                }
            }
        }
    }
}

#[test]
fn a_zero_alpha_stroke_edge_or_light_draws_nothing() {
    let mut pixels = patterned(20, 12);
    let before = pixels.clone();
    let mut canvas = Canvas::new(&mut pixels, 20, 12).unwrap();
    canvas.stroke_rounded(rect(1, 1, 18, 10), 4, 2, RED, 0);
    canvas.fill_rounded_edge(rect(1, 1, 18, 10), 4, 3, RED, 0);
    canvas.edge_light(rect(1, 1, 18, 10), 4, WHITE, 0);
    assert_eq!(pixels, before);
}

#[test]
fn a_translucent_accent_edge_blends_over_the_card() {
    let mut pixels = flat(24, 16, SURFACE);
    Canvas::new(&mut pixels, 24, 16)
        .unwrap()
        .fill_rounded_edge(rect(2, 1, 20, 14), 6, 3, RED, 128);
    // A straight row of the edge: the half mix; past the edge: untouched.
    assert_eq!(pixel(&pixels, 24, 3, 8), opaque(SURFACE.mix(RED, 128)));
    assert_eq!(pixel(&pixels, 24, 5, 8), opaque(SURFACE));
}

/// The lit edge of `rect` (radius `radius`, `alpha` white) over an opaque
/// surface on a canvas `w` × `h`.
fn lit(w: u32, h: u32, r: Rect, radius: u32, alpha: u8) -> Vec<u8> {
    let mut pixels = flat(w, h, SURFACE);
    Canvas::new(&mut pixels, w, h)
        .unwrap()
        .edge_light(r, radius, WHITE, alpha);
    pixels
}

#[test]
fn the_lit_edge_is_one_row_at_the_premixed_color_between_the_corners() {
    let pixels = lit(40, 20, rect(2, 3, 36, 14), 6, 15);
    let want = opaque(SURFACE.mix(WHITE, 15));
    // The straight run of the top row: the premixed color.
    for x in 8..32 {
        assert_eq!(pixel(&pixels, 40, x, 3), want, "({x}, 3)");
    }
    // No other row is touched, and nothing outside the rectangle.
    for y in (0..20).filter(|&y| y != 3) {
        for x in 0..40 {
            assert_eq!(pixel(&pixels, 40, x, y), opaque(SURFACE), "({x}, {y})");
        }
    }
    for x in (0..2).chain(38..40) {
        assert_eq!(pixel(&pixels, 40, x, 3), opaque(SURFACE), "({x}, 3)");
    }
}

#[test]
fn the_lit_edge_fades_to_nothing_across_the_corner_arcs() {
    // Tall enough that the radius is not cut back (half of 20 is 10).
    let (w, r) = (40, rect(2, 3, 36, 20));
    let pixels = lit(w, 24, r, 8, 255);
    // Brightness along the row: never more toward the side, symmetric,
    // and whole from the end of the arc inward.
    let level = |x: u32| pixel(&pixels, w, x, 3)[2];
    for x in 2..10 {
        assert!(level(x) <= level(x + 1), "left ramp at {x}");
        assert_eq!(level(x), level(37 - (x - 2)), "symmetric at {x}");
    }
    assert_eq!(level(10), 255, "whole past the arc");
    assert_eq!(level(2), SURFACE.r, "the outermost pixel is cut by the arc");
    // Strictly dimmer than the run inside the corner square.
    assert!(level(9) < 255);
}

#[test]
fn a_square_lit_edge_is_the_whole_row() {
    let pixels = lit(12, 4, rect(1, 1, 10, 2), 0, 51);
    let want = opaque(SURFACE.mix(WHITE, 51));
    for x in 1..11 {
        assert_eq!(pixel(&pixels, 12, x, 1), want, "({x}, 1)");
    }
    assert_eq!(pixel(&pixels, 12, 0, 1), opaque(SURFACE));
    assert_eq!(pixel(&pixels, 12, 11, 1), opaque(SURFACE));
}

#[test]
fn a_lit_edge_on_a_stadium_or_a_sliver_does_not_panic() {
    // A radius past half the rectangle is cut back (a stadium: the
    // corners meet, there is no straight run); one-pixel shapes; a
    // radius as large as `u32` holds.
    for (r, radius) in [
        (rect(0, 0, 10, 4), 99),
        (rect(0, 0, 1, 1), 5),
        (rect(0, 0, 2, 1), u32::MAX),
        (rect(3, 2, 1, 9), 4),
    ] {
        let pixels = lit(12, 12, r, radius, 200);
        // Nothing lands outside the rectangle's top row.
        for y in 0..12 {
            for x in 0..12 {
                let inside = y == r.y && x >= r.x && x < r.x + r.width;
                if !inside {
                    assert_eq!(
                        pixel(&pixels, 12, x, y),
                        opaque(SURFACE),
                        "{r:?} ({x}, {y})"
                    );
                }
            }
        }
    }
}

#[test]
fn a_lit_edge_off_the_canvas_or_empty_draws_nothing_and_does_not_panic() {
    let mut pixels = flat(10, 6, SURFACE);
    let before = pixels.clone();
    let mut canvas = Canvas::new(&mut pixels, 10, 6).unwrap();
    canvas.edge_light(rect(1, 1, 0, 4), 3, WHITE, 255);
    canvas.edge_light(rect(1, 1, 4, 0), 3, WHITE, 255);
    canvas.edge_light(rect(50, 1, 8, 8), 3, WHITE, 255);
    canvas.edge_light(rect(1, 6, 8, 8), 3, WHITE, 255);
    canvas.edge_light(rect(u32::MAX - 3, 0, u32::MAX, u32::MAX), 100, WHITE, 255);
    canvas.edge_light(rect(0, u32::MAX, 4, u32::MAX), u32::MAX, WHITE, 255);
    assert_eq!(pixels, before);
}

#[test]
fn a_lit_edge_clipped_by_the_canvas_draws_its_visible_part() {
    let r = rect(0, 0, 30, 12);
    let clipped = lit(10, 6, r, 6, 200);
    let whole = lit(30, 12, r, 6, 200);
    for x in 0..10 {
        assert_eq!(
            pixel(&clipped, 10, x, 0),
            pixel(&whole, 30, x, 0),
            "({x}, 0)"
        );
    }
}

#[test]
fn the_sixteen_bit_division_is_exact_over_every_blend_sum() {
    // `blend_run`'s `(x + 1 + (x >> 8)) >> 8` against `x / 255` for every
    // sum a blend can reach (rounding bias included).
    for x in 0u32..=255 * 255 + 127 {
        let fast = (x + 1 + (x >> 8)) >> 8;
        assert_eq!(fast, x / 255, "{x}");
    }
    // And a run blended at every alpha over every byte is the per-pixel
    // blend's bytes.
    for alpha in 1u8..255 {
        let mut run: Vec<u8> = (0..=255u8).flat_map(|v| [v, 255 - v, v / 2, v]).collect();
        let mut each = run.clone();
        let width = (run.len() / 4) as u32;
        Canvas::new(&mut run, width, 1)
            .unwrap()
            .fill_rounded_gradient(rect(0, 0, width, 1), 0, RED, RED, alpha);
        let mut canvas = Canvas::new(&mut each, width, 1).unwrap();
        let clip = Span { x: 0, width };
        for x in 0..width {
            canvas.blend(i64::from(x), 0, alpha, RED, clip);
        }
        assert_eq!(run, each, "alpha {alpha}");
    }
}
