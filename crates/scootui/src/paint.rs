//! Pixels: the drawing the bar does, with no Wayland objects, so it is
//! tested on plain byte slices. A [`Canvas`] over an `XRGB8888` or
//! premultiplied `ARGB8888` buffer (4 bytes a pixel, little-endian), with
//! full-height span fills, glyph coverage blended over what is there, and the
//! bar's rounded corners. This is the pure canvas that
//! `https://linear.app/yackey-labs/issue/YAC-973` extracted.

use crate::color::Color;

mod depth;
mod layer;
mod rounded;

pub use depth::{MAX_BLUR, MAX_OFFSET, Pad, Shadow, ShadowSpec};
pub use layer::{Layer, MAX_LAYER_PIXELS};
pub use rounded::row_color;

#[cfg(test)]
mod tests;

/// A horizontal span of the bar: `x .. x + width`, in device pixels. Each
/// module owns one, full height.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Span {
    pub x: u32,
    pub width: u32,
}

impl Span {
    pub fn end(self) -> u32 {
        self.x.saturating_add(self.width)
    }
}

/// The bar's rounded corners: the coverage (0 to 255, how much of the pixel
/// is inside the bar) of the top-left quadrant, `radius` × `radius` pixels,
/// which the other three mirror. Analytic, no supersampling: a pixel's
/// coverage is how far its center sits inside the circle, as a fraction of
/// a pixel. Built once per radius (the scene caches it), read every time
/// the background is painted.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Corners {
    radius: u32,
    coverage: Vec<u8>,
}

impl Corners {
    /// Square corners: nothing is cut.
    pub const NONE: Self = Self {
        radius: 0,
        coverage: Vec::new(),
    };

    /// Corners of `radius` device pixels.
    pub fn new(radius: u32) -> Self {
        let r = radius as usize;
        let mut coverage = Vec::with_capacity(r * r);
        let edge = radius as f32;
        for y in 0..r {
            for x in 0..r {
                let dx = edge - (x as f32 + 0.5);
                let dy = edge - (y as f32 + 0.5);
                coverage.push(corner_coverage(edge, dx, dy));
            }
        }
        Self { radius, coverage }
    }

    pub fn radius(&self) -> u32 {
        self.radius
    }

    /// The coverage at quadrant pixel `(x, y)`, for the region tests
    /// (kept alongside `radius` so those call sites move unchanged).
    pub fn coverage_at(&self, x: u32, y: u32) -> u8 {
        self.at(x as usize, y as usize)
    }

    /// The coverage of quadrant pixel `(x, y)`, from the corner; 0 outside
    /// the table.
    fn at(&self, x: usize, y: usize) -> u8 {
        let r = self.radius as usize;
        if x >= r {
            return 255;
        }
        self.coverage.get(y * r + x).copied().unwrap_or(255)
    }
}

