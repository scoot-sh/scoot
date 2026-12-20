//! One output's screen: the surface covering it, that surface's buffers
//! and its bands. What makes the surface a screen is its [`Role`]: the lock
//! screen's is a session-lock surface, the login screen's a full-screen
//! toplevel.
//!
//! ## One full-frame buffer
//!
//! The surface's own buffer is the **frame**: the baked backdrop
//! (picture or flat color, scrim, glow), the whole output, drawn once per
//! size, scale or picture into a fresh `wl_shm` buffer and never written
//! again once attached. It is the only full-frame memory an output keeps.
//!
//! Everything that changes after the first frame is drawn in the
//! **bands** (`band`): the clock's box and the card's box, each a
//! synchronized subsurface with two buffers of its own size. A repaint
//! restores the region from the frame's pixels and paints it again; a
//! keystroke paints the card into one card-band buffer, and the other
//! owes it until its own turn. The bands' commits apply with the lock
//! surface's own, so a frame is whole: a new backdrop and the bands over
//! it reach the screen together, never one without the other.
//!
//! A frame is drawn only when every band it touches has a free buffer,
//! so a frame is never half shown (a band that commits before another
//! fails waits, unshown, in its subsurface's cache).
//!
//! Nothing is ever written into a buffer the compositor may be reading: a
//! new frame goes into a new buffer (the old one is destroyed after the
//! commit that replaces it), and a band's pool hands out only released
//! buffers. When the compositor holds both of a band's buffers, nothing
//! is drawn and nothing is lost: the release wakes the loop, which draws
//! then.
//!
//! All of it is allocated when the surface is configured (the frame) or
//! first drawn (the bands' buffers) and reused for every frame after:
//! nothing on the keystroke or clock path allocates.

use crate::entry::{Avatar, PasswordEntry, SecretBuf};
use crate::surfaces::Buffers;
use crate::text::Text;
use scootbg_mem::ShmBuffer;
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_callback::WlCallback;
use wayland_client::protocol::wl_shm::{self, WlShm};
use wayland_client::protocol::wl_shm_pool::WlShmPool;
use wayland_client::protocol::wl_subsurface::WlSubsurface;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Dispatch, QueueHandle};
use wayland_protocols::ext::session_lock::v1::client::ext_session_lock_surface_v1::ExtSessionLockSurfaceV1;
use wayland_protocols::wp::presentation_time::client::wp_presentation::WpPresentation;
use wayland_protocols::wp::presentation_time::client::wp_presentation_feedback::WpPresentationFeedback;
use wayland_protocols::xdg::shell::client::xdg_surface::XdgSurface;
use wayland_protocols::xdg::shell::client::xdg_toplevel::XdgToplevel;

use super::bake;
pub use super::band::Repaint;
use super::band::{self, Band, Ledger, Scene};
use super::clock::ClockText;
use super::drive::FieldDrive;
use super::layout::{self, Layout, Side};
use super::look::Look;
use super::picture::{self, Picture};
use super::view::{self, CardContent, Typed};

/// What makes the surface a screen.
pub trait Role {
    /// Accept the size a configure gave.
    fn ack_configure(&self, serial: u32);
    /// Give the role up; the surface goes after it.
    fn destroy(&self);
}

impl Role for ExtSessionLockSurfaceV1 {
    fn ack_configure(&self, serial: u32) {
        ExtSessionLockSurfaceV1::ack_configure(self, serial);
    }

    fn destroy(&self) {
        ExtSessionLockSurfaceV1::destroy(self);
    }
}

/// A full-screen `xdg_toplevel`.
#[derive(Debug)]
pub struct Toplevel {
    pub xdg: XdgSurface,
    pub toplevel: XdgToplevel,
}

impl Role for Toplevel {
    fn ack_configure(&self, serial: u32) {
        self.xdg.ack_configure(serial);
    }

    fn destroy(&self) {
        self.toplevel.destroy();
        self.xdg.destroy();
    }
}

