//! Compositor-side rounded window corners (`[appearance] corner_radius`).
//!
//! Windows are client surfaces; the compositor cannot ask the client to draw
//! itself round. What it can do is draw less of the window: each window
//! element is wrapped in [`Rounded`], which cuts the four corners (row by row)
//! out of every draw and shrinks the element's opaque region to match, so
//! whatever is below shows through the corners. Popups are gathered
//! separately and never wrapped -- menus stay square by decision, and a popup
//! usually extends past its parent's rect, so the parent's clip must not
//! touch it.
//!
//! # Why the opaque region and the draw clip are one atomic change
//!
//! Neither half is correct alone:
//!
//! - Opaque-only (no draw clip) changes no pixel -- the window still paints
//!   its full rect -- while pointlessly compositing what is below. Pure
//!   slowdown, zero visual change.
//! - Draw-clip-only (no opaque change) is a persistent-artifact bug: the
//!   damage tracker trusts the full-rect opaque claim and never redraws what
//!   is below the cut corners, so the corners show stale pixels until some
//!   unrelated damage repaints them.
//!
//! [`Rounded`] therefore always does both, computed from the same radius, so
//! the two cannot drift apart.
//!
//! # Anti-aliased where the outside is known, a staircase where it is not
//!
//! A per-pixel mask on the window needs per-pixel blending the pixman path
//! cannot express through Smithay's renderer-agnostic `draw` (damage rects
//! are the only clip). So the window is cut by rect lists only, row by row
//! ([`mask::CornerMask`]), and the smoothing happens around it:
//!
//! - **A window under an opaque ring** is cut where a pixel has no coverage
//!   at all, so its partly covered edge pixels draw whole, and a small
//!   fringe image above each corner blends the ring color back in at `255 -
//!   coverage` (see `fringe.rs`). The ring is the color just outside the
//!   corner -- it is drawn under the window -- so the edge comes out
//!   anti-aliased, on pixman and GLES alike. The ring's own outer edge is
//!   painted with coverage alpha into its strip buffers, which already carry
//!   alpha.
//! - **A window under a translucent ring** (the faint edge the shipped looks
//!   draw around unfocused windows) cannot be blended over like that: what
//!   shows outside its corner is the ring over whatever is behind the
//!   window. So the ring is painted under its partly covered pixels too, the
//!   window is cut where coverage is full, and each partly covered pixel is
//!   drawn again on its own at its coverage as alpha (see `blend.rs`): one
//!   draw per coverage step, exact over any wallpaper.
//! - **A window with no ring** (`focus_ring_width = 0`, an unfocused
//!   window under `focus_ring_inactive_width = 0`, or a ring color whose
//!   alpha is 0: see `Appearance::painted_ring_width`) keeps the pixel-center
//!   staircase: what lies outside its corner (wallpaper, another window) is
//!   unknown, so there is nothing to blend toward. At the radii people
//!   configure (8-16px) that still reads as rounded at a glance.
//!
//! `radius = 1` cuts nothing on the staircase path: the corner pixel's
//! center is still inside the circle (see `cut_width`), so a radius of 1
//! renders square. That is the pixel-center rule applied uniformly, not a
//! special case, and it is pinned by test.
//!
//! # The client's margin
//!
//! A client that draws its own decorations can paint outside its
//! `xdg_surface` window geometry: Chrome's custom frame is a 1px square
//! border one pixel outside it, GTK's is a shadow. The corner cut and the
//! ring are both computed from the geometry, so the margin used to show in
//! the layout gap, square, past the ring's curve (gh #818).
//! [`Rounded::clipped_to`] therefore also clips the draw, and the opaque
//! region, to the geometry rect. The two halves are one atomic change for
//! the same reason as the corners: an opaque claim reaching past the bounds
//! would let the damage tracker skip what is below pixels the draw leaves
//! untouched.
//!
//! Only the window's own surface tree is clipped (popups are never
//! wrapped), and only where the radius is non-zero, because that is the one
//! case that already pays for a wrapper. A session with `corner_radius = 0`
//! keeps the unwrapped fast path and draws the margin as it always did.
//! The bounds are the geometry as laid out (`clip_rect` of the mapped
//! location and the committed geometry size), not the drawn rect: a client
//! whose geometry overhangs its slot for a frame or two (see `drawn.rs`)
//! keeps drawing that overhang over the ring, exactly as before. At a
//! fractional scale the geometry edge is rounded to the nearest physical
//! pixel, the same rounding the ring's inner edge uses, so the two meet.
//!
//! # One truth, three consumers
//!
//! The window clip ([`Rounded`]), the focus-ring paint ([`paint_ring`]) and
//! the fringe all read one [`mask::CornerMask`] per corner radius, and
//! share [`clip_rect`]: the ring's inner edge is the window's smooth cut
//! computed by the same table, so window and ring tile every corner pixel
//! with no gap and no overlap, and the fringe covers exactly the pixels the
//! window draws partly.
//!
//! # Cost model
//!
//! Per window element per frame, when the radius is non-zero: one damage
//! filter over a handful of rects (allocation-free once warm, through a per-thread
//! scratch buffer) plus ~4 extra pixman composite ops per radius pixel, and
//! for a ringed window four small fringe composites (`radius` square each).
//! The tables behind both are cached (`CornerMasks`, `FringeCache`) and
//! rebuilt only on a radius, profile, color or scale change. The
//! opacity loss the ticket prices is separate and real: a window fully behind
//! a rounded one can no longer be skipped, because its corner pixels are now
//! visible. Both are measured, not reasoned about -- see the benchmark.
//!
//! `corner_radius = 0` wraps nothing and paints nothing new: the gather path
//! (`render/elements.rs`'s `window_elements`) pushes each window's own
//! `AsRenderElements` output unwrapped, and the ring keeps its four solid
//! rects. (Around the same rect as the rounded path: what the window drew,
//! `drawn.rs` -- which for a window that fills its slot, the common case, is
//! the slot.)

