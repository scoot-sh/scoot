//! The shadow under each window (`[appearance] window_shadow`): the look's
//! shared `[effects] shadow` preset, the one the bar, the launcher and the
//! notification cards cast, so the whole desktop reads as one family.
//!
//! # What it draws
//!
//! The window's rounded rect, moved by the preset's offset and blurred by
//! its blur (logical pixels, scaled to the output), at the preset's
//! strength: black for `soft` and `deep`, the focused ring's active color
//! for `glow` (as the bar tints its glow with the accent). The falloff is
//! scootui's (`scootui/src/paint/depth.rs`): a smoothstep across `2 × blur`
//! centered on the shape's edge, the numbers `scoot_look::shadow`'s. Like a
//! CSS outer shadow it is cut to the window's own rounded rect, through the
//! same corner coverage the window clip reads (`rounded/mask.rs`), so a
//! translucent window never shows its own shadow through its body.
//!
//! # Nine tiles, built once
//!
//! As the ring's glow (`glow.rs`), the shadow is a 9-slice without its
//! middle: four corner tiles and four edge strips one texel long, stretched
//! along the sides. The offset makes the four corners differ, so each is
//! painted on its own, and each corner tile reaches past the corner square
//! by the offset on the side the shadow moves toward, so the edge strips
//! begin only where both the window's side and the shadow's are straight.
//! The tiles depend on the corner extent in physical pixels, the corner
//! profile, the scale, the style and its color ([`ShadowKey`]), never on a
//! window's size or position, so every window of the same corner shares one
//! set, and a move, a scroll or a resize repaints nothing. A small cache
//! keeps the few sets in use.
//!
//! # Element identity
//!
//! Each window keeps its own eight element `Id`s and a commit counter for
//! as long as it is placed. The commit is bumped only when the images under
//! those ids change (a style, radius, scale or color change); a move or a
//! resize changes only their geometry, which the damage tracker follows by
//! `Id`: it damages the old and the new rects and nothing else.
//!
//! # Which windows
//!
//! Every window that gets a ring ([`super::ringed`]: visible, placed on the
//! output, not fullscreen), except a self-decorated (CSD) one drawn
//! unclipped (`corner_radius = 0`), which shows its own shadow in its
//! geometry margin. With rounded corners scoot clips every window to its
//! geometry (`rounded.rs`), so a CSD client's own shadow never shows and
//! the window casts this one instead. A window smaller than its corner
//! tiles (under two corner extents plus the offset, in physical pixels)
//! casts none rather than a wrong one.
//!
//! # Where it sits
//!
//! Under every tiled window, ring and glow and over the bottom and
//! background layers, so it shows in the gaps and never darkens a tiled
//! neighbor: the caller appends a tiled window's shadow after the strip's
//! rings (`render/elements.rs`). A floating window's shadow goes directly
//! under its own ring, so it falls on the strip it floats over.
//!
//! # Approximations
//!
//! The shadow's own corner is a circular arc of the window's corner extent;
//! with `corner_profile = "continuous"` the window's corner is a
//! superellipse. The cut under the window follows the window's real curve;
//! only the faint falloff outside it is measured from the arc.

use std::sync::Arc;

use scoot_core::{Placement, Rect, WindowId};
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::element::memory::MemoryRenderBuffer;
use smithay::backend::renderer::element::{Element, Id, Kind, RenderElement, UnderlyingStorage};
use smithay::backend::renderer::utils::CommitCounter;
use smithay::backend::renderer::{ImportMem, Renderer};
use smithay::utils::user_data::UserDataMap;
use smithay::utils::{Buffer as BufferSpace, Physical, Rectangle, Scale, Transform};

use super::Appearance;
use super::glow::GlowTile;
use crate::compositor::output_clip::to_output_local;
use crate::compositor::rounded::fringe::MAX_FRINGE_RADIUS;
use crate::compositor::rounded::mask::{CornerMask, CornerMasks, CornerProfile};
use crate::compositor::rounded::{clip_rect, physical_radius};

/// How many tiles one window's shadow is: four corners and four edges.
pub const SHADOW_TILES: usize = 8;

/// The largest corner extent (physical pixels) that casts a shadow: the
/// fringe's bound, as for the glow, so a corner tile stays small.
pub const MAX_SHADOW_RADIUS: i32 = MAX_FRINGE_RADIUS;

