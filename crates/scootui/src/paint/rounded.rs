//! A rounded rectangle filled with a vertical gradient, composited over
//! what is already in the buffer.
//!
//! Coverage is analytic per pixel (a pixel's center within half a pixel of
//! the corner circle), and every pixel goes through [`Canvas::blend`], so
//! the fill reads correctly over any destination: an inner fill over its
//! border ring, a translucent card over a shadow, text over the fill. It
//! allocates nothing and needs no table. A solid fill is the gradient with
//! one stop twice, and writes the bytes the plain fill always wrote.

use super::{Canvas, Span};
use crate::color::Color;
use crate::region::{Rect, effective_radius};

impl Canvas<'_> {
    /// Fills `rect` (clipped to the canvas) with rounded corners of
    /// `radius` (cut back to what the rectangle holds) and a vertical
    /// gradient from `top` (the first row) to `bottom` (the last), at
    /// `alpha` (255 opaque). `top == bottom` is a solid fill. Premultiplied
    /// `ARGB8888` only: on `XRGB8888` the blend would corrupt the pad byte.
    ///
    /// Only the corner squares compute coverage; everything between them
    /// is one color at one strength, written as a run (an opaque run is a
    /// plain store, which is what the blend of an opaque color is, byte
    /// for byte).
    pub fn fill_rounded_gradient(
        &mut self,
        rect: Rect,
        radius: u32,
        top: Color,
        bottom: Color,
        alpha: u8,
    ) {
        let all = Span {
            x: 0,
            width: self.width(),
        };
        self.fill_rounded_gradient_within(rect, radius, top, bottom, alpha, all);
    }

    /// [`Canvas::fill_rounded_gradient`] painting only the columns `clip`:
    /// the shape, corners and gradient are `rect`'s own, and every pixel
    /// in `clip` gets exactly what the whole fill gives it; nothing outside
    /// `clip` is touched. One slice of a rounded surface (a bar capsule's
    /// module) repainted over what is under it. With `clip` the whole
    /// canvas this is `fill_rounded_gradient`, byte for byte. No allocation.
    pub fn fill_rounded_gradient_within(
        &mut self,
        rect: Rect,
        radius: u32,
        top: Color,
        bottom: Color,
        alpha: u8,
        clip: Span,
    ) {
        if rect.width == 0 || rect.height == 0 {
            return;
        }
        let (lo, hi) = (clip.x, clip.end());
        let cut = |from: u32, to: u32| (from.max(lo), to.min(hi));
        let radius = effective_radius(radius, rect.width, rect.height);
        let rows = rect.height;
        let y_end = rect.y.saturating_add(rows).min(self.height());
        let x_end = rect.x.saturating_add(rect.width).min(self.width());
        if rect.x >= x_end {
            return;
        }
        let corner_width = u64::from(radius);
        let right_corner = u64::from(rect.x) + u64::from(rect.width) - corner_width;
        for y in rect.y..y_end {
            let color = row_color(top, bottom, y - rect.y, rows);
            let from_top = y - rect.y;
            let in_corner_band = radius > 0 && (from_top < radius || from_top >= rows - radius);
            let (mut run_from, mut run_to) = (rect.x, x_end);
            if in_corner_band {
                // Each corner square of the row is three stretches: clear
                // (coverage 0), the anti-aliased few, and whole (a run).
                // Coverage grows toward the shape inward, so the two
                // boundaries are found by search instead of evaluating
                // every pixel: a pill's 36 px corners cost a few
                // evaluations a row, not 36.
                let left_end = rect.x.saturating_add(radius).min(x_end);
                let covered = |x: u32| rounded_coverage(x, y, rect, radius);
                let seen = first_where(rect.x, left_end, |x| covered(x) > 0);
                let whole = first_where(seen, left_end, |x| covered(x) == 255);
                let (a, b) = cut(seen, whole);
                for x in a..b {
                    self.blend_covered(x, y, rect, radius, alpha, color);
                }
                let (a, b) = cut(whole, left_end);
                self.blend_run(a, b, y, alpha, color);
                run_from = left_end;
                let right_start = u32::try_from(right_corner).unwrap_or(u32::MAX);
                let first = right_start.max(run_from);
                let whole_end = first_where(first, x_end, |x| covered(x) < 255);
                let gone = first_where(whole_end, x_end, |x| covered(x) == 0);
                let (a, b) = cut(first, whole_end);
                self.blend_run(a, b, y, alpha, color);
                let (a, b) = cut(whole_end, gone);
                for x in a..b {
                    self.blend_covered(x, y, rect, radius, alpha, color);
                }
                run_to = right_start.min(x_end);
            }
            let (run_from, run_to) = cut(run_from, run_to);
            if run_from < run_to {
                self.blend_run(run_from, run_to, y, alpha, color);
            }
        }
    }

    /// Paints the leftmost `width` columns of the rounded rectangle `rect`
    /// (clipped to the canvas, corners of `radius` cut back to what the
    /// rectangle holds) in `color` at `alpha` (255 opaque), shaped by the
    /// same coverage as [`Canvas::fill_rounded_gradient`]: an accent bar
    /// down a card's leading edge that follows the card's corners instead
    /// of spilling past them. A `width` past the rectangle's is its whole
    /// width. The straight rows are runs (plain stores when opaque); only
    /// the corner rows compute coverage. Premultiplied `ARGB8888` only.
    /// Allocates nothing.
    pub fn fill_rounded_edge(
        &mut self,
        rect: Rect,
        radius: u32,
        width: u32,
        color: Color,
        alpha: u8,
    ) {
        if rect.width == 0 || rect.height == 0 || width == 0 || alpha == 0 {
            return;
        }
        let radius = effective_radius(radius, rect.width, rect.height);
        let x_end = rect
            .x
            .saturating_add(width.min(rect.width))
            .min(self.width());
        let y_end = rect.y.saturating_add(rect.height).min(self.height());
        for y in rect.y..y_end {
            let from_top = y - rect.y;
            let from_bottom = rect.height - 1 - from_top;
            if radius == 0 || (from_top >= radius && from_bottom >= radius) {
                self.blend_run(rect.x, x_end, y, alpha, color);
                continue;
            }
            for x in rect.x..x_end {
                let coverage = rounded_coverage(x, y, rect, radius);
                self.blend_at(x, y, coverage, alpha, color);
            }
        }
    }

    /// Paints the outline of the rounded rectangle `rect` (clipped to the
    /// canvas, corners of `radius` cut back to what the rectangle holds),
    /// `width` pixels thick, in `color`, opaque: the pixels the outer
    /// shape covers and the shape inset by `width` (corners of `radius -
    /// width`, concentric with the outer's) does not, at the difference of
    /// the two coverages, times `alpha` (255 opaque): a hairline is one
    /// pixel of the foreground at a low alpha, blended over whatever fill
    /// or shadow is under it. The straight sides are runs (plain stores
    /// when opaque); only the corner rows compute coverage, so the cost is
    /// the perimeter's pixels, never the area's. A `width` of half the
    /// rectangle or more fills it. Premultiplied `ARGB8888` only.
    /// Allocates nothing.
    pub fn stroke_rounded(&mut self, rect: Rect, radius: u32, width: u32, color: Color, alpha: u8) {
        if rect.width == 0 || rect.height == 0 || width == 0 || alpha == 0 {
            return;
        }
        let radius = effective_radius(radius, rect.width, rect.height);
        let width = width
            .min(rect.width.div_ceil(2))
            .min(rect.height.div_ceil(2));
        let inner = Rect {
            x: rect.x.saturating_add(width),
            y: rect.y.saturating_add(width),
            width: rect.width.saturating_sub(width.saturating_mul(2)),
            height: rect.height.saturating_sub(width.saturating_mul(2)),
        };
        let inner_radius =
            effective_radius(radius.saturating_sub(width), inner.width, inner.height);
        let x_end = rect.x.saturating_add(rect.width).min(self.width());
        let y_end = rect.y.saturating_add(rect.height).min(self.height());
        if rect.x >= x_end {
            return;
        }
        let right = rect.x.saturating_add(rect.width);
        let ring = |x: u32, y: u32| {
            let inside = inner.width > 0
                && inner.height > 0
                && x >= inner.x
                && u64::from(x) < u64::from(inner.x) + u64::from(inner.width)
                && y >= inner.y
                && u64::from(y) < u64::from(inner.y) + u64::from(inner.height);
            let hole = if inside {
                rounded_coverage(x, y, inner, inner_radius)
            } else {
                0
            };
            rounded_coverage(x, y, rect, radius).saturating_sub(hole)
        };
        for y in rect.y..y_end {
            let from_top = y - rect.y;
            let from_bottom = rect.height - 1 - from_top;
            let edge_row = from_top < width || from_bottom < width;
            let corner_row = radius > 0 && (from_top < radius || from_bottom < radius);
            if !corner_row {
                if edge_row {
                    self.blend_run(rect.x, x_end, y, alpha, color);
                } else {
                    self.blend_run(
                        rect.x,
                        rect.x.saturating_add(width).min(x_end),
                        y,
                        alpha,
                        color,
                    );
                    self.blend_run(
                        right.saturating_sub(width).max(rect.x).min(x_end),
                        x_end,
                        y,
                        alpha,
                        color,
                    );
                }
                continue;
            }
            let zone = radius.max(width).min(rect.width.div_ceil(2));
            let left_end = rect.x.saturating_add(zone).min(x_end);
            let right_start = right.saturating_sub(zone).max(left_end).min(x_end);
            for x in (rect.x..left_end).chain(right_start..x_end) {
                self.blend_at(x, y, ring(x, y), alpha, color);
            }
            if edge_row {
                self.blend_run(left_end, right_start, y, alpha, color);
            }
        }
    }

    /// A horizontal fade of `color` inside the rounded rectangle `rect`:
    /// `alpha` at its left edge falling linearly to nothing `reach` pixels
    /// in, blended over what is there and cut by the shape's own coverage at
    /// the corners. A wash of an app's color across the left of a card. Each
    /// column is one alpha, so the cost is `reach × height` blends; nothing
    /// is drawn past `reach`. Premultiplied `ARGB8888` only. Allocates
    /// nothing.
    pub fn fill_rounded_hfade(
        &mut self,
        rect: Rect,
        radius: u32,
        color: Color,
        alpha: u8,
        reach: u32,
    ) {
        let rows = rect.y..rect.y.saturating_add(rect.height);
        self.fill_rounded_hfade_rows(rect, radius, color, alpha, reach, rows);
    }

    /// [`Canvas::fill_rounded_hfade`] on the canvas rows in `rows` alone:
    /// each row drawn exactly as the whole fade draws it, the rest left
    /// alone (a painter that copies identical rows paints one of them).
    /// Allocates nothing.
    pub fn fill_rounded_hfade_rows(
        &mut self,
        rect: Rect,
        radius: u32,
        color: Color,
        alpha: u8,
        reach: u32,
        rows: std::ops::Range<u32>,
    ) {
        if rect.width == 0 || rect.height == 0 || alpha == 0 || reach == 0 {
            return;
        }
        let radius = effective_radius(radius, rect.width, rect.height);
        let reach = reach.min(rect.width);
        let y_end = rect
            .y
            .saturating_add(rect.height)
            .min(self.height())
            .min(rows.end);
        let y_start = rect.y.max(rows.start);
        if y_start >= y_end {
            return;
        }
        let x_end = rect.x.saturating_add(reach).min(self.width());
        if rect.x >= x_end {
            return;
        }
        // Column `col`'s strength is `alpha × (2(reach − col) − 1) / 2reach`
        // (sampled at the column's center), as fixed point: one multiply
        // and shift a pixel instead of a division.
        let half_steps = 2 * u64::from(reach);
        let inverse = (1u64 << 32) / half_steps;
        let strength_of = |col: u32| -> u32 {
            let numerator = u64::from(alpha) * (half_steps - 2 * u64::from(col) - 1);
            ((numerator * inverse) >> 32) as u32
        };
        let right_corner = rect.width.saturating_sub(radius);
        // The fade is a staircase: at most 256 strengths (`alpha` is a u8),
        // each held over a run of columns. Found once, on the stack; every
        // straight row is then one constant-alpha run per step, the same
        // blend a fill uses.
        let columns = x_end - rect.x;
        let mut steps = [(0u32, 0u8); 256];
        let mut count = 0;
        let mut col = 0;
        while col < columns && count < steps.len() {
            let strength = strength_of(col);
            let mut end = col + 1;
            while end < columns && strength_of(end) == strength {
                end += 1;
            }
            steps[count] = (end, strength as u8);
            count += 1;
            col = end;
        }
        for y in y_start..y_end {
            let from_top = y - rect.y;
            let in_corner_band =
                radius > 0 && (from_top < radius || from_top >= rect.height - radius);
            if !in_corner_band {
                let mut from = 0;
                for &(end, strength) in &steps[..count] {
                    self.blend_run(rect.x + from, rect.x + end, y, strength, color);
                    from = end;
                }
                continue;
            }
            // The corner columns alone need the shape's coverage; the
            // straight columns between them take the same steps the
            // straight rows do. Drawing the middle a step at a time keeps
            // the corner rows as cheap as the rest (the coverage lookup is
            // the cost), and the blend is the same arithmetic, byte for
            // byte: only the columns' strengths decide it.
            let left_end = radius.min(columns);
            let right_start = right_corner.min(columns).max(left_end);
            for col in (0..left_end).chain(right_start..columns) {
                let strength = strength_of(col);
                if strength == 0 {
                    continue;
                }
                let coverage = u32::from(rounded_coverage(rect.x + col, y, rect, radius));
                let strength = ((strength * coverage + 127) / 255) as u8;
                if strength > 0 {
                    self.blend_covered_pixel(rect.x + col, y, strength, color);
                }
            }
            let mut from = 0;
            for &(end, strength) in &steps[..count] {
                let (a, b) = (from.max(left_end), end.min(right_start));
                if a < b {
                    self.blend_run_faded(rect.x + a, rect.x + b, y, strength, color);
                }
                from = end;
            }
        }
    }

    /// Composites a `side × side` premultiplied BGRA image at `(x, y)` with
    /// its corners rounded by `radius` (cut back to what the square holds):
    /// each corner pixel's source scaled by the shape's coverage there, every
    /// pixel source-over through [`Canvas::blend_premultiplied`], clipped to
    /// `clip` and the canvas. The image is drawn one to one (decode it at
    /// the device size once, never per paint). `pixels` shorter than the
    /// square draws nothing. Allocates nothing.
    pub fn blit_rounded(
        &mut self,
        x: u32,
        y: u32,
        side: u32,
        pixels: &[u8],
        radius: u32,
        clip: Span,
    ) {
        let len = side as usize * side as usize * 4;
        if side == 0 || pixels.len() < len {
            return;
        }
        let rect = Rect {
            x,
            y,
            width: side,
            height: side,
        };
        let radius = effective_radius(radius, side, side);
        for (row, line) in pixels[..len].chunks_exact(side as usize * 4).enumerate() {
            let py = u64::from(y) + row as u64;
            for (col, pixel) in line.as_chunks::<4>().0.iter().enumerate() {
                let px = u64::from(x) + col as u64;
                let (Ok(px), Ok(py)) = (u32::try_from(px), u32::try_from(py)) else {
                    continue;
                };
                let in_corner = (col < radius as usize || col >= (side - radius) as usize)
                    && (row < radius as usize || row >= (side - radius) as usize);
                let source = if in_corner {
                    let coverage = u32::from(rounded_coverage(px, py, rect, radius));
                    if coverage == 0 {
                        continue;
                    }
                    pixel.map(|c| ((u32::from(c) * coverage + 127) / 255) as u8)
                } else {
                    *pixel
                };
                self.blend_premultiplied(i64::from(px), i64::from(py), source, clip);
            }
        }
    }

    /// Lays row `y` of an opaque picture over the rounded rectangle `rect`
    /// (clipped to the canvas, corners of `radius` cut back to what the
    /// rectangle holds): `row` holds the rectangle's pixels of that row,
    /// `B, G, R, 255`, one per column from `rect.x`. Inside the shape the
    /// pixel replaces what is there (an opaque source over anything is
    /// itself, so the straight run is one copy); on the corners' edge it is
    /// scaled by the shape's coverage and composited source-over, so the
    /// edge is anti-aliased against a shadow or a transparent surround.
    /// `y` outside the rectangle or the canvas, or `row` shorter than the
    /// rectangle's visible part, draws nothing. Premultiplied `ARGB8888`
    /// only. Allocates nothing: the frosted backdrop's paint
    /// (`crate::backdrop`).
    pub fn lay_row_rounded(&mut self, rect: Rect, radius: u32, y: u32, row: &[u8]) {
        if rect.width == 0
            || rect.height == 0
            || y < rect.y
            || y - rect.y >= rect.height
            || y >= self.height()
        {
            return;
        }
        let x_end = rect.x.saturating_add(rect.width).min(self.width());
        if rect.x >= x_end || row.len() < (x_end - rect.x) as usize * 4 {
            return;
        }
        let radius = effective_radius(radius, rect.width, rect.height);
        let from_top = y - rect.y;
        let in_band = radius > 0 && (from_top < radius || from_top >= rect.height - radius);
        if !in_band {
            self.copy_run(rect.x, rect.x, x_end, y, row);
            return;
        }
        // A corner row is five stretches: clear, the anti-aliased few,
        // whole (one copy from the left corner through the right), the
        // anti-aliased few, clear. Coverage only grows inward, so the
        // boundaries are found by search, as the gradient fill finds them.
        let covered = |x: u32| rounded_coverage(x, y, rect, radius);
        let left_end = rect.x.saturating_add(radius).min(x_end);
        let seen = first_where(rect.x, left_end, |x| covered(x) > 0);
        let whole = first_where(seen, left_end, |x| covered(x) == 255);
        let right_start = rect
            .x
            .saturating_add(rect.width)
            .saturating_sub(radius)
            .clamp(left_end, x_end);
        let whole_end = first_where(right_start, x_end, |x| covered(x) < 255);
        let gone = first_where(whole_end, x_end, |x| covered(x) == 0);
        for x in (seen..whole).chain(whole_end..gone) {
            self.lay_covered(rect.x, x, y, covered(x), row);
        }
        self.copy_run(rect.x, whole, whole_end, y, row);
    }

    /// Copies `row`'s pixels for columns `from..to` (the row starting at
    /// column `origin`) into row `y`. Clipped by the caller.
    fn copy_run(&mut self, origin: u32, from: u32, to: u32, y: u32, row: &[u8]) {
        if from >= to {
            return;
        }
        let width = self.width() as usize;
        let at = (y as usize * width + from as usize) * 4;
        let len = (to - from) as usize * 4;
        let source = (from - origin) as usize * 4;
        if let (Some(dest), Some(src)) = (
            self.pixels.get_mut(at..at + len),
            row.get(source..source + len),
        ) {
            dest.copy_from_slice(src);
        }
    }

    /// Composites `row`'s pixel for column `x` (the row starting at column
    /// `origin`) at `coverage` over row `y`.
    fn lay_covered(&mut self, origin: u32, x: u32, y: u32, coverage: u8, row: &[u8]) {
        if coverage == 0 {
            return;
        }
        let at = (x - origin) as usize * 4;
        let Some(source) = row.get(at..at + 4) else {
            return;
        };
        let pixel = super::scaled([source[0], source[1], source[2], 255], coverage);
        self.blend_premultiplied(
            i64::from(x),
            i64::from(y),
            pixel,
            Span {
                x: 0,
                width: u32::MAX,
            },
        );
    }

    /// A one-pixel lit edge along the top of the rounded rectangle `rect`
    /// (clipped to the canvas, corners of `radius` cut back to what the
    /// rectangle holds): its first row, `color` at `alpha` blended over
    /// what is there, inside the shape's own coverage and faded linearly
    /// to nothing across each corner square, so the light dies out along
    /// the arcs instead of ending in a hard step. Paint it over the fill
    /// (inside a border, pass the rectangle inside the border). One row,
    /// so the cost is the rectangle's width in pixels: the straight run is
    /// one blended run, and only the `2 × radius` corner pixels compute a
    /// coverage. Premultiplied `ARGB8888` only. Allocates nothing.
    pub fn edge_light(&mut self, rect: Rect, radius: u32, color: Color, alpha: u8) {
        if rect.width == 0 || rect.height == 0 || alpha == 0 || rect.y >= self.height() {
            return;
        }
        let radius = effective_radius(radius, rect.width, rect.height);
        let x_end = rect.x.saturating_add(rect.width).min(self.width());
        if rect.x >= x_end {
            return;
        }
        let y = rect.y;
        let left_end = rect.x.saturating_add(radius).min(x_end);
        let right = u64::from(rect.x) + u64::from(rect.width);
        let right_start = u32::try_from(right - u64::from(radius))
            .unwrap_or(u32::MAX)
            .clamp(left_end, x_end);
        self.blend_run(left_end, right_start, y, alpha, color);
        // The corners: the shape's coverage on the row, times a ramp that
        // is 0 at the rectangle's side and whole where the arc ends,
        // sampled at each pixel's center.
        // (Square corners leave both corner ranges empty; `max` only
        // keeps the division total.)
        let span = (u64::from(radius) * 2).max(1);
        let ramp = |from_side: u64| ((from_side * 2 + 1) * 255 / span).min(255) as u8;
        for x in (rect.x..left_end).chain(right_start..x_end) {
            let from_side = u64::from(x - rect.x).min(right - 1 - u64::from(x));
            let coverage = rounded_coverage(x, y, rect, radius);
            let faded = (u32::from(coverage) * u32::from(ramp(from_side)) + 127) / 255;
            self.blend_at(x, y, faded as u8, alpha, color);
        }
    }

    /// One pixel at `coverage` (0 to 255) of a paint at `alpha`: the two
    /// multiplied, through one blend. Whole coverage at 255 alpha is a
    /// plain store, the bytes an opaque paint always wrote.
    #[inline]
    fn blend_at(&mut self, x: u32, y: u32, coverage: u8, alpha: u8, color: Color) {
        match coverage {
            0 => {}
            255 => self.blend_run(x, x.saturating_add(1), y, alpha, color),
            coverage => {
                // At 255 the product is the coverage itself: skip the
                // division on the opaque path every outline takes.
                let blended = if alpha == 255 {
                    coverage
                } else {
                    ((u32::from(alpha) * u32::from(coverage) + 127) / 255) as u8
                };
                let clip = Span {
                    x: 0,
                    width: self.width(),
                };
                self.blend(i64::from(x), i64::from(y), blended, color, clip);
            }
        }
    }

    /// One corner pixel: the fill's alpha times the circle's coverage,
    /// through one blend.
    fn blend_covered(&mut self, x: u32, y: u32, rect: Rect, radius: u32, alpha: u8, color: Color) {
        let coverage = rounded_coverage(x, y, rect, radius);
        if coverage == 0 {
            return;
        }
        let blended = (u32::from(alpha) * u32::from(coverage) + 127) / 255;
        let clip = Span {
            x: 0,
            width: self.width(),
        };
        self.blend(
            i64::from(x),
            i64::from(y),
            blended.min(255) as u8,
            color,
            clip,
        );
    }

    /// The corner columns of row `y` of a horizontal fade: what
    /// [`Canvas::fill_rounded_hfade_rows`] draws on the shape's corners,
    /// and nothing of the straight columns between them (a caller that
    /// copied a straight row's middle first adds the corners to it).
    pub fn fill_rounded_hfade_corners(
        &mut self,
        rect: Rect,
        radius: u32,
        color: Color,
        alpha: u8,
        reach: u32,
        y: u32,
    ) {
        if rect.width == 0 || rect.height == 0 || alpha == 0 || reach == 0 {
            return;
        }
        let radius = effective_radius(radius, rect.width, rect.height);
        let reach = reach.min(rect.width);
        if y < rect.y || y >= rect.y.saturating_add(rect.height) {
            return;
        }
        let from_top = y - rect.y;
        if radius == 0 || (from_top >= radius && from_top < rect.height - radius) {
            return;
        }
        let x_end = rect.x.saturating_add(reach).min(self.width());
        if rect.x >= x_end {
            return;
        }
        let half_steps = 2 * u64::from(reach);
        let inverse = (1u64 << 32) / half_steps;
        let strength_of = |col: u32| -> u32 {
            let numerator = u64::from(alpha) * (half_steps - 2 * u64::from(col) - 1);
            ((numerator * inverse) >> 32) as u32
        };
        let columns = x_end - rect.x;
        let right_corner = rect.width.saturating_sub(radius);
        let left_end = radius.min(columns);
        let right_start = right_corner.min(columns).max(left_end);
        for col in (0..left_end).chain(right_start..columns) {
            let strength = strength_of(col);
            if strength == 0 {
                continue;
            }
            let coverage = u32::from(rounded_coverage(rect.x + col, y, rect, radius));
            let strength = ((strength * coverage + 127) / 255) as u8;
            if strength > 0 {
                self.blend_covered_pixel(rect.x + col, y, strength, color);
            }
        }
    }

    /// One pixel at `strength` (0 to 255) of a horizontal fade without the
    /// coverage lookup: the corner columns' blend, byte for byte.
    fn blend_covered_pixel(&mut self, x: u32, y: u32, strength: u8, color: Color) {
        if strength == 0 || y >= self.height() || x >= self.width() {
            return;
        }
        let index = (y as usize * self.width() as usize + x as usize) * 4;
        let Some([blue, green, red, pad]) = self.pixels.get_mut(index..index + 4) else {
            return;
        };
        let strength = u32::from(strength);
        let keep = 255 - strength;
        let over = |source: u8, dest: u8| -> u8 {
            let sum = u32::from(source) * strength + u32::from(dest) * keep + 128;
            ((sum + (sum >> 8)) >> 8) as u8
        };
        *blue = over(color.b, *blue);
        *green = over(color.g, *green);
        *red = over(color.r, *red);
        *pad = over(255, *pad);
    }

    /// `color` at `alpha` over columns `from .. to` of row `y`, inside the
    /// canvas, with the rounding of [`Canvas::blend`] (not
    /// [`Canvas::blend_run`], whose 16-bit lane adds the rounding a step
    /// earlier): the middle of a corner row, one constant-alpha run a step.
    fn blend_run_faded(&mut self, from: u32, to: u32, y: u32, alpha: u8, color: Color) {
        if alpha == 0 {
            return;
        }
        let row = y as usize * self.width() as usize * 4;
        let Some(run) = self
            .pixels
            .get_mut(row + from as usize * 4..row + to as usize * 4)
        else {
            return;
        };
        let a = u16::from(alpha);
        let keep = 255 - a;
        let pixel = [color.b, color.g, color.r, 0xff].map(|c| u16::from(c) * a + 128);
        let over: [u16; 16] = std::array::from_fn(|i| pixel[i % 4]);
        let mix = |bytes: &mut [u8], over: &[u16]| {
            for (byte, over) in bytes.iter_mut().zip(over) {
                let x = over + u16::from(*byte) * keep;
                *byte = ((x + (x >> 8)) >> 8) as u8;
            }
        };
        let (quads, rest) = run.as_chunks_mut::<16>();
        for quad in quads {
            mix(quad, &over);
        }
        mix(rest, &over);
    }

    /// `color` at `alpha` over columns `from .. to` of row `y`, both
    /// inside the canvas: the arithmetic of [`Canvas::blend`] on a whole
    /// slice, and a plain store when `alpha` is 255.
    fn blend_run(&mut self, from: u32, to: u32, y: u32, alpha: u8, color: Color) {
        if alpha == 0 {
            return;
        }
        let row = y as usize * self.width() as usize * 4;
        let Some(run) = self
            .pixels
            .get_mut(row + from as usize * 4..row + to as usize * 4)
        else {
            return;
        };
        if alpha == 255 {
            let opaque = [color.b, color.g, color.r, 0xff];
            for pixel in run.as_chunks_mut::<4>().0 {
                *pixel = opaque;
            }
            return;
        }
        // The arithmetic of `blend`, `(over × a + under × (255 − a) + 127)
        // / 255`, in 16-bit lanes so the loop vectorizes: the sum is at
        // most 255 × 255 + 127 = 65 152, and `(x + 1 + (x >> 8)) >> 8` is
        // `x / 255` exactly over that whole range (checked for every value),
        // so the bytes are the per-pixel blend's.
        // Four pixels a step, in fixed-size arrays, so it vectorizes.
        let a = u16::from(alpha);
        let keep = 255 - a;
        let pixel = [color.b, color.g, color.r, 0xff].map(|c| u16::from(c) * a + 127);
        let over: [u16; 16] = std::array::from_fn(|i| pixel[i % 4]);
        let mix = |bytes: &mut [u8], over: &[u16]| {
            for (byte, over) in bytes.iter_mut().zip(over) {
                let x = over + u16::from(*byte) * keep;
                *byte = ((x + 1 + (x >> 8)) >> 8) as u8;
            }
        };
        let (quads, rest) = run.as_chunks_mut::<16>();
        for quad in quads {
            mix(quad, &over);
        }
        mix(rest, &over);
    }
}

