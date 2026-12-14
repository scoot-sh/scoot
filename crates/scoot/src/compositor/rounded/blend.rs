//! Anti-aliased corners for a window under a translucent ring.
//!
//! The fringe (`fringe.rs`) blends a window's partly covered corner pixels
//! toward the color outside them, which it can only know when the ring is
//! opaque. Under a translucent ring -- the faint edge every shipped look
//! draws around unfocused windows -- the outside is the ring over whatever
//! lies behind the window: a wallpaper, another window, the clear color.
//! None of that is known when the fringe image is painted, and by the time
//! it draws, the window's own opaque edge pixels hide it.
//!
//! So such a window blends instead of being blended over: the ring paints
//! under its partly covered pixels too (`paint_ring`'s inner edge becomes
//! the full cut), the window is cut at the full cut, and each partly
//! covered pixel is drawn once more on its own at its coverage as alpha.
//! Source-over then gives `window * coverage + (ring over what is behind)
//! * (1 - coverage)` on every edge pixel, exactly, whatever is behind.
//!
//! # Where it is approximate
//!
//! pixman cannot draw a texture with no alpha channel (`Xrgb8888`, what
//! most opaque `wl_shm` clients and Xwayland send) at a partial alpha: the
//! pinned Smithay fork composites such a source with `Src` through a solid
//! alpha mask, which writes `window * alpha` and throws away what was
//! below. So on pixman such a window's edge pixels are drawn whole where
//! at least half covered and left to the ring otherwise -- the smooth cut,
//! jagged but the right colors ([`draws_at_alpha`]). GLES, and pixman with
//! an alpha channel, blend exactly. So does such a window while it fades or
//! carries an alpha multiplier: it is then drawn from an `Argb8888` copy
//! (`render/opaque_copy.rs`), and its edge with it.
//!
//! A subsurface that covers a corner pixel blends over its parent's own
//! partial draw of that pixel rather than over the ring alone, so the
//! parent shows through by up to `coverage * (1 - coverage)` (a quarter, at
//! half coverage) on those sub-pixel edges. Each surface of the tree is
//! wrapped and drawn on its own, so the parent's pixel is already there.
//! Most windows have no subsurface at their corners.
//!
//! # Cost
//!
//! A draw per coverage step present in the corner, not per pixel: the
//! mask keeps its partly covered pixels ordered by coverage
//! ([`CornerMask::by_coverage`]), so one walk groups them into runs of one
//! step, and each run's pixels (in all four corners, which share their
//! coverage) go to the renderer as one damage list at that step's alpha.
//! [`EDGE_LEVELS`] caps the steps at 64 (half a step is under 2 levels of
//! any channel), and a 16 px corner has about 20 distinct coverages, so a
//! window costs about 20 small draws, only where the frame's damage reaches
//! its corners. The rects go into a per-thread scratch that keeps its
//! capacity across frames, so the steady state allocates nothing.

use std::any::TypeId;

use smithay::backend::allocator::Fourcc;
use smithay::backend::allocator::format::has_alpha;
use smithay::backend::renderer::element::solid::SolidColorRenderElement;
use smithay::backend::renderer::element::surface::{
    WaylandSurfaceRenderElement, WaylandSurfaceTexture,
};
use smithay::backend::renderer::element::{Element, RenderElement};
use smithay::backend::renderer::pixman::PixmanTexture;
use smithay::backend::renderer::{Frame, ImportAll, Renderer, Texture};
use smithay::utils::user_data::UserDataMap;
use smithay::utils::{Buffer as BufferSpace, Physical, Rectangle};

use super::mask::CornerMask;

/// How many alpha steps a partly covered pixel's coverage is drawn in.
pub const EDGE_LEVELS: u32 = 64;

/// Whether a window under a ring of `color` (premultiplied `Argb8888`
/// bytes) blends its own edge rather than carrying a fringe: exactly when
/// the ring is translucent. The ring paint (its inner edge) and the window
/// cut both read this, so they agree on which pixels the ring lies under.
pub fn blends_edge(color: [u8; 4]) -> bool {
    color[3] < u8::MAX
}

/// The alpha step (`0..=EDGE_LEVELS`) a coverage byte is drawn at, rounded
/// to the nearest.
pub fn step(coverage: u8) -> u32 {
    (u32::from(coverage) * EDGE_LEVELS + 127) / 255
}

/// Whether a texture of renderer `R` in `format` can be drawn at a partial
/// alpha over what is below it. Every renderer can, except pixman for a
/// source with no alpha channel: the pinned Smithay fork picks `Src` for
/// those (`pixman/mod.rs`, `render_texture_from_to`) and masks it, which
/// replaces what is below with `texture * alpha`. A format pixman cannot
/// name counts as having alpha, as it does there.
pub fn draws_at_alpha<R: Renderer>(format: Option<Fourcc>) -> bool
where
    R::TextureId: 'static,
{
    TypeId::of::<R::TextureId>() != TypeId::of::<PixmanTexture>() || format.is_none_or(has_alpha)
}

/// An element that can draw itself at a multiple of its own alpha. A
/// window surface can; anything else draws its edge pixels whole (the
/// smooth cut's look, still gap-free).
pub trait DrawAtAlpha<R: Renderer> {
    /// [`RenderElement::draw`] at `alpha` times the element's own alpha,
    /// with no opaque regions. `None` when the element cannot.
    fn draw_at_alpha(
        &self,
        _frame: &mut R::Frame<'_, '_>,
        _src: Rectangle<f64, BufferSpace>,
        _dst: Rectangle<i32, Physical>,
        _damage: &[Rectangle<i32, Physical>],
        _alpha: f32,
    ) -> Option<Result<(), R::Error>> {
        None
    }
}

