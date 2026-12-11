//! One output: its `wl_output`, and the lock surface covering it with
//! that surface's buffers, scene and damage.
//!
//! ## Drawing without redrawing everything
//!
//! Each lock surface keeps a **scene**: the whole frame, in memory, that
//! the region paints update in place. Under the two regions that ever
//! change (the clock band and the card, `Layout::dynamic`) it keeps the
//! pristine backdrop, so repainting a region is "restore its rows, paint
//! it again" and nothing else on the screen is touched.
//!
//! A frame copies only damaged rows from the scene into a `wl_shm`
//! buffer. There are two buffers (scootui's pool), and the compositor may
//! still hold the one drawn last, so each buffer remembers the damage it
//! has missed since it was last drawn into: a keystroke copies the card
//! (twice, once into each buffer as they alternate), never the screen.
//!
//! All of it is allocated when the surface is configured (the scene and
//! the backdrop strip once, the buffers on first use) and reused for every
//! frame after: nothing on the keystroke or clock path allocates.

use scootui::paint::Canvas;
use scootui::surfaces::Buffers;
use scootui::text::Text;
use wayland_client::QueueHandle;
use wayland_client::protocol::wl_callback::WlCallback;
use wayland_client::protocol::wl_output::WlOutput;
use wayland_client::protocol::wl_shm::{self, WlShm};
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_protocols::ext::session_lock::v1::client::ext_session_lock_surface_v1::ExtSessionLockSurfaceV1;
use wayland_protocols::wp::presentation_time::client::wp_presentation::WpPresentation;
use wayland_protocols::wp::presentation_time::client::wp_presentation_feedback::WpPresentationFeedback;

use crate::backdrop::{self, Picture};
use crate::bake;
use crate::clock::ClockText;
use crate::layout::{self, Layout, Rect, Side};
use crate::look::Look;
use crate::view::{self, CardContent};

/// One `wl_output` global.
#[derive(Debug)]
pub struct Output {
    /// The registry name of the global: the key everything is found by.
    pub global: u32,
    pub wl_output: WlOutput,
    /// The output's name (`wl_output.name`, v4), for the backdrop index.
    pub name: Option<String>,
    /// `wl_output.scale`.
    pub scale: i32,
    pub lock: Option<LockSurface>,
}

/// The pristine backdrop under the dynamic regions, and where it is.
#[derive(Debug, Default)]
struct Under {
    rect: Rect,
    pixels: Vec<u8>,
}

/// What a frame needs repainted in the scene.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Repaint {
    pub clock: bool,
    pub card: bool,
}

/// The lock surface on one output.
pub struct LockSurface {
    pub surface: WlSurface,
    pub role: ExtSessionLockSurfaceV1,
    /// The configured logical size, once a configure has arrived and
    /// been acked.
    configured: Option<(u32, u32)>,
    /// The scale the buffer is drawn at (`preferred_buffer_scale`, else
    /// the output's).
    preferred_scale: Option<i32>,
    buffers: Buffers,
    /// The whole frame in memory (see the module docs).
    scene: Vec<u8>,
    under: Under,
    /// The buffer size the scene is for, and the scale it was drawn at.
    dims: (u32, u32),
    scale: u32,
    layout: Layout,
    /// Whether the card is in the scene now.
    card_shown: bool,
    /// The translucent inks, mixed over this output's backdrop at bake.
    inks: view::Inks,
    /// The auth kit's painters for the card at this scale, made the first
    /// time the card is drawn here.
    kit: Option<view::Kit>,
    /// Scene damage not yet copied into any buffer, by buffer: the
    /// `wl_buffer` protocol id and what it has missed. A buffer not in
    /// here gets a full copy.
    missed: [(u32, Rect); 2],
    /// Damage since the last frame, to send with it.
    frame_damage: Rect,
    /// A frame callback is outstanding: do not commit again until done.
    pub frame_pending: bool,
    /// A frame of the lock screen has been shown on this output (its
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

impl std::fmt::Debug for LockSurface {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LockSurface")
            .field("configured", &self.configured)
            .field("dims", &self.dims)
            .field("frame_pending", &self.frame_pending)
            .finish_non_exhaustive()
    }
}