use std::cell::RefCell;
use std::sync::Arc;

use scoot_core::Rect;
use smithay::backend::renderer::Renderer;
use smithay::backend::renderer::element::{Element, Id, Kind, RenderElement, UnderlyingStorage};
use smithay::backend::renderer::utils::{CommitCounter, DamageSet, OpaqueRegions};
use smithay::utils::user_data::UserDataMap;
use smithay::utils::{
    Buffer as BufferSpace, Logical, Physical, Point, Rectangle, Scale, Size, Transform,
};

pub mod blend;
pub mod fringe;
pub mod mask;

use blend::DrawAtAlpha;
use fringe::scaled;
use mask::{CornerMask, CornerProfile};

/// The configured radius made effective for one window: clamped into
/// `0..=min(w, h) / 2`, so a radius larger than the window rounds it into a
/// stadium/circle rather than cutting into negative geometry.
///
/// Non-positive window dimensions (a zero-size window) yield 0 -- nothing to
/// round -- instead of a clamp panic. Pure and unit-tested.
pub fn effective_radius(configured: i32, w: i32, h: i32) -> i32 {
    if w <= 0 || h <= 0 {
        return 0;
    }
    configured.max(0).min(w.min(h) / 2)
}

/// How many pixels of one corner row lie outside the quarter circle: `row`
/// counts from the outer edge (`0` is the outermost row), `radius` is in the
/// same physical pixels.
///
/// Pixel-center rule: a pixel draws iff its center is inside the circle, so
/// `cut_width` is the count of pixels in `0..radius` whose center is outside.
/// Closed form of that predicate -- `covers` in the tests below is the
/// independent per-pixel oracle, and a differential test pins the two equal
/// on every radius `0..=64` plus spot larges, so a formula slip fails loudly
/// rather than drawing a wrong staircase.
///
/// The `ceil` cannot produce a tie either way: pixel centers sit on
/// half-integers while the circle equation in those coordinates is `2 (mod
/// 4) == 0 (mod 4)` -- unsatisfiable -- so no pixel center is ever exactly
/// *on* the circle.
pub fn cut_width(radius: i32, row: i32) -> i32 {
    debug_assert!(radius >= 0 && row >= 0 && row < radius);
    let r = f64::from(radius);
    // Pixel-center distance from the outer edge; the circle's center is one
    // radius in from each edge.
    let dy = r - (f64::from(row) + 0.5);
    let dx = (r * r - dy * dy).sqrt();
    // Pixels with index `i` draw where `i + 0.5 >= r - dx`: everything below
    // that bound is cut.
    (r - dx - 0.5).ceil() as i32
}

/// One window's outer rect in physical output pixels: `rect`, the part of
/// its slot the window drew (`drawn.rs` -- the layout placement clamped to
/// the window's committed size), converted the way surface-element
/// locations are
/// (`to_physical_precise_round`, so the clip and the drawn content agree on
/// where the window starts) with the size scaled and rounded (so they agree
/// on where it ends).
///
/// Shared by the window clip and the ring paint -- see the module doc -- so
/// the two edges coincide by construction rather than by matching
/// conversions written twice.
pub fn clip_rect(rect: Rect, scale: f64) -> Rectangle<i32, Physical> {
    let loc = Point::<i32, _>::from((rect.x, rect.y)).to_physical_precise_round(scale);
    let size = (
        (f64::from(rect.w) * scale).round() as i32,
        (f64::from(rect.h) * scale).round() as i32,
    );
    Rectangle::new(loc, size.into())
}

