//! The power row on screen: its own small subsurface in the corner of the
//! window that holds the card, drawn on a transparent buffer and
//! committed on its own (desynchronized), so a hover, a ring or the
//! confirm repaints that rect alone and never the screen's frame or card.
//!
//! The row sits `POWER_INSET` in from the output's bottom corner away
//! from the text column, as the lab's `KitGreeter.vue` puts it: bottom-right,
//! or bottom-left when the look's `text-side` is `right`; there its left
//! edge stays put while the confirm opens wider. A refusal is said under the row, right-aligned and at most two lines
//! [`REFUSED_WIDTH`] wide, and lifts the row by its height, as the lab
//! draws it (`lab/src/scene/auth/PowerActions.vue`).
//!
//! A new position applies with the window's next commit, so the row waits
//! for that commit before it draws: it is never shown where it was not
//! placed.

use scootui::auth_screen::bake;
use scootui::auth_screen::layout::Side;
use scootui::auth_screen::look::Look;
use scootui::auth_screen::view::field_style;
use scootui::entry::{PowerLayout, PowerPainter, PowerView};
use scootui::paint::{Canvas, Span};
use scootui::surface::auth::POWER_INSET;
use scootui::surfaces::Buffers;
use scootui::text::Text;
use wayland_client::QueueHandle;
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_compositor::WlCompositor;
use wayland_client::protocol::wl_shm::{self, WlShm};
use wayland_client::protocol::wl_subcompositor::WlSubcompositor;
use wayland_client::protocol::wl_subsurface::WlSubsurface;
use wayland_client::protocol::wl_surface::WlSurface;

use crate::screen::app::App;

/// The refusal's size, gap above it and widest line, logical px: the lab's.
const REFUSED_EM: f32 = 13.0;
const REFUSED_GAP: u32 = 8;
const REFUSED_WIDTH: u32 = 360;
const REFUSED_LINES: usize = 2;
/// Where the row's extent is measured from: far from every edge.
const FAR: u32 = 1 << 20;

/// Where everything sits, for one scale, text scale and window size.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Geometry {
    key: (u32, u32, (u32, u32), bool),
    /// In the bottom-left corner: the text column is on the right.
    left_side: bool,
    /// The left corner's inset, device px.
    inset: u32,
    /// The buffer, device px: a whole number of logical px.
    size: (u32, u32),
    /// The widget's bottom-right corner in the buffer.
    corner: (u32, u32),
    /// The buffer's place on the window, logical px.
    origin: (i32, i32),
    em: f32,
    line: u32,
    gap: u32,
    width: u32,
}

pub struct Row {
    /// The output whose window holds it.
    pub parent: u32,
    surface: WlSurface,
    subsurface: WlSubsurface,
    buffers: Buffers,
    painter: Option<(PowerPainter, (u32, u32))>,
    geometry: Option<Geometry>,
    /// Placed, and the window has not committed since.
    awaiting_parent: bool,
    /// What the last frame drew, for the pointer.
    layout: Option<PowerLayout>,
    drawn_scale: u32,
}

