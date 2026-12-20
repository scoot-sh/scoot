//! The power row on screen: its own small subsurface in the corner of the
//! window that holds the card, drawn on a transparent buffer and
//! committed on its own (desynchronized), so a hover, a ring or the
//! confirm repaints that rect alone and never the screen's frame or card.
//!
//! The row sits `POWER_INSET` in from the output's bottom corner away
//! from the text column, as the lab's `KitGreeter.vue` puts it: bottom-right,
//! or bottom-left when the look's `text-side` is `right`; there its left
//! edge stays put while the confirm opens wider. A refusal is said under
//! the row, right-aligned and at most two lines [`POWER_REFUSED_WIDTH`]
//! wide, and lifts the row by its height, as the lab draws it
//! (`lab/src/scene/auth/PowerActions.vue`).
//!
//! Nothing the row draws covers the card's text column: the clock, the
//! card and every line it can say under its field. Where that leaves too
//! little room, the row gives way, in this order (`geometry`): its focus
//! labels go, the confirm drops its question, the chip takes its own line
//! or is left out, a refusal is said on the card's message row
//! (`Power::refusal_on_card`). Before any of those, the row tries the
//! other places it could go (`fitted`): at a text scale above 1, the row
//! and the chip at the output's own scale; then the top corner on the same
//! side (an upright screen), its labels, chip and popup under it. The
//! card's text always keeps greet.toml's text scale. Only with no room
//! anywhere does the row draw nothing and offer nothing (`Row::room`), and
//! the journal says so.
//!
//! A new position applies with the window's next commit, so the row waits
//! for that commit before it draws: it is never shown where it was not
//! placed.
//!
//! The session chip leads the row (`PowerLayout::lead`), 12 px before
//! Suspend, and goes with the row while a confirm is open. Its popup opens
//! above it (under it, in a top corner) on a subsurface of its own
//! (`Overlay`), which also draws the
//! chip while the popup is open; it lines up with the chip's edge away from
//! the screen's: its right edge in the bottom-right corner, its left in the
//! bottom-left, as the lab's `KitGreeter.vue` has it. It shows as many
//! sessions as fit between the chip and the window's top inset (bottom
//! inset, opening down), and
//! scrolls the rest: a subsurface reaching past the window's edge would
//! move the whole window.

use scootui::auth_screen::bake;
use scootui::auth_screen::layout::Side;
use scootui::auth_screen::look::Look;
use scootui::auth_screen::view::field_style;
use scootui::entry::FieldStyle;
use scootui::entry::{
    LeadSlot, PopupPlacement, PowerAction, PowerActions, PowerCan, PowerHit, PowerLayout,
    PowerPainter, PowerView, SessionPicker, SessionPickerPainter, SessionPickerView,
};
use scootui::paint::{Canvas, Span};
use scootui::region::Rect;
use scootui::surface::auth::{POWER_INSET, POWER_REFUSED_WIDTH};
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
use crate::screen::pick::overlay::{Overlay, whole};

#[cfg(test)]
mod tests;

/// The refusal's size and gap above it, logical px: the lab's.
const REFUSED_EM: f32 = 13.0;
const REFUSED_GAP: u32 = 8;
const REFUSED_LINES: usize = 2;
/// The narrowest a refusal is said under the row, logical px.
const REFUSED_LEAST: u32 = 160;
/// Where the row's extent is measured from: far from every edge.
const FAR: u32 = 1 << 20;
/// The space between the chip and Suspend, logical px: the row's own gap.
const LEAD_GAP: u32 = 12;
/// The least space beside the card's text and anything the row draws,
/// logical px: the row's own inset from the screen's edge. Below the text
/// the row's shapes may come up to the text column's edge (whose last line
/// is the message row's, with its own space under the words), their rings
/// and soft shadows past it.
const CARD_GAP: u32 = POWER_INSET;

/// What the pointer is over in the corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CornerHit {
    /// A power button, or a part of the confirm.
    Power(PowerHit),
    /// The session chip.
    Chip,
    /// An entry of the open session popup.
    Session(usize),
}

/// The session chip, as a frame draws it.
#[derive(Clone, Copy)]
pub struct Chip<'a> {
    pub picker: &'a SessionPicker,
    /// Keyboard focus is on it: the ring shows.
    pub ring: bool,
}

/// Where the popup's subsurface is, for one row geometry and refusal.
#[derive(Debug, Clone, Copy, PartialEq)]
struct PopupGeometry {
    key: (u32, usize),
    /// The rows the popup shows: as many as fit above the chip.
    rows: usize,
    /// In the bottom-left corner: the chip's left edge is `edge`.
    left_side: bool,
    /// It opens above the chip; in a top corner, under it.
    up: bool,
    /// The chip's edge it lines up with, its top, on the row's buffer
    /// moved down and right by a margin (`place_popup`), as `corner` is.
    edge: u32,
    top: u32,
    /// The subsurface's top-left on the row's buffer, device px.
    corner: (u32, u32),
    size: (u32, u32),
}