/// Whose screen it is, for the buffers' names and the warnings.
#[derive(Debug, Clone, Copy)]
pub struct Owner {
    /// The program, before every warning.
    pub name: &'static str,
    /// The memfd name of its buffers.
    pub memfd: &'static std::ffi::CStr,
    /// What an output without memory for its screen shows instead.
    pub without: &'static str,
}

/// A full-frame buffer: its pages, and once attached its `wl_buffer`.
/// Written only before it is attached (see the module docs).
struct Frame {
    shm: ShmBuffer,
    buffer: Option<WlBuffer>,
}

impl Frame {
    /// The `wl_buffer` over these pages, made on first need (after the
    /// pixels are drawn: the compositor never sees a half-drawn frame,
    /// even through its own mapping). Its pool goes at once: a buffer
    /// keeps its pool's memory alive.
    fn buffer<S>(&mut self, shm: &WlShm, qh: &QueueHandle<S>, global: u32) -> Option<&WlBuffer>
    where
        S: Dispatch<WlBuffer, u32> + Dispatch<WlShmPool, ()> + 'static,
    {
        if self.buffer.is_none() {
            let geometry = self.shm.geometry();
            let fd = self.shm.fd()?;
            let pool = shm.create_pool(fd, geometry.len, qh, ());
            self.buffer = Some(pool.create_buffer(
                0,
                geometry.width,
                geometry.height,
                geometry.stride,
                wl_shm::Format::Xrgb8888,
                qh,
                global,
            ));
            pool.destroy();
            // The queued request holds its own copy of the fd.
            self.shm.close_fd();
        }
        self.buffer.as_ref()
    }

    /// Destroy the `wl_buffer` and unmap the pages. Safe while the
    /// compositor still holds the buffer: it has its own mapping, the
    /// seals keep it whole, and these pages are never written again.
    fn destroy(self) {
        if let Some(buffer) = self.buffer {
            buffer.destroy();
        }
    }
}

/// A band subsurface: its surface, its role, its two buffers, and what
/// each has missed.
struct BandSurface {
    surface: WlSurface,
    subsurface: WlSubsurface,
    buffers: Buffers,
    /// Where it sits on the frame and what it holds (an empty box: no
    /// band, nothing ever attached).
    band: Band,
    /// The layout in the band's coordinates.
    layout: Layout,
    ledger: Ledger,
}

impl BandSurface {
    fn new(owner: Owner, surface: WlSurface, subsurface: WlSubsurface) -> Self {
        Self {
            surface,
            subsurface,
            buffers: Buffers::new(owner.memfd),
            band: Band::default(),
            layout: Layout::default(),
            ledger: Ledger::default(),
        }
    }

    fn dims(&self) -> (u32, u32) {
        (self.band.rect.w, self.band.rect.h)
    }

    fn destroy(mut self) {
        self.subsurface.destroy();
        self.surface.destroy();
        self.buffers.clear();
    }
}

/// The screen on one output.
pub struct ScreenSurface<R: Role> {
    owner: Owner,
    pub surface: WlSurface,
    pub role: R,
    /// The configured logical size, once a configure has arrived and
    /// been acked.
    configured: Option<(u32, u32)>,
    /// The scale the buffer is drawn at (`preferred_buffer_scale`, else
    /// the output's).
    preferred_scale: Option<i32>,
    /// The frame on screen (attached; read only).
    shown_frame: Option<Frame>,
    /// A frame drawn and not yet attached: the next commit shows it.
    next_frame: Option<Frame>,
    /// The clock's band and the card's (or one holding both, and an
    /// unused second).
    bands: [BandSurface; 2],
    /// The buffer size the frame is for, and the scale it was drawn at.
    dims: (u32, u32),
    scale: u32,
    /// `scale` with the text scale: what the layout and the kit draw at.
    drawn: f32,
    layout: Layout,
    /// What the frame drawn last took its size from: a frame asked for
    /// with another rebuilds.
    built: Option<Size>,
    /// Whether the card is in its band now.
    card_shown: bool,
    /// The translucent inks, mixed over this output's backdrop at bake.
    inks: view::Inks,
    /// The auth kit's painters for the card at this scale, made the first
    /// time the card is drawn here.
    kit: Option<view::Kit>,
    /// A frame callback is outstanding: do not commit again until done.
    pub frame_pending: bool,
    /// A frame of the screen has been shown on this output (its
    /// presentation feedback said `presented`, or without
    /// `wp_presentation` its first frame callback came back): what the
    /// ready signal waits for. Never goes back to false.
    pub shown: bool,
    /// The buffer size and scale a rebuild could not get memory for: not
    /// retried (nor its picture re-read) until the configure or the scale
    /// changes. The compositor's own opaque lock backdrop covers the
    /// output meanwhile.
    refused: Option<(u32, u32, u32)>,
    pub repaint: Repaint,
}