impl Row {
    /// The row's surface on `parent`'s window `window`.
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
            painter: None,
            geometry: None,
            awaiting_parent: false,
            layout: None,
            drawn_scale: 1,
        }
    }

    pub fn surface(&self) -> &WlSurface {
        &self.surface
    }

    pub fn destroy(mut self) {
        self.subsurface.destroy();
        self.surface.destroy();
        self.buffers.clear();
    }

    pub fn released(&mut self, buffer: &WlBuffer) {
        self.buffers.released(buffer);
    }

    /// What the pointer at `(x, y)` (logical, on this surface) is over.
    pub fn hit(&self, x: f64, y: f64) -> Option<scootui::entry::PowerHit> {
        let scale = f64::from(self.drawn_scale);
        let device = |v: f64| (v * scale).max(0.0) as u32;
        self.layout?.hit(device(x), device(y))
    }

    /// Places the row for a window of `logical` size drawn at `scale`.
    /// Whether it moved: the window must commit before the row draws, and
    /// the caller has the card repaint so that it does.
    pub fn place(
        &mut self,
        scale: u32,
        text_scale: f32,
        logical: (u32, u32),
        look: &Look,
        text: &Text,
    ) -> bool {
        let key = (
            scale,
            text_scale.to_bits(),
            logical,
            look.side == Side::Right,
        );
        if self.geometry.is_some_and(|g| g.key == key) {
            return false;
        }
        let drawn = scale as f32 * text_scale;
        let painter = match self.painter.take() {
            Some((painter, at)) if at == (scale, text_scale.to_bits()) => painter,
            _ => PowerPainter::new(field_style(look, bake::is_dark(look.background)), drawn),
        };
        let geometry = geometry(&painter, text, key, drawn);
        self.painter = Some((painter, (scale, text_scale.to_bits())));
        let moved = self.geometry.is_none_or(|g| g.origin != geometry.origin);
        self.geometry = Some(geometry);
        if moved {
            self.subsurface
                .set_position(geometry.origin.0, geometry.origin.1);
            self.awaiting_parent = true;
        }
        moved
    }

    /// The window committed: what [`Self::place`] asked for has applied.
    pub fn parent_committed(&mut self) {
        self.awaiting_parent = false;
    }

    /// Draws and commits the row. False when it could not (not placed, the
    /// window has not committed the place yet, no free buffer, no memory):
    /// it stays owed.
    pub fn draw(
        &mut self,
        shm: &WlShm,
        qh: &QueueHandle<App>,
        text: &mut Text,
        look: &Look,
        view: &PowerView<'_>,
        refused: Option<&str>,
    ) -> bool {
        let (Some(g), Some((painter, (scale, _)))) = (self.geometry, self.painter.as_ref()) else {
            return false;
        };
        if self.awaiting_parent {
            return false;
        }
        let slot = match self
            .buffers
            .take(shm, qh, g.size, wl_shm::Format::Argb8888, self.parent)
        {
            Ok(Some(slot)) => slot,
            Ok(None) => return false,
            Err(error) => {
                scoot_rt::print::warn(format_args!(
                    "scootgreet: no buffer for the power buttons ({error})"
                ));
                return false;
            }
        };
        let Some(mut canvas) = Canvas::new(slot.pixels_mut(), g.size.0, g.size.1) else {
            return false;
        };
        canvas.clear();
        // On the left, the widget's left edge is the anchor: its corner is
        // as far right of it as this state is wide.
        let corner_x = if g.left_side {
            let at = painter.layout(text, view.power, FAR, FAR, 0);
            let left = at
                .confirm
                .map_or(at.row[0].x, |c| c.capsule.x)
                .min(at.row[0].x);
            g.inset + FAR.saturating_sub(left)
        } else {
            g.corner.0
        };
        let g = Geometry {
            corner: (corner_x, g.corner.1),
            ..g
        };
        let lines = refused.map_or(0, |said| refusal_lines(text, said, g));
        let lift = if lines == 0 {
            0
        } else {
            g.gap + g.line * lines as u32
        };
        let bottom = g.corner.1.saturating_sub(lift);
        painter.paint(&mut canvas, text, view, g.corner.0, bottom, 0);
        if let Some(said) = refused {
            draw_refusal(&mut canvas, text, said, g, bottom + g.gap, look);
        }
        self.layout = Some(painter.layout(text, view.power, g.corner.0, bottom, 0));
        self.drawn_scale = *scale;
        self.surface.attach(Some(slot.buffer()), 0, 0);
        self.surface.set_buffer_scale(*scale as i32);
        self.surface
            .damage_buffer(0, 0, g.size.0 as i32, g.size.1 as i32);
        self.surface.commit();
        slot.mark_committed();
        true
    }
}