/// The coverage (0 to 255) of a pixel whose center is `dx` and `dy` from the
/// center of a circle of `radius`: how far inside it sits, in pixels,
/// clamped to one. The one formula the bar's corners and the pill share.
fn corner_coverage(radius: f32, dx: f32, dy: f32) -> u8 {
    let inside = radius - dx.hypot(dy) + 0.5;
    (inside.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// `pixel` (`b, g, r, a`, premultiplied) with every channel scaled by
/// `coverage` out of 255, rounded.
fn scaled(pixel: [u8; 4], coverage: u8) -> [u8; 4] {
    let scale = |c: u8| ((u32::from(c) * u32::from(coverage) + 127) / 255) as u8;
    pixel.map(scale)
}

/// An `XRGB8888` or premultiplied `ARGB8888` image `width` × `height`, rows packed (`stride = width ×
/// 4`). Every access is bounds-checked: a draw outside it is clipped, never
/// a panic.
pub struct Canvas<'a> {
    pixels: &'a mut [u8],
    width: u32,
    height: u32,
}

impl<'a> Canvas<'a> {
    /// `None` if `pixels` is shorter than `width × height` pixels.
    pub fn new(pixels: &'a mut [u8], width: u32, height: u32) -> Option<Self> {
        let needed = (width as usize)
            .checked_mul(height as usize)?
            .checked_mul(4)?;
        (pixels.len() >= needed).then_some(Self {
            pixels,
            width,
            height,
        })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// The canvas without its first `rows` rows: the same pixels seen from
    /// `rows` lower, so a paint written for a surface that starts at the
    /// top lands that much further down. Empty when `rows` reaches the
    /// bottom.
    pub fn below(&mut self, rows: u32) -> Canvas<'_> {
        let rows = rows.min(self.height);
        let skipped = rows as usize * self.width as usize * 4;
        let pixels = self.pixels.get_mut(skipped..).unwrap_or_default();
        Canvas {
            pixels,
            width: self.width,
            height: self.height - rows,
        }
    }

    /// The rows `y .. y + height` as a canvas: the bar's own rect inside a
    /// taller shadowed surface, so module paints written for a bar land in
    /// the bar and never in its shadow. Clipped to what the canvas holds;
    /// empty when `y` reaches the bottom. Allocates nothing.
    pub fn window(&mut self, y: u32, height: u32) -> Canvas<'_> {
        let y = y.min(self.height);
        let height = height.min(self.height.saturating_sub(y));
        let skipped = y as usize * self.width as usize * 4;
        let kept = height as usize * self.width as usize * 4;
        let pixels = self
            .pixels
            .get_mut(skipped..)
            .and_then(|pixels| pixels.get_mut(..kept))
            .unwrap_or_default();
        Canvas {
            pixels,
            width: self.width,
            height,
        }
    }

    /// Copies the pixels of row `from` in `span` onto row `to` (a painter
    /// whose rows come out the same paints one and copies it). Clipped to
    /// the canvas; rows outside it copy nothing. Allocates nothing.
    pub fn copy_row(&mut self, from: u32, to: u32, span: Span) {
        if from >= self.height || to >= self.height || from == to {
            return;
        }
        let x0 = span.x.min(self.width) as usize;
        let x1 = span.x.saturating_add(span.width).min(self.width) as usize;
        if x0 >= x1 {
            return;
        }
        let stride = self.width as usize * 4;
        let source = from as usize * stride + x0 * 4..from as usize * stride + x1 * 4;
        self.pixels
            .copy_within(source, to as usize * stride + x0 * 4);
    }

    /// Copies row `y`'s pixels in `span` into `out` (4 bytes a pixel, from
    /// its start), as many as both hold: the pixels under a list, saved so
    /// a fade mask can blend back toward them ([`Self::fade_row_toward`]).
    /// Rows and columns outside the canvas copy nothing. Allocates nothing.
    pub fn save_row(&self, y: u32, span: Span, out: &mut [u8]) {
        if y >= self.height {
            return;
        }
        let x0 = span.x.min(self.width) as usize;
        let x1 = span.x.saturating_add(span.width).min(self.width) as usize;
        let stride = self.width as usize * 4;
        let start = y as usize * stride + x0 * 4;
        let len = ((x1.saturating_sub(x0)) * 4).min(out.len());
        if let (Some(src), Some(dst)) = (self.pixels.get(start..start + len), out.get_mut(..len)) {
            dst.copy_from_slice(src);
        }
    }

    /// Blends row `y` in `span` back toward `saved` (what
    /// [`Self::save_row`] took from the same place), keeping `keep` out of
    /// 255 of what is drawn now: a mask's soft edge. Clipped like
    /// `save_row`; allocates nothing.
    pub fn fade_row_toward(&mut self, y: u32, span: Span, saved: &[u8], keep: u8) {
        if y >= self.height || keep == 255 {
            return;
        }
        let x0 = span.x.min(self.width) as usize;
        let x1 = span.x.saturating_add(span.width).min(self.width) as usize;
        let stride = self.width as usize * 4;
        let start = y as usize * stride + x0 * 4;
        let len = ((x1.saturating_sub(x0)) * 4).min(saved.len());
        let (k, back) = (u32::from(keep), 255 - u32::from(keep));
        if let (Some(dst), Some(src)) = (self.pixels.get_mut(start..start + len), saved.get(..len))
        {
            for (d, &s) in dst.iter_mut().zip(src) {
                *d = ((u32::from(*d) * k + u32::from(s) * back + 127) / 255) as u8;
            }
        }
    }

    /// Fills the full-height `span`, clipped to the canvas, with `color`.
    #[allow(dead_code)] // Only the workspaces module reads it; the bar fills through `fill_shaped`.
    pub fn fill_span(&mut self, span: Span, color: Color) {
        let x0 = span.x.min(self.width) as usize;
        let x1 = span.end().min(self.width) as usize;
        if x0 >= x1 {
            return;
        }
        let pixel = color.xrgb8888().to_le_bytes();
        let stride = self.width as usize * 4;
        for row in self
            .pixels
            .chunks_exact_mut(stride)
            .take(self.height as usize)
        {
            if let Some(run) = row.get_mut(x0 * 4..x1 * 4) {
                for chunk in run.as_chunks_mut::<4>().0 {
                    chunk.copy_from_slice(&pixel);
                }
            }
        }
    }

    /// Fills rows `y0 .. y1` of `span`, both clipped to the canvas, with
    /// `color`, opaque: the separators' lines.
    pub fn fill_rect(&mut self, span: Span, y0: u32, y1: u32, color: Color) {
        let x0 = span.x.min(self.width) as usize;
        let x1 = span.end().min(self.width) as usize;
        let (y0, y1) = (y0.min(self.height) as usize, y1.min(self.height) as usize);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let pixel = color.xrgb8888().to_le_bytes();
        let stride = self.width as usize * 4;
        for row in self.pixels.chunks_exact_mut(stride).take(y1).skip(y0) {
            if let Some(run) = row.get_mut(x0 * 4..x1 * 4) {
                for chunk in run.as_chunks_mut::<4>().0 {
                    chunk.copy_from_slice(&pixel);
                }
            }
        }
    }

    /// Clears the canvas to transparent black, for a surface whose corners
    /// are cut (a rounded popup's `ARGB8888` buffer): what the rounded
    /// fills then draw over.
    #[cfg_attr(not(feature = "widgets"), allow(dead_code))] // Only the popup's paint clears.
    pub fn clear(&mut self) {
        self.pixels.fill(0);
    }

    /// Fills the rounded rectangle `x0 .. x1` by `y0 .. y1`, clipped to the
    /// canvas, with `color` opaque. `corners` is the rectangle's own corner
    /// table ([`Corners::new`] of its radius, cut back to what the rectangle
    /// holds before it was built), reused across frames; with square corners
    /// this is a plain fill. The straight runs are written whole, the corner
    /// pixels blended over what is there, so an inner fill composites over
    /// an outer one. No allocation. Only for a buffer with an alpha channel:
    /// on an `XRGB8888` buffer the blend would corrupt the pad byte.
    #[cfg_attr(not(feature = "widgets"), allow(dead_code))] // Only the popup's paint rounds.
    pub fn fill_rounded(
        &mut self,
        x0: u32,
        y0: u32,
        x1: u32,
        y1: u32,
        color: Color,
        corners: &Corners,
    ) {
        let (x0, x1) = (x0.min(self.width) as usize, x1.min(self.width) as usize);
        let (y0, y1) = (y0.min(self.height) as usize, y1.min(self.height) as usize);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        if corners.radius == 0 {
            self.fill_rect(
                Span {
                    x: x0 as u32,
                    width: (x1 - x0) as u32,
                },
                y0 as u32,
                y1 as u32,
                color,
            );
            return;
        }
        let radius = corners.radius as usize;
        if x0.saturating_add(radius) > x1.saturating_sub(radius) {
            // A table that does not fit its rectangle (the canvas clipped
            // it, or a programming error: the popup cuts the radius back
            // first): square, not a panic. The bytes are the same opaque
            // ones either way.
            self.fill_rect(
                Span {
                    x: x0 as u32,
                    width: (x1 - x0) as u32,
                },
                y0 as u32,
                y1 as u32,
                color,
            );
            return;
        }
        let pixel = color.argb8888(255).to_le_bytes();
        let width = self.width;
        let full = Span { x: 0, width };
        for y in y0..y1 {
            let from_edge = (y - y0).min(y1 - 1 - y);
            if from_edge >= radius {
                self.fill_rect(
                    Span {
                        x: x0 as u32,
                        width: (x1 - x0) as u32,
                    },
                    y as u32,
                    y as u32 + 1,
                    color,
                );
                continue;
            }
            self.fill_rect(
                Span {
                    x: (x0 + radius) as u32,
                    width: (x1 - x0 - 2 * radius) as u32,
                },
                y as u32,
                y as u32 + 1,
                color,
            );
            // The table is symmetric: the left pixel and its mirror share
            // one coverage.
            for lx in 0..radius {
                let coverage = corners.at(lx, from_edge);
                if coverage == 0 {
                    continue;
                }
                for x in [x0 + lx, x1 - 1 - lx] {
                    if coverage == 255 {
                        let cell = (y * width as usize + x) * 4;
                        if let Some(dest) = self.pixels.get_mut(cell..cell + 4) {
                            dest.copy_from_slice(&pixel);
                        }
                    } else {
                        self.blend(x as i64, y as i64, coverage, color, full);
                    }
                }
            }
        }
    }

    /// Restores the rounded frame's own edge over the rectangle `x0 .. x1`
    /// by `y0 .. y1`'s four corner squares: pixels the content painted
    /// outside the frame's inner shape return to the frame's colors, so
    /// text, hover fills and slider ends are clipped to the rounded shape.
    /// Pixels fully inside keep what the content drew. `frame` is the
    /// border's width in device pixels, `frame_color` its color and `fill`
    /// the inside's; `outer` and `inner` are the frame's own corner tables
    /// (the [`crate::popup::Round`]). No allocation.
    #[allow(clippy::too_many_arguments)] // A paint helper, as the bar's own are.
    #[cfg_attr(not(feature = "widgets"), allow(dead_code))] // Only the popup's paint restores.
    pub fn restore_frame_edge(
        &mut self,
        x0: u32,
        y0: u32,
        x1: u32,
        y1: u32,
        frame: u32,
        frame_color: Color,
        fill: Color,
        outer: &Corners,
        inner: &Corners,
    ) {
        let radius = outer.radius as usize;
        if radius == 0 {
            return;
        }
        let frame_px = frame_color.argb8888(255);
        let fill_px = fill.argb8888(255);
        let edge = |coverage: u8, inside: u8| {
            let framed = scaled(frame_px.to_le_bytes(), coverage);
            let over = |fg: u8, bg: u8| {
                ((u32::from(fg) * u32::from(inside)
                    + u32::from(bg) * (255 - u32::from(inside))
                    + 127)
                    / 255) as u8
            };
            [
                over(fill_px.to_le_bytes()[0], framed[0]),
                over(fill_px.to_le_bytes()[1], framed[1]),
                over(fill_px.to_le_bytes()[2], framed[2]),
                over(fill_px.to_le_bytes()[3], framed[3]),
            ]
        };
        let (ix0, iy0) = (x0.saturating_add(frame), y0.saturating_add(frame));
        let (ix1, iy1) = (x1.saturating_sub(frame), y1.saturating_sub(frame));
        // The table is symmetric: a pixel's coverage is its distance from
        // the rectangle's edges, whichever corner square it is in.
        for (cx, cy) in [
            (x0, y0),
            (x1.saturating_sub(radius as u32), y0),
            (x0, y1.saturating_sub(radius as u32)),
            (
                x1.saturating_sub(radius as u32),
                y1.saturating_sub(radius as u32),
            ),
        ] {
            for ly in 0..radius {
                for lx in 0..radius {
                    let (x, y) = (cx.saturating_add(lx as u32), cy.saturating_add(ly as u32));
                    if x >= self.width || y >= self.height {
                        continue;
                    }
                    let coverage = outer.at(
                        (x.saturating_sub(x0)).min(x1.saturating_sub(x + 1)) as usize,
                        (y.saturating_sub(y0)).min(y1.saturating_sub(y + 1)) as usize,
                    );
                    let inside = if x >= ix0 && x < ix1 && y >= iy0 && y < iy1 {
                        inner.at(
                            ((x - ix0).min(ix1 - 1 - x)) as usize,
                            ((y - iy0).min(iy1 - 1 - y)) as usize,
                        )
                    } else {
                        0
                    };
                    if coverage == 255 && inside == 255 {
                        continue;
                    }
                    let cell = (y as usize * self.width as usize + x as usize) * 4;
                    if let Some(dest) = self.pixels.get_mut(cell..cell + 4) {
                        dest.copy_from_slice(&edge(coverage, inside));
                    }
                }
            }
        }
    }

    /// Fills the rounded rectangle `span` x rows `y0 .. y1`, clipped to the
    /// canvas, with `color`: corners of `radius` (cut back to what it can
    /// hold), antialiased over what is there, the rest opaque. The
    /// active-workspace pill. No allocation: a corner pixel's coverage is
    /// computed as [`Corners::new`] does, only for the few in the corners,
    /// and everything else is whole-row runs.
    #[allow(dead_code)] // Only the workspaces module draws a pill.
    pub fn fill_pill(&mut self, span: Span, y0: u32, y1: u32, radius: u32, color: Color) {
        let (w, h) = (span.width, y1.saturating_sub(y0));
        let radius = radius.min(w / 2).min(h / 2);
        if radius == 0 {
            self.fill_rect(span, y0, y1, color);
            return;
        }
        self.fill_rect(
            span,
            y0.saturating_add(radius),
            y1.saturating_sub(radius),
            color,
        );
        let r = radius as f32;
        let pixel = color.xrgb8888().to_le_bytes();
        let clip = Span {
            x: 0,
            width: self.width,
        };
        for ly in (0..radius).chain(h - radius..h) {
            let y = y0.saturating_add(ly);
            if y >= self.height {
                break;
            }
            let dy = if ly < radius {
                r - (ly as f32 + 0.5)
            } else {
                (ly as f32 + 0.5) - (h - radius) as f32
            };
            self.fill_rect(
                Span {
                    x: span.x.saturating_add(radius),
                    width: w - 2 * radius,
                },
                y,
                y.saturating_add(1),
                color,
            );
            for lx in (0..radius).chain(w - radius..w) {
                let x = span.x.saturating_add(lx);
                if x >= self.width {
                    break;
                }
                let dx = if lx < radius {
                    r - (lx as f32 + 0.5)
                } else {
                    (lx as f32 + 0.5) - (w - radius) as f32
                };
                match corner_coverage(r, dx, dy) {
                    0 => {}
                    255 => {
                        let at = (y as usize * self.width as usize + x as usize) * 4;
                        if let Some(dest) = self.pixels.get_mut(at..at + 4) {
                            dest.copy_from_slice(&pixel);
                        }
                    }
                    coverage => self.blend(i64::from(x), i64::from(y), coverage, color, clip),
                }
            }
        }
    }

    /// The stored bytes of the pixel at `(x, y)` (`b, g, r, a`,
    /// premultiplied on an `ARGB8888` buffer), or `None` outside the
    /// canvas: what a module reads of its own background before drawing
    /// over it.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let at = (y as usize * self.width as usize + x as usize) * 4;
        let p = self.pixels.get(at..at + 4)?;
        Some([p[0], p[1], p[2], p[3]])
    }

    /// Paints the pill `span` x `y0 .. y1` (corners of `radius`, cut back
    /// to what it holds; clipped to the canvas) with stored pixels: each
    /// row `y` takes `ground(y)` (premultiplied bytes, as [`Canvas::pixel`]
    /// reads them), whole inside the shape and mixed by coverage at its
    /// antialiased edge. Puts back what was under something drawn since
    /// (a translucent fill, a chip, a gradient's row), rather than an
    /// opaque color: a badge's cutout over its icon. Only the shape's own
    /// pixels are visited. No allocation.
    pub fn fill_pill_from(
        &mut self,
        span: Span,
        y0: u32,
        y1: u32,
        radius: u32,
        ground: impl Fn(u32) -> [u8; 4],
    ) {
        let (w, h) = (span.width, y1.saturating_sub(y0));
        let radius = radius.min(w / 2).min(h / 2);
        let r = radius as f32;
        for ly in 0..h {
            let y = y0.saturating_add(ly);
            if y >= self.height {
                break;
            }
            let pixel = ground(y);
            let dy = if ly < radius {
                Some(r - (ly as f32 + 0.5))
            } else if ly >= h - radius {
                Some((ly as f32 + 0.5) - (h - radius) as f32)
            } else {
                None
            };
            for lx in 0..w {
                let x = span.x.saturating_add(lx);
                if x >= self.width {
                    break;
                }
                let dx = if lx < radius {
                    Some(r - (lx as f32 + 0.5))
                } else if lx >= w - radius {
                    Some((lx as f32 + 0.5) - (w - radius) as f32)
                } else {
                    None
                };
                let coverage = match (dx, dy) {
                    (Some(dx), Some(dy)) => corner_coverage(r, dx, dy),
                    _ => 255,
                };
                let at = (y as usize * self.width as usize + x as usize) * 4;
                let Some(dest) = self.pixels.get_mut(at..at + 4) else {
                    continue;
                };
                let c = u32::from(coverage);
                for (d, &s) in dest.iter_mut().zip(&pixel) {
                    *d = ((u32::from(s) * c + u32::from(*d) * (255 - c) + 127) / 255) as u8;
                }
            }
        }
    }

    /// Fills the full-height `span`, clipped to the canvas, with `color` at
    /// `alpha` (premultiplied), less the pixels `corners` cuts from the
    /// canvas's four corners (partly, at their edge). With square corners,
    /// or a canvas too small to hold them (`2 × radius` past a side), this
    /// is a plain fill.
    pub fn fill_shaped(&mut self, span: Span, color: Color, alpha: u8, corners: &Corners) {
        let x0 = span.x.min(self.width) as usize;
        let x1 = span.end().min(self.width) as usize;
        if x0 >= x1 {
            return;
        }
        let pixel = color.argb8888(alpha).to_le_bytes();
        let (width, height) = (self.width as usize, self.height as usize);
        let radius = corners.radius as usize;
        let cut = if radius > 0 && radius * 2 <= width.min(height) {
            radius
        } else {
            0
        };
        let stride = width * 4;
        for (y, row) in self
            .pixels
            .chunks_exact_mut(stride)
            .take(height)
            .enumerate()
        {
            let Some(run) = row.get_mut(x0 * 4..x1 * 4) else {
                continue;
            };
            for chunk in run.as_chunks_mut::<4>().0 {
                chunk.copy_from_slice(&pixel);
            }
            if cut == 0 || (y >= cut && y < height - cut) {
                continue;
            }
            let from_edge = y.min(height - 1 - y);
            for x in x0..x1.min(cut) {
                let at = x * 4;
                row[at..at + 4].copy_from_slice(&scaled(pixel, corners.at(x, from_edge)));
            }
            for x in x0.max(width - cut)..x1 {
                let at = x * 4;
                row[at..at + 4]
                    .copy_from_slice(&scaled(pixel, corners.at(width - 1 - x, from_edge)));
            }
        }
    }

    /// Blends `color` at `coverage` (0 to 255) over the pixel at `(x, y)`,
    /// if it is inside `clip` and the canvas.
    pub fn blend(&mut self, x: i64, y: i64, coverage: u8, color: Color, clip: Span) {
        if coverage == 0
            || x < i64::from(clip.x)
            || x >= i64::from(clip.end())
            || x < 0
            || y < 0
            || x >= i64::from(self.width)
            || y >= i64::from(self.height)
        {
            return;
        }
        // Both within the canvas, whose size in bytes is a `usize`.
        let index = (y as usize * self.width as usize + x as usize) * 4;
        let Some([blue, green, red, pad]) = self.pixels.get_mut(index..index + 4) else {
            return;
        };
        let alpha = u32::from(coverage);
        let mix = |over: u8, under: u8| -> u8 {
            // Rounded (a × c + b × (255 − c)) / 255: at most 255.
            ((u32::from(over) * alpha + u32::from(under) * (255 - alpha) + 127) / 255) as u8
        };
        *blue = mix(color.b, *blue);
        *green = mix(color.g, *green);
        *red = mix(color.r, *red);
        // Premultiplied: the alpha channel is blended like the others,
        // with an opaque source (a no-op on an opaque pixel, and the pad
        // byte of `XRGB8888` is not read).
        *pad = mix(0xff, *pad);
    }

    /// Blends `pixel` (`b, g, r, a`, premultiplied: an image's) over the
    /// pixel at `(x, y)`, if it is inside `clip` and the canvas: the
    /// source-over `src + dst × (255 − a) ÷ 255` on every channel.
    pub fn blend_premultiplied(&mut self, x: i64, y: i64, pixel: [u8; 4], clip: Span) {
        if pixel[3] == 0
            || x < i64::from(clip.x)
            || x >= i64::from(clip.end())
            || x < 0
            || y < 0
            || x >= i64::from(self.width)
            || y >= i64::from(self.height)
        {
            return;
        }
        let index = (y as usize * self.width as usize + x as usize) * 4;
        let Some(dest) = self.pixels.get_mut(index..index + 4) else {
            return;
        };
        let keep = 255 - u32::from(pixel[3]);
        for (d, &s) in dest.iter_mut().zip(&pixel) {
            // At most `s + d`, which a valid premultiplied pixel keeps
            // within 255; clamped in case the source is not valid.
            *d = (u32::from(s) + (u32::from(*d) * keep + 127) / 255).min(255) as u8;
        }
    }

    /// The alpha byte at `(x, y)`, for tests.
    #[cfg(test)]
    pub fn alpha_at(&self, x: u32, y: u32) -> u8 {
        self.pixels[(y as usize * self.width as usize + x as usize) * 4 + 3]
    }

    /// The pixel at `(x, y)` as `[r, g, b]`, for tests.
    #[cfg(test)]
    pub fn at(&self, x: u32, y: u32) -> [u8; 3] {
        let index = (y as usize * self.width as usize + x as usize) * 4;
        let p = &self.pixels[index..index + 4];
        [p[2], p[1], p[0]]
    }
}