impl<R: Role> std::fmt::Debug for ScreenSurface<R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScreenSurface")
            .field("configured", &self.configured)
            .field("dims", &self.dims)
            .field("bands", &[self.bands[0].band, self.bands[1].band])
            .field("frame_pending", &self.frame_pending)
            .finish_non_exhaustive()
    }
}

/// The layout of a `(width, height, scale)` frame of `size`, its clock
/// fitted to the loaded face's own width (tabular digits: every time is
/// as wide as this one), and the scale it draws at.
fn laid_out(
    (width, height, scale): (u32, u32, u32),
    size: Size,
    side: Side,
    dark: bool,
    text: Option<&Text>,
) -> (Layout, f32) {
    let (mut layout, drawn) = match size {
        Size::Fixed => (
            layout::layout(width, height, scale, side, true),
            scale as f32,
        ),
        Size::Fitted(text_scale) => layout::fitted(width, height, scale, text_scale, side),
    };
    if let Some(text) = text {
        let run = view::time_run(layout.time.em, dark);
        layout.fit_clock(text.measure_run(None, "00:00", run));
    }
    (layout, drawn)
}

/// How a layout takes its size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Size {
    /// The spec's places at the output's scale.
    Fixed,
    /// Those at a text scale, made to fit the output ([`layout::fitted`]).
    Fitted(f32),
}

/// What a frame draws from: the app's state, borrowed.
pub struct FrameInputs<'a, T: Typed = PasswordEntry<SecretBuf>> {
    pub look: &'a Look,
    /// Which side the text column takes.
    pub side: Side,
    /// How the layout takes its size.
    pub size: Size,
    pub text: Option<&'a mut Text>,
    pub picture: Option<&'a Picture>,
    pub clock: &'a ClockText,
    pub card: Option<CardContent<'a, T>>,
    /// The card names a user: their avatar shows, and the name beside it.
    /// Otherwise the name's line starts where the avatar would be.
    pub known: bool,
    /// The user's avatar, its picture scaled here for the card's diameter.
    pub avatar: &'a mut Avatar,
    /// The field's clock, with the card: observed for each frame that
    /// paints the card.
    pub field: Option<&'a mut FieldDrive>,
}

impl<R: Role> ScreenSurface<R> {
    /// `surface` with its role, and the two band surfaces already
    /// made its subsurfaces (synchronized: their commits apply with
    /// `surface`'s).
    pub fn new(
        owner: Owner,
        surface: WlSurface,
        role: R,
        bands: [(WlSurface, WlSubsurface); 2],
    ) -> Self {
        let [first, second] = bands;
        Self {
            owner,
            surface,
            role,
            configured: None,
            preferred_scale: None,
            shown_frame: None,
            next_frame: None,
            bands: [
                BandSurface::new(owner, first.0, first.1),
                BandSurface::new(owner, second.0, second.1),
            ],
            dims: (0, 0),
            scale: 1,
            drawn: 1.0,
            layout: Layout::default(),
            built: None,
            card_shown: false,
            inks: view::Inks {
                colon: crate::color::Color { r: 0, g: 0, b: 0 },
                kicker: crate::color::Color { r: 0, g: 0, b: 0 },
                dark: true,
            },
            kit: None,
            frame_pending: false,
            shown: false,
            refused: None,
            repaint: Repaint::default(),
        }
    }

