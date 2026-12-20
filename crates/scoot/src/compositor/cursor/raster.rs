//! A tiny supersampled rasterizer for the cursor outlines.
//!
//! The caller describes a shape as a signed-distance field (negative inside
//! the fill, positive outside, in pixels -- [`sd_path`] over flattened
//! outlines). [`render`] evaluates it at `SS x SS` subpixel taps per output
//! pixel, once per bitmap at startup or on config reload -- never per frame
//! -- and paints fill plus a rim of the outline color around it into
//! premultiplied `Argb8888` bytes. [`over`] stacks the layers a cursor is
//! made of.
//!
//! Supersampling (rather than analytic coverage) is what keeps the two
//! render tiers identical: the bitmap is plain `Argb8888` pixels by the
//! time any renderer sees it, so pixman and the GPU tier composite
//! byte-identical input.
//!
//! # Coordinate convention
//!
//! Subpixel taps are at `(x + (sx + 0.5) / SS, y + (sy + 0.5) / SS)` for the
//! output pixel `(x, y)` -- i.e. pixel centers sit on the half grid, the
//! same convention pixman samples with. A shape edge exactly on an integer
//! coordinate therefore covers its pixels fully or not at all, which is
//! what makes a grid-fitted edge crisp.

/// Subpixel taps per pixel axis at display sizes (see [`supersample`]).
pub const SS: i32 = 4;

/// How far, in pixels, a band [`render`] infers from a centre sample (for a
/// run of pixels or a tap) stays short of the band edge it was measured
/// against: room for the rounding in a field's arithmetic (around 1e-12 px
/// for the bitmap coordinates here), far below anything a tap could resolve.
const RUN_SLACK: f64 = 1e-6;

/// Subpixel taps per pixel axis for `size`: 4x4 (16 taps) at the sizes a
/// cursor is actually drawn at, 2x2 above 64px, where every feature is tens
/// of pixels wide and 4 taps still resolve the edge. The build runs once per
/// startup or reload -- never per frame -- but a 256px bitmap at 16 taps is
/// ten million field evaluations; this keeps the largest allowed size
/// honest without touching small-size quality.
fn supersample(size: i32) -> i32 {
    if size > 64 { 2 } else { SS }
}

/// The squared distance from `(px, py)` to the segment `a -> b`, in
/// pixels squared: what [`sd_path`] compares, so it takes one square root
/// per call rather than one per segment. The square root is correctly
/// rounded and monotonic, so the root of the least square is exactly the
/// least root.
#[inline(always)]
fn sq_segment(px: f64, py: f64, ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    let abx = bx - ax;
    let aby = by - ay;
    let len_sq = abx * abx + aby * aby;
    // A degenerate segment is a point; dividing by its zero length would
    // produce NaN and silently erase the stroke.
    if len_sq == 0.0 {
        return (px - ax) * (px - ax) + (py - ay) * (py - ay);
    }
    // `clamp(0.0, 1.0)`, spelled out: the same value (a NaN passes
    // through either way), without the call an unoptimized build makes of
    // it once per segment per tap.
    let t = ((px - ax) * abx + (py - ay) * aby) / len_sq;
    #[allow(clippy::manual_clamp)]
    let t = if t < 0.0 {
        0.0
    } else if t > 1.0 {
        1.0
    } else {
        t
    };
    let cx = ax + abx * t;
    let cy = ay + aby * t;
    (px - cx) * (px - cx) + (py - cy) * (py - cy)
}

/// Whether the edge `a -> b` crosses the ray from `(px, py)` towards +x:
/// one step of the even-odd rule [`sd_path`] and [`inside`] share.
#[inline(always)]
fn crosses(px: f64, py: f64, (ax, ay): (f64, f64), (bx, by): (f64, f64)) -> bool {
    (ay > py) != (by > py) && px < (bx - ax) * (py - ay) / (by - ay) + ax
}

