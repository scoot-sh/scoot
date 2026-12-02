//! The focused ring's glow (`[appearance] focus_ring_glow`): a soft bloom of
//! the ring color around the focused window, so it reads as lit rather than
//! outlined.
//!
//! # What it draws
//!
//! The bloom is the window's rounded rect grown by [`GLOW_SPREAD`] and
//! blurred by [`GLOW_BLUR`] (logical pixels, scaled to the output), in the
//! ring color at [`GLOW_PEAK`] times the strength, the way the design lab
//! draws it (`box-shadow: 0 0 12px 1px`, `lab/src/scene/Window.vue`). Its
//! falloff is the same smoothstep across `2 × blur` that scootui's shadows
//! use for a Gaussian of `sigma = blur / 2` (`scootui/src/paint/depth.rs`),
//! so it reaches exactly `spread + blur` past the window's edge and is
//! transparent there. Nothing is drawn inside the window: like a CSS outer
//! shadow, the bloom is cut to the window's own rounded rect, so a
//! translucent window never shows it through its body.
//!
//! # Nine tiles, built once
//!
//! The bloom around a rounded rect is the same along each straight side, so
//! it is drawn as a 9-slice without its middle: four corner tiles, `reach +
//! radius` pixels square, and four edge strips one pixel long, stretched
//! along the side (the stretched axis has a single texel, so the bilinear
//! filter and pixman's `Repeat::Pad` read the same value everywhere; the
//! other axis is drawn 1:1). The tiles depend only on the corner radius in
//! physical pixels, the scale, the ring color and the strength
//! ([`GlowKey`]), not on the window's size or position, so a move, a scroll
//! or a resize never repaints them. They are painted on a key change (a
//! reload, a scale change, focus moving to a window whose ring color or
//! corner differs) into a small cache of shared `MemoryRenderBuffer`s.
//!
//! # Through a chrome cross-fade
//!
//! A look change's cross-fade (`chrome_fade.rs`) steps the ring color and
//! the strength every frame, so every frame is a new key. Caching each step
//! would paint eight new buffers, import eight new textures and evict the
//! sets that outlive the fade, every frame. Instead, while the fade runs a
//! key the cache does not already hold is painted into one scratch set,
//! over the same buffers in place (their textures are updated, not
//! created), and the cache is neither searched-and-filled nor evicted. The
//! scratch is sized by the radius and scale alone: its tiles carry the
//! untrimmed reach ([`full_reach`]), so a strength or color step never
//! resizes them (the pixels past the trimmed reach are transparent, so it
//! draws the same image). The first frame after the fade is back on the
//! cache, at the landed key, and the scratch is dropped.
//!
//! # Where it sits
//!
//! Under every tiled window and ring and over the bottom and background
//! layers, so it shows in the gaps and never tints a tiled neighbor: the
//! caller appends it after the strip's rings (`render/elements.rs`). A
//! floating window's glow goes directly under its own ring instead, since
//! the window floats over the strip and the bloom is around it there.
//!
//! The eight tiles keep the same element `Id`s for the whole session (only
//! one window is focused at a time) and one commit counter, bumped when
//! the tiles' images change; a move or a resize changes only their
//! geometry, which the damage tracker follows by `Id`.
//!
//! # Approximations
//!
//! The corner tiles measure distance to a circular arc of the window's
//! corner extent. With `corner_profile = "continuous"` the window's corner
//! is a superellipse instead; the difference lies under the ring (which
//! covers the band just outside the window) and in the faint outer bloom.

use std::sync::Arc;

use scoot_core::{Arrangement, OutputId, Placement, Rect, WindowId};
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::element::memory::{
    MemoryRenderBuffer, MemoryRenderBufferRenderElement,
};
use smithay::backend::renderer::element::{Element, Id, Kind, RenderElement, UnderlyingStorage};
use smithay::backend::renderer::utils::CommitCounter;
use smithay::backend::renderer::{ImportMem, Renderer};
use smithay::utils::user_data::UserDataMap;
use smithay::utils::{
    Buffer as BufferSpace, Logical, Physical, Point, Rectangle, Scale, Size, Transform,
};