    /// A configure arrived: ack it and remember the size (the next frame
    /// rebuilds when the size or scale changed).
    pub fn configure(&mut self, serial: u32, width: u32, height: u32) {
        self.role.ack_configure(serial);
        self.configured = Some((width, height));
    }

    pub fn prefer_scale(&mut self, factor: i32) {
        self.preferred_scale = Some(factor);
    }

    /// Rebuild at the next frame (a backdrop picture arrived).
    pub fn invalidate(&mut self) {
        self.dims = (0, 0);
    }

    /// The size of the frame drawn last, in buffer pixels; (0, 0) before
    /// the first, and once invalidated.
    pub fn frame_size(&self) -> (u32, u32) {
        self.dims
    }

    pub fn is_configured(&self) -> bool {
        self.configured.is_some()
    }

    /// The configured size, in logical pixels, once a configure has
    /// arrived: what a subsurface the app adds is placed in.
    pub fn logical_size(&self) -> Option<(u32, u32)> {
        self.configured
    }

    /// The buffer scale of the frame drawn last (1 before the first).
    pub fn scale(&self) -> u32 {
        self.scale
    }

    /// The text's bounding box on the whole window, device px: the clock,
    /// the card, and every line its message row and field can say under
    /// the field (as many as their painters repaint), cut to the window.
    /// `None` before the first configure.
    pub fn text_column(&self) -> Option<super::layout::Rect> {
        (self.dims != (0, 0)).then(|| self.layout.text_extent())
    }

    /// [`Self::text_column`] as a frame of `size` would lay it out, at
    /// this frame's size and scale: what an app asks before it picks the
    /// size the next frame draws at. `None` before the first frame.
    pub fn text_column_at(
        &self,
        size: Size,
        side: Side,
        look: &Look,
        text: &Text,
    ) -> Option<super::layout::Rect> {
        if self.dims == (0, 0) {
            return None;
        }
        if self.built == Some(size) {
            return Some(self.layout.text_extent());
        }
        let dark = bake::is_dark(look.background);
        let at = (self.dims.0, self.dims.1, self.scale);
        Some(laid_out(at, size, side, dark, Some(text)).0.text_extent())
    }

    /// Where the card's parts are in the frame drawn last, in device px on
    /// the whole window: what an app lays its own subsurface over (the
    /// greeter's user row on the avatar). `labelled`: the field has a
    /// label above it, which lifts the avatar and the name, as the frame
    /// draws them. `None` before the first frame.
    pub fn card_rects(&self, labelled: bool) -> Option<super::layout::Card> {
        if self.dims == (0, 0) {
            return None;
        }
        let layout = if labelled {
            self.layout.with_label(self.drawn)
        } else {
            self.layout
        };
        layout.card
    }

    /// A buffer was released by the compositor. Only the bands' are ever
    /// reused; a frame is never written after it is attached, so its
    /// release changes nothing.
    pub fn released(&mut self, buffer: &WlBuffer) {
        for band in &mut self.bands {
            band.buffers.released(buffer);
        }
    }

    /// Whether anything waits to be shown.
    pub fn wants_frame(&self) -> bool {
        self.configured.is_some()
            && (self.repaint != Repaint::default()
                || self.next_frame.is_some()
                || self.dims == (0, 0))
    }

    /// Tear down: the bands, the role, the surface, every buffer.
    pub fn destroy(mut self) {
        for band in self.bands {
            band.destroy();
        }
        self.role.destroy();
        self.surface.destroy();
        for frame in [self.shown_frame.take(), self.next_frame.take()]
            .into_iter()
            .flatten()
        {
            frame.destroy();
        }
    }