/// The configured radius as a corner extent in physical pixels, clamped to
/// the clip: what [`Rounded`], the ring paint and the fringe all consume.
/// For the circular profile that is the radius itself; the continuous curve
/// spreads over [`CornerProfile::extent`] of it. Saturates rather than
/// overflowing on absurd configs (`i32::MAX` at scale 4.0 is past `i32` as a
/// float, and `as` saturates) because the clamp below bounds it to half the
/// window either way.
pub fn physical_radius(
    configured: i32,
    profile: CornerProfile,
    clip: Rectangle<i32, Physical>,
    scale: f64,
) -> i32 {
    let radius = (profile.extent(f64::from(configured)) * scale).round() as i32;
    effective_radius(radius, clip.size.w, clip.size.h)
}

/// One window's corner squares in output coordinates: the conservative
/// opaque-region cut [`Rounded::opaque_regions`] subtracts. Whole squares
/// rather than the staircase -- a superset of the pixels [`cut_width`]
/// removes from the draw, which is the direction that keeps the opaque claim
/// a subset of what the element really paints (see the module doc's atomicity
/// section). Cheaper than per-row rects (four rects, not `4 * radius`) for a
/// precision loss of `(1 - pi/4) * r^2` pixels per corner -- negligible
/// against the window area, and irrelevant to the full-occlusion skip either
/// way (any cut pixel visible defeats the skip under both shapes).
fn corner_squares(clip: Rectangle<i32, Physical>, radius: i32) -> [Rectangle<i32, Physical>; 4] {
    let (x, y, w, h) = (clip.loc.x, clip.loc.y, clip.size.w, clip.size.h);
    let size = (radius, radius).into();
    [
        Rectangle::new((x, y).into(), size),
        Rectangle::new((x + w - radius, y).into(), size),
        Rectangle::new((x, y + h - radius).into(), size),
        Rectangle::new((x + w - radius, y + h - radius).into(), size),
    ]
}

/// A painted focus ring's geometry: where its image sits and how big it is.
///
/// `rect` is the window's drawn rect in logical pixels (see [`clip_rect`]).
/// `loc` is the ring image's origin in exact physical pixels (the window
/// origin minus the ring thickness, unrounded -- the element rounds it the
/// same way for every scale), `logical` the image's size in logical pixels
/// (what the element is built at), and `canvas` the image's size in physical
/// pixels (what [`paint_ring`] fills). The canvas is computed with the same
/// rounding Smithay's memory-render element uses internally
/// (`physical_size`: offset-then-round minus origin-round), so the painted
/// pixels and the drawn element agree on every scale -- at scale 1.0 both
/// are exact integers.
pub fn ring_layout(
    rect: Rect,
    thickness: i32,
    scale: f64,
) -> (
    Point<f64, Physical>,
    Size<i32, Logical>,
    Size<i32, Physical>,
) {
    let loc =
        Point::<f64, Logical>::from((f64::from(rect.x - thickness), f64::from(rect.y - thickness)))
            .to_physical(scale);
    let logical = Size::<i32, Logical>::from((
        rect.w.saturating_add(thickness.saturating_mul(2)),
        rect.h.saturating_add(thickness.saturating_mul(2)),
    ));
    (loc, logical, element_canvas(loc, logical, scale))
}

/// The physical pixels an element with logical `size` at `loc` actually
/// draws at `scale`: the same offset-then-round minus origin-round Smithay's
/// memory-render element uses internally (`physical_size`), so painted pixels
/// and the drawn element agree on every scale -- at scale 1.0 both are exact
/// integers.
pub fn element_canvas(
    loc: Point<f64, Physical>,
    logical: Size<i32, Logical>,
    scale: f64,
) -> Size<i32, Physical> {
    let end = (logical.to_f64().to_physical(scale).to_point() + loc).to_i32_round();
    (end - loc.to_i32_round()).to_size()
}

