//! The anti-aliasing fringe over a ringed window's corners.
//!
//! A per-pixel mask on the window itself is out of reach: Smithay's
//! renderer-agnostic `draw` clips by damage rects only (see the parent
//! module's doc). What the compositor does know is the color just outside a
//! ringed window's corner -- the ring, drawn under the window. So the window
//! is cut only where a pixel has no coverage at all ([`CornerMask::smooth`]),
//! drawing its partly covered edge pixels whole, and a small image above
//! each corner composites the ring color at `255 - coverage` over them.
//! Source-over gives `window * coverage + ring * (1 - coverage)` on every
//! edge pixel: an anti-aliased edge on pixman and GLES alike, with no mask.
//!
//! The images are shared: one set of four (one per corner orientation) per
//! radius, profile and ring color, cached in [`FringeCache`] and handed to
//! every window with that corner (`MemoryRenderBuffer` clones share their
//! pixels and their imported texture). Each window still needs its own
//! element identity, because the damage tracker tracks elements by `Id` and
//! two elements sharing one in a frame would confuse its bookkeeping:
//! [`Fringe`] wraps the shared buffer's element with the window's own `Id`
//! per corner and its own commit counter, bumped whenever the window's
//! fringe changes image (a focus change recolors it, a resize can re-radius
//! it).
//!
//! A look change's chrome cross-fade is the exception to the sharing: it
//! moves the ring color every frame, and a cached set per step would be
//! four new buffers and textures per color per frame, evicting the colors
//! that outlive the fade. While it runs, each window repaints its own set
//! in place ([`FringeCache::recolor`], [`OwnFringe`]): built once, then
//! repainted and damaged whole each step, so its textures are updated, not
//! created. The first pass after the fade drops the set and puts the window
//! back on the cache at the landed color.
//!
//! # What it assumes, and where that stops holding
//!
//! The blend toward the ring color is right wherever the ring really is the
//! color outside the corner. One place it is approximate, sub-pixel:
//!
//! - A ring so thin at the diagonal that one pixel holds the window's edge
//!   *and* the ring's outer edge (about 1.4 physical pixels or less): the
//!   fringe paints that pixel's whole uncovered part ring, where part of it
//!   is really the gap behind the ring.
//!
//! A translucent ring gets no fringe at all. What
//! shows outside such a corner is the ring over whatever is behind the
//! window, which no image painted here can know, so the window blends its
//! own edge pixels over the ring instead (`blend.rs`). A window with no
//! ring around it gets no fringe either and keeps the staircase cut
//! ([`CornerMask::staircase`]): the color outside its corners is unknown.
//! See `Decorations::corners`, which decides.

use std::sync::Arc;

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

use super::mask::{CornerMask, CornerProfile};

/// The largest corner (in physical pixels) that gets a fringe. Its four
/// images are `4 * radius^2 * 4` bytes, a megabyte at this cap; past it the
/// window is still cut smooth (so ring and window still tile the corner)
/// but its edge pixels are drawn whole rather than blended. 256 is the
/// look allowlist's largest radius (64) at the largest output scale (4).
pub const MAX_FRINGE_RADIUS: i32 = 256;

/// The four corners, in the order every per-corner array here uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
    pub const ALL: [Corner; 4] = [
        Corner::TopLeft,
        Corner::TopRight,
        Corner::BottomLeft,
        Corner::BottomRight,
    ];

    /// Whether this corner's image is the top-left one mirrored
    /// horizontally / vertically.
    fn mirrored(self) -> (bool, bool) {
        match self {
            Corner::TopLeft => (false, false),
            Corner::TopRight => (true, false),
            Corner::BottomLeft => (false, true),
            Corner::BottomRight => (true, true),
        }
    }

    /// This corner's `radius`-square in output pixels, for a window whose
    /// clip is `clip`.
    pub fn square(self, clip: Rectangle<i32, Physical>, radius: i32) -> Rectangle<i32, Physical> {
        let (x, y, w, h) = (clip.loc.x, clip.loc.y, clip.size.w, clip.size.h);
        let loc = match self {
            Corner::TopLeft => (x, y),
            Corner::TopRight => (x + w - radius, y),
            Corner::BottomLeft => (x, y + h - radius),
            Corner::BottomRight => (x + w - radius, y + h - radius),
        };
        Rectangle::new(loc.into(), (radius, radius).into())
    }
}

/// `pixel` (premultiplied `Argb8888` bytes) with every channel scaled by
/// `alpha` out of 255, rounded.
pub fn scaled(pixel: [u8; 4], alpha: u8) -> [u8; 4] {
    pixel.map(|channel| ((u32::from(channel) * u32::from(alpha) + 127) / 255) as u8)
}