    /// Draw a new frame for a new size, scale or picture into a fresh
    /// buffer (never the one on screen): backdrop, scrim and glow; then
    /// place the bands. Allocates (once per configure). False when the
    /// memory is not there (nothing is committed: whatever
    /// the compositor shows, or the last whole frame, stays).
    fn rebuild<T: Typed>(&mut self, scale: u32, inputs: &mut FrameInputs<'_, T>) -> bool {
        let Some((lw, lh)) = self.configured else {
            return false;
        };
        let (width, height) = (lw.saturating_mul(scale), lh.saturating_mul(scale));
        if width == 0 || height == 0 {
            return false;
        }
        // A frame drawn but never attached is reused at the same size;
        // the one on screen never is.
        let mut frame = match self.next_frame.take() {
            Some(frame)
                if frame.shm.geometry().width as u32 == width
                    && frame.shm.geometry().height as u32 == height =>
            {
                frame
            }
            stale => {
                if let Some(stale) = stale {
                    stale.destroy();
                }
                match ShmBuffer::with_name(width, height, self.owner.memfd) {
                    Ok(shm) => Frame { shm, buffer: None },
                    Err(_) => return false,
                }
            }
        };
        let pixels = frame.shm.pixels_mut();
        match inputs.picture {
            Some(picture) => picture::cover(picture, width, height, pixels),
            None => {
                let pixel = inputs.look.background.xrgb8888().to_le_bytes();
                for chunk in pixels.as_chunks_mut::<4>().0 {
                    *chunk = pixel;
                }
            }
        }
        // The layout is the same with or without the card (the card only
        // adds the user stack), so it is laid out once with it, and a
        // band covers where a card *could* go: the card can move to this
        // output later without a rebuild.
        let look = inputs.look;
        let dark = bake::is_dark(look.background);
        (self.layout, self.drawn) = laid_out(
            (width, height, scale),
            inputs.size,
            inputs.side,
            dark,
            inputs.text.as_deref(),
        );
        self.built = Some(inputs.size);
        bake::bake(
            pixels,
            (width, height),
            &self.layout,
            bake::Colors {
                background: look.background,
                foreground: look.foreground,
                accent: look.accent,
            },
            look.high_contrast,
        );
        let average = view::average(pixels, width, self.layout.clock).unwrap_or(look.background);
        self.inks = view::Inks::new(look, average, dark);
        let split = band::split(&self.layout, scale, width, height);
        for (surface, band) in self.bands.iter_mut().zip(split) {
            surface.band = band;
            surface.layout = self.layout.within(band.rect);
            surface.ledger.reset();
            surface
                .subsurface
                .set_position((band.rect.x / scale) as i32, (band.rect.y / scale) as i32);
        }
        self.next_frame = Some(frame);
        self.dims = (width, height);
        self.scale = scale;
        self.refused = None;
        self.card_shown = false;
        self.repaint = Repaint {
            clock: true,
            card: true,
        };
        true
    }

    /// The scale this surface draws at on an output of `output_scale`.
    fn scale_for(&self, output_scale: i32) -> u32 {
        self.preferred_scale.unwrap_or(output_scale).clamp(1, 8) as u32
    }

    /// The size the next frame is drawn at, in buffer pixels, once
    /// configured.
    pub fn next_size(&self, output_scale: i32) -> Option<(u32, u32)> {
        let (lw, lh) = self.configured?;
        let scale = self.scale_for(output_scale);
        Some((lw.saturating_mul(scale), lh.saturating_mul(scale)))
    }

    /// Whether the next frame rebuilds (and so needs the backdrop
    /// picture: the caller reads it only then, and drops it after, so no
    /// decoded picture is kept between rebuilds).
    pub fn needs_rebuild(&self, output_scale: i32) -> bool {
        let Some((lw, lh)) = self.configured else {
            return false;
        };
        let scale = self.scale_for(output_scale);
        let wanted = (lw.saturating_mul(scale), lh.saturating_mul(scale));
        if self.refused == Some((wanted.0, wanted.1, scale)) {
            return false;
        }
        wanted != self.dims || scale != self.scale
    }