/// What a frame draws from: the app's state, borrowed.
pub struct FrameInputs<'a> {
    pub look: &'a Look,
    /// Which side the text column takes.
    pub side: Side,
    pub text: Option<&'a mut Text>,
    pub picture: Option<&'a Picture>,
    pub clock: &'a ClockText,
    pub card: Option<CardContent<'a>>,
}

impl LockSurface {
    pub fn new(surface: WlSurface, role: ExtSessionLockSurfaceV1) -> Self {
        Self {
            surface,
            role,
            configured: None,
            preferred_scale: None,
            buffers: Buffers::new(c"scootlock"),
            scene: Vec::new(),
            under: Under::default(),
            dims: (0, 0),
            scale: 1,
            layout: Layout::default(),
            card_shown: false,
            inks: view::Inks {
                colon: scootui::color::Color { r: 0, g: 0, b: 0 },
                kicker: scootui::color::Color { r: 0, g: 0, b: 0 },
                dark: true,
            },
            kit: None,
            missed: [(0, Rect::default()); 2],
            frame_damage: Rect::default(),
            frame_pending: false,
            shown: false,
            refused: None,
            repaint: Repaint::default(),
        }
    }

    /// A configure arrived: ack it and remember the size (the next frame
    /// rebuilds the scene when the size or scale changed).
    pub fn configure(&mut self, serial: u32, width: u32, height: u32) {
        self.role.ack_configure(serial);
        self.configured = Some((width, height));
    }

    pub fn prefer_scale(&mut self, factor: i32) {
        self.preferred_scale = Some(factor);
    }

    /// Rebuild the scene at the next frame (a backdrop picture arrived).
    pub fn invalidate(&mut self) {
        self.dims = (0, 0);
    }

    pub fn is_configured(&self) -> bool {
        self.configured.is_some()
    }

    /// The buffer was released by the compositor.
    pub fn released(&mut self, buffer: &wayland_client::protocol::wl_buffer::WlBuffer) {
        self.buffers.released(buffer);
    }

    /// Whether anything waits to be shown.
    pub fn wants_frame(&self) -> bool {
        self.configured.is_some()
            && (!self.frame_damage.is_empty()
                || self.repaint != Repaint::default()
                || self.dims == (0, 0))
    }

    /// Tear down: the role, the surface, the buffers (unmapped).
    pub fn destroy(mut self) {
        self.role.destroy();
        self.surface.destroy();
        self.buffers.clear();
    }

    /// Rebuild the scene for a new size or scale: backdrop, pristine
    /// strip, both regions. Allocates (once per configure). False when the
    /// memory is not there (the surface then stays unconfigured-looking:
    /// the compositor's own opaque lock backdrop covers the output).
    fn rebuild(&mut self, scale: u32, inputs: &mut FrameInputs<'_>) -> bool {
        let Some((lw, lh)) = self.configured else {
            return false;
        };
        let (width, height) = (lw.saturating_mul(scale), lh.saturating_mul(scale));
        let Some(bytes) = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
        else {
            return false;
        };
        if bytes == 0 {
            return false;
        }
        if self.scene.len() != bytes {
            self.scene = Vec::new();
            let Some(scene) = scootbg_mem::zeroed_bytes(bytes) else {
                return false;
            };
            self.scene = scene;
        }
        match inputs.picture {
            Some(picture) => backdrop::cover(picture, width, height, &mut self.scene),
            None => {
                let pixel = inputs.look.background.xrgb8888().to_le_bytes();
                for chunk in self.scene.as_chunks_mut::<4>().0 {
                    *chunk = pixel;
                }
            }
        }
        // The layout is the same with or without the card (the card only
        // adds the user stack), so it is laid out once with it, and the
        // pristine strip covers where a card *could* go: the card can move
        // to this output later without a rebuild.
        self.layout = layout::layout(width, height, scale, inputs.side, true);
        // The clock's box from the loaded face's own width (tabular
        // digits: every time is as wide as this one).
        if let Some(text) = inputs.text.as_deref() {
            let run = scootui::text::Run::new(self.layout.time.em)
                .with_digits(scootui::text::Digits::Tabular);
            self.layout.fit_clock(text.measure_run(None, "00:00", run));
        }
        let look = inputs.look;
        let dark = bake::is_dark(look.background);
        let scrim = bake::solve(
            &self.scene,
            width,
            self.layout.column,
            look.foreground,
            look.background,
            bake::base(dark, self.layout.side),
        );
        bake::apply_scrim(
            &mut self.scene,
            width,
            height,
            self.layout.side,
            scrim,
            look.background,
        );
        let column = self.layout.column;
        bake::glow(
            &mut self.scene,
            width,
            height,
            (column.x + column.w / 2, column.y + column.h / 2),
            column.h.max(column.w),
            look.accent,
            if dark { 0.10 } else { 0.06 },
        );
        let average =
            view::average(&self.scene, width, self.layout.clock).unwrap_or(look.background);
        self.inks = view::Inks::new(look, average, dark);
        let under_rect = self.layout.dynamic().clip(width, height);
        let under_bytes = under_rect.w as usize * under_rect.h as usize * 4;
        if self.under.pixels.len() != under_bytes {
            self.under.pixels = Vec::new();
            let Some(pixels) = scootbg_mem::zeroed_bytes(under_bytes) else {
                return false;
            };
            self.under.pixels = pixels;
        }
        self.under.rect = under_rect;
        view::capture(&self.scene, width, &mut self.under.pixels, under_rect);
        self.dims = (width, height);
        self.scale = scale;
        self.refused = None;
        self.card_shown = false;
        self.missed = [(0, Rect::default()); 2];
        self.repaint = Repaint {
            clock: true,
            card: true,
        };
        self.frame_damage = Rect {
            x: 0,
            y: 0,
            w: width,
            h: height,
        };
        true
    }