use super::{Appearance, Color, ring_color, ring_width, ringed};
use crate::compositor::output_clip::to_output_local;
use crate::compositor::rounded::fringe::MAX_FRINGE_RADIUS;
use crate::compositor::rounded::{clip_rect, physical_radius};

/// How far the bloom's blur reaches past its grown edge, in logical pixels:
/// the lab's `box-shadow` blur radius.
pub const GLOW_BLUR: f64 = 12.0;
/// How far the bloom's shape grows past the window before it is blurred, in
/// logical pixels: the lab's `box-shadow` spread.
pub const GLOW_SPREAD: f64 = 1.0;
/// The bloom's alpha at full coverage for strength 1.0: the lab's
/// `rgba(ring, glow * 0.55)`.
pub const GLOW_PEAK: f64 = 0.55;

/// The largest corner (physical pixels) that gets a glow: the same bound as
/// the fringe's, so a corner tile is at most `(256 + reach)² × 4` bytes. A
/// window rounded past it (an absurd `corner_radius` on a big window) draws
/// its ring with no glow rather than a multi-megabyte tile.
pub const MAX_GLOW_RADIUS: i32 = MAX_FRINGE_RADIUS;

/// How many tiles one glow is: four corners and four edges. A frame's ring
/// list leaves room for them (`render/elements.rs`).
pub const GLOW_TILES: usize = 8;

/// How many tile sets the cache keeps. With `focus_ring_app_tint` every
/// app's focused ring has its own color, so focus moving back and forth
/// between a few apps should not repaint on every move; past this the
/// least recently used set is rebuilt on its next use.
const GLOW_CACHE_ENTRIES: usize = 4;

/// `focus_ring_glow` brought into `0.0..=1.0`; NaN (which TOML can spell,
/// and which `clamp` would pass through) is no glow.
pub fn clamp_glow(glow: f32) -> f32 {
    if glow.is_nan() {
        0.0
    } else {
        glow.clamp(0.0, 1.0)
    }
}

/// The bloom's share (`0.0..=1.0`, before the peak and the strength) at a
/// pixel center `distance` physical pixels outside the window's edge
/// (negative: inside), for a `spread` and `blur` in physical pixels.
///
/// The blurred grown shape is a smoothstep across `2 × blur` centered on its
/// edge (half strength at `distance == spread`, none from `spread + blur`
/// out). Inside the window the bloom is cut by the window's own coverage of
/// the pixel (`0.5 - distance`, clamped), so its inner edge is
/// anti-aliased like the window's and nothing is drawn under the window's
/// body. `blur` must be positive.
pub fn falloff(distance: f64, spread: f64, blur: f64) -> f64 {
    let x = ((distance - spread + blur) / (2.0 * blur)).clamp(0.0, 1.0);
    let blurred = 1.0 - x * x * (3.0 - 2.0 * x);
    let window = (0.5 - distance).clamp(0.0, 1.0);
    blurred * (1.0 - window)
}

/// What one set of glow tiles is painted for. Two windows with the same
/// key share the tiles; position and size are not inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlowKey {
    /// The window's corner extent in physical pixels.
    pub radius: i32,
    /// Output scale bits (`f64` has no `Eq`; the bits do).
    pub scale_bits: u64,
    /// The ring color, premultiplied `Argb8888` bytes.
    pub color: [u8; 4],
    /// The clamped strength's bits.
    pub strength_bits: u32,
}

impl GlowKey {
    fn scale(self) -> f64 {
        f64::from_bits(self.scale_bits)
    }

    fn strength(self) -> f64 {
        f64::from(f32::from_bits(self.strength_bits))
    }

    /// How far the bloom reaches past the window's edge, in physical
    /// pixels: `spread + blur` rounded up ([`full_reach`]), trimmed to the
    /// last pixel whose alpha does not round to zero at this strength and
    /// color. The falloff never rises outward, and a premultiplied pixel's
    /// alpha is its largest channel, so every pixel past the trimmed reach
    /// (corners included: a corner pixel is at least as far from the shape
    /// as its distance along either axis) would be fully transparent: the
    /// tiles carry none of them, and compositing skips them. At the shipped
    /// 0.35 that is 12 of the 13 pixels at scale 1. 0 means nothing would
    /// show at all.
    pub fn reach(self) -> i32 {
        let scale = self.scale();
        let full = full_reach(scale);
        let (spread, blur) = (GLOW_SPREAD * scale, GLOW_BLUR * scale);
        let peak = f64::from(self.color[3]) * GLOW_PEAK * self.strength();
        (0..full)
            .find(|&step| (peak * falloff(f64::from(step) + 0.5, spread, blur)).round() <= 0.0)
            .unwrap_or(full)
    }
}