impl<R> DrawAtAlpha<R> for WaylandSurfaceRenderElement<R>
where
    R: Renderer + ImportAll,
    R::TextureId: Texture + 'static,
{
    fn draw_at_alpha(
        &self,
        frame: &mut R::Frame<'_, '_>,
        src: Rectangle<f64, BufferSpace>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        alpha: f32,
    ) -> Option<Result<(), R::Error>> {
        // The same two arms as the surface's own `draw`, at the product of
        // the two alphas.
        let alpha = self.alpha() * alpha;
        Some(match self.texture() {
            WaylandSurfaceTexture::Texture(texture) if !draws_at_alpha::<R>(texture.format()) => {
                return None;
            }
            WaylandSurfaceTexture::Texture(texture) => frame.render_texture_from_to(
                texture,
                src,
                dst,
                damage,
                &[],
                self.transform(),
                alpha,
            ),
            WaylandSurfaceTexture::SolidColor(color) => {
                frame.draw_solid(dst, damage, *color * alpha)
            }
        })
    }
}

/// A solid fill: what the damage benches and tests stand in for a window
/// surface with.
impl<R: Renderer> DrawAtAlpha<R> for SolidColorRenderElement {
    fn draw_at_alpha(
        &self,
        frame: &mut R::Frame<'_, '_>,
        _src: Rectangle<f64, BufferSpace>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        alpha: f32,
    ) -> Option<Result<(), R::Error>> {
        Some(frame.draw_solid(dst, damage, self.color() * alpha))
    }
}

/// Draws `inner`'s partly covered corner pixels at their coverage: the
/// pixels of `mask` in the four corners of `clip`, each where `damage`
/// reaches it and inside `bounds` (when set), one draw per coverage step.
/// `clip`, `damage` and `bounds` are element-relative. `rects` is scratch.
/// An element that cannot draw at an alpha draws the pixels at least half
/// covered whole instead, and leaves the rest to what is below: the smooth
/// cut.
#[allow(clippy::too_many_arguments)]
pub fn draw_edge<R, E>(
    inner: &E,
    frame: &mut R::Frame<'_, '_>,
    (src, dst): (Rectangle<f64, BufferSpace>, Rectangle<i32, Physical>),
    damage: &[Rectangle<i32, Physical>],
    bounds: Option<Rectangle<i32, Physical>>,
    clip: Rectangle<i32, Physical>,
    mask: &CornerMask,
    rects: &mut Vec<Rectangle<i32, Physical>>,
    cache: Option<&UserDataMap>,
) -> Result<(), R::Error>
where
    R: Renderer,
    E: RenderElement<R> + DrawAtAlpha<R>,
{
    if !reaches_a_corner(damage, clip, mask.radius()) {
        return Ok(());
    }
    let (x0, y0, w, h) = (clip.loc.x, clip.loc.y, clip.size.w, clip.size.h);
    let pixels = mask.by_coverage();
    let mut start = 0;
    while start < pixels.len() {
        let level = step(pixels[start].coverage);
        let end = start
            + pixels[start..]
                .iter()
                .take_while(|pixel| step(pixel.coverage) == level)
                .count();
        let run = &pixels[start..end];
        start = end;
        if level == 0 {
            // Nothing of the window: the ring under it is the whole pixel.
            continue;
        }
        rects.clear();
        for pixel in run {
            let (left, right) = (x0 + pixel.x, x0 + w - 1 - pixel.x);
            let (top, bottom) = (y0 + pixel.y, y0 + h - 1 - pixel.y);
            for (x, y) in [(left, top), (right, top), (left, bottom), (right, bottom)] {
                let at = Rectangle::new((x, y).into(), (1, 1).into());
                // Once, however many damage rects reach it: a pixel drawn
                // twice at an alpha would blend twice.
                if bounds.is_none_or(|bounds| bounds.overlaps(at))
                    && damage.iter().any(|rect| rect.overlaps(at))
                {
                    rects.push(at);
                }
            }
        }
        if rects.is_empty() {
            continue;
        }
        let alpha = level as f32 / EDGE_LEVELS as f32;
        match inner.draw_at_alpha(frame, src, dst, rects, alpha) {
            Some(result) => result?,
            None if 2 * level >= EDGE_LEVELS => inner.draw(frame, src, dst, rects, &[], cache)?,
            None => {}
        }
    }
    Ok(())
}

/// Whether any of `damage` reaches one of the four `radius` squares in the
/// corners of `clip`, where every partly covered pixel lies.
fn reaches_a_corner(
    damage: &[Rectangle<i32, Physical>],
    clip: Rectangle<i32, Physical>,
    radius: i32,
) -> bool {
    if radius <= 0 {
        return false;
    }
    let (x0, y0) = (clip.loc.x, clip.loc.y);
    let (x1, y1) = (x0 + clip.size.w - radius, y0 + clip.size.h - radius);
    let size = (radius, radius);
    let corners = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)]
        .map(|(x, y)| Rectangle::new((x, y).into(), size.into()));
    damage
        .iter()
        .any(|rect| corners.iter().any(|corner| corner.overlaps(*rect)))
}

#[cfg(test)]
mod tests;