/// Paints one window's rounded focus ring into `pixels`: the band between the
/// outer rounded rect (`outer`, shaped by `outer_mask`) and the window's own
/// rounded rect (`inner`, shaped by `inner_mask`), in `color`, transparent
/// everywhere else. Both rects are in canvas coordinates (canvas origin is
/// `(0, 0)`); rows neither rect reaches paint nothing.
///
/// The outer edge is anti-aliased: its corner pixels carry the color scaled
/// by their coverage, so the ring's edge against the gap is smooth. The
/// inner edge is the window's smooth cut ([`CornerMask::smooth`]): the ring
/// paints exactly the pixels the window leaves undrawn, and the fringe above
/// the window blends the ring into the ones it draws partly (see
/// `fringe.rs`). A translucent `color` reaches in to the window's full cut
/// instead: the window draws its partly covered pixels at their coverage
/// over the ring (see `blend.rs`). Row spans, not a per-pixel test, except across the outer
/// arc's partly covered pixels: runs only on repaints (resize, radius,
/// width, color or profile change), never per frame.
///
/// The ring is painted as two strips (top and bottom -- see
/// `decorations.rs`), not one full-window image: a full-canvas buffer is
/// mostly transparent middle, and compositing it costs a full-window blend
/// every frame for pixels that change nothing. The strips cover only rows
/// that actually hold ring pixels; the straight side runs stay solid rects.
///
/// `color` is one premultiplied `Argb8888` pixel in little-endian order (see
/// `Color::to_argb8888`); the buffer is `canvas_w * canvas_h * 4` bytes,
/// row-major. The caller sizes both from [`ring_layout`], and the debug
/// assert pins that contract wherever tests repaint.
pub fn paint_ring(pixels: &mut [u8], paint: &RingPaint<'_>, color: [u8; 4]) {
    let (canvas_w, canvas_h) = (paint.canvas.w, paint.canvas.h);
    debug_assert_eq!(
        pixels.len(),
        canvas_w as usize * canvas_h as usize * 4,
        "paint_ring's buffer must be exactly the canvas"
    );
    let row_bytes = canvas_w as usize * 4;
    for y in 0..canvas_h {
        let Some(outer) = RoundedRow::of(paint.outer_mask, y, paint.outer) else {
            continue;
        };
        let (outer_left, outer_right) = outer.span(true);
        let spans: [(i32, i32); 2] = match RoundedRow::of(paint.inner_mask, y, paint.inner)
            .map(|inner| inner.inner_span(blend::blends_edge(color)))
            .filter(|(left, right)| left < right)
        {
            Some((inner_left, inner_right)) => {
                [(outer_left, inner_left), (inner_right, outer_right)]
            }
            None => [(outer_left, outer_right), (0, 0)],
        };
        let row = &mut pixels[y as usize * row_bytes..(y as usize + 1) * row_bytes];
        for (start, end) in spans {
            outer.fill(row, start, end, color, canvas_w);
        }
    }
}

/// What [`paint_ring`] fills: the canvas size plus the two rounded rects
/// (in canvas coordinates) whose band is the ring, each with the mask that
/// shapes its corners.
pub struct RingPaint<'a> {
    /// Canvas size in physical pixels (what the pixel buffer holds).
    pub canvas: Size<i32, Physical>,
    /// The ring's outer edge and its corner shape.
    pub outer: Rectangle<i32, Physical>,
    pub outer_mask: &'a CornerMask,
    /// The window's edge and its corner shape.
    pub inner: Rectangle<i32, Physical>,
    pub inner_mask: &'a CornerMask,
}

/// Paints a CSD backdrop into the same strip buffer [`paint_ring`] fills: the
/// four corner squares at the window's (`inner`) corners, each `side` physical
/// pixels a side, clipped to the ring's outer rounded rect.
///
/// The squares live under the window (the strips draw behind it), so opaque
/// window content covers them and only the client's own transparent crescent
/// shows -- the backdrop the CSD rule exists for. Clipping to `outer` is what
/// keeps the backdrop from becoming the corner wedge: a solid square would
/// stick out past the outer arc by `(sqrt(2) - 1) * radius_outer` along the
/// diagonal, while the intersection never leaves the ring's outer curve --
/// anti-aliased the same way the ring's own outer edge is, so where the
/// square reaches the arc the two paint identical pixels.
///
/// `paint` is the strip's own [`RingPaint`] (full-canvas `outer`/`inner` in
/// the strip's coordinates -- shifted for the bottom strip exactly like the
/// ring paint); `side` is already clamped to the window. Runs only on
/// repaints, never per frame, and overwrites (never blends) with the ring's
/// color, so overlapping the band inside one buffer is idempotent for any
/// color, translucent included.
pub fn paint_backdrop_corners(pixels: &mut [u8], paint: &RingPaint<'_>, side: i32, color: [u8; 4]) {
    let (canvas_w, canvas_h) = (paint.canvas.w, paint.canvas.h);
    debug_assert_eq!(
        pixels.len(),
        canvas_w as usize * canvas_h as usize * 4,
        "backdrop paint's buffer must be exactly the canvas"
    );
    let side = side.min(paint.inner.size.w).min(paint.inner.size.h).max(0);
    if side <= 0 {
        return;
    }
    let (ix, iy, iw, ih) = (
        paint.inner.loc.x,
        paint.inner.loc.y,
        paint.inner.size.w,
        paint.inner.size.h,
    );
    let squares = [
        (ix, iy),
        (ix + iw - side, iy),
        (ix, iy + ih - side),
        (ix + iw - side, iy + ih - side),
    ];
    let row_bytes = canvas_w as usize * 4;
    for y in 0..canvas_h {
        let Some(outer) = RoundedRow::of(paint.outer_mask, y, paint.outer) else {
            continue;
        };
        let row = &mut pixels[y as usize * row_bytes..(y as usize + 1) * row_bytes];
        for (sx, sy) in squares {
            if y < sy || y >= sy + side {
                continue;
            }
            outer.fill(row, sx, sx + side, color, canvas_w);
        }
    }
}