/// How far the bloom could reach at `scale`, before trimming: `spread +
/// blur`, rounded up. The scale is the output's, which `output_scale.rs`
/// bounds, so this is a small positive number.
pub fn full_reach(scale: f64) -> i32 {
    ((GLOW_SPREAD + GLOW_BLUR) * scale).ceil() as i32
}

/// One key's tiles: the four corners (top-left, top-right, bottom-left,
/// bottom-right) and the four edge strips (top, bottom, left, right), with
/// the sizes they were painted at.
#[derive(Debug)]
pub struct GlowImages {
    pub key: GlowKey,
    /// The corner tiles' side, `reach + radius`.
    pub side: i32,
    pub reach: i32,
    pub corners: [MemoryRenderBuffer; 4],
    /// Top and bottom are one pixel wide and `reach` tall; left and right
    /// `reach` wide and one pixel tall.
    pub edges: [MemoryRenderBuffer; 4],
}

/// Paints the top-left corner tile into `pixels` (`side × side × 4` bytes,
/// premultiplied `Argb8888`), mirrored by `flip_x`/`flip_y` for the other
/// corners. `color` is the ring's premultiplied pixel; `alpha` the peak
/// times the strength.
/// `reach` is the tile's reach: [`GlowKey::reach`], or more (the pixels past
/// it are transparent).
pub fn paint_corner(
    pixels: &mut [u8],
    key: GlowKey,
    reach: i32,
    alpha: f64,
    flip_x: bool,
    flip_y: bool,
) {
    let radius = key.radius;
    let side = reach + radius;
    debug_assert_eq!(pixels.len(), side as usize * side as usize * 4);
    let scale = key.scale();
    let (spread, blur) = (GLOW_SPREAD * scale, GLOW_BLUR * scale);
    let r = f64::from(radius);
    for (by, row) in pixels
        .chunks_exact_mut(side.max(1) as usize * 4)
        .enumerate()
    {
        let y = if flip_y {
            side - 1 - by as i32
        } else {
            by as i32
        };
        // Pixel centers inward from the window's edges (negative: outside);
        // the corner arc's center sits `radius` in from both.
        let py = f64::from(y - reach) + 0.5;
        for (bx, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = if flip_x {
                side - 1 - bx as i32
            } else {
                bx as i32
            };
            let px = f64::from(x - reach) + 0.5;
            // `sqrt` of the squares, not `hypot`: correctly rounded on every
            // platform, so the tiles are too.
            let distance = ((r - px) * (r - px) + (r - py) * (r - py)).sqrt() - r;
            *pixel = shade(key.color, alpha * falloff(distance, spread, blur));
        }
    }
}

/// Paints one edge strip into `pixels` (`reach × 4` bytes): entry `i` is the
/// pixel `i` steps from the strip's outer end when `outward_first`, else
/// from the window's edge. `reach` as for [`paint_corner`].
pub fn paint_edge(pixels: &mut [u8], key: GlowKey, reach: i32, alpha: f64, outward_first: bool) {
    debug_assert_eq!(pixels.len(), reach as usize * 4);
    let scale = key.scale();
    let (spread, blur) = (GLOW_SPREAD * scale, GLOW_BLUR * scale);
    for (index, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let index = index as i32;
        let step = if outward_first {
            reach - 1 - index
        } else {
            index
        };
        let distance = f64::from(step) + 0.5;
        *pixel = shade(key.color, alpha * falloff(distance, spread, blur));
    }
}

/// `color` (premultiplied) scaled by `share`, rounded per channel.
fn shade(color: [u8; 4], share: f64) -> [u8; 4] {
    color.map(|channel| (f64::from(channel) * share).round().clamp(0.0, 255.0) as u8)
}