/// How many tile sets the cache keeps: one per corner extent in use (a
/// window smaller than two radii has a smaller one) and per style. Past it
/// the least recently used set is rebuilt on its next use.
const SHADOW_CACHE_ENTRIES: usize = 6;

/// `[appearance] window_shadow`: which of the look's shadow presets the
/// windows cast.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum WindowShadow {
    /// None: the default, and free (no element, no table).
    #[default]
    None,
    /// The tight, low shadow.
    Soft,
    /// The wide, heavy shadow.
    Deep,
    /// A zero-offset shadow in the focused ring's active color.
    Glow,
}

impl WindowShadow {
    /// The style a `window_shadow` value names (`scoot_look`'s
    /// `SHADOW_STYLES`), exactly; `None` for anything else.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "none" => Some(Self::None),
            "soft" => Some(Self::Soft),
            "deep" => Some(Self::Deep),
            "glow" => Some(Self::Glow),
            _ => None,
        }
    }

    /// The config spelling; [`Self::parse`]'s inverse.
    pub fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Soft => "soft",
            Self::Deep => "deep",
            Self::Glow => "glow",
        }
    }

    /// The preset's numbers in logical pixels; `None` for no shadow.
    pub fn preset(self) -> Option<scoot_look::shadow::ShadowPreset> {
        scoot_look::shadow::preset(self.name())
    }

    /// The premultiplied `Argb8888` pixel the shadow is painted in: black,
    /// or for `glow` the focused ring's active color.
    fn color(self, appearance: &Appearance) -> [u8; 4] {
        match self {
            Self::Glow => appearance.focus_ring_active_color.to_argb8888(),
            _ => [0, 0, 0, 0xff],
        }
    }
}

/// What one set of shadow tiles is painted for. Two windows with the same
/// key share the tiles; position and size are not inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShadowKey {
    /// The window's corner extent in physical pixels.
    pub radius: i32,
    pub profile: CornerProfile,
    /// Output scale bits (`f64` has no `Eq`; the bits do).
    pub scale_bits: u64,
    pub style: WindowShadow,
    /// The shadow's color, premultiplied `Argb8888` bytes.
    pub color: [u8; 4],
}

/// A key's geometry in physical pixels: the offset (rounded to whole
/// pixels, so the straight runs stay one profile), the blur, and per side
/// how far the shadow reaches out past the window (`pad`) and how far the
/// corner tile reaches in (`inset`). Sides are top, right, bottom, left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Geometry {
    pub offset: (i32, i32),
    pub blur: f64,
    /// The strength at full coverage, `0.0..=1.0`.
    pub peak: f64,
    pub pad: [i32; 4],
    pub inset: [i32; 4],
}

const TOP: usize = 0;
const RIGHT: usize = 1;
const BOTTOM: usize = 2;
const LEFT: usize = 3;

impl ShadowKey {
    fn scale(self) -> f64 {
        f64::from_bits(self.scale_bits)
    }

    /// The key's geometry, or `None` when it draws nothing (no preset, a
    /// zero strength or a transparent color).
    pub fn geometry(self) -> Option<Geometry> {
        let preset = self.style.preset()?;
        if preset.alpha == 0 || self.color[3] == 0 {
            return None;
        }
        let scale = self.scale();
        let ox = (f64::from(preset.offset_x) * scale).round() as i32;
        let oy = (f64::from(preset.offset_y) * scale).round() as i32;
        let blur = f64::from(preset.blur) * scale;
        // A pixel whose center is `blur` or more outside the shape has no
        // shadow (the smoothstep is 0 there), so the last one that can is
        // within `ceil(blur)` of the shape's edge.
        let reach = blur.ceil() as i32;
        let out = |toward: i32| reach.saturating_sub(toward).max(0);
        let r = self.radius;
        Some(Geometry {
            offset: (ox, oy),
            blur,
            peak: f64::from(preset.alpha) / 255.0,
            pad: [out(oy), out(-ox), out(-oy), out(ox)],
            inset: [
                r + oy.max(0),
                r + (-ox).max(0),
                r + (-oy).max(0),
                r + ox.max(0),
            ],
        })
    }
}

