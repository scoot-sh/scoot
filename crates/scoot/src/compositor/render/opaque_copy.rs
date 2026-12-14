//! `Argb8888` copies of surfaces with no alpha channel, for drawing them at
//! a partial alpha under pixman.
//!
//! pixman cannot draw a texture with no alpha channel (`Xrgb8888`, what most
//! opaque `wl_shm` clients and Xwayland send) at a partial alpha: the pinned
//! Smithay fork composites such a source with `Src` through a solid alpha
//! mask (`pixman/mod.rs`, `render_texture_from_to`), which writes `texture *
//! alpha` and throws away what was below. The window open fade and
//! `wp_alpha_modifier_v1` both draw at a partial alpha, so such a window
//! went dark and see-through instead of blending.
//!
//! So before a frame draws, [`OpaqueCopies::prepare`] finds every client
//! surface drawn at alpha < 1 whose texture has no alpha channel, copies the
//! texture whole into an `Argb8888` image at alpha 1 (`Src` with no mask:
//! exact, and the padding byte becomes alpha 255), and has the surface draw
//! from the copy (`client_surface.rs`). A source with an alpha channel
//! composites with `Over`, so the copy blends: `texture * alpha + below * (1
//! - alpha)`, what GLES draws.
//!
//! # Cost
//!
//! Nothing for a surface at full alpha, which keeps the direct `Src` path,
//! and nothing on GLES. A faded surface costs one copy per commit -- the
//! copy is kept per surface and redone only when its buffer or commit
//! changes -- so a fade over a client that does not redraw is one copy, then
//! one `Over` composite per frame. A faded client that commits every frame
//! -- a video or a busy terminal under a lasting `wp_alpha_modifier_v1`
//! multiplier or `_NET_WM_WINDOW_OPACITY` below 1 -- pays a whole-surface
//! copy every frame on top of that composite, and keeps one surface-sized
//! buffer per output for as long as it stays below full alpha
//! (`xrgb_frame_cost` measures both cases). The image is allocated when a
//! surface first needs one (or changes size) and reused after, so a frame
//! allocates nothing. A copy is dropped at the end of the first frame that did not
//! draw from it ([`PrepareElements::sweep`]): the memory lasts as long as
//! the fade.
//!
//! The alternative is a one-line commit on the Smithay fork (`Over` whenever
//! the alpha is below 1), which costs no copy at all. A fork is the last
//! resort, and this route works through Smithay's public API, so it is
//! this one.

use smithay::backend::allocator::format::has_alpha;
use smithay::backend::renderer::element::surface::{
    WaylandSurfaceRenderElement, WaylandSurfaceTexture,
};
use smithay::backend::renderer::element::{Element, Id};
use smithay::backend::renderer::pixman::{PixmanRenderer, PixmanTexture};
use smithay::backend::renderer::utils::CommitCounter;
use smithay::backend::renderer::{Bind, Frame, Renderer, Texture};
use smithay::reexports::wayland_server::Resource;
use smithay::reexports::wayland_server::backend::ObjectId;
use smithay::utils::{Rectangle, Transform};

use super::client_surface::ClientSurface;
use super::elements::Elements;

/// What a backend does to a gathered element list before drawing it: the
/// pixman backend copies surfaces it cannot blend ([`OpaqueCopies`]);
/// every other renderer blends them already and does nothing (`()`).
pub(super) trait PrepareElements<R: Renderer> {
    /// Readies `elements` to be drawn by `renderer`.
    fn prepare(&mut self, renderer: &mut R, elements: &mut [Elements<R>]);

    /// The frame that drew the last [`PrepareElements::prepare`]d list is
    /// done.
    fn sweep(&mut self) {}
}

impl<R: Renderer> PrepareElements<R> for () {
    fn prepare(&mut self, _: &mut R, _: &mut [Elements<R>]) {}
}

/// The copies one pixman output keeps (see the module doc).
#[derive(Debug, Default)]
pub(super) struct OpaqueCopies {
    copies: Vec<OpaqueCopy>,
}

/// One surface's copy.
#[derive(Debug)]
struct OpaqueCopy {
    /// The surface element it is a copy of.
    id: Id,
    /// The buffer and commit it was copied from: either changing means the
    /// pixels did.
    buffer: ObjectId,
    commit: CommitCounter,
    /// What the copy is drawn into: the same pixels as `texture`'s image,
    /// bound as a render target.
    ///
    /// Declared before `texture` so it is dropped first. The pixels belong
    /// to `texture`'s image (pixman allocated them with it, and frees them
    /// when the last reference to that image goes), and `target` only
    /// borrows them; `texture` keeps them alive for as long as this copy
    /// exists, and the clones handed to a frame's elements for as long as
    /// those exist.
    target: pixman::Image<'static, 'static>,
    texture: PixmanTexture,
    /// Whether a frame since the last sweep drew from it.
    used: bool,
}