/// The corner tiles' mirroring, in [`GlowImages::corners`] order.
const CORNER_FLIPS: [(bool, bool); 4] =
    [(false, false), (true, false), (false, true), (true, true)];
/// Whether each edge strip runs outward first, in [`GlowImages::edges`]
/// order (top and left run from their outer end to the window).
const EDGE_OUTWARD: [bool; 4] = [true, false, true, false];

/// Edge strip `index`'s size in texels: top and bottom one pixel wide and
/// `reach` tall, left and right the other way round.
fn edge_size(index: usize, reach: i32) -> (i32, i32) {
    if index < 2 { (1, reach) } else { (reach, 1) }
}

impl GlowImages {
    /// Paints every tile for `key` at `reach` through the reused `pixels`
    /// scratch.
    fn paint(key: GlowKey, reach: i32, pixels: &mut Vec<u8>) -> Self {
        let side = reach + key.radius;
        let alpha = GLOW_PEAK * key.strength();
        let corner_len = side as usize * side as usize * 4;
        let corners = CORNER_FLIPS.map(|(flip_x, flip_y)| {
            pixels.clear();
            pixels.resize(corner_len, 0);
            paint_corner(pixels, key, reach, alpha, flip_x, flip_y);
            buffer(pixels, (side, side))
        });
        let edges = std::array::from_fn(|index| {
            pixels.clear();
            pixels.resize(reach as usize * 4, 0);
            paint_edge(pixels, key, reach, alpha, EDGE_OUTWARD[index]);
            buffer(pixels, edge_size(index, reach))
        });
        Self {
            key,
            side,
            reach,
            corners,
            edges,
        }
    }

    /// Repaints these tiles for `key` in place, at the reach and side they
    /// were built at: each buffer's pixels painted over and damaged whole,
    /// so its texture is updated rather than imported anew. `key` must have
    /// the radius and scale they were built for (the sizes depend on
    /// nothing else). False, with the tiles part-painted, if a buffer is not
    /// the size it was built at (it cannot be: nothing else resizes them).
    fn repaint(&mut self, key: GlowKey) -> bool {
        debug_assert_eq!(
            (key.radius, key.scale_bits),
            (self.key.radius, self.key.scale_bits)
        );
        let (reach, side) = (self.reach, self.side);
        let alpha = GLOW_PEAK * key.strength();
        let corner = Rectangle::<i32, BufferSpace>::from_size((side, side).into());
        let corners = self
            .corners
            .iter_mut()
            .zip(CORNER_FLIPS)
            .all(|(image, (flip_x, flip_y))| {
                image
                    .render()
                    .draw(|mem| {
                        if mem.len() != side as usize * side as usize * 4 {
                            return Err(());
                        }
                        paint_corner(mem, key, reach, alpha, flip_x, flip_y);
                        Ok(vec![corner])
                    })
                    .is_ok()
            });
        let edges = corners
            && self.edges.iter_mut().zip(EDGE_OUTWARD).enumerate().all(
                |(index, (image, outward_first))| {
                    let whole =
                        Rectangle::<i32, BufferSpace>::from_size(edge_size(index, reach).into());
                    image
                        .render()
                        .draw(|mem| {
                            if mem.len() != reach as usize * 4 {
                                return Err(());
                            }
                            paint_edge(mem, key, reach, alpha, outward_first);
                            Ok(vec![whole])
                        })
                        .is_ok()
                },
            );
        if edges {
            self.key = key;
        }
        edges
    }
}

fn buffer(pixels: &[u8], size: (i32, i32)) -> MemoryRenderBuffer {
    MemoryRenderBuffer::from_slice(pixels, Fourcc::Argb8888, size, 1, Transform::Normal, None)
}