/// The shadow's strength (`0.0..=1.0` of the peak) at signed distance `d`
/// from its shape's edge (positive outside), pixel centers: scootui's
/// `depth.rs` falloff. `blur` must be positive.
pub fn falloff(d: f64, blur: f64) -> f64 {
    let x = ((d + blur) / (2.0 * blur)).clamp(0.0, 1.0);
    1.0 - x * x * (3.0 - 2.0 * x)
}

/// The signed distance (positive outside) from the pixel center `(px, py)`
/// to a rounded corner of radius `r` whose square starts at `(x0, y0)`
/// and opens toward `+x, +y`: a rounded rect's distance near one corner,
/// whose far sides are out of reach.
fn corner_distance(px: f64, py: f64, x0: f64, y0: f64, r: f64) -> f64 {
    let ax = x0 + r - px;
    let ay = y0 + r - py;
    ax.max(0.0).hypot(ay.max(0.0)) + ax.max(ay).min(0.0) - r
}

/// `color` (premultiplied) scaled by `share`, rounded per channel.
fn shade(color: [u8; 4], share: f64) -> [u8; 4] {
    color.map(|channel| (f64::from(channel) * share).round().clamp(0.0, 255.0) as u8)
}

/// The corner tiles' mirroring, top-left, top-right, bottom-left,
/// bottom-right, as `(flip_x, flip_y)`.
const CORNER_FLIPS: [(bool, bool); 4] =
    [(false, false), (true, false), (false, true), (true, true)];

/// Corner `index`'s tile size: its side's pad plus its inset on each axis.
fn corner_size(geometry: &Geometry, (flip_x, flip_y): (bool, bool)) -> (i32, i32) {
    let (x_side, y_side) = (
        if flip_x { RIGHT } else { LEFT },
        if flip_y { BOTTOM } else { TOP },
    );
    (
        geometry.pad[x_side] + geometry.inset[x_side],
        geometry.pad[y_side] + geometry.inset[y_side],
    )
}

/// Paints one corner tile into `pixels` (`size.0 × size.1 × 4` bytes,
/// premultiplied `Argb8888`), mirrored by `flips` for all but the top-left.
/// `mask` is the window's own corner, which cuts the shadow under it.
pub fn paint_corner(
    pixels: &mut [u8],
    key: ShadowKey,
    geometry: &Geometry,
    mask: &CornerMask,
    flips: (bool, bool),
) {
    let (flip_x, flip_y) = flips;
    let (w, h) = corner_size(geometry, flips);
    debug_assert_eq!(pixels.len(), w as usize * h as usize * 4);
    // In the top-left frame every corner is the same problem with the
    // offset mirrored: x grows inward from the window's side edge, y
    // inward from its top or bottom edge.
    let (ox, oy) = (
        if flip_x {
            -geometry.offset.0
        } else {
            geometry.offset.0
        },
        if flip_y {
            -geometry.offset.1
        } else {
            geometry.offset.1
        },
    );
    let (pad_x, pad_y) = (
        geometry.pad[if flip_x { RIGHT } else { LEFT }],
        geometry.pad[if flip_y { BOTTOM } else { TOP }],
    );
    let r = f64::from(key.radius);
    for (by, row) in pixels.chunks_exact_mut(w.max(1) as usize * 4).enumerate() {
        let ty = if flip_y { h - 1 - by as i32 } else { by as i32 };
        // Pixel rows inward from the window's edge (negative: outside).
        let y = ty - pad_y;
        let py = f64::from(y) + 0.5;
        for (bx, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let tx = if flip_x { w - 1 - bx as i32 } else { bx as i32 };
            let x = tx - pad_x;
            let px = f64::from(x) + 0.5;
            let d = corner_distance(px, py, f64::from(ox), f64::from(oy), r);
            let covered = if x < 0 || y < 0 {
                0
            } else {
                mask.coverage(x, y)
            };
            let share =
                geometry.peak * falloff(d, geometry.blur) * (1.0 - f64::from(covered) / 255.0);
            *pixel = shade(key.color, share);
        }
    }
}