    /// The scale this surface draws at on an output of `output_scale`.
    fn scale_for(&self, output_scale: i32) -> u32 {
        self.preferred_scale.unwrap_or(output_scale).clamp(1, 8) as u32
    }

    /// Whether the next frame rebuilds the scene (and so needs the
    /// backdrop picture: the caller reads it only then, and drops it after,
    /// so no decoded picture is kept between rebuilds).
    pub fn needs_rebuild(&self, output_scale: i32) -> bool {
        let Some((lw, lh)) = self.configured else {
            return false;
        };
        let scale = self.scale_for(output_scale);
        let wanted = (lw.saturating_mul(scale), lh.saturating_mul(scale));
        if self.refused == Some((wanted.0, wanted.1, scale)) {
            return false;
        }
        wanted != self.dims || scale != self.scale || self.scene.is_empty()
    }

    /// Bring the scene up to date: rebuild on a size or scale change,
    /// repaint the regions asked for, and move the card here or away.
    fn update_scene(&mut self, output_scale: i32, inputs: &mut FrameInputs<'_>) -> bool {
        let scale = self.scale_for(output_scale);
        if self.needs_rebuild(output_scale) && !self.rebuild(scale, inputs) {
            if let Some((lw, lh)) = self.configured {
                self.refused = Some((lw.saturating_mul(scale), lh.saturating_mul(scale), scale));
                scoot_rt::print::warn(format_args!(
                    "scootlock: no memory for a {}x{} lock surface; the compositor's own \
                     lock backdrop covers that output",
                    lw.saturating_mul(scale),
                    lh.saturating_mul(scale)
                ));
            }
            return false;
        }
        // Refused at this size: never paint the old scene into a buffer
        // the new configure would not accept.
        if let Some((lw, lh)) = self.configured
            && self.refused == Some((lw.saturating_mul(scale), lh.saturating_mul(scale), scale))
        {
            return false;
        }
        let (width, height) = self.dims;
        let want_card = inputs.card.is_some();
        if want_card != self.card_shown {
            // The card arrives or leaves (the keyboard moved outputs).
            if let Some(card) = self.layout.card {
                self.restore(card.rect);
                self.frame_damage = self.frame_damage.union(card.rect);
            }
            self.repaint.card = want_card;
            self.card_shown = want_card;
        }
        if self.repaint.clock {
            let band = self.layout.clock;
            self.restore(band);
            // The card may overlap nothing of the band, but repaint
            // order matters if a look ever makes them touch.
            if let Some(mut canvas) = Canvas::new(&mut self.scene, width, height) {
                view::paint_clock(
                    &mut canvas,
                    inputs.text.as_deref_mut(),
                    inputs.look,
                    &self.layout,
                    inputs.clock,
                    self.inks,
                );
            }
            self.frame_damage = self.frame_damage.union(band);
        }
        if self.repaint.card
            && let (Some(card), Some(content)) = (self.layout.card, inputs.card.as_ref())
        {
            self.restore(card.rect);
            let kit = match self.kit.take() {
                Some(kit) if kit.fits(self.scale, card.compact) => kit,
                _ => view::Kit::new(inputs.look, self.inks.dark, self.scale, card.compact),
            };
            if let Some(mut canvas) = Canvas::new(&mut self.scene, width, height) {
                view::paint_card(
                    &mut canvas,
                    inputs.text.as_deref_mut(),
                    inputs.look,
                    &card,
                    content,
                    &kit,
                );
            }
            self.kit = Some(kit);
            self.frame_damage = self.frame_damage.union(card.rect);
        }
        self.repaint = Repaint::default();
        true
    }