/// What the row's place hangs on: the scale, the text scale's bits, the
/// output's logical size, whether the text is on the right (the row in the
/// bottom-left corner), whether the chip shows, and the card's text box
/// with the clock (left, top, right and bottom edges, device px), which
/// the row keeps clear of.
type Key = (
    u32,
    u32,
    (u32, u32),
    bool,
    bool,
    Option<(u32, u32, u32, u32)>,
);

/// Where everything sits, for one scale, text scale and window size.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Geometry {
    key: Key,
    /// In the bottom-left corner: the text column is on the right.
    left_side: bool,
    /// The left corner's inset, device px.
    inset: u32,
    /// The buffer, device px: a whole number of logical px.
    size: (u32, u32),
    /// The widget's bottom-right corner in the buffer.
    corner: (u32, u32),
    /// The corner while a confirm shows, device px across the buffer: the
    /// same unless the confirm is wider than the row's room, when it moves
    /// right into the inset (and past it only on an output narrower than
    /// it), so the row's buttons never do.
    armed_corner: u32,
    /// The buffer's place on the window, logical px.
    origin: (i32, i32),
    em: f32,
    line: u32,
    gap: u32,
    width: u32,
    /// Device px per logical px, with the text scale.
    drawn: f32,
    /// Whether the row shows: there is room for its buttons and its short
    /// confirm beside the card's text.
    shown: bool,
    /// Whether the session chip shows: there is room for it.
    chip_shown: bool,
    /// The chip is drawn under the buttons, on a line of its own: it comes
    /// after them in the focus chain.
    chip_last: bool,
    /// The confirm leaves its question out.
    compact: bool,
    /// A refusal is said on the card: under the row it would reach the
    /// text.
    refusal_on_card: bool,
    /// In a top corner: the bottom one has no room.
    top: bool,
    /// The buttons show their focus labels.
    labels: bool,
}