/// Where the eight tiles go for a window whose clip (output-physical) is
/// `clip`, at corner extent `radius` and `reach`: corners top-left,
/// top-right, bottom-left, bottom-right, then edges top, bottom, left,
/// right. An edge is `None` where the corners meet (a side no longer than
/// two radii). Saturating, so a clip at the far end of `i32` cannot wrap.
pub fn tile_rects(
    clip: Rectangle<i32, Physical>,
    radius: i32,
    reach: i32,
) -> [Option<Rectangle<i32, Physical>>; GLOW_TILES] {
    let (x, y, w, h) = (clip.loc.x, clip.loc.y, clip.size.w, clip.size.h);
    let side = reach.saturating_add(radius);
    let left = x.saturating_sub(reach);
    let top = y.saturating_sub(reach);
    let right = x.saturating_add(w).saturating_sub(radius);
    let bottom = y.saturating_add(h).saturating_sub(radius);
    let corner = |cx: i32, cy: i32| Some(Rectangle::new((cx, cy).into(), (side, side).into()));
    let run_w = w.saturating_sub(radius.saturating_mul(2));
    let run_h = h.saturating_sub(radius.saturating_mul(2));
    let edge = |ex: i32, ey: i32, ew: i32, eh: i32| {
        (ew > 0 && eh > 0).then(|| Rectangle::new((ex, ey).into(), (ew, eh).into()))
    };
    [
        corner(left, top),
        corner(right, top),
        corner(left, bottom),
        corner(right, bottom),
        edge(x.saturating_add(radius), top, run_w, reach),
        edge(x.saturating_add(radius), y.saturating_add(h), run_w, reach),
        edge(left, y.saturating_add(radius), reach, run_h),
        edge(x.saturating_add(w), y.saturating_add(radius), reach, run_h),
    ]
}

/// The session's glow state, owned by `Decorations`: the tile cache, the
/// eight tiles' element identity, and which key they last showed.
#[derive(Debug)]
pub struct Glow {
    cache: Vec<(Arc<GlowImages>, u64)>,
    /// The paint scratch, reused across misses.
    pixels: Vec<u8>,
    tick: u64,
    ids: [Id; GLOW_TILES],
    commit: CommitCounter,
    /// The key the tiles last went into a frame with, and whether from
    /// `scratch`: a different one bumps `commit`, since the images under the
    /// same `Id`s changed.
    shown: Option<(GlowKey, bool)>,
    /// Whether a chrome cross-fade is stepping the ring colors and the
    /// strength this frame (`Decorations::set_chrome_fading`).
    pub(super) fading: bool,
    /// The one tile set a fade repaints in place for keys the cache does
    /// not hold, painted at the untrimmed reach (see the module doc). `None`
    /// outside a fade.
    scratch: Option<GlowImages>,
}

impl Default for Glow {
    fn default() -> Self {
        Self {
            cache: Vec::new(),
            pixels: Vec::new(),
            tick: 0,
            ids: std::array::from_fn(|_| Id::new()),
            commit: CommitCounter::default(),
            shown: None,
            fading: false,
            scratch: None,
        }
    }
}

impl Glow {
    /// The tiles for `key`, painted on first use (or after eviction).
    fn images(&mut self, key: GlowKey) -> Arc<GlowImages> {
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
        if let Some((images, used)) = self.cache.iter_mut().find(|(i, _)| i.key == key) {
            *used = tick;
            return Arc::clone(images);
        }
        let images = Arc::new(GlowImages::paint(key, key.reach(), &mut self.pixels));
        if self.cache.len() >= GLOW_CACHE_ENTRIES
            && let Some(oldest) = self
                .cache
                .iter()
                .enumerate()
                .min_by_key(|(_, (_, used))| *used)
                .map(|(index, _)| index)
        {
            self.cache.swap_remove(oldest);
        }
        self.cache.push((Arc::clone(&images), tick));
        images
    }

    /// The cached tiles for `key`, if any: a fade's lookup, which never
    /// paints into the cache.
    fn cached_images(&mut self, key: GlowKey) -> Option<Arc<GlowImages>> {
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
        let (images, used) = self.cache.iter_mut().find(|(i, _)| i.key == key)?;
        *used = tick;
        Some(Arc::clone(images))
    }

    /// Drops every cached tile set and the fade's scratch: the glow is off,
    /// so nothing should hold its memory.
    fn clear(&mut self) {
        self.scratch = None;
        if !self.cache.is_empty() {
            self.cache.clear();
            self.pixels = Vec::new();
        }
    }

    /// Whether a fade's scratch set is held. Test-only.
    #[cfg(test)]
    pub fn has_scratch(&self) -> bool {
        self.scratch.is_some()
    }