/// Paints one edge strip into `pixels` (`pad × 4` bytes) for the side
/// `side`: entry `i` is the pixel `i` steps from the strip's outer end for
/// the top and left strips, from the window's edge for the bottom and
/// right ones, so each strip reads outward the way it is placed.
pub fn paint_edge(pixels: &mut [u8], key: ShadowKey, geometry: &Geometry, side: usize) {
    let pad = geometry.pad[side];
    debug_assert_eq!(pixels.len(), pad as usize * 4);
    // How far the shadow's edge on this side sits inside the window's.
    let inward = match side {
        TOP => geometry.offset.1,
        BOTTOM => -geometry.offset.1,
        LEFT => geometry.offset.0,
        _ => -geometry.offset.0,
    };
    let outer_first = side == TOP || side == LEFT;
    for (index, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let index = index as i32;
        let step = if outer_first { pad - 1 - index } else { index };
        let d = f64::from(step) + 0.5 + f64::from(inward);
        *pixel = shade(key.color, geometry.peak * falloff(d, geometry.blur));
    }
}

/// One key's tiles: the four corners (top-left, top-right, bottom-left,
/// bottom-right) and the four edge strips (top, right, bottom, left), with
/// the geometry they were painted at. An edge with no pad has no strip.
#[derive(Debug)]
pub struct ShadowImages {
    pub key: ShadowKey,
    pub geometry: Geometry,
    pub corners: [MemoryRenderBuffer; 4],
    pub edges: [Option<MemoryRenderBuffer>; 4],
}

/// Edge strip `side`'s size in texels: the top and bottom one texel wide,
/// the left and right one tall.
fn edge_size(side: usize, pad: i32) -> (i32, i32) {
    if side == TOP || side == BOTTOM {
        (1, pad)
    } else {
        (pad, 1)
    }
}

fn buffer(pixels: &[u8], size: (i32, i32)) -> MemoryRenderBuffer {
    MemoryRenderBuffer::from_slice(pixels, Fourcc::Argb8888, size, 1, Transform::Normal, None)
}

impl ShadowImages {
    /// Paints every tile for `key` through the reused `pixels` scratch.
    fn paint(key: ShadowKey, geometry: Geometry, mask: &CornerMask, pixels: &mut Vec<u8>) -> Self {
        let corners = CORNER_FLIPS.map(|flips| {
            let (w, h) = corner_size(&geometry, flips);
            pixels.clear();
            pixels.resize(w as usize * h as usize * 4, 0);
            paint_corner(pixels, key, &geometry, mask, flips);
            buffer(pixels, (w, h))
        });
        let edges = std::array::from_fn(|side| {
            let pad = geometry.pad[side];
            (pad > 0).then(|| {
                pixels.clear();
                pixels.resize(pad as usize * 4, 0);
                paint_edge(pixels, key, &geometry, side);
                buffer(pixels, edge_size(side, pad))
            })
        });
        Self {
            key,
            geometry,
            corners,
            edges,
        }
    }
}

/// Where the eight tiles go for a window whose clip (output-physical) is
/// `clip`: corners top-left, top-right, bottom-left, bottom-right, then
/// edges top, right, bottom, left. `None` for the whole set when the window
/// is smaller than its corner tiles; an edge is `None` where it has no
/// length or no pad. Saturating, so a clip at the far end of `i32` cannot
/// wrap.
pub fn tile_rects(
    clip: Rectangle<i32, Physical>,
    geometry: &Geometry,
) -> Option<[Option<Rectangle<i32, Physical>>; SHADOW_TILES]> {
    let (x, y, w, h) = (clip.loc.x, clip.loc.y, clip.size.w, clip.size.h);
    let [pad_t, pad_r, pad_b, pad_l] = geometry.pad;
    let [in_t, in_r, in_b, in_l] = geometry.inset;
    let run_w = w.saturating_sub(in_l.saturating_add(in_r));
    let run_h = h.saturating_sub(in_t.saturating_add(in_b));
    if run_w < 0 || run_h < 0 {
        return None;
    }
    let rect = |rx: i32, ry: i32, rw: i32, rh: i32| {
        (rw > 0 && rh > 0).then(|| Rectangle::new((rx, ry).into(), (rw, rh).into()))
    };
    let left = x.saturating_sub(pad_l);
    let top = y.saturating_sub(pad_t);
    let right = x.saturating_add(w);
    let bottom = y.saturating_add(h);
    Some([
        rect(left, top, pad_l + in_l, pad_t + in_t),
        rect(right.saturating_sub(in_r), top, in_r + pad_r, pad_t + in_t),
        rect(
            left,
            bottom.saturating_sub(in_b),
            pad_l + in_l,
            in_b + pad_b,
        ),
        rect(
            right.saturating_sub(in_r),
            bottom.saturating_sub(in_b),
            in_r + pad_r,
            in_b + pad_b,
        ),
        rect(x.saturating_add(in_l), top, run_w, pad_t),
        rect(right, y.saturating_add(in_t), pad_r, run_h),
        rect(x.saturating_add(in_l), bottom, run_w, pad_b),
        rect(left, y.saturating_add(in_t), pad_l, run_h),
    ])
}

