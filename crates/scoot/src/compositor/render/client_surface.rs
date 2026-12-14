//! A client surface as a frame draws it.
//!
//! Every client surface in a frame (window, popup, layer surface, lock
//! surface) is a [`ClientSurface`]: Smithay's [`WaylandSurfaceRenderElement`]
//! plus, at most, an `Argb8888` copy of its texture that the pixman backend
//! made for this frame (see `opaque_copy.rs`). Without a copy -- always on
//! GLES, and on pixman for anything at full alpha or with an alpha channel
//! of its own -- it draws exactly as the inner element does.
//!
//! The copy exists because pixman cannot draw a texture with no alpha
//! channel at a partial alpha: the pinned Smithay fork composites such a
//! source with `Src` through a solid alpha mask, which writes `texture *
//! alpha` and throws away what was below. The copy has an alpha channel, so
//! it composites with `Over`: `texture * alpha + below * (1 - alpha)`.

use smithay::backend::renderer::element::surface::WaylandSurfaceRenderElement;
use smithay::backend::renderer::element::{Element, Id, Kind, RenderElement, UnderlyingStorage};
use smithay::backend::renderer::utils::{CommitCounter, DamageSet, OpaqueRegions};
use smithay::backend::renderer::{Frame, ImportAll, Renderer, Texture};
use smithay::utils::user_data::UserDataMap;
use smithay::utils::{Buffer as BufferSpace, Physical, Point, Rectangle, Scale, Transform};

use crate::compositor::rounded::blend::DrawAtAlpha;

/// A client surface, and the copy it draws from instead of its own texture
/// when it has one (see the module doc).
pub struct ClientSurface<R: Renderer> {
    inner: WaylandSurfaceRenderElement<R>,
    copy: Option<R::TextureId>,
}

impl<R: Renderer> ClientSurface<R> {
    /// The surface as Smithay built it.
    pub fn inner(&self) -> &WaylandSurfaceRenderElement<R> {
        &self.inner
    }

    /// Draw from `copy` -- the surface's texture, copied whole into a format
    /// with an alpha channel, at the same size -- instead of the texture.
    pub fn draw_from(&mut self, copy: R::TextureId) {
        self.copy = Some(copy);
    }
}

impl<R: Renderer> From<WaylandSurfaceRenderElement<R>> for ClientSurface<R> {
    fn from(inner: WaylandSurfaceRenderElement<R>) -> Self {
        Self { inner, copy: None }
    }
}

impl<R> Element for ClientSurface<R>
where
    R: Renderer + ImportAll,
{
    fn id(&self) -> &Id {
        self.inner.id()
    }

    fn current_commit(&self) -> CommitCounter {
        self.inner.current_commit()
    }

    fn location(&self, scale: Scale<f64>) -> Point<i32, Physical> {
        self.inner.location(scale)
    }

    fn src(&self) -> Rectangle<f64, BufferSpace> {
        self.inner.src()
    }

    fn transform(&self) -> Transform {
        self.inner.transform()
    }

    fn geometry(&self, scale: Scale<f64>) -> Rectangle<i32, Physical> {
        self.inner.geometry(scale)
    }

    fn damage_since(
        &self,
        scale: Scale<f64>,
        commit: Option<CommitCounter>,
    ) -> DamageSet<i32, Physical> {
        self.inner.damage_since(scale, commit)
    }

    fn opaque_regions(&self, scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        self.inner.opaque_regions(scale)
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

impl<R> RenderElement<R> for ClientSurface<R>
where
    R: Renderer + ImportAll,
    R::TextureId: Texture + 'static,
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
        match &self.copy {
            // The inner element's own texture arm, with the copy in the
            // texture's place: same buffer coordinates, same transform.
            Some(copy) => frame.render_texture_from_to(
                copy,
                src,
                dst,
                damage,
                opaque_regions,
                self.inner.transform(),
                self.inner.alpha(),
            ),
            None => self
                .inner
                .draw(frame, src, dst, damage, opaque_regions, cache),
        }
    }

    #[inline]
    fn underlying_storage(&self, renderer: &mut R) -> Option<UnderlyingStorage<'_>> {
        self.inner.underlying_storage(renderer)
    }
}

impl<R> DrawAtAlpha<R> for ClientSurface<R>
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
        match &self.copy {
            Some(copy) => Some(frame.render_texture_from_to(
                copy,
                src,
                dst,
                damage,
                &[],
                self.inner.transform(),
                self.inner.alpha() * alpha,
            )),
            None => self.inner.draw_at_alpha(frame, src, dst, damage, alpha),
        }
    }
}