    /// How many tile sets are cached. Test-only.
    #[cfg(test)]
    pub fn cached(&self) -> usize {
        self.cache.len()
    }

    /// This frame's glow on `output`: the eight tiles around the focused
    /// window, each handed to `push`, when the glow is on and that window
    /// is ringed on this output (visible, not fullscreen) with a ring wider
    /// than zero. Returns the window and whether it floats (the caller
    /// places a floating window's glow under its own ring), or `None` when
    /// nothing was pushed.
    ///
    /// `drawn` is the same rect the ring surrounds; `tinted` the focused
    /// ring's app-tinted color when one is settled. Allocates only when
    /// the key changed and the tiles are not cached; otherwise eight
    /// element constructions over shared buffers. While a fade runs, a key
    /// the cache lacks repaints the scratch set in place instead (eight
    /// one-rect damage lists, smithay's `RenderContext::draw` contract; no
    /// pixel buffer, texture or cache entry).
    #[allow(clippy::too_many_arguments)]
    pub fn elements<R>(
        &mut self,
        arrangement: &Arrangement,
        appearance: &Appearance,
        output: OutputId,
        bounds: Rect,
        scale: f64,
        drawn: impl Fn(&Placement) -> Rect,
        tinted: Option<Color>,
        renderer: &mut R,
        mut push: impl FnMut(GlowTile<R>),
    ) -> Option<(WindowId, bool)>
    where
        R: Renderer + ImportMem,
        R::TextureId: Send + Clone + 'static,
    {
        let strength = clamp_glow(appearance.focus_ring_glow);
        if strength <= 0.0 {
            self.clear();
            return None;
        }
        if !self.fading {
            // The first frame after a fade: its scratch is done with.
            self.scratch = None;
        }
        let focused = arrangement.focused?;
        let placement = arrangement
            .placements
            .iter()
            .find(|placement| placement.id == focused)?;
        if !ringed(placement, output) || ring_width(arrangement, focused, appearance) <= 0 {
            return None;
        }
        let clip = clip_rect(to_output_local(drawn(placement), bounds), scale);
        if clip.size.w <= 0 || clip.size.h <= 0 {
            return None;
        }
        let radius = if appearance.corner_radius > 0 {
            physical_radius(
                appearance.corner_radius,
                appearance.corner_profile,
                clip,
                scale,
            )
        } else {
            0
        };
        if radius > MAX_GLOW_RADIUS {
            return None;
        }
        let color = ring_color(arrangement, focused, appearance, tinted).to_argb8888();
        if color[3] == 0 {
            return None;
        }
        let key = GlowKey {
            radius,
            scale_bits: scale.to_bits(),
            color,
            strength_bits: strength.to_bits(),
        };
        let cached = if self.fading {
            self.cached_images(key)
        } else {
            Some(self.images(key))
        };
        let images: &GlowImages = match &cached {
            Some(images) => images,
            // A fade step the cache lacks (`key.reach()` is the trim the
            // cache's tiles are cut to; the scratch carries the full reach).
            None if key.reach() > 0 => scratch_images(&mut self.scratch, &mut self.pixels, key),
            None => return None,
        };
        if images.reach <= 0 {
            // A strength so faint that no pixel survives rounding.
            return None;
        }
        let shown = Some((key, cached.is_none()));
        if self.shown != shown {
            self.shown = shown;
            self.commit.increment();
        }
        let rects = tile_rects(clip, radius, images.reach);
        let sources = images.corners.iter().chain(images.edges.iter());
        let texels = [(images.side, images.side); 4]
            .into_iter()
            .chain((0..4).map(|index| edge_size(index, images.reach)));
        for (((rect, image), texels), id) in
            rects.into_iter().zip(sources).zip(texels).zip(&self.ids)
        {
            let Some(rect) = rect else { continue };
            match GlowTile::new(renderer, image, texels, rect, id.clone(), self.commit) {
                Ok(tile) => push(tile),
                // The ring imports through the same path, so a refusal here
                // is all but unreachable; the frame then lacks that tile.
                Err(error) => {
                    tracing::debug!(%error, "could not import a ring glow tile; skipping it")
                }
            }
        }
        Some((focused, placement.floating))
    }
}