/// Signed distance from `(px, py)` to a compound polygon made of several
/// closed `subpaths`: negative inside, in pixels. Inside is decided by the
/// even-odd rule across *all* subpaths together, which is how a ring (an
/// outer circle with an inner one) or a lens with a handle gets its hole --
/// the same result SVG's nonzero rule gives for the vendored cursor art,
/// whose holes always wind against their outlines. Subpaths with fewer than
/// three vertices contribute nothing.
///
/// One pass over the edges answers both the distance and the side: this is
/// the inner loop of every cursor build (see [`render`]), and every
/// compositor start runs it. The loop walks the vertices by slice pattern
/// and keeps the least square by comparison, the same values as an iterator
/// and `f64::min` (no square is NaN), because an unoptimized build -- every
/// test run -- makes a call of each of those per edge per tap.
pub fn sd_path(px: f64, py: f64, subpaths: &[Vec<(f64, f64)>]) -> f64 {
    let mut nearest = f64::INFINITY;
    let mut inside = false;
    for verts in subpaths {
        // Each edge runs from one vertex to the next, the last closing back
        // to the first.
        let Some(&last) = verts.last() else { continue };
        if verts.len() < 3 {
            continue;
        }
        let mut a = last;
        let mut rest = verts.as_slice();
        while let [b, tail @ ..] = rest {
            let square = sq_segment(px, py, a.0, a.1, b.0, b.1);
            if square < nearest {
                nearest = square;
            }
            inside ^= crosses(px, py, a, *b);
            a = *b;
            rest = tail;
        }
    }
    let outside = nearest.sqrt();
    if inside { -outside } else { outside }
}

/// Whether `(px, py)` is inside the compound polygon `subpaths`, by the same
/// even-odd rule as [`sd_path`] -- without the distance, for callers that
/// only need the side (the spinner's mask).
pub fn inside(px: f64, py: f64, subpaths: &[Vec<(f64, f64)>]) -> bool {
    let mut inside = false;
    for verts in subpaths {
        let Some(&last) = verts.last() else { continue };
        if verts.len() < 3 {
            continue;
        }
        let mut a = last;
        for &b in verts {
            inside ^= crosses(px, py, a, b);
            a = b;
        }
    }
    inside
}

/// Composites the premultiplied `Argb8888` buffer `src` over `dst` in place
/// (`out = src + dst * (1 - src_alpha)`, per channel): how a shape's second
/// layer -- a badge with its own rim, the spinner -- lands over the first. Both buffers are
/// the same size; a shorter `src` composites only what it covers.
pub fn over(dst: &mut [u8], src: &[u8]) {
    for (d, s) in dst
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(src.as_chunks::<4>().0.iter())
    {
        let keep = 255 - u32::from(s[3]);
        for c in 0..4 {
            // Rounded `d * keep / 255`, exact for 8-bit premultiplied data.
            let scaled = (u32::from(d[c]) * keep + 127) / 255;
            d[c] = (u32::from(s[c]) + scaled).min(255) as u8;
        }
    }
}

/// Straight-alpha `rgb` plus alpha, all 0.0..=1.0, decoded from one
/// premultiplied little-endian `Argb8888` `[B, G, R, A]` pixel.
fn straight_from_premul(pixel: [u8; 4]) -> (f64, f64, f64, f64) {
    let a = f64::from(pixel[3]) / 255.0;
    if a <= 0.0 {
        return (0.0, 0.0, 0.0, 0.0);
    }
    (
        (f64::from(pixel[2]) / 255.0) / a,
        (f64::from(pixel[1]) / 255.0) / a,
        (f64::from(pixel[0]) / 255.0) / a,
        a,
    )
}

/// One flat-color coat of paint: a fill plus the rim around it.
#[derive(Clone, Copy)]
pub struct Coat {
    /// Flat color, premultiplied little-endian `Argb8888`.
    pub fill: [u8; 4],
    /// Rim color, in the caller's color (see `shapes::generate`).
    pub outline: [u8; 4],
    /// How far past the fill edge the rim reaches, in pixels (0: no rim).
    pub outline_width: f64,
}