/// One canvas row of a rounded rect: the rect's own left and right edges on
/// that row, the corner row it falls on (`None` on the straight rows
/// between the corners), and the mask shaping the corners.
#[derive(Clone, Copy)]
struct RoundedRow<'a> {
    left: i32,
    right: i32,
    corner_row: Option<i32>,
    mask: &'a CornerMask,
}

impl<'a> RoundedRow<'a> {
    /// Row `y` of `rect` (canvas coordinates) with corners shaped by `mask`,
    /// or `None` when the row misses the rect.
    fn of(mask: &'a CornerMask, y: i32, rect: Rectangle<i32, Physical>) -> Option<Self> {
        let yi = y - rect.loc.y;
        if yi < 0 || yi >= rect.size.h {
            return None;
        }
        let radius = mask.radius();
        let corner_row = if yi < radius {
            Some(yi)
        } else if yi >= rect.size.h - radius {
            Some(rect.size.h - 1 - yi)
        } else {
            None
        };
        Some(Self {
            left: rect.loc.x,
            right: rect.loc.x + rect.size.w,
            corner_row,
            mask,
        })
    }

    /// The pixels this row covers at all under the chosen cut: smooth (any
    /// coverage) or the pixel-center staircase. May be empty
    /// (`left >= right`) on a row cut away entirely.
    fn span(&self, smooth: bool) -> (i32, i32) {
        let cut = self.corner_row.map_or(0, |row| self.mask.cut(row, smooth));
        (self.left + cut, self.right - cut)
    }

    /// The window side of a ring's band on this row: the window's smooth cut
    /// (the ring stops where the window starts to cover), or under a
    /// window that blends its edge (`under_edge`, a translucent ring: see
    /// `rounded/blend.rs`) its full cut, so the ring also lies under the
    /// partly covered pixels the window draws at its coverage.
    fn inner_span(&self, under_edge: bool) -> (i32, i32) {
        if !under_edge {
            return self.span(true);
        }
        let cut = self.corner_row.map_or(0, |row| self.mask.full(row));
        (self.left + cut, self.right - cut)
    }

    /// The coverage of canvas column `x` on this row: the mask's, mirrored
    /// for the right-hand corner, and full on straight rows and between the
    /// corners.
    fn coverage(&self, x: i32) -> u8 {
        let Some(row) = self.corner_row else {
            return 255;
        };
        let radius = self.mask.radius();
        if x < self.left + radius {
            self.mask.coverage(x - self.left, row)
        } else if x >= self.right - radius {
            self.mask.coverage(self.right - 1 - x, row)
        } else {
            255
        }
    }

    /// Writes `color` scaled by this row's coverage over `start..end` of
    /// `row` (one canvas row, `canvas_w` pixels), clipped to the rect's
    /// covered span and to the canvas. Solid runs are plain copies; only
    /// the corner columns evaluate coverage.
    fn fill(&self, row: &mut [u8], start: i32, end: i32, color: [u8; 4], canvas_w: i32) {
        let (left, right) = self.span(true);
        // A miscomputed span must clip to the canvas, never index out of it.
        // Spans are inside by construction, so in practice these clamps are
        // no-ops that read as the contract.
        let start = start.max(left).max(0);
        let end = end.min(right).min(canvas_w);
        if start >= end {
            return;
        }
        let pixels = &mut row[start as usize * 4..end as usize * 4];
        let pixels = pixels.as_chunks_mut::<4>().0;
        if self.corner_row.is_none() {
            for pixel in pixels {
                *pixel = color;
            }
            return;
        }
        for (x, pixel) in (start..end).zip(pixels.iter_mut()) {
            let coverage = self.coverage(x);
            *pixel = if coverage == 255 {
                color
            } else {
                scaled(color, coverage)
            };
        }
    }
}