pub struct Row {
    /// The output whose window holds it.
    pub parent: u32,
    surface: WlSurface,
    subsurface: WlSubsurface,
    buffers: Buffers,
    painter: Option<(PowerPainter, SessionPickerPainter, (u32, u32))>,
    geometry: Option<Geometry>,
    popup: Overlay,
    popup_geometry: Option<PopupGeometry>,
    /// Placed, and the window has not committed since.
    awaiting_parent: bool,
    /// The row was last drawn left out, for want of room: said once in
    /// the journal each time it goes, so a missing row is explained.
    left_out: bool,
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
        // After the row's: above it.
        let popup = Overlay::new(parent, window, compositor, subcompositor, qh);
        Self {
            parent,
            surface,
            subsurface,
            buffers: Buffers::new(c"scootgreet"),
            painter: None,
            geometry: None,
            popup,
            popup_geometry: None,
            awaiting_parent: false,
            left_out: false,
            layout: None,
            drawn_scale: 1,
        }
    }

    pub fn surface(&self) -> &WlSurface {
        &self.surface
    }

    pub fn popup_surface(&self) -> &WlSurface {
        self.popup.surface()
    }

    pub fn destroy(mut self) {
        self.popup.destroy();
        self.subsurface.destroy();
        self.surface.destroy();
        self.buffers.clear();
    }

    pub fn released(&mut self, buffer: &WlBuffer) {
        self.buffers.released(buffer);
        self.popup.released(buffer);
    }

    /// What has room on this window: the row, and the session chip.
    /// `None` before the row is placed.
    pub fn room(&self) -> Option<(bool, bool)> {
        self.geometry.map(|g| (g.shown, g.shown && g.chip_shown))
    }

    /// Whether the chip is drawn under the buttons, on a line of its own
    /// (in a top corner): Tab reaches it after them.
    pub fn chip_last(&self) -> bool {
        self.geometry.is_some_and(|g| g.shown && g.chip_last)
    }

    /// Whether `said` is said under the row: there is room for it there,
    /// in at most two lines. Otherwise the card says it.
    pub fn says_under(&self, text: &Text, said: &str) -> bool {
        self.geometry.is_some_and(|g| says_under(g, text, said))
    }

    /// What the pointer at `(x, y)` (logical, on the row's surface) is
    /// over.
    pub fn hit(&self, x: f64, y: f64) -> Option<CornerHit> {
        let scale = f64::from(self.drawn_scale);
        let device = |v: f64| (v * scale).max(0.0) as u32;
        let (x, y) = (device(x), device(y));
        let layout = self.layout?;
        if layout.lead.is_some_and(|r| inside(r, x, y)) {
            return Some(CornerHit::Chip);
        }
        layout.hit(x, y).map(CornerHit::Power)
    }

    /// What the pointer at `(x, y)` (logical, on the popup's surface) is
    /// over: an entry, or the chip under it.
    pub fn popup_hit(
        &self,
        text: &Text,
        picker: &SessionPicker,
        x: f64,
        y: f64,
    ) -> Option<CornerHit> {
        let (Some(p), Some((_, sessions, _))) = (self.popup_geometry, self.painter.as_ref()) else {
            return None;
        };
        let scale = f64::from(self.popup.scale());
        let device = |v: f64| (v * scale).max(0.0) as u32;
        let at = (device(x), device(y));
        let chip = chip_on(sessions, text, picker, p);
        if let Some(entry) =
            sessions.entry_at(text, picker, placement_for(p.left_side, p.up), chip, at)
        {
            return Some(CornerHit::Session(entry));
        }
        let (w, h) = sessions.chip_size(text, picker);
        inside(
            Rect {
                x: chip.0,
                y: chip.1,
                width: w,
                height: h,
            },
            at.0,
            at.1,
        )
        .then_some(CornerHit::Chip)
    }

    /// Places the row for a window of `logical` size drawn at `scale`.
    /// Whether it moved: the window must commit before the row draws, and
    /// the caller has the card repaint so that it does.
    #[allow(clippy::too_many_arguments)] // What the row and its chip are drawn from, as one place call.
    pub fn place(
        &mut self,
        scale: u32,
        text_scale: f32,
        logical: (u32, u32),
        look: &Look,
        text: &Text,
        sessions: Option<&SessionPicker>,
        refused: Option<&str>,
        card: Option<(u32, u32, u32, u32)>,
    ) -> bool {
        let chip = sessions.filter(|picker| picker.is_shown());
        let key = key_for(scale, text_scale, logical, look, chip.is_some(), card);
        let mut moved = false;
        if self.geometry.is_none_or(|g| g.key != key) {
            let style = field_style(look, bake::is_dark(look.background));
            let (painter, picker_painter, geometry) = fitted(style, text, key, chip);
            self.painter = Some((painter, picker_painter, (scale, text_scale.to_bits())));
            moved = self.geometry.is_none_or(|g| g.origin != geometry.origin);
            self.geometry = Some(geometry);
            if moved {
                self.subsurface
                    .set_position(geometry.origin.0, geometry.origin.1);
                self.awaiting_parent = true;
            }
            self.popup_geometry = None;
        }
        moved | self.place_popup(text, chip, refused)
    }

    /// Places the popup's subsurface above the chip of `picker`, on a row
    /// lifted by `refused`. Whether it moved.
    fn place_popup(
        &mut self,
        text: &Text,
        picker: Option<&SessionPicker>,
        refused: Option<&str>,
    ) -> bool {
        let (Some(g), Some((painter, sessions, (scale, _))), Some(picker)) = (
            self.geometry.filter(|g| g.shown && g.chip_shown),
            self.painter.as_ref(),
            picker,
        ) else {
            self.popup_geometry = None;
            return false;
        };
        let refused = refused.filter(|said| says_under(g, text, said));
        let lines = refused.map_or(0, |said| refusal_lines(text, said, g));
        let key = (lines as u32, picker.names().len());
        if self.popup_geometry.is_some_and(|p| p.key == key) {
            return false;
        }
        let bottom = g.corner.1.saturating_sub(lift(g, lines));
        // The row's place does not hang on the confirm or the chip's width:
        // only the chip's own left edge does, in the bottom-left corner.
        let calm = PowerActions::new(PowerCan {
            suspend: true,
            restart: true,
            shut_down: true,
        });
        let at = painter.layout(text, &calm, g.corner.0, bottom, 1);
        // The chip's slot, 1 px wide: its end, on the row's line or above.
        let Some(lead) = at.lead else {
            self.popup_geometry = None;
            return false;
        };
        // The popup opens above the row's buffer: everything here is
        // measured `shift` down and right of it, so nothing goes below 0.
        let scale = (*scale).max(1);
        let shift = scale << 16;
        let edge = shift
            + if g.left_side {
                g.inset
            } else {
                lead.x + lead.width
            };
        let top = shift + lead.y;
        let place = placement_for(g.left_side, !g.top);
        // The rows that fit between the chip and the window's top inset;
        // in a top corner, between the chip and the bottom one.
        let chip_top = i64::from(g.origin.1) * i64::from(scale) + i64::from(lead.y);
        let space = if g.top {
            let out_h = i64::from(g.key.2.1) * i64::from(scale);
            out_h - chip_top - i64::from(lead.height)
        } else {
            chip_top
        };
        let space = u32::try_from(space.max(0)).unwrap_or(u32::MAX);
        let rows = sessions.popup_rows_within(space.saturating_sub(g.inset));
        // Every chip and popup it can draw: one per current session.
        let mut all: Option<Rect> = None;
        let mut each = picker.clone();
        each.set_rows_shown(rows);
        for current in 0..picker.names().len().max(1) {
            each.set_current(current);
            each.open();
            let (w, h) = sessions.chip_size(text, &each);
            let x = if g.left_side {
                edge
            } else {
                edge.saturating_sub(w)
            };
            let popup = sessions.popup_damage(text, &each, place, x, top);
            let chip = grow(
                Rect {
                    x,
                    y: top,
                    width: w,
                    height: h,
                },
                px(8, g),
            );
            for r in [popup, chip] {
                all = Some(all.map_or(r, |a| union(a, r)));
            }
        }
        let Some(all) = all else {
            return false;
        };
        let corner = ((all.x / scale) * scale, (all.y / scale) * scale);
        let size = (
            whole(all.x + all.width - corner.0, scale),
            whole(all.y + all.height - corner.1, scale),
        );
        self.popup_geometry = Some(PopupGeometry {
            key,
            rows,
            left_side: g.left_side,
            up: !g.top,
            edge,
            top,
            corner,
            size,
        });
        let logical = |v: u32| (i64::from(v) - i64::from(shift)) / i64::from(scale);
        let origin = (
            g.origin.0 + logical(corner.0) as i32,
            g.origin.1 + logical(corner.1) as i32,
        );
        self.popup.place(origin)
    }

    /// The rows the session popup shows: as many as fit above the chip.
    /// `None` until the popup is placed.
    pub fn popup_rows(&self) -> Option<usize> {
        self.popup_geometry.map(|p| p.rows)
    }

    /// The window committed: what [`Self::place`] asked for has applied.
    pub fn parent_committed(&mut self) {
        self.awaiting_parent = false;
        self.popup.parent_committed();
    }

    /// Draws and commits the row. False when it could not (not placed, the
    /// window has not committed the place yet, no free buffer, no memory):
    /// it stays owed.
    #[allow(clippy::too_many_arguments)] // The row, its refusal line and its chip, drawn in one commit.
    pub fn draw(
        &mut self,
        shm: &WlShm,
        qh: &QueueHandle<App>,
        text: &mut Text,
        look: &Look,
        view: &PowerView<'_>,
        refused: Option<&str>,
        chip: Option<Chip<'_>>,
    ) -> bool {
        let (Some(g), Some((painter, sessions, (scale, _)))) =
            (self.geometry, self.painter.as_ref())
        else {
            return false;
        };
        let chip = chip.filter(|chip| chip.picker.is_shown() && g.chip_shown);
        let lead = chip.map_or(0, |chip| sessions.chip_size(text, chip.picker).0);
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
                crate::say::warning(format_args!(
                    "scootgreet: no buffer for the power buttons ({error})"
                ));
                return false;
            }
        };
        let Some(mut canvas) = Canvas::new(slot.pixels_mut(), g.size.0, g.size.1) else {
            return false;
        };
        canvas.clear();
        if !g.shown {
            // No room for the row: nothing drawn, nothing to hit.
            if !self.left_out {
                scoot_rt::print::warn(format_args!(
                    "scootgreet: power: no room on this {}x{} output for the power buttons \
                     or the session chip: left out",
                    g.key.2.0, g.key.2.1
                ));
                self.left_out = true;
            }
            self.layout = None;
            self.drawn_scale = *scale;
            self.surface.attach(Some(slot.buffer()), 0, 0);
            self.surface.set_buffer_scale(*scale as i32);
            self.surface
                .damage_buffer(0, 0, g.size.0 as i32, g.size.1 as i32);
            self.surface.commit();
            slot.mark_committed();
            self.popup.hide();
            return true;
        }
        if std::mem::take(&mut self.left_out) {
            scoot_rt::print::warn(format_args!(
                "scootgreet: power: room for the buttons again"
            ));
        }
        // On the left, the widget's left edge is the anchor: its corner is
        // as far right of it as this state is wide.
        let corner_x = state_corner(g, painter, text, view.power, lead);
        let g = Geometry {
            corner: (corner_x, g.corner.1),
            ..g
        };
        let refused = refused.filter(|said| says_under(g, text, said));
        let lines = refused.map_or(0, |said| refusal_lines(text, said, g));
        let bottom = g.corner.1.saturating_sub(lift(g, lines));
        painter.paint(&mut canvas, text, view, g.corner.0, bottom, lead);
        let layout = painter.layout(text, view.power, g.corner.0, bottom, lead);
        let chip_view = |ring| SessionPickerView {
            focus_visible: ring,
            placement: placement_for(g.left_side, !g.top),
        };
        // While its popup is open the chip is the popup's to draw, over it.
        if let (Some(chip), Some(r)) = (chip.filter(|chip| !chip.picker.is_open()), layout.lead) {
            sessions.paint(
                &mut canvas,
                text,
                chip.picker,
                &chip_view(chip.ring),
                r.x,
                r.y,
            );
        }
        if let Some(said) = refused {
            draw_refusal(&mut canvas, text, said, g, bottom + g.gap, look);
        }
        self.layout = Some(layout);
        self.drawn_scale = *scale;
        self.surface.attach(Some(slot.buffer()), 0, 0);
        self.surface.set_buffer_scale(*scale as i32);
        self.surface
            .damage_buffer(0, 0, g.size.0 as i32, g.size.1 as i32);
        self.surface.commit();
        slot.mark_committed();
        // The popup, over the chip, while it is open and the row shows it.
        let open = chip.filter(|chip| chip.picker.is_open() && layout.lead.is_some());
        match (open, self.popup_geometry) {
            (Some(chip), Some(p)) => {
                let at = chip_on(sessions, text, chip.picker, p);
                let view = chip_view(chip.ring);
                self.popup
                    .draw(shm, qh, *scale, p.size, "the session list", |canvas| {
                        sessions.paint(canvas, text, chip.picker, &view, at.0, at.1);
                    });
            }
            _ => self.popup.hide(),
        }
        true
    }
}