/// The first `x` in `from..to` where `test` holds, or `to` when none does,
/// for a `test` that is false and then true across the range (a corner's
/// coverage is monotone along a row): a binary search.
fn first_where(from: u32, to: u32, test: impl Fn(u32) -> bool) -> u32 {
    let (mut low, mut high) = (from, to.max(from));
    while low < high {
        let mid = low + (high - low) / 2;
        if test(mid) {
            high = mid;
        } else {
            low = mid + 1;
        }
    }
    low
}

/// The gradient's color at row `row` of `rows`: sampled at the row's
/// center, so a two-row fill is not the stops themselves and a one-row
/// fill is their midpoint. Equal stops short-circuit to the stop.
pub fn row_color(top: Color, bottom: Color, row: u32, rows: u32) -> Color {
    if top == bottom {
        return top;
    }
    let toward = (u64::from(row) * 2 + 1) * 255 / (u64::from(rows) * 2);
    top.mix(bottom, toward.min(255) as u8)
}

/// The rounded-rectangle coverage of the pixel at `(x, y)` (0 to 255):
/// 255 in the straight runs, the circle's analytic coverage in the
/// corners (a pixel's center within half a pixel of the circle, as the
/// bar's own corner tables read it). `radius` is already
/// [`effective_radius`].
pub(super) fn rounded_coverage(x: u32, y: u32, rect: Rect, radius: u32) -> u8 {
    if radius == 0 {
        return 255;
    }
    // Widened: a rectangle at the edge of `u32` must not overflow.
    let (left, top) = (i64::from(rect.x), i64::from(rect.y));
    let (right, bottom) = (left + i64::from(rect.width), top + i64::from(rect.height));
    let (x, y, edge) = (i64::from(x), i64::from(y), i64::from(radius));
    let r = f64::from(radius);
    let cx = if x < left + edge {
        (left + edge) as f64 - (x as f64 + 0.5)
    } else if x >= right - edge {
        (x as f64 + 0.5) - (right - edge) as f64
    } else {
        return 255;
    };
    let cy = if y < top + edge {
        (top + edge) as f64 - (y as f64 + 0.5)
    } else if y >= bottom - edge {
        (y as f64 + 0.5) - (bottom - edge) as f64
    } else {
        return 255;
    };
    let distance = (cx * cx + cy * cy).sqrt();
    ((r + 0.5 - distance).clamp(0.0, 1.0) * 255.0).round() as u8
}

#[cfg(test)]
mod alpha_tests;
#[cfg(test)]
mod tests;