/// [`cut_width`] for a full-height rect: `y` in `0..h`, mirroring the same
/// staircase at the bottom edge. Rows outside both corner bands cut nothing.
/// The circular staircase's oracle for the tests; production reads the
/// cached [`CornerMask`] instead.
#[cfg(test)]
pub fn row_cut(radius: i32, y: i32, h: i32) -> i32 {
    if radius <= 0 {
        return 0;
    }
    if y < radius {
        cut_width(radius, y)
    } else if y >= h - radius {
        cut_width(radius, h - 1 - y)
    } else {
        0
    }
}

/// The corner cut as damage rects in output coordinates: one 1px-tall rect
/// per corner row with a non-zero cut, read from `mask` under the chosen
/// rule (smooth or staircase -- see [`CornerMask::cut`] -- or, for a window
/// that `blend`s its edge, the full cut: its partly covered pixels are
/// drawn separately, at their coverage). Lazy -- no allocation for the row
/// list -- since this runs per element per frame.
fn corner_rows(
    clip: Rectangle<i32, Physical>,
    mask: &CornerMask,
    smooth: bool,
    blend: bool,
) -> impl Iterator<Item = Rectangle<i32, Physical>> + '_ {
    let (x, y, w, h) = (clip.loc.x, clip.loc.y, clip.size.w, clip.size.h);
    (0..mask.radius())
        .flat_map(move |row| {
            let cut = if blend {
                mask.full(row)
            } else {
                mask.cut(row, smooth)
            };
            if cut <= 0 {
                return None;
            }
            let size = (cut, 1).into();
            Some(
                [
                    Rectangle::new((x, y + row).into(), size),
                    Rectangle::new((x + w - cut, y + row).into(), size),
                    Rectangle::new((x, y + h - 1 - row).into(), size),
                    Rectangle::new((x + w - cut, y + h - 1 - row).into(), size),
                ]
                .into_iter(),
            )
        })
        .flatten()
}

/// A window surface element with its corners cut out. Wraps one
/// `WaylandSurfaceRenderElement` from the window's *toplevel* tree; popup
/// trees are gathered separately and never wrapped.
///
/// `clip` is the window's outer rect in output-physical pixels; `mask` the
/// corner shape at the window's effective radius in the same units (see
/// [`physical_radius`]), and `smooth` which of its cuts applies: the
/// zero-coverage cut for a ringed window whose fringe blends the edge, the
/// pixel-center staircase otherwise (see the module doc). A window under a
/// translucent ring blends its own edge instead ([`Rounded::blending`]).
/// Subsurface elements smaller than, or offset inside, the clip work
/// unchanged: the corner rects simply miss them (or intersect partially),
/// because every cut is computed in output coordinates and converted to the
/// element's own frame only for the opaque subtraction.
pub struct Rounded<E> {
    inner: E,
    clip: Rectangle<i32, Physical>,
    /// `mask.radius()`, read once: the opaque cut and the bypass test use it
    /// on every call.
    radius: i32,
    /// The shared corner tables (an `Arc` bump per element, no allocation).
    mask: Arc<CornerMask>,
    smooth: bool,
    /// Whether the partly covered corner pixels are drawn at their coverage
    /// rather than whole (see [`Rounded::blending`] and `rounded/blend.rs`):
    /// a window under a translucent ring.
    blend: bool,
    /// How far this wrapper was moved after it was built (see
    /// [`Rounded::relocate`]): added to the inner element's geometry. The
    /// clip and bounds already include it.
    shift: Point<i32, Physical>,
    /// The window geometry in output-physical pixels, when the draw is also
    /// clipped to it (see [`Rounded::clipped_to`]): nothing the client drew
    /// outside this rect is painted, and none of it is claimed opaque.
    bounds: Option<Rectangle<i32, Physical>>,
}

thread_local! {
    /// The corner-filtered damage every [`Rounded`] draw hands its inner
    /// element, and the edge pass's rects after it. `draw` takes `&self` and
    /// a wrapper is rebuilt every frame, so storage on the wrapper would be
    /// allocated afresh each frame; this one keeps its capacity for the
    /// thread's life, so the steady state allocates nothing. `take`n and
    /// restored per draw: a reentrant draw (none does) would only start
    /// from an empty vector.
    static DAMAGE_SCRATCH: RefCell<Vec<Rectangle<i32, Physical>>> =
        const { RefCell::new(Vec::new()) };
}

