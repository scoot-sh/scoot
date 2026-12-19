//! One small transparent subsurface over a window, committed on its own
//! (desynchronized): what the card's user row and the session popup draw
//! on, so opening a menu or moving in it repaints that rect alone and
//! never the screen's frame.
//!
//! Its place is the window's state: a new one applies with the window's
//! next commit, so a moved overlay waits for that commit before it draws,
//! and is never shown where it was not placed.

use scootui::paint::Canvas;
use scootui::surfaces::Buffers;
use wayland_client::QueueHandle;
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_compositor::WlCompositor;
use wayland_client::protocol::wl_shm::{self, WlShm};
use wayland_client::protocol::wl_subcompositor::WlSubcompositor;
use wayland_client::protocol::wl_subsurface::WlSubsurface;
use wayland_client::protocol::wl_surface::WlSurface;

use crate::screen::app::App;

pub struct Overlay {
    /// The output whose window holds it.
    pub parent: u32,
    surface: WlSurface,
    subsurface: WlSubsurface,
    buffers: Buffers,
    /// Where it is on the window, logical px.
    origin: Option<(i32, i32)>,
    /// Placed, and the window has not committed since.
    awaiting_parent: bool,
    /// A buffer is attached.
    mapped: bool,
    /// The scale of the buffer attached last.
    scale: u32,
}

impl Overlay {
    pub fn new(
        parent: u32,
        window: &WlSurface,
        compositor: &WlCompositor,
        subcompositor: &WlSubcompositor,
        qh: &QueueHandle<App>,
    ) -> Self {
        let surface = compositor.create_surface(qh, parent);
        let subsurface = subcompositor.get_subsurface(&surface, window, qh, ());
        subsurface.set_desync();
        Self {
            parent,
            surface,
            subsurface,
            buffers: Buffers::new(c"scootgreet"),
            origin: None,
            awaiting_parent: false,
            mapped: false,
            scale: 1,
        }
    }

    pub fn surface(&self) -> &WlSurface {
        &self.surface
    }

    /// The scale it was drawn at last.
    pub fn scale(&self) -> u32 {
        self.scale
    }

    pub fn destroy(mut self) {
        self.subsurface.destroy();
        self.surface.destroy();
        self.buffers.clear();
    }

    pub fn released(&mut self, buffer: &WlBuffer) {
        self.buffers.released(buffer);
    }

    /// Puts it at `origin` (logical px on the window). Whether it moved:
    /// the window must commit before it draws there.
    pub fn place(&mut self, origin: (i32, i32)) -> bool {
        if self.origin == Some(origin) {
            return false;
        }
        self.origin = Some(origin);
        self.subsurface.set_position(origin.0, origin.1);
        self.awaiting_parent = true;
        true
    }

    /// The window committed: the place has applied.
    pub fn parent_committed(&mut self) {
        self.awaiting_parent = false;
    }

    /// Draws a transparent `size` (device px, a whole number of logical
    /// px at `scale`) with `paint` and commits it. False when it could
    /// not (not placed, the place not applied yet, no free buffer, no
    /// memory): it stays owed.
    pub fn draw(
        &mut self,
        shm: &WlShm,
        qh: &QueueHandle<App>,
        scale: u32,
        size: (u32, u32),
        what: &str,
        paint: impl FnOnce(&mut Canvas<'_>),
    ) -> bool {
        if self.origin.is_none() || self.awaiting_parent || size.0 == 0 || size.1 == 0 {
            return false;
        }
        let slot = match self
            .buffers
            .take(shm, qh, size, wl_shm::Format::Argb8888, self.parent)
        {
            Ok(Some(slot)) => slot,
            Ok(None) => return false,
            Err(error) => {
                scoot_rt::print::warn(format_args!("scootgreet: no buffer for {what} ({error})"));
                return false;
            }
        };
        let Some(mut canvas) = Canvas::new(slot.pixels_mut(), size.0, size.1) else {
            return false;
        };
        canvas.clear();
        paint(&mut canvas);
        self.scale = scale.max(1);
        self.surface.attach(Some(slot.buffer()), 0, 0);
        self.surface.set_buffer_scale(self.scale as i32);
        self.surface
            .damage_buffer(0, 0, size.0 as i32, size.1 as i32);
        self.surface.commit();
        slot.mark_committed();
        self.mapped = true;
        true
    }

    /// Takes it off the screen until it draws again.
    pub fn hide(&mut self) {
        if !self.mapped {
            return;
        }
        self.surface.attach(None, 0, 0);
        self.surface.commit();
        self.mapped = false;
    }
}

/// `v` device px rounded up to whole logical px at `scale`.
pub fn whole(v: u32, scale: u32) -> u32 {
    let scale = scale.max(1);
    v.div_ceil(scale) * scale
}