fn placement_for(left_side: bool, up: bool) -> PopupPlacement {
    PopupPlacement {
        up,
        align_right: !left_side,
    }
}

/// The chip's top-left on the popup's buffer.
fn chip_on(
    sessions: &SessionPickerPainter,
    text: &Text,
    picker: &SessionPicker,
    p: PopupGeometry,
) -> (u32, u32) {
    let (w, _) = sessions.chip_size(text, picker);
    let x = if p.left_side {
        p.edge
    } else {
        p.edge.saturating_sub(w)
    };
    (
        x.saturating_sub(p.corner.0),
        p.top.saturating_sub(p.corner.1),
    )
}

/// The painters and the place for `key`, with the session list
/// `picker` when the chip shows. Tried in order: the bottom corner at the
/// text scale, then at the output's own; the top corner the same two
/// ways. The first that shows the row, its chip, its focus labels and the
/// whole confirm wins; else the first that shows the row and its chip;
/// else the first that shows the row; else nothing (`Geometry::shown`).
/// So the row's own scale gives way first, then the corner, and only then
/// the labels and the confirm's question. The card's text is not
/// touched.
fn fitted(
    style: FieldStyle,
    text: &Text,
    key: Key,
    picker: Option<&SessionPicker>,
) -> (PowerPainter, SessionPickerPainter, Geometry) {
    let (scale, text_scale, _, _, chip, _) = key;
    let zoomed = scale.max(1) as f32 * f32::from_bits(text_scale);
    let plain = scale.max(1) as f32;
    let mut tries = vec![
        (false, zoomed),
        (false, plain),
        (true, zoomed),
        (true, plain),
    ];
    tries.dedup_by(|a, b| a.0 == b.0 && a.1.to_bits() == b.1.to_bits());
    let mut best: Option<(u8, (PowerPainter, SessionPickerPainter, Geometry))> = None;
    for (top, drawn) in tries {
        let mut painter = PowerPainter::new(style, drawn);
        let mut sessions = SessionPickerPainter::new(style, drawn);
        if let Some(picker) = picker {
            sessions.measure_names(text, picker);
        }
        let g = geometry(&mut painter, &mut sessions, text, key, drawn, top);
        let rank = match (g.shown, g.chip_shown || !chip, g.labels && !g.compact) {
            (true, true, true) => 3,
            (true, true, false) => 2,
            (true, false, _) => 1,
            _ => 0,
        };
        if best.as_ref().is_none_or(|(had, _)| rank > *had) {
            best = Some((rank, (painter, sessions, g)));
        }
        if rank == 3 {
            break;
        }
    }
    best.map(|(_, placed)| placed).expect("at least one try")
}