impl OpaqueCopies {
    /// How many copies are kept.
    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.copies.len()
    }

    /// The copy `element` should draw from this frame, made or refreshed as
    /// needed, or `None` when it draws from its own texture: at full alpha,
    /// with an alpha channel of its own, as a solid color, or when the copy
    /// cannot be made (then it draws as it did before copies existed).
    fn copy_for(
        &mut self,
        renderer: &mut PixmanRenderer,
        element: &WaylandSurfaceRenderElement<PixmanRenderer>,
    ) -> Option<PixmanTexture> {
        if element.alpha() >= 1.0 {
            return None;
        }
        let WaylandSurfaceTexture::Texture(texture) = element.texture() else {
            return None;
        };
        // A format pixman cannot name counts as having alpha, as it does in
        // the fork's own choice of operator.
        if texture.format().is_none_or(has_alpha) {
            return None;
        }
        let size = texture.size();
        if size.w <= 0 || size.h <= 0 {
            return None;
        }
        let buffer = element.buffer().id();
        let commit = element.current_commit();
        let index = match self.copies.iter().position(|copy| copy.id == *element.id()) {
            Some(index) => {
                let copy = &mut self.copies[index];
                let same_size = (copy.target.width(), copy.target.height())
                    == (size.w as usize, size.h as usize);
                if same_size && copy.buffer == buffer && copy.commit == commit {
                    copy.used = true;
                    return Some(copy.texture.clone());
                }
                if !same_size {
                    // A new image at the new size, in place: the old one
                    // goes once no element holds it.
                    let (target, texture) = image(size.w, size.h)?;
                    copy.target = target;
                    copy.texture = texture;
                }
                copy.buffer = buffer;
                copy.commit = commit;
                index
            }
            None => {
                let (target, texture) = image(size.w, size.h)?;
                self.copies.push(OpaqueCopy {
                    id: element.id().clone(),
                    buffer,
                    commit,
                    target,
                    texture,
                    used: false,
                });
                self.copies.len() - 1
            }
        };
        let copy = &mut self.copies[index];
        match copy_whole(renderer, texture, &mut copy.target) {
            Ok(()) => {
                copy.used = true;
                Some(copy.texture.clone())
            }
            Err(error) => {
                // Left unused, so the sweep drops it; the surface draws from
                // its own texture.
                tracing::debug!(%error, "could not copy a surface with no alpha channel");
                copy.commit = CommitCounter::default();
                None
            }
        }
    }
}

impl PrepareElements<PixmanRenderer> for OpaqueCopies {
    fn prepare(
        &mut self,
        renderer: &mut PixmanRenderer,
        elements: &mut [Elements<PixmanRenderer>],
    ) {
        for element in elements {
            let surface: &mut ClientSurface<PixmanRenderer> = match element {
                Elements::Surface(surface) => surface,
                Elements::RoundedSurface(rounded) => rounded.inner_mut(),
                _ => continue,
            };
            if let Some(copy) = self.copy_for(renderer, surface.inner()) {
                surface.draw_from(copy);
            }
        }
    }

    fn sweep(&mut self) {
        // `retain_mut` keeps the allocation; nothing here allocates.
        self.copies
            .retain_mut(|copy| std::mem::take(&mut copy.used));
    }
}

/// A new `Argb8888` image of `width` x `height`: the target to draw into,
/// and the texture to draw from, over the same pixels (see
/// [`OpaqueCopy::target`]).
fn image(width: i32, height: i32) -> Option<(pixman::Image<'static, 'static>, PixmanTexture)> {
    let (width, height) = (width as usize, height as usize);
    // Not cleared: `copy_whole` writes every pixel before anything reads.
    let owner = pixman::Image::new(pixman::FormatCode::A8R8G8B8, width, height, false)
        .inspect_err(|_| {
            tracing::debug!(width, height, "could not allocate a surface copy");
        })
        .ok()?;
    let stride = owner.stride();
    // SAFETY: `bits` is `owner`'s own pixel memory, `stride * height` bytes
    // in the same format and size. The image built over it here never
    // outlives `owner`'s pixels: it goes into `OpaqueCopy::target`, which is
    // dropped (or replaced) before or with the `OpaqueCopy::texture` that
    // `owner` becomes, and the texture's clones only extend those pixels'
    // life. pixman frees the pixels with the last reference to `owner`.
    let target = unsafe {
        let bits = owner.data();
        pixman::Image::from_raw_mut(
            pixman::FormatCode::A8R8G8B8,
            width,
            height,
            bits,
            stride,
            false,
        )
    }
    .ok()?;
    Some((target, PixmanTexture::from(owner)))
}

/// Copies `texture` whole into `target`, which is its size, at alpha 1:
/// `Src` with no mask, exact, with the padding byte read as alpha 255.
fn copy_whole(
    renderer: &mut PixmanRenderer,
    texture: &PixmanTexture,
    target: &mut pixman::Image<'static, 'static>,
) -> Result<(), smithay::backend::renderer::pixman::PixmanError> {
    let size = texture.size();
    let whole = Rectangle::from_size((size.w, size.h).into());
    let mut framebuffer = renderer.bind(target)?;
    let mut frame = renderer.render(&mut framebuffer, whole.size, Transform::Normal)?;
    frame.render_texture_from_to(
        texture,
        Rectangle::from_size(size.to_f64()),
        whole,
        &[whole],
        &[],
        Transform::Normal,
        1.0,
    )?;
    // pixman draws synchronously: its sync point is already signaled.
    let _signaled = frame.finish()?;
    Ok(())
}

#[cfg(test)]
mod tests;