    /// Draw and commit a frame if one is wanted and allowed (configured,
    /// no frame callback outstanding, a band buffer free).
    pub fn present<S, T: Typed>(
        &mut self,
        output_scale: i32,
        inputs: &mut FrameInputs<'_, T>,
        shm: &WlShm,
        presentation: Option<&WpPresentation>,
        qh: &QueueHandle<S>,
        global: u32,
    ) where
        S: Dispatch<WlBuffer, u32>
            + Dispatch<WlShmPool, ()>
            + Dispatch<WlCallback, u32>
            + Dispatch<WpPresentationFeedback, u32>
            + 'static,
    {
        // A frame of another size (a text scale an app changed) rebuilds.
        let resized = self.built.is_some_and(|built| built != inputs.size);
        if self.frame_pending || !(self.wants_frame() || resized) {
            return;
        }
        let scale = self.scale_for(output_scale);
        let Some((lw, lh)) = self.configured else {
            return;
        };
        let wanted = (lw.saturating_mul(scale), lh.saturating_mul(scale), scale);
        if (self.needs_rebuild(output_scale) || resized) && !self.rebuild(scale, inputs) {
            self.refused = Some(wanted);
            scoot_rt::print::warn(format_args!(
                "{}: no memory for a {}x{} screen; {} covers that output",
                self.owner.name, wanted.0, wanted.1, self.owner.without
            ));
            return;
        }
        // Refused at this size: never commit a frame the new configure
        // would not accept.
        if self.refused == Some(wanted) {
            return;
        }
        let want_card = inputs.card.is_some();
        if want_card != self.card_shown {
            // The card arrives or leaves (the keyboard moved outputs).
            self.repaint.card = true;
        }
        if self.repaint == Repaint::default() && self.next_frame.is_none() {
            return;
        }
        // Which bands this frame draws: every one on a new frame, else
        // those holding what changed. All of them must have a free buffer
        // before any is drawn, or the frame waits whole.
        let new_frame = self.next_frame.is_some();
        let repaint = self.repaint;
        let drawn = self.bands.each_ref().map(|b| {
            !b.band.rect.is_empty() && (new_frame || b.band.owes(repaint) != Repaint::default())
        });
        let free = self
            .bands
            .iter()
            .zip(drawn)
            .all(|(b, drawn)| !drawn || b.buffers.can_take(b.dims(), wl_shm::Format::Xrgb8888));
        if !free {
            // The release wakes the loop, which draws then.
            return;
        }
        for (at, drawn) in drawn.into_iter().enumerate() {
            // A band that fails after another committed leaves that
            // commit in its subsurface's cache, unshown: never half a
            // frame on screen, though on the wire it may be.
            if drawn && !self.draw_band(at, inputs, shm, qh, global) {
                return;
            }
        }
        if new_frame {
            // A band the new layout has no use for (the clock and the
            // card now share one) leaves with the old frame: unmapped in
            // the same commit, its memory freed.
            for band in &mut self.bands {
                if band.band.rect.is_empty() {
                    band.surface.attach(None, 0, 0);
                    band.surface.commit();
                    band.buffers.clear();
                }
            }
        }
        self.card_shown = want_card;
        self.repaint = Repaint::default();
        // A new frame goes up with the band over it, in one commit.
        let mut replaced = None;
        if let Some(mut frame) = self.next_frame.take() {
            let Some(buffer) = frame.buffer(shm, qh, global) else {
                frame.destroy();
                return;
            };
            self.surface.attach(Some(buffer), 0, 0);
            self.surface.set_buffer_scale(self.scale as i32);
            self.surface.damage_buffer(
                0,
                0,
                self.dims.0.min(i32::MAX as u32) as i32,
                self.dims.1.min(i32::MAX as u32) as i32,
            );
            replaced = self.shown_frame.replace(frame);
        }
        self.surface.frame(qh, global);
        // Until a frame has been shown here, ask whether this one is (the
        // ready signal); a frame replaced before it reached the screen is
        // `discarded`, and the next commit asks again.
        if !self.shown
            && let Some(presentation) = presentation
        {
            presentation.feedback(&self.surface, qh, global);
        }
        self.surface.commit();
        // The old frame is off screen from this commit on: its buffer
        // goes now (after the commit on the wire), its pages with it.
        if let Some(old) = replaced {
            old.destroy();
        }
        self.frame_pending = true;
    }