fn key_for(
    scale: u32,
    text_scale: f32,
    logical: (u32, u32),
    look: &Look,
    chip: bool,
    card: Option<(u32, u32, u32, u32)>,
) -> Key {
    (
        scale,
        text_scale.to_bits(),
        logical,
        look.side == Side::Right,
        chip,
        card,
    )
}

/// The widget's corner across the buffer for `power`'s state with a lead
/// slot `lead` wide. On the left, the widget's left edge is the anchor:
/// its corner is as far right of it as this state is wide.
fn state_corner(
    g: Geometry,
    painter: &PowerPainter,
    text: &Text,
    power: &PowerActions,
    lead: u32,
) -> u32 {
    if g.left_side {
        let at = painter.layout(text, power, FAR, FAR, lead);
        let left = at
            .confirm
            .map_or(at.row[0].x, |c| c.capsule.x)
            .min(at.row[0].x)
            .min(at.lead.map_or(u32::MAX, |r| r.x));
        g.inset + FAR.saturating_sub(left)
    } else if power.armed().is_some() {
        g.armed_corner
    } else {
        g.corner.0
    }
}

/// Whether `said` is said under the row placed at `g`: the row shows,
/// lifted over a refusal it keeps off the text, and `said` fits in at
/// most [`REFUSED_LINES`] lines of the room there.
fn says_under(g: Geometry, text: &Text, said: &str) -> bool {
    if !g.shown || g.refusal_on_card {
        return false;
    }
    let mut rest = said;
    for _ in 0..REFUSED_LINES {
        let (_, next) = next_line(text, rest, g.em, g.width);
        rest = rest.get(next..).unwrap_or("");
    }
    rest.is_empty()
}