/// Paints one corner's fringe image into `pixels` (`radius * radius * 4`
/// bytes, row-major, premultiplied `Argb8888`): `color` at `255 - coverage`
/// on every pixel the window draws, transparent where it does not (left of
/// [`CornerMask::smooth`], which the ring itself paints -- drawing the ring
/// color there again would double a translucent ring) and where coverage is
/// full.
pub fn paint_fringe(pixels: &mut [u8], mask: &CornerMask, color: [u8; 4], corner: Corner) {
    let radius = mask.radius();
    debug_assert_eq!(
        pixels.len(),
        radius.max(0) as usize * radius.max(0) as usize * 4
    );
    let (flip_x, flip_y) = corner.mirrored();
    let row_bytes = radius as usize * 4;
    for (by, row) in pixels.chunks_exact_mut(row_bytes.max(1)).enumerate() {
        let by = by as i32;
        let y = if flip_y { radius - 1 - by } else { by };
        for (bx, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let bx = bx as i32;
            let x = if flip_x { radius - 1 - bx } else { bx };
            *pixel = if x < mask.smooth(y) {
                [0; 4]
            } else {
                scaled(color, 255 - mask.coverage(x, y))
            };
        }
    }
}

/// What one set of fringe images is painted for. Two windows with the same
/// key share the images.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FringeKey {
    /// The corner's extent in physical pixels.
    pub radius: i32,
    pub profile: CornerProfile,
    /// The ring color, premultiplied `Argb8888` bytes.
    pub color: [u8; 4],
}

/// One key's four images, top-left first (see [`Corner::ALL`]).
pub type FringeImages = Arc<[MemoryRenderBuffer; 4]>;

/// How many image sets the cache keeps: two ring colors (focused and not)
/// times the radii in use. Past it the least recently used set is rebuilt
/// on its next use.
const FRINGE_CACHE_ENTRIES: usize = 16;

/// The shared fringe images, keyed by [`FringeKey`]. A miss paints and
/// inserts (a few KiB at the radii people configure); a hit is an `Arc`
/// bump.
#[derive(Debug, Default)]
pub struct FringeCache {
    entries: Vec<(FringeKey, FringeImages, u64)>,
    /// The paint scratch, reused across misses.
    pixels: Vec<u8>,
    tick: u64,
}

impl FringeCache {
    /// The images for `key`, painted from `mask` (which must be the mask for
    /// `key.radius` and `key.profile`) on first use. `None` for a radius
    /// outside `1..=MAX_FRINGE_RADIUS`.
    pub fn get(&mut self, key: FringeKey, mask: &CornerMask) -> Option<FringeImages> {
        if key.radius <= 0 || key.radius > MAX_FRINGE_RADIUS {
            return None;
        }
        // The window's own curve, never a ring's offset outer edge: the
        // fringe blends the window clip's partly covered pixels.
        debug_assert_eq!(
            (mask.radius(), mask.profile(), mask.offset_by()),
            (key.radius, key.profile, 0),
            "a fringe must be painted from its own (unoffset) mask"
        );
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
        if let Some((_, images, used)) = self.entries.iter_mut().find(|(k, _, _)| *k == key) {
            *used = tick;
            return Some(Arc::clone(images));
        }
        let images = Arc::new(self.paint(key, mask));
        if self.entries.len() >= FRINGE_CACHE_ENTRIES
            && let Some(oldest) = self
                .entries
                .iter()
                .enumerate()
                .min_by_key(|(_, (_, _, used))| *used)
                .map(|(index, _)| index)
        {
            self.entries.swap_remove(oldest);
        }
        self.entries.push((key, Arc::clone(&images), tick));
        Some(images)
    }

    /// `own`'s images repainted for `key` in place, for a window whose ring
    /// color is stepping through a chrome cross-fade: every frame of a fade
    /// is a new color, which [`FringeCache::get`] would paint into four new
    /// buffers (and four new textures) and cache, flushing the colors that
    /// outlive the fade. Here the window's own set is painted over and
    /// damaged whole, so its textures are updated, not created, and the
    /// cache is not touched. The first call (or a radius change) builds the
    /// set. `None` for a radius outside `1..=MAX_FRINGE_RADIUS`.
    pub fn recolor(
        &mut self,
        own: &mut Option<OwnFringe>,
        key: FringeKey,
        mask: &CornerMask,
    ) -> Option<FringeImages> {
        if key.radius <= 0 || key.radius > MAX_FRINGE_RADIUS {
            return None;
        }
        debug_assert_eq!(
            (mask.radius(), mask.profile()),
            (key.radius, key.profile),
            "a fringe must be painted from its own mask"
        );
        if let Some(set) = own.as_ref().filter(|set| set.radius == key.radius) {
            let side = key.radius as usize;
            self.pixels.resize(side * side * 4, 0);
            let whole = Rectangle::<i32, BufferSpace>::from_size((key.radius, key.radius).into());
            let pixels = &mut self.pixels;
            let painted = Corner::ALL
                .iter()
                .zip(set.images.iter())
                .all(|(&corner, image)| {
                    paint_fringe(pixels, mask, key.color, corner);
                    // A clone shares the image's pixels and textures (two
                    // refcount bumps); `render` only wants it mutable.
                    let mut image = image.clone();
                    image
                        .render()
                        .draw(|mem| {
                            if mem.len() != pixels.len() {
                                return Err(());
                            }
                            mem.copy_from_slice(pixels);
                            Ok(vec![whole])
                        })
                        .is_ok()
                });
            if painted {
                return Some(Arc::clone(&set.images));
            }
        }
        let images = Arc::new(self.paint(key, mask));
        *own = Some(OwnFringe {
            radius: key.radius,
            images: Arc::clone(&images),
        });
        Some(images)
    }