impl<E> Rounded<E> {
    /// Wraps `inner` with `mask`'s corners, cut by the smooth rule when
    /// `smooth` and the staircase otherwise. The mask's radius must already
    /// be the window's effective one ([`physical_radius`] clamps it); a
    /// zero-radius mask still wraps -- the caller decides whether to wrap at
    /// all (it shouldn't: an unwrapped element is cheaper and keeps the
    /// damage tracker's element identity untouched).
    pub fn with_mask(
        inner: E,
        clip: Rectangle<i32, Physical>,
        mask: Arc<CornerMask>,
        smooth: bool,
    ) -> Self {
        debug_assert_eq!(
            effective_radius(mask.radius(), clip.size.w, clip.size.h),
            mask.radius(),
            "a corner mask must fit its clip"
        );
        Self {
            inner,
            clip,
            radius: mask.radius(),
            mask,
            smooth,
            blend: false,
            shift: Point::default(),
            bounds: None,
        }
    }

    /// Draws the partly covered corner pixels at their coverage over what is
    /// below instead of whole (when `blend`): the window is cut at the full
    /// cut and each edge pixel is drawn again at its coverage as alpha (see
    /// `rounded/blend.rs`). For a window under a translucent ring, whose
    /// fringe cannot be right (the module doc says why). Smooth or not, the
    /// staircase and smooth cuts no longer apply once this is set.
    pub fn blending(mut self, blend: bool) -> Self {
        self.blend = blend;
        self
    }

    /// Whether this wrapper blends its edge (see [`Rounded::blending`]).
    #[cfg(test)]
    pub fn blends(&self) -> bool {
        self.blend
    }

    /// A circular staircase wrapper at `radius`, clamped to the clip (see
    /// [`effective_radius`]), building its own mask. Test-only: production
    /// reads masks from the shared cache.
    #[cfg(test)]
    pub fn new(inner: E, clip: Rectangle<i32, Physical>, radius: i32) -> Self {
        let radius = effective_radius(radius, clip.size.w, clip.size.h);
        Self::with_mask(
            inner,
            clip,
            Arc::new(CornerMask::new(radius, CornerProfile::Circular)),
            false,
        )
    }

    /// Also clips the draw to `bounds` (output-physical pixels): the window
    /// geometry, so a client's CSD margin -- the 1px frame Chrome draws
    /// outside its `xdg_surface` geometry, a drop shadow, a resize handle --
    /// never reaches the screen. See the module doc's margin section. An
    /// empty `bounds` clips nothing rather than everything: a window with no
    /// usable geometry is drawn as before.
    pub fn clipped_to(mut self, bounds: Rectangle<i32, Physical>) -> Self {
        self.bounds = (bounds.size.w > 0 && bounds.size.h > 0).then_some(bounds);
        self
    }

    /// The wrapped element, to change how it draws (see
    /// `render/opaque_copy.rs`).
    pub fn inner_mut(&mut self) -> &mut E {
        &mut self.inner
    }

    /// This wrapper moved by `by` physical pixels: the inner element's
    /// geometry and the clip moved together.
    ///
    /// Why `Rounded` has to do this itself rather than be wrapped in a
    /// relocation from outside: [`RenderElement::draw`] finds the corner
    /// rows from `dst`, the rect the element is drawn at, and the clip,
    /// which is in output coordinates. An outside relocation moves `dst` and
    /// leaves the clip where it was, so every corner cut would land `by`
    /// pixels off. Moving both together keeps them in the same space, which
    /// is the one thing the cut depends on. The capture path is the caller:
    /// it re-renders a cursor-sized region of the output into a target of
    /// that size (`render::capture_cursor`), which is a relocation of
    /// everything in the frame by the region's origin.
    ///
    /// The move is kept here (`shift`) rather than in a relocation wrapper
    /// around the inner element, so the edge blend can still reach the
    /// surface it draws at an alpha (see `rounded/blend.rs`).
    pub fn relocate(mut self, by: Point<i32, Physical>) -> Self {
        self.clip.loc += by;
        if let Some(bounds) = &mut self.bounds {
            bounds.loc += by;
        }
        self.shift += by;
        self
    }

    /// The clamped radius this wrapper actually cuts. Test-only: production
    /// code picks wrapped-vs-plain before constructing.
    #[cfg(test)]
    fn radius(&self) -> i32 {
        self.radius
    }
}

impl<E: Element> Element for Rounded<E> {
    fn id(&self) -> &Id {
        self.inner.id()
    }

    fn current_commit(&self) -> CommitCounter {
        self.inner.current_commit()
    }

    fn src(&self) -> Rectangle<f64, BufferSpace> {
        self.inner.src()
    }

    fn geometry(&self, scale: Scale<f64>) -> Rectangle<i32, Physical> {
        // The bounding box, unchanged but for a relocation: damage stays the
        // bounding box (correct by construction -- the corners repaint
        // through to whatever is below, since the draw clip below applies on
        // every draw no matter whose damage it is).
        let mut geometry = self.inner.geometry(scale);
        geometry.loc += self.shift;
        geometry
    }