/// How far a refusal of `lines` lifts the row.
fn lift(g: Geometry, lines: usize) -> u32 {
    if lines == 0 {
        0
    } else {
        g.gap + g.line * lines as u32
    }
}

fn px(v: u32, g: Geometry) -> u32 {
    (v as f32 * g.drawn).round() as u32
}

fn inside(r: Rect, x: u32, y: u32) -> bool {
    x >= r.x && x - r.x < r.width && y >= r.y && y - r.y < r.height
}

fn union(a: Rect, b: Rect) -> Rect {
    let x = a.x.min(b.x);
    let y = a.y.min(b.y);
    let right = (a.x + a.width).max(b.x + b.width);
    let bottom = (a.y + a.height).max(b.y + b.height);
    Rect {
        x,
        y,
        width: right - x,
        height: bottom - y,
    }
}

fn grow(r: Rect, by: u32) -> Rect {
    Rect {
        x: r.x.saturating_sub(by),
        y: r.y.saturating_sub(by),
        width: r.width + 2 * by,
        height: r.height + 2 * by,
    }
}

fn geometry(
    painter: &mut PowerPainter,
    sessions: &mut SessionPickerPainter,
    text: &Text,
    key: Key,
    drawn: f32,
    top: bool,
) -> Geometry {
    let (scale, _, logical, left_side, chip, card) = key;
    let scale = scale.max(1);
    let round = |v: u32| v.div_ceil(scale) * scale;
    let px = |v: u32| (v as f32 * drawn).round() as u32;
    // Everything the row draws stays inside the output's insets (a row
    // surface reaching past the window's edge moves the whole window) and
    // off the card's text and the clock (`card`, the text column): the
    // buttons, the chip, the confirm and a refusal alike. Where something
    // has no room, it gives way, in this order: the buttons' focus labels
    // are left out; the confirm leaves its question out; the chip ellipsizes beside the buttons, or takes a
    // line of its own above them where that has more room, or is left
    // out; a refusal is said on the card instead of under the row; and on
    // an output with no room for even the buttons and the short confirm
    // beside the text, the row is left out altogether. In a top corner
    // (`top`) the row is as far from the output's top as it is from its
    // bottom in a bottom one, its focus labels and the chip's own line go
    // under it, and a refusal is always said on the card.
    let room = logical.0.saturating_sub(2 * POWER_INSET) * scale;
    let inset_px = POWER_INSET * scale;
    let (out_w, out_h) = (i64::from(logical.0 * scale), i64::from(logical.1 * scale));
    let beside_text = i64::from(px(CARD_GAP));
    // The text and the gap kept from it, on the window.
    let keep_off = card.map(|(x, y, right, bottom)| {
        (
            i64::from(x) - beside_text,
            i64::from(y),
            i64::from(right) + beside_text,
            i64::from(bottom),
        )
    });
    // What a control draws solid: its damage less its ring's and shadow's
    // reach.
    let (l, t, r, b) = painter.reach();
    let solid = move |d: (i64, i64, i64, i64)| {
        (
            d.0 + i64::from(l),
            d.1 + i64::from(t),
            d.2 - i64::from(r),
            d.3 - i64::from(b),
        )
    };
    let calm = PowerActions::new(PowerCan {
        suspend: true,
        restart: true,
        shut_down: true,
    });
    painter.set_labels_below(top);
    painter.set_lead_slot(LeadSlot::Before);
    // Where the anchor (the row's bottom-right corner) is down the window.
    let side = FAR - painter.layout(text, &calm, FAR, FAR, 0).row[0].y;
    let anchor_y = if top {
        i64::from(inset_px + side)
    } else {
        out_h - i64::from(inset_px)
    };
    // A rect measured from the anchor at `(FAR, FAR)`, on the window: in
    // the right-hand corners the anchor is the inset corner; in the
    // left-hand ones, `start` (the state's left edge) is at the inset.
    let on_window = |r: Rect, start: u32, lifted: u32| {
        let x = if left_side {
            i64::from(r.x) - i64::from(start) + i64::from(inset_px)
        } else {
            i64::from(r.x) - i64::from(FAR) + out_w - i64::from(inset_px)
        };
        let y = i64::from(r.y) - i64::from(FAR) + anchor_y - i64::from(lifted);
        (x, y, x + i64::from(r.width), y + i64::from(r.height))
    };
    let hits = |d: (i64, i64, i64, i64)| {
        let r = solid(d);
        keep_off.is_some_and(|k| r.0 < k.2 && k.0 < r.2 && r.1 < k.3 && k.1 < r.3)
    };
    let inside = |r: (i64, i64, i64, i64)| r.0 >= 0 && r.2 <= out_w && r.1 >= 0 && r.3 <= out_h;
    painter.set_compact_confirm(false);
    let row_start = painter.row_start(FAR, FAR);
    let buttons = FAR.saturating_sub(row_start);
    painter.set_row_labels(true);
    let mut labels = true;
    let mut row_reach = painter.row_damage(text, FAR, FAR);
    if hits(on_window(row_reach, row_start, 0)) {
        // The label over a focused button would reach the text: the
        // buttons go without.
        painter.set_row_labels(false);
        labels = false;
        row_reach = painter.row_damage(text, FAR, FAR);
    }
    let mut shown = !hits(on_window(row_reach, row_start, 0));
    // The confirm: the whole question where it fits, else Cancel and the
    // action alone.
    let confirm_at = |painter: &PowerPainter, lifted: u32| {
        let c = painter.confirm_damage(text, FAR, FAR);
        // In a left-hand corner the capsule's own edge is at the inset, as
        // `state_corner` draws it, its shadow reaching past: the widest
        // capsule's edge, not its shadow's, is where it starts.
        let start = PowerAction::ALL
            .into_iter()
            .filter_map(|action| {
                let mut armed = calm;
                armed.press(action, 0);
                painter.layout(text, &armed, FAR, FAR, 0).confirm
            })
            .map(|confirm| confirm.capsule.x)
            .min()
            .unwrap_or(c.x);
        on_window(c, start, lifted)
    };
    let mut compact = false;
    if shown {
        let whole = confirm_at(painter, 0);
        if hits(whole) || !inside(whole) {
            painter.set_compact_confirm(true);
            compact = true;
            let short = confirm_at(painter, 0);
            shown = !hits(short) && inside(short);
        }
    }
    let mut all = union(row_reach, painter.confirm_damage(text, FAR, FAR));
    // The room a line of the row has, from its inset in, when its top is
    // `line` device px down the window: all of it above or below the
    // card's text, else only what the text leaves beside it.
    let free = |line: i64| match keep_off {
        _ if line < 0 || line + i64::from(side) > out_h => 0,
        Some((x, y, right, bottom)) if bottom > line && y < line + i64::from(side) => {
            if left_side {
                (x - i64::from(inset_px)).max(0) as u32
            } else {
                (out_w - i64::from(inset_px) - right).max(0) as u32
            }
            .min(room)
        }
        _ => room,
    };
    let line_top = |painter: &PowerPainter| {
        let lead = painter.layout(text, &calm, FAR, FAR, 1).lead;
        let y = lead.map_or(FAR, |lead| lead.y);
        i64::from(y) - i64::from(FAR) + anchor_y
    };
    let on_row = line_top(painter);
    let mut chip_shown = chip && shown;
    let own_line = if top {
        LeadSlot::Below {
            at_start: left_side,
        }
    } else {
        LeadSlot::Above {
            at_start: left_side,
        }
    };
    // Where the chip reaches on the window, with the row's start beside it,
    // in the slot the painter has: none where it would reach the text, or
    // past the window's top or bottom.
    let chip_at = |painter: &PowerPainter, sessions: &SessionPickerPainter| {
        let at = painter.layout(text, &calm, FAR, FAR, sessions.chip_width_widest());
        at.lead
            .map(|lead| (sessions.chip_damage(lead.x, lead.y), lead.x.min(row_start)))
            .filter(|&(r, start)| {
                let w = on_window(r, start, 0);
                !hits(w) && w.1 >= 0 && w.3 <= out_h
            })
    };
    let mut chip_reach = None;
    // The chip on a line of its own, not beside the buttons.
    let mut chip_alone = false;
    if chip_shown {
        let beside = free(on_row).saturating_sub(buttons + px(LEAD_GAP));
        sessions.fit(0, room);
        let least = sessions.chip_damage(FAR, FAR).width;
        // As wide as the widest installed name needs.
        sessions.fit(room, room);
        let whole = sessions.chip_damage(FAR, FAR).width;
        painter.set_lead_slot(own_line);
        let above = free(line_top(painter));
        // The popup lines up with the chip's edge away from the corner and
        // opens over the row: from the inset across, or back from there.
        let alone = whole > beside && above > beside && above >= least;
        chip_alone = alone;
        if alone {
            sessions.fit(above, room);
        } else if beside >= least {
            painter.set_lead_slot(LeadSlot::Before);
            sessions.fit(beside, if left_side { room } else { beside });
        } else {
            painter.set_lead_slot(LeadSlot::Before);
            chip_shown = false;
        }
        if chip_shown {
            chip_reach = chip_at(painter, sessions);
            // In a left-hand corner the chip before the buttons moves them
            // right, and a focused button's label with them: on its own
            // line, where that has room, the labels stay, as they do in a
            // right-hand corner.
            let pushes = |reach: Option<(Rect, u32)>| {
                reach.is_some_and(|(_, start)| labels && hits(on_window(row_reach, start, 0)))
            };
            if !alone && above >= least && pushes(chip_reach) {
                painter.set_lead_slot(own_line);
                sessions.fit(above, room);
                let own = chip_at(painter, sessions);
                if own.is_some() && !pushes(own) {
                    chip_reach = own;
                    chip_alone = true;
                } else {
                    painter.set_lead_slot(LeadSlot::Before);
                    sessions.fit(beside, if left_side { room } else { beside });
                }
            }
            if chip_reach.is_none() {
                chip_shown = false;
                chip_alone = false;
                painter.set_lead_slot(LeadSlot::Before);
            }
        }
    }
    if let Some((r, start)) = chip_reach {
        all = union(all, r);
        // Beside the buttons all the same: the labels go.
        if labels && hits(on_window(row_reach, start, 0)) {
            painter.set_row_labels(false);
            labels = false;
            row_reach = painter.row_damage(text, FAR, FAR);
        }
    }
    // A refusal: under the row, which it lifts, no wider than the room the
    // text leaves there; said on the card when the lifted row or the
    // refusal would reach the text.
    let em = REFUSED_EM * drawn;
    let metrics = text.metrics(em);
    let line = (metrics.ascent - metrics.descent).ceil().max(1.0) as u32;
    let gap = px(REFUSED_GAP);
    let lifted = gap + line * REFUSED_LINES as u32;
    let refusal_top = out_h - i64::from(inset_px) - i64::from(lifted - gap);
    let width = px(POWER_REFUSED_WIDTH).min(room).min(free(refusal_top));
    // A refusal stays until the next confirmed press, so a confirm opens
    // over it, lifted as the row is: whole or compact, as decided above.
    // The state's left edge: the chip's, where it is before the buttons.
    let state_start = chip_reach.map_or(row_start, |(_, start)| start);
    let refusal_on_card = top
        || width < px(REFUSED_LEAST)
        || hits(on_window(row_reach, state_start, lifted))
        || hits(confirm_at(painter, lifted))
        || confirm_at(painter, lifted).1 < 0
        || chip_reach.is_some_and(|(r, start)| hits(on_window(r, start, lifted)))
        || on_window(row_reach, state_start, lifted).1 < 0;
    if !shown {
        // Nothing: a pixel in the corner, drawn clear and never hit.
        chip_shown = false;
        chip_alone = false;
        all = Rect {
            x: FAR - scale,
            y: FAR - scale,
            width: scale,
            height: scale,
        };
    }
    let left = FAR.saturating_sub(all.x);
    let reach = all;
    let up = FAR.saturating_sub(reach.y);
    let right = round((reach.x + reach.width).saturating_sub(FAR));
    let down = round((reach.y + reach.height).saturating_sub(FAR));
    let (width, below) = if refusal_on_card || !shown {
        (0, 0)
    } else {
        (width, lifted)
    };
    let inset = POWER_INSET as i32;
    let mut height = round(up + below) + down;
    let (size, corner, armed_corner, origin_x) = if left_side {
        // From the output's left edge: the inset, the widest state and
        // what it draws past its corner.
        let size = round(inset_px + left.max(width)) + right;
        (size, size - right, size - right, 0)
    } else {
        let size = round(left.max(width)) + right;
        let corner = size - right;
        let origin = logical.0 as i32 - inset - (corner / scale) as i32;
        if origin >= 0 {
            (size, corner, corner, origin)
        } else {
            // Never left of the window: a confirm wider than the output
            // starts at the window's left edge and reaches into the inset,
            // cut on the right only past the output's edge, while the
            // buttons keep their corner.
            let calm = logical.0.saturating_sub(POWER_INSET) * scale;
            (size, calm.min(corner), corner, 0)
        }
    };
    // Never above the window either: a row taller than the output leaves
    // starts at the window's top, its buttons kept at their corner and
    // only what reaches above the window cut. In a top corner the anchor
    // is `anchor_y` down: the buffer starts a whole logical px above
    // what the row draws there.
    let origin_y = logical.1 as i32 - inset - ((height - down) / scale) as i32;
    let (corner_y, origin_y) = if top {
        let anchor = anchor_y.max(0) as u32;
        let origin = anchor.saturating_sub(up) / scale;
        let corner_y = anchor - origin * scale;
        height = corner_y + down;
        (corner_y, origin as i32)
    } else if origin_y >= 0 {
        (height - down, origin_y)
    } else {
        (
            (logical.1.saturating_sub(POWER_INSET) * scale).min(height - down),
            0,
        )
    };
    let size = (size, height);
    let corner = (corner, corner_y);
    let origin = (origin_x, origin_y);
    Geometry {
        key,
        left_side,
        inset: inset_px,
        size,
        corner,
        armed_corner,
        origin,
        em,
        line,
        gap,
        width,
        drawn,
        shown,
        chip_shown,
        chip_last: chip_shown && chip_alone && top,
        compact,
        refusal_on_card,
        top,
        labels,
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