    /// Bring a free buffer of band `at` up to date and commit it (it
    /// applies with the surface's next commit). False when no buffer
    /// can be had: nothing more is committed then, and what is owed stays
    /// owed.
    fn draw_band<S, T: Typed>(
        &mut self,
        at: usize,
        inputs: &mut FrameInputs<'_, T>,
        shm: &WlShm,
        qh: &QueueHandle<S>,
        global: u32,
    ) -> bool
    where
        S: Dispatch<WlBuffer, u32> + Dispatch<WlShmPool, ()> + 'static,
    {
        let Some(frame) = self.next_frame.as_ref().or(self.shown_frame.as_ref()) else {
            return false;
        };
        let Some(target) = self.bands.get_mut(at) else {
            return false;
        };
        let band = target.band;
        let mut card = inputs.card.as_mut().filter(|_| band.holds.card);
        let kit = match (target.layout.card, card.is_some()) {
            (Some(placed), true) => {
                // `placed` is in band coordinates; the kit compares only
                // the card's sizes, which the translation keeps.
                let kit = match self.kit.take() {
                    Some(kit) if kit.fits(self.drawn, &placed) => kit,
                    _ => view::Kit::new(inputs.look, self.inks.dark, self.drawn, &placed),
                };
                // The picture at this diameter: scaled once (a lookup
                // after); the tile draws if the allocator refuses.
                inputs.avatar.prepare(kit.avatar_diameter());
                Some(kit)
            }
            _ => self.kit.take(),
        };
        let slot = match target.buffers.take(
            shm,
            qh,
            (band.rect.w, band.rect.h),
            wl_shm::Format::Xrgb8888,
            global,
        ) {
            Ok(Some(slot)) => slot,
            Ok(None) => {
                self.kit = kit;
                return false;
            }
            Err(error) => {
                scoot_rt::print::warn(format_args!(
                    "{}: no buffer for the clock or the card ({error}); {} covers that output",
                    self.owner.name, self.owner.without
                ));
                self.kit = kit;
                return false;
            }
        };
        let id = wayland_client::Proxy::id(slot.buffer()).protocol_id();
        let owed = target.ledger.owed_by(id, band.owes(self.repaint));
        // The field's tweens move on to this frame, which paints the card
        // (with no font the field is drawn plain and settled).
        if let (Some(content), Some(kit), Some(placed), Some(text), Some(drive)) = (
            card.as_deref_mut(),
            kit.as_ref(),
            target.layout.card.as_ref(),
            inputs.text.as_deref_mut(),
            inputs.field.as_deref_mut(),
        ) && owed.paints_card()
        {
            let wake =
                view::observe_field(&mut drive.clock, drive.now_ms, text, placed, content, kit);
            drive.painted(wake);
        }
        let layout = if inputs.known {
            target.layout
        } else {
            target.layout.without_avatar()
        };
        let labelled = matches!(inputs.size, Size::Fitted(_))
            && card
                .as_ref()
                .is_some_and(|content| content.field.label_text().is_some());
        let layout = if labelled {
            layout.with_label(self.drawn)
        } else {
            layout
        };
        let scene = Scene {
            look: inputs.look,
            layout: &layout,
            clock: inputs.clock,
            inks: self.inks,
            card: card
                .map(|content| &*content)
                .zip(kit.as_ref())
                .map(|(content, kit)| (content, kit, &*inputs.avatar)),
        };
        let damage = band::paint(
            slot.pixels_mut(),
            band,
            frame.shm.pixels(),
            self.dims.0,
            owed,
            inputs.text.as_deref_mut(),
            &scene,
        );
        let surface = &target.surface;
        surface.attach(Some(slot.buffer()), 0, 0);
        surface.set_buffer_scale(self.scale as i32);
        if !damage.is_empty() {
            surface.damage_buffer(
                damage.x as i32,
                damage.y as i32,
                damage.w.min(i32::MAX as u32) as i32,
                damage.h.min(i32::MAX as u32) as i32,
            );
        }
        surface.commit();
        slot.mark_committed();
        self.kit = kit;
        true
    }
}