    /// A fresh set of four images for `key`, painted through the scratch.
    fn paint(&mut self, key: FringeKey, mask: &CornerMask) -> [MemoryRenderBuffer; 4] {
        let side = key.radius as usize;
        self.pixels.resize(side * side * 4, 0);
        Corner::ALL.map(|corner| {
            paint_fringe(&mut self.pixels, mask, key.color, corner);
            MemoryRenderBuffer::from_slice(
                &self.pixels,
                Fourcc::Argb8888,
                (key.radius, key.radius),
                1,
                Transform::Normal,
                None,
            )
        })
    }

    /// How many image sets are cached. Test-only.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

/// One window's own fringe images while the chrome cross-fades (see
/// [`FringeCache::recolor`]): kept out of the shared cache, repainted in
/// place each step, and dropped once the fade lands and the window is back
/// on the cache.
#[derive(Debug)]
pub struct OwnFringe {
    /// The corner extent the images were built at, in physical pixels.
    radius: i32,
    images: FringeImages,
}

/// One window's fringe identity, kept for as long as the window keeps a
/// painted ring: an element `Id` per corner, and the commit counter the
/// damage tracker reads, bumped whenever the window's [`FringeKey`] changes
/// (the image under the same `Id` changed).
#[derive(Debug)]
pub struct FringeIds {
    pub ids: [Id; 4],
    pub commit: CommitCounter,
    pub key: Option<FringeKey>,
}

impl Default for FringeIds {
    fn default() -> Self {
        Self {
            ids: [Id::new(), Id::new(), Id::new(), Id::new()],
            commit: CommitCounter::default(),
            key: None,
        }
    }
}

impl FringeIds {
    /// Records that this window's fringe is painted for `key` this frame,
    /// bumping the commit when that differs from last time.
    pub fn update(&mut self, key: FringeKey) {
        if self.key != Some(key) {
            self.key = Some(key);
            self.commit.increment();
        }
    }
}

/// One corner's fringe element: a shared image drawn at one window's corner
/// under that window's own `Id` and commit (see the module doc).
///
/// The geometry is the corner square in exact physical pixels, not derived
/// from a logical size, so it lands on the window's clip at every scale
/// (the buffer is physical pixels at buffer scale 1, and is drawn 1:1).
pub struct Fringe<R: Renderer> {
    inner: MemoryRenderBufferRenderElement<R>,
    id: Id,
    commit: CommitCounter,
    geometry: Rectangle<i32, Physical>,
}

impl<R: Renderer> Fringe<R> {
    /// The element for `image` drawn over `square` (output-physical). Fails
    /// only if the renderer refuses the image's import.
    pub fn new(
        renderer: &mut R,
        image: &MemoryRenderBuffer,
        square: Rectangle<i32, Physical>,
        id: Id,
        commit: CommitCounter,
    ) -> Result<Self, R::Error>
    where
        R: ImportMem,
        R::TextureId: Send + Clone + 'static,
    {
        let size = Size::<f64, Logical>::from((f64::from(square.size.w), f64::from(square.size.h)));
        let inner = MemoryRenderBufferRenderElement::from_buffer(
            renderer,
            Point::<f64, Physical>::from((f64::from(square.loc.x), f64::from(square.loc.y))),
            image,
            None,
            Some(Rectangle::from_size(size)),
            Some(Size::from((square.size.w, square.size.h))),
            Kind::Unspecified,
        )?;
        Ok(Self {
            inner,
            id,
            commit,
            geometry: square,
        })
    }
}

impl<R: Renderer> Element for Fringe<R> {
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

    // `damage_since` is the trait default: the whole square whenever the
    // commit moved, nothing otherwise -- exactly what an image swap under a
    // stable `Id` needs. `opaque_regions` is the default (none): the fringe
    // is translucent by design.

    fn alpha(&self) -> f32 {
        1.0
    }

    fn kind(&self) -> Kind {
        Kind::Unspecified
    }
}

impl<R> RenderElement<R> for Fringe<R>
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
        // handed, never its own geometry, so the exact square above (or a
        // relocated one) is where it lands.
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