    fn transform(&self) -> Transform {
        self.inner.transform()
    }

    fn damage_since(
        &self,
        scale: Scale<f64>,
        commit: Option<CommitCounter>,
    ) -> DamageSet<i32, Physical> {
        self.inner.damage_since(scale, commit)
    }

    fn opaque_regions(&self, scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        if self.radius <= 0 && self.bounds.is_none() {
            return self.inner.opaque_regions(scale);
        }
        let opaque = self.inner.opaque_regions(scale);
        if opaque.is_empty() {
            return opaque;
        }
        // Element-relative corner squares: the opaque regions are relative
        // to the element, the clip is in output coordinates.
        let offset = self.geometry(scale).loc;
        // The draw never paints outside the bounds, so neither may the
        // opaque claim: a region reaching past them would let the damage
        // tracker skip what is below pixels this element leaves untouched.
        let bounds = self.bounds.map(|mut bounds| {
            bounds.loc -= offset;
            bounds
        });
        let opaque = opaque
            .iter()
            .filter_map(|rect| bounds.map_or(Some(*rect), |bounds| rect.intersection(bounds)));
        let squares = corner_squares(self.clip, self.radius)
            .into_iter()
            .map(|mut rect| {
                rect.loc -= offset;
                rect
            });
        Rectangle::subtract_rects_many(opaque, squares)
            .into_iter()
            .collect()
    }

    fn alpha(&self) -> f32 {
        self.inner.alpha()
    }

    fn kind(&self) -> Kind {
        self.inner.kind()
    }

    fn is_framebuffer_effect(&self) -> bool {
        self.inner.is_framebuffer_effect()
    }
}

impl<R: Renderer, E: RenderElement<R> + DrawAtAlpha<R>> RenderElement<R> for Rounded<E> {
    fn draw(
        &self,
        frame: &mut R::Frame<'_, '_>,
        src: Rectangle<f64, BufferSpace>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        opaque_regions: &[Rectangle<i32, Physical>],
        cache: Option<&UserDataMap>,
    ) -> Result<(), R::Error> {
        if self.radius <= 0 && self.bounds.is_none() {
            return self
                .inner
                .draw(frame, src, dst, damage, opaque_regions, cache);
        }
        // `damage` arrives relative to the element (the damage tracker
        // subtracts the element geometry before calling draw), while the clip
        // is in output coordinates: convert the corner rows into the
        // element's frame. `dst` is that geometry -- the tracker passes the
        // same rect it positioned the element at -- so no second
        // `geometry()` call is needed.
        let offset = dst.loc;
        let rows = corner_rows(self.clip, &self.mask, self.smooth, self.blend).map(|mut rect| {
            rect.loc -= offset;
            rect
        });
        let mut filtered =
            DAMAGE_SCRATCH.with(|scratch| std::mem::take(&mut *scratch.borrow_mut()));
        // What the last draw left behind is not this draw's damage.
        filtered.clear();
        let bounds = self.bounds.map(|mut bounds| {
            bounds.loc -= offset;
            bounds
        });
        match bounds {
            // Damage outside the window geometry is dropped, not clamped to
            // an empty rect: the inner draw sees only what it may paint.
            Some(bounds) => {
                filtered.extend(damage.iter().filter_map(|rect| rect.intersection(bounds)));
            }
            None => filtered.extend(damage.iter().copied()),
        }
        filtered = Rectangle::subtract_rects_many_in_place(filtered, rows);
        let mut result = self
            .inner
            .draw(frame, src, dst, &filtered, opaque_regions, cache);
        if self.blend && result.is_ok() {
            let mut clip = self.clip;
            clip.loc -= offset;
            // The edge pass tests each pixel against the damage and bounds
            // itself, so it needs no copy of them.
            result = blend::draw_edge(
                &self.inner,
                frame,
                (src, dst),
                damage,
                bounds,
                clip,
                &self.mask,
                &mut filtered,
                cache,
            );
        }
        DAMAGE_SCRATCH.with(|scratch| *scratch.borrow_mut() = filtered);
        result
    }

    #[inline]
    fn underlying_storage(&self, renderer: &mut R) -> Option<UnderlyingStorage<'_>> {
        self.inner.underlying_storage(renderer)
    }

    fn capture_framebuffer(
        &self,
        frame: &mut <R>::Frame<'_, '_>,
        src: Rectangle<f64, BufferSpace>,
        dst: Rectangle<i32, Physical>,
        cache: &UserDataMap,
    ) -> Result<(), <R>::Error> {
        self.inner.capture_framebuffer(frame, src, dst, cache)
    }
}

#[cfg(test)]
mod tests;