fn geometry(
    painter: &PowerPainter,
    text: &Text,
    key: (u32, u32, (u32, u32), bool),
    drawn: f32,
) -> Geometry {
    let (scale, _, logical, left_side) = key;
    let scale = scale.max(1);
    let round = |v: u32| v.div_ceil(scale) * scale;
    let px = |v: u32| (v as f32 * drawn).round() as u32;
    let reach = painter.damage(text, FAR, FAR);
    let left = FAR.saturating_sub(reach.x);
    let up = FAR.saturating_sub(reach.y);
    let right = round((reach.x + reach.width).saturating_sub(FAR));
    let down = round((reach.y + reach.height).saturating_sub(FAR));
    let em = REFUSED_EM * drawn;
    let metrics = text.metrics(em);
    let line = (metrics.ascent - metrics.descent).ceil().max(1.0) as u32;
    let gap = px(REFUSED_GAP);
    let width = px(REFUSED_WIDTH);
    let below = gap + line * REFUSED_LINES as u32;
    let inset = POWER_INSET as i32;
    let inset_px = POWER_INSET * scale;
    let height = round(up + below) + down;
    let (size, corner, origin_x) = if left_side {
        // From the output's left edge: the inset, the widest state and
        // what it draws past its corner.
        let size = round(inset_px + left.max(width)) + right;
        (size, size - right, 0)
    } else {
        let size = round(left.max(width)) + right;
        let corner = size - right;
        (
            size,
            corner,
            logical.0 as i32 - inset - (corner / scale) as i32,
        )
    };
    let corner = (corner, height - down);
    let size = (size, height);
    let origin = (
        origin_x,
        logical.1 as i32 - inset - (corner.1 / scale) as i32,
    );
    Geometry {
        key,
        left_side,
        inset: inset_px,
        size,
        corner,
        origin,
        em,
        line,
        gap,
        width,
    }
}

/// The next line of `said`: as many whole words as fit `width`, at least
/// one. Its length in bytes, and where the next starts.
fn next_line(text: &Text, said: &str, em: f32, width: u32) -> (usize, usize) {
    let breaks = said
        .match_indices(' ')
        .map(|(at, _)| at)
        .chain(std::iter::once(said.len()));
    let mut end = 0;
    for at in breaks {
        let line = said.get(..at).unwrap_or(said);
        if end > 0 && text.measure(None, line, em) > width {
            break;
        }
        end = at;
    }
    (end, (end + 1).min(said.len()))
}

/// How many lines `said` takes, at most [`REFUSED_LINES`].
fn refusal_lines(text: &Text, said: &str, g: Geometry) -> usize {
    let mut rest = said;
    let mut lines = 0;
    while !rest.is_empty() && lines < REFUSED_LINES {
        let (_, next) = next_line(text, rest, g.em, g.width);
        rest = rest.get(next..).unwrap_or("");
        lines += 1;
    }
    lines
}

fn draw_refusal(
    canvas: &mut Canvas<'_>,
    text: &mut Text,
    said: &str,
    g: Geometry,
    top: u32,
    look: &Look,
) {
    let mut rest = said;
    let clip = Span {
        x: g.corner.0.saturating_sub(g.width),
        width: g.width,
    };
    let mut y = top;
    for _ in 0..REFUSED_LINES {
        if rest.is_empty() {
            break;
        }
        let (len, next) = next_line(text, rest, g.em, g.width);
        let line = rest.get(..len).unwrap_or(rest);
        let wide = text.measure(None, line, g.em);
        let x = i64::from(g.corner.0) - i64::from(wide.min(g.width));
        let baseline = i64::from(y) + text.metrics(g.em).baseline(g.line);
        text.draw(canvas, None, line, g.em, x, baseline, look.foreground, clip);
        rest = rest.get(next..).unwrap_or("");
        y += g.line;
    }
}