/// Renders `field` (signed distance to the fill edge, negative inside, in
/// pixels) into a fresh `size * size * 4` premultiplied `Argb8888` buffer:
/// the rim, then the fill over it.
///
/// `mask`, when given, scales the fill's opacity tap by tap (`0.0..=1.0`):
/// how Mocu's busy spinner is seen through its wedge mask. `bounds` is the
/// field's bounding box, already expanded by the caller past the rim and one
/// pixel of bleed: taps outside it are transparent without evaluating the
/// field. `None` evaluates everywhere.
///
/// # Skipping taps that cannot differ
///
/// The fields here are 1-Lipschitz (true distances, or offsets and minima
/// of them), so one evaluation at a pixel's centre bounds the field at all
/// of its taps: none sits further than `reach` (the tap grid's half
/// diagonal) from the centre. When that bound puts every tap in the same
/// band -- all fill, all rim, or all clear -- the pixel's coverage is known
/// without the other taps, and the result is bit-identical to evaluating
/// them. Only pixels an edge crosses pay for the full grid, which keeps the
/// many-edged outlines cheap at large sizes. A masked render samples every
/// tap: its opacity varies inside the fill.
///
/// The same bound carries along a row: a centre whose distance clears its
/// band's edges by `margin` puts every centre within `margin - reach` of
/// it in that band with all of its taps, so those pixels take the band
/// without an evaluation of their own -- exactly the band their own centre
/// sample would have found. Deep inside a fill or far outside it, a run of
/// pixels costs one evaluation. And in a pixel an edge does cross, a tap
/// close enough to the centre for the bound to settle its band takes it
/// from the centre's sample -- masked renders included: the mask scales a
/// tap's fill, it does not move the tap's band.
pub fn render(
    size: i32,
    field: &dyn Fn(f64, f64) -> f64,
    coat: Coat,
    mask: Option<&dyn Fn(f64, f64) -> f64>,
    bounds: Option<[f64; 4]>,
) -> Vec<u8> {
    let (fr, fg, fb, fa) = straight_from_premul(coat.fill);
    let (orr, ogg, obb, oa) = straight_from_premul(coat.outline);
    let rim = coat.outline_width;
    let ss = supersample(size);
    let taps = f64::from(ss * ss);
    let step = 1.0 / f64::from(ss);
    let reach = (0.5 - step / 2.0) * std::f64::consts::SQRT_2;
    let [bx0, by0, bx1, by1] = bounds.unwrap_or([0.0, 0.0, f64::from(size), f64::from(size)]);
    // Which band a tap at distance `d` lands in: fill, rim or clear.
    let band = |d: f64| -> u8 {
        if d <= 0.0 {
            0
        } else if d <= rim {
            1
        } else {
            2
        }
    };
    // How far `d` sits inside its band: the distance to the band's nearer
    // edge (the fill's ends at 0, the rim's at 0 and `rim`).
    let margin = |d: f64, band: u8| -> f64 {
        match band {
            0 => -d,
            1 => d.min(rim - d),
            _ => d - rim,
        }
    };
    let mut pixels = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        // The pixels before `run_end` on this row are known to be wholly in
        // `run_band` (see the doc above).
        let (mut run_end, mut run_band) = (0, 0);
        for x in 0..size {
            let (cx, cy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
            let in_bounds =
                cx - reach >= bx0 && cx + reach <= bx1 && cy - reach >= by0 && cy + reach <= by1;
            // The field at the centre, once it has been sampled.
            let mut centre = None;
            let uniform = if !in_bounds || mask.is_some() {
                None
            } else if x < run_end {
                Some(run_band)
            } else {
                let d = field(cx, cy);
                centre = Some(d);
                let lo = band(d - reach);
                (lo == band(d + reach)).then(|| {
                    // Centres up to `ahead` pixels on are within `ahead`
                    // of this one, so their taps within `ahead + reach`:
                    // strictly inside the band while that stays under the
                    // margin. `RUN_SLACK` keeps it strict and absorbs the
                    // field's rounding; a NaN or a negative margin runs
                    // nowhere, an infinite one to the row's end.
                    let ahead = (margin(d, lo) - reach - RUN_SLACK)
                        .floor()
                        .clamp(0.0, f64::from(size));
                    run_end = x + 1 + ahead as i32;
                    run_band = lo;
                    lo
                })
            };
            let (fill_cov, outline_cov) = match uniform {
                Some(0) => (1.0, 0.0),
                Some(1) => (0.0, 1.0),
                Some(_) => (0.0, 0.0),
                None => {
                    // The centre bounds the taps nearest it as it bounds the
                    // whole pixel: a tap `spread` from it that the bound
                    // puts in one band takes that band without a sample.
                    // A pixel with no tap in the bounds samples nothing.
                    let near = cx + reach >= bx0
                        && cx - reach <= bx1
                        && cy + reach >= by0
                        && cy - reach <= by1;
                    let centre = centre.or_else(|| near.then(|| field(cx, cy)));
                    let (mut f, mut o) = (0.0, 0.0);
                    for sy in 0..ss {
                        for sx in 0..ss {
                            let px = f64::from(x) + (f64::from(sx) + 0.5) * step;
                            let py = f64::from(y) + (f64::from(sy) + 0.5) * step;
                            if px < bx0 || px > bx1 || py < by0 || py > by1 {
                                continue;
                            }
                            let known = centre.and_then(|d| {
                                let spread = (px - cx).hypot(py - cy) + RUN_SLACK;
                                let lo = band(d - spread);
                                (lo == band(d + spread)).then_some(lo)
                            });
                            match known.unwrap_or_else(|| band(field(px, py))) {
                                0 => f += mask.map_or(1.0, |m| m(px, py).clamp(0.0, 1.0)),
                                1 => o += 1.0,
                                _ => {}
                            }
                        }
                    }
                    (f / taps, o / taps)
                }
            };
            // Fill and rim cover disjoint sets of taps, so the pixel is their
            // coverage-weighted sum (premultiplied): a pixel half fill, half
            // rim is fully covered, not the 75% that compositing one over the
            // other as if they overlapped would give.
            let ola = (outline_cov * oa).clamp(0.0, 1.0);
            let fla = (fill_cov * fa).clamp(0.0, 1.0);
            let r = fr * fla + orr * ola;
            let g = fg * fla + ogg * ola;
            let b = fb * fla + obb * ola;
            let a = (fla + ola).min(1.0);
            let idx = ((y * size + x) * 4) as usize;
            pixels[idx] = (b * 255.0).round().clamp(0.0, 255.0) as u8;
            pixels[idx + 1] = (g * 255.0).round().clamp(0.0, 255.0) as u8;
            pixels[idx + 2] = (r * 255.0).round().clamp(0.0, 255.0) as u8;
            pixels[idx + 3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<(f64, f64)> {
        vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
    }

    #[test]
    fn a_degenerate_segment_measures_distance_to_its_point() {
        assert_eq!(sq_segment(3.0, 4.0, 0.0, 0.0, 0.0, 0.0), 25.0);
    }

    #[test]
    fn a_square_is_negative_inside_regardless_of_winding() {
        let ccw = vec![square(0.0, 0.0, 4.0, 4.0)];
        let mut cw = ccw.clone();
        cw[0].reverse();
        for path in [&ccw, &cw] {
            assert!(sd_path(2.0, 2.0, path) < 0.0);
            assert!(sd_path(6.0, 2.0, path) > 0.0);
            assert_eq!(sd_path(2.0, 1.0, path), -1.0);
            assert_eq!(sd_path(7.0, 2.0, path), 3.0);
        }
    }

    #[test]
    fn a_degenerate_path_contains_nothing() {
        assert!(sd_path(0.0, 0.0, &[]).is_infinite());
        assert!(sd_path(0.0, 0.0, &[vec![(0.0, 0.0)], vec![(1.0, 1.0), (2.0, 2.0)]]).is_infinite());
    }

    #[test]
    fn an_inner_subpath_is_a_hole() {
        // The even-odd rule across subpaths makes the inner one a hole
        // whichever way it winds, which is how Mocu's rings get theirs.
        for reverse in [false, true] {
            let mut inner = square(2.0, 2.0, 6.0, 6.0);
            if reverse {
                inner.reverse();
            }
            let ring = vec![square(0.0, 0.0, 8.0, 8.0), inner];
            assert!(sd_path(1.0, 4.0, &ring) < 0.0, "the band is inside");
            assert_eq!(sd_path(4.0, 4.0, &ring), 2.0, "the hole is outside");
        }
    }

    #[test]
    fn over_composites_premultiplied_pixels() {
        let mut dst = vec![10, 20, 30, 255, 0, 0, 0, 0, 100, 100, 100, 255];
        let src = vec![0, 0, 0, 0, 40, 50, 60, 128, 255, 255, 255, 255];
        over(&mut dst, &src);
        assert_eq!(&dst[0..4], &[10, 20, 30, 255]);
        assert_eq!(&dst[4..8], &[40, 50, 60, 128]);
        assert_eq!(&dst[8..12], &[255, 255, 255, 255]);
        let mut dst = vec![200, 200, 200, 255];
        over(&mut dst, &[64, 64, 64, 128]);
        assert_eq!(dst, vec![164, 164, 164, 255]);
    }

    const COAT: Coat = Coat {
        fill: [10, 20, 30, 255],
        outline: [200, 210, 220, 255],
        outline_width: 1.5,
    };

    #[test]
    fn a_fully_covered_field_writes_the_fill_verbatim() {
        let pixels = render(4, &|_, _| -1.0, COAT, None, None);
        assert_eq!(&pixels[0..4], &[10, 20, 30, 255]);
    }

    #[test]
    fn an_empty_field_stays_transparent() {
        let pixels = render(4, &|_, _| f64::INFINITY, COAT, None, None);
        assert!(pixels.iter().all(|b| *b == 0));
    }

    #[test]
    fn a_pixel_split_between_fill_and_rim_is_fully_covered() {
        // Left half fill, right half rim: opaque, the two paints averaged.
        let coat = Coat {
            fill: [0, 0, 200, 255],
            outline: [100, 0, 0, 255],
            outline_width: 10.0,
        };
        let pixels = render(1, &|x, _| x - 0.5, coat, None, None);
        assert_eq!(pixels, vec![50, 0, 100, 255]);
    }

    #[test]
    fn a_mask_scales_the_fill_and_leaves_the_rim() {
        // Half opacity everywhere: the fill lands at half alpha, while a
        // pure-rim pixel is untouched by the mask.
        let half = |_: f64, _: f64| 0.5;
        let pixels = render(4, &|_, _| -1.0, COAT, Some(&half), None);
        assert_eq!(&pixels[0..4], &[5, 10, 15, 128]);
        let pixels = render(4, &|_, _| 1.0, COAT, Some(&half), None);
        assert_eq!(&pixels[0..4], &[200, 210, 220, 255]);
    }

    /// A field or a mask, as [`render`] takes them.
    type Field<'a> = &'a dyn Fn(f64, f64) -> f64;

    /// [`render`] with none of its shortcuts: every tap in the bounds
    /// sampled, every pixel, then the same paint. The reference the
    /// shortcuts must match byte for byte.
    fn every_tap(
        size: i32,
        field: &dyn Fn(f64, f64) -> f64,
        coat: Coat,
        mask: Option<&dyn Fn(f64, f64) -> f64>,
        bounds: Option<[f64; 4]>,
    ) -> Vec<u8> {
        let (fr, fg, fb, fa) = straight_from_premul(coat.fill);
        let (orr, ogg, obb, oa) = straight_from_premul(coat.outline);
        let ss = supersample(size);
        let step = 1.0 / f64::from(ss);
        let [bx0, by0, bx1, by1] = bounds.unwrap_or([0.0, 0.0, f64::from(size), f64::from(size)]);
        let mut pixels = vec![0u8; (size * size * 4) as usize];
        for y in 0..size {
            for x in 0..size {
                let (mut f, mut o) = (0.0, 0.0);
                for sy in 0..ss {
                    for sx in 0..ss {
                        let px = f64::from(x) + (f64::from(sx) + 0.5) * step;
                        let py = f64::from(y) + (f64::from(sy) + 0.5) * step;
                        if px < bx0 || px > bx1 || py < by0 || py > by1 {
                            continue;
                        }
                        let d = field(px, py);
                        if d <= 0.0 {
                            f += mask.map_or(1.0, |m| m(px, py).clamp(0.0, 1.0));
                        } else if d <= coat.outline_width {
                            o += 1.0;
                        }
                    }
                }
                let taps = f64::from(ss * ss);
                let ola = (o / taps * oa).clamp(0.0, 1.0);
                let fla = (f / taps * fa).clamp(0.0, 1.0);
                let paint = [
                    fb * fla + obb * ola,
                    fg * fla + ogg * ola,
                    fr * fla + orr * ola,
                    (fla + ola).min(1.0),
                ];
                let idx = ((y * size + x) * 4) as usize;
                for (byte, value) in pixels[idx..idx + 4].iter_mut().zip(paint) {
                    *byte = (value * 255.0).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        pixels
    }

    /// The shortcuts in [`render`] -- the centre sample, the runs along a
    /// row, the taps a centre settles -- must be invisible: the same bytes
    /// as sampling every tap, on the 4x4 grid and the 2x2 one, for a plain
    /// outline and for the shadow's offset-and-cut field, with and without
    /// a mask and bounds. The rims: none, a thin one, and ones as wide as
    /// the large cursors draw (2 to 4 px), the only ones wide enough for a
    /// run of pixels to sit inside the rim band.
    #[test]
    fn the_shortcuts_change_no_pixel() {
        let ring = [
            vec![(3.0, 3.0), (60.0, 5.0), (58.0, 61.0), (4.0, 57.0)],
            vec![(20.0, 20.0), (40.0, 22.0), (38.0, 40.0), (21.0, 39.0)],
        ];
        let coats = [0.0, COAT.outline_width, 2.0, 3.0, 4.0].map(|outline_width| Coat {
            outline_width,
            ..COAT
        });
        // An opacity that varies across the fill, as the spinner's does.
        let wedge = |x: f64, y: f64| if x > y { 0.25 } else { 0.75 };
        for size in [16, 24, 96] {
            let scale = f64::from(size) / 64.0;
            let scaled: Vec<Vec<(f64, f64)>> = ring
                .iter()
                .map(|s| s.iter().map(|(x, y)| (x * scale, y * scale)).collect())
                .collect();
            let body = |x: f64, y: f64| sd_path(x, y, &scaled);
            let off = f64::from(size) / 24.0;
            let shadow = |x: f64, y: f64| body(x - off, y - off).max(-body(x, y));
            let fields: [(&str, Field<'_>); 2] = [("outline", &body), ("shadow", &shadow)];
            let pad = [2.0 * scale, 2.0 * scale, 62.0 * scale, 62.0 * scale];
            for (name, field) in fields {
                for coat in coats {
                    for mask in [None, Some(&wedge as Field<'_>)] {
                        for bounds in [None, Some(pad)] {
                            assert_eq!(
                                render(size, field, coat, mask, bounds),
                                every_tap(size, field, coat, mask, bounds),
                                "{name} at {size}px, rim {}, mask {}, bounds {bounds:?}",
                                coat.outline_width,
                                mask.is_some()
                            );
                        }
                    }
                }
            }
        }
    }
}