    fn restore(&mut self, rect: Rect) {
        view::restore(
            &mut self.scene,
            self.dims.0,
            &self.under.pixels,
            self.under.rect,
            rect,
        );
    }

    /// Draw and commit a frame if one is wanted and allowed (configured,
    /// no frame callback outstanding, a buffer free).
    pub fn present<S>(
        &mut self,
        output_scale: i32,
        inputs: &mut FrameInputs<'_>,
        shm: &WlShm,
        presentation: Option<&WpPresentation>,
        qh: &QueueHandle<S>,
        global: u32,
    ) where
        S: wayland_client::Dispatch<wayland_client::protocol::wl_buffer::WlBuffer, u32>
            + wayland_client::Dispatch<wayland_client::protocol::wl_shm_pool::WlShmPool, ()>
            + wayland_client::Dispatch<WlCallback, u32>
            + wayland_client::Dispatch<WpPresentationFeedback, u32>
            + 'static,
    {
        if self.frame_pending || !self.wants_frame() {
            return;
        }
        if !self.update_scene(output_scale, inputs) {
            return;
        }
        let damage = self.frame_damage.clip(self.dims.0, self.dims.1);
        if damage.is_empty() {
            return;
        }
        for (_, missed) in &mut self.missed {
            *missed = missed.union(damage);
        }
        let dims = self.dims;
        let slot = match self
            .buffers
            .take(shm, qh, dims, wl_shm::Format::Xrgb8888, global)
        {
            Ok(Some(slot)) => slot,
            // Every buffer is held: the release wakes the loop, which
            // presents then (the damage is kept).
            Ok(None) => return,
            Err(error) => {
                scoot_rt::print::warn(format_args!(
                    "scootlock: no buffer for the lock surface ({error}); the compositor's \
                     own lock backdrop covers that output"
                ));
                return;
            }
        };
        let id = wayland_client::Proxy::id(slot.buffer()).protocol_id();
        let copy = match self.missed.iter_mut().find(|(known, _)| *known == id) {
            Some((_, missed)) => std::mem::take(missed),
            None => {
                // A fresh buffer: everything. It takes the place of an
                // entry no live buffer has (the pool holds two).
                // (Ids only change within one size when a buffer is
                // first made; a resize resets the table in `rebuild`.)
                match self.missed.iter_mut().find(|(known, _)| *known == 0) {
                    Some(entry) => *entry = (id, Rect::default()),
                    None => self.missed[0] = (id, Rect::default()),
                }
                Rect {
                    x: 0,
                    y: 0,
                    w: dims.0,
                    h: dims.1,
                }
            }
        };
        copy_rect(&self.scene, slot.pixels_mut(), dims.0, copy);
        self.surface.set_buffer_scale(self.scale as i32);
        self.surface.attach(Some(slot.buffer()), 0, 0);
        self.surface.damage_buffer(
            damage.x as i32,
            damage.y as i32,
            damage.w.min(i32::MAX as u32) as i32,
            damage.h.min(i32::MAX as u32) as i32,
        );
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
        slot.mark_committed();
        self.frame_pending = true;
        self.frame_damage = Rect::default();
    }
}

/// Copy `rect` of `src` into `dst` (both `width` px wide, same height).
fn copy_rect(src: &[u8], dst: &mut [u8], width: u32, rect: Rect) {
    let stride = width as usize * 4;
    let run = rect.w as usize * 4;
    for y in rect.y as usize..rect.bottom() as usize {
        let at = y * stride + rect.x as usize * 4;
        if let (Some(s), Some(d)) = (src.get(at..at + run), dst.get_mut(at..at + run)) {
            d.copy_from_slice(s);
        }
    }
}