/// One window's element identity: its eight `Id`s, its commit, and the key
/// its tiles last went into a frame with.
#[derive(Debug)]
struct WindowTiles {
    ids: [Id; SHADOW_TILES],
    commit: CommitCounter,
    shown: Option<ShadowKey>,
}

impl Default for WindowTiles {
    fn default() -> Self {
        Self {
            ids: std::array::from_fn(|_| Id::new()),
            commit: CommitCounter::default(),
            shown: None,
        }
    }
}

/// The session's window shadows, owned by `Decorations`: the shared tile
/// cache and each window's element identity.
#[derive(Debug, Default)]
pub struct Shadows {
    cache: Vec<(Arc<ShadowImages>, u64)>,
    /// The paint scratch, reused across misses.
    pixels: Vec<u8>,
    tick: u64,
    windows: std::collections::HashMap<WindowId, WindowTiles>,
    /// Whether a chrome cross-fade is stepping the ring colors this frame
    /// (`Decorations::set_chrome_fading`): a `glow` key the cache lacks then
    /// reuses a set of the same shape in its previous color rather than
    /// painting one per step.
    pub(super) fading: bool,
}

impl Shadows {
    /// Drops every tile set and every window's identity: the shadow is
    /// off, so nothing should hold its memory.
    pub fn clear(&mut self) {
        if !self.cache.is_empty() || !self.windows.is_empty() {
            self.cache.clear();
            self.windows.clear();
            self.pixels = Vec::new();
        }
    }

    /// Forgets the windows `placed` no longer holds. Allocates nothing.
    pub fn retain(&mut self, placed: &[Placement]) {
        if self.windows.len() > placed.len()
            || self
                .windows
                .keys()
                .any(|id| !placed.iter().any(|p| p.id == *id))
        {
            self.windows
                .retain(|id, _| placed.iter().any(|placement| placement.id == *id));
        }
    }

    /// How many tile sets are cached. Test-only.
    #[cfg(test)]
    pub fn cached(&self) -> usize {
        self.cache.len()
    }

    /// How many windows hold element ids. Test-only.
    #[cfg(test)]
    pub fn tracked(&self) -> usize {
        self.windows.len()
    }