/// The fade's scratch tiles showing `key`: repainted in place when they
/// were built for its radius and scale, else (the fade's first miss, or the
/// focused window's corner or output scale changed mid-fade) built anew at
/// the untrimmed reach.
fn scratch_images<'a>(
    scratch: &'a mut Option<GlowImages>,
    pixels: &mut Vec<u8>,
    key: GlowKey,
) -> &'a GlowImages {
    let fits = scratch.as_ref().is_some_and(|images| {
        (images.key.radius, images.key.scale_bits) == (key.radius, key.scale_bits)
    });
    let current = fits
        && scratch
            .as_mut()
            .is_some_and(|images| images.key == key || images.repaint(key));
    if !current {
        *scratch = None;
    }
    scratch.get_or_insert_with(|| GlowImages::paint(key, full_reach(key.scale()), pixels))
}

/// One glow tile: a shared image drawn over an exact physical rect under
/// the glow's own `Id` and commit. The same shape as the corner fringe
/// (`rounded::fringe::Fringe`), except that the image may be smaller than
/// the rect along one axis (an edge strip, one texel long) and is stretched
/// over it.
pub struct GlowTile<R: Renderer> {
    inner: MemoryRenderBufferRenderElement<R>,
    id: Id,
    commit: CommitCounter,
    geometry: Rectangle<i32, Physical>,
}

impl<R: Renderer> GlowTile<R> {
    /// The element for `image` (`texels` in size) drawn over `rect`
    /// (output-physical). Fails only if the renderer refuses the import.
    pub fn new(
        renderer: &mut R,
        image: &MemoryRenderBuffer,
        texels: (i32, i32),
        rect: Rectangle<i32, Physical>,
        id: Id,
        commit: CommitCounter,
    ) -> Result<Self, R::Error>
    where
        R: ImportMem,
        R::TextureId: Send + Clone + 'static,
    {
        let src = Size::<f64, Logical>::from((f64::from(texels.0), f64::from(texels.1)));
        let inner = MemoryRenderBufferRenderElement::from_buffer(
            renderer,
            Point::<f64, Physical>::from((f64::from(rect.loc.x), f64::from(rect.loc.y))),
            image,
            None,
            Some(Rectangle::from_size(src)),
            Some(Size::from((rect.size.w, rect.size.h))),
            Kind::Unspecified,
        )?;
        Ok(Self {
            inner,
            id,
            commit,
            geometry: rect,
        })
    }
}

impl<R: Renderer> Element for GlowTile<R> {
    fn id(&self) -> &Id {
        &self.id
    }

    fn current_commit(&self) -> CommitCounter {
        self.commit
    }

    fn src(&self) -> Rectangle<f64, BufferSpace> {
        self.inner.src()
    }

    fn geometry(&self, _scale: Scale<f64>) -> Rectangle<i32, Physical> {
        self.geometry
    }

    fn transform(&self) -> Transform {
        Transform::Normal
    }

    // `damage_since` is the trait default: the whole rect whenever the
    // commit moved, nothing otherwise (a geometry change is damaged by the
    // tracker itself, old and new rect). `opaque_regions` is the default
    // (none): the glow is translucent by design.

    fn alpha(&self) -> f32 {
        1.0
    }

    fn kind(&self) -> Kind {
        Kind::Unspecified
    }
}

impl<R> RenderElement<R> for GlowTile<R>
where
    R: Renderer + ImportMem,
    R::TextureId: 'static,
{
    fn draw(
        &self,
        frame: &mut R::Frame<'_, '_>,
        src: Rectangle<f64, BufferSpace>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        opaque_regions: &[Rectangle<i32, Physical>],
        cache: Option<&UserDataMap>,
    ) -> Result<(), R::Error> {
        // The memory element draws its texture into whatever `dst` it is
        // handed, stretching `src` over it.
        self.inner
            .draw(frame, src, dst, damage, opaque_regions, cache)
    }

    #[inline]
    fn underlying_storage(&self, renderer: &mut R) -> Option<UnderlyingStorage<'_>> {
        self.inner.underlying_storage(renderer)
    }
}

#[cfg(test)]
mod tests;