    /// The tiles for `key`, painted on first use (or after eviction). While
    /// a fade runs, a miss takes a cached set of the same shape in another
    /// color when there is one (see [`Shadows::fading`]).
    fn images(
        &mut self,
        key: ShadowKey,
        geometry: Geometry,
        masks: &mut CornerMasks,
    ) -> Arc<ShadowImages> {
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
        if let Some((images, used)) = self.cache.iter_mut().find(|(i, _)| i.key == key) {
            *used = tick;
            return Arc::clone(images);
        }
        if self.fading
            && let Some((images, used)) = self.cache.iter_mut().find(|(i, _)| {
                (i.key.radius, i.key.profile, i.key.scale_bits, i.key.style)
                    == (key.radius, key.profile, key.scale_bits, key.style)
            })
        {
            *used = tick;
            return Arc::clone(images);
        }
        let mask = masks.get(key.radius, key.profile);
        let images = Arc::new(ShadowImages::paint(key, geometry, &mask, &mut self.pixels));
        if self.cache.len() >= SHADOW_CACHE_ENTRIES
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

    /// One window's shadow on this frame: its tiles around `rect` (the
    /// window's drawn rect, output-global logical), each handed to `push`.
    /// The caller has already decided the window casts one. Allocates only
    /// when the key is not cached, or the first time a window is seen;
    /// otherwise eight element constructions over shared buffers.
    #[allow(clippy::too_many_arguments)]
    pub fn window<R>(
        &mut self,
        id: WindowId,
        rect: Rect,
        appearance: &Appearance,
        bounds: Rect,
        scale: f64,
        masks: &mut CornerMasks,
        renderer: &mut R,
        mut push: impl FnMut(ShadowTile<R>),
    ) where
        R: Renderer + ImportMem,
        R::TextureId: Send + Clone + 'static,
    {
        let style = appearance.window_shadow;
        let clip = clip_rect(to_output_local(rect, bounds), scale);
        if clip.size.w <= 0 || clip.size.h <= 0 {
            return;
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
        if radius > MAX_SHADOW_RADIUS {
            return;
        }
        let key = ShadowKey {
            radius,
            profile: appearance.corner_profile,
            scale_bits: scale.to_bits(),
            style,
            color: style.color(appearance),
        };
        let Some(geometry) = key.geometry() else {
            return;
        };
        let Some(rects) = tile_rects(clip, &geometry) else {
            return;
        };
        let output = Rectangle::<i32, Physical>::from_size(
            (
                (f64::from(bounds.w) * scale).round() as i32,
                (f64::from(bounds.h) * scale).round() as i32,
            )
                .into(),
        );
        if !rects.iter().flatten().any(|rect| rect.overlaps(output)) {
            return;
        }
        let images = self.images(key, geometry, masks);
        let tiles = self.windows.entry(id).or_default();
        if tiles.shown != Some(images.key) {
            tiles.shown = Some(images.key);
            tiles.commit.increment();
        }
        let geometry = &images.geometry;
        let sources = images
            .corners
            .iter()
            .map(Some)
            .chain(images.edges.iter().map(Option::as_ref));
        let texels = CORNER_FLIPS
            .map(|flips| corner_size(geometry, flips))
            .into_iter()
            .chain((0..4).map(|side| edge_size(side, geometry.pad[side])));
        for (((rect, image), texels), tile_id) in
            rects.into_iter().zip(sources).zip(texels).zip(&tiles.ids)
        {
            let (Some(rect), Some(image)) = (rect, image) else {
                continue;
            };
            // Clipped at the output edge: a tile wholly off this output is
            // not drawn on it.
            if !rect.overlaps(output) {
                continue;
            }
            match GlowTile::new(renderer, image, texels, rect, tile_id.clone(), tiles.commit) {
                Ok(tile) => push(ShadowTile(tile)),
                // The ring imports through the same path, so a refusal here
                // is all but unreachable; the frame then lacks that tile.
                Err(error) => {
                    tracing::debug!(%error, "could not import a window shadow tile; skipping it")
                }
            }
        }
    }
}

/// One shadow tile: the glow's tile element (a shared image stretched over
/// an exact physical rect under its own `Id` and commit), as its own type
/// so a frame tells a window's shadow from the ring's glow.
pub struct ShadowTile<R: Renderer>(GlowTile<R>);

impl<R: Renderer> Element for ShadowTile<R> {
    fn id(&self) -> &Id {
        self.0.id()
    }

    fn current_commit(&self) -> CommitCounter {
        self.0.current_commit()
    }

    fn src(&self) -> Rectangle<f64, BufferSpace> {
        self.0.src()
    }

    fn geometry(&self, scale: Scale<f64>) -> Rectangle<i32, Physical> {
        self.0.geometry(scale)
    }

    fn transform(&self) -> Transform {
        self.0.transform()
    }

    // No opaque region (the default): a shadow is translucent by design.

    fn alpha(&self) -> f32 {
        self.0.alpha()
    }

    fn kind(&self) -> Kind {
        Kind::Unspecified
    }
}

impl<R> RenderElement<R> for ShadowTile<R>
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
        self.0.draw(frame, src, dst, damage, opaque_regions, cache)
    }

    #[inline]
    fn underlying_storage(&self, renderer: &mut R) -> Option<UnderlyingStorage<'_>> {
        self.0.underlying_storage(renderer)
    }
}

/// The pixel `style` paints its shadow in under `appearance`. Test-only.
#[cfg(test)]
pub fn shadow_color(style: WindowShadow, appearance: &Appearance) -> [u8; 4] {
    style.color(appearance)
}

#[cfg(test)]
mod tests;
