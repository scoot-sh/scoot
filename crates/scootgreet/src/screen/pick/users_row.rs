//! The card's user row on screen: the auth kit's `UserPickerPainter` on
//! its own subsurface (`overlay`) over the card's avatar and name, which
//! the card then leaves out. Its menu opens under it, over the field.
//!
//! In the editorial look with the text on the left the row starts at the
//! avatar's place; on the right, and in the hero look, at the field's left
//! edge, so the menu lines up with the field under it, as the lab draws it
//! (`lab/src/scene/greet/login.ts`).

use scootui::auth_screen::bake;
use scootui::auth_screen::layout::{Rect as LayoutRect, Side};
use scootui::auth_screen::look::Look;
use scootui::auth_screen::surface::{ScreenSurface, Toplevel};
use scootui::auth_screen::view::field_style;
use scootui::entry::{UserPicker, UserPickerPainter, UserPickerView};
use scootui::region::Rect;
use scootui::text::Text;
use wayland_client::QueueHandle;
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_compositor::WlCompositor;
use wayland_client::protocol::wl_shm::WlShm;
use wayland_client::protocol::wl_subcompositor::WlSubcompositor;

use super::overlay::{Overlay, whole};
use crate::screen::app::App;

/// What the pointer is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserHit {
    /// The row: a click opens or closes the menu.
    Row,
    /// The menu's entry: a user's index, or "Other…" after the last.
    Entry(usize),
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Geometry {
    key: (u32, u32, LayoutRect, LayoutRect, usize),
    /// The row's avatar on the buffer, device px.
    anchor: (u32, u32),
    /// The buffer with the menu open, and with it shut.
    open: (u32, u32),
    shut: (u32, u32),
    origin: (i32, i32),
}

pub struct UsersRow {
    overlay: Overlay,
    painter: Option<(UserPickerPainter, (u32, u32))>,
    geometry: Option<Geometry>,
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

impl UsersRow {
    pub fn new(
        parent: u32,
        screen: &ScreenSurface<Toplevel>,
        compositor: &WlCompositor,
        subcompositor: &WlSubcompositor,
        qh: &QueueHandle<App>,
    ) -> Self {
        Self {
            overlay: Overlay::new(parent, &screen.surface, compositor, subcompositor, qh),
            painter: None,
            geometry: None,
        }
    }

    pub fn parent(&self) -> u32 {
        self.overlay.parent
    }

    pub fn surface(&self) -> &wayland_client::protocol::wl_surface::WlSurface {
        self.overlay.surface()
    }

    pub fn destroy(self) {
        self.overlay.destroy();
    }

    pub fn released(&mut self, buffer: &WlBuffer) {
        self.overlay.released(buffer);
    }

    pub fn parent_committed(&mut self) {
        self.overlay.parent_committed();
    }

    /// Places the row over the card `screen` drew last (`labelled`: with
    /// a label over its field). Whether it moved: the window must commit
    /// before it draws, and the caller has the card repaint so that it
    /// does. A new scale prepares `picker`'s pictures and login lines for
    /// it.
    #[allow(clippy::too_many_arguments)]
    pub fn place(
        &mut self,
        screen: &ScreenSurface<Toplevel>,
        labelled: bool,
        look: &Look,
        text_scale: f32,
        text: &Text,
        picker: &mut UserPicker,
    ) -> bool {
        let Some(card) = screen.card_rects(labelled) else {
            return false;
        };
        let scale = screen.scale().max(1);
        let at = (scale, text_scale.to_bits());
        let painter = match self.painter.take() {
            Some((painter, key)) if key == at => painter,
            _ => {
                let painter = UserPickerPainter::new(
                    field_style(look, bake::is_dark(look.background)),
                    scale as f32 * text_scale,
                );
                picker.prepare_pictures(&painter);
                picker.prepare_login_lines(&painter, text);
                painter
            }
        };
        let ax = match look.side {
            Side::Left => card.avatar.x,
            Side::Right | Side::Center => card.field.x,
        };
        let ay = card.avatar.y;
        // Four rows on a short output, five on any other (UX brief §1.9).
        picker.set_rows_shown(if card.compact {
            super::ROWS_COMPACT
        } else {
            super::ROWS
        });
        let key = (
            scale,
            text_scale.to_bits(),
            card.avatar,
            card.field,
            picker.users().len(),
        );
        let row = painter.row_damage(ax, ay);
        let menu = painter.menu_damage(picker, ax, ay);
        let all = union(row, menu);
        let origin = ((all.x / scale) as i32, (all.y / scale) as i32);
        let (ox, oy) = (origin.0 as u32 * scale, origin.1 as u32 * scale);
        let width = whole(all.x + all.width - ox, scale);
        let geometry = Geometry {
            key,
            anchor: (ax - ox, ay - oy),
            open: (width, whole(all.y + all.height - oy, scale)),
            shut: (width, whole(row.y + row.height - oy, scale)),
            origin,
        };
        self.painter = Some((painter, at));
        if self.geometry.is_some_and(|g| g.key == key) {
            return false;
        }
        self.geometry = Some(geometry);
        self.overlay.place(origin)
    }

    /// Draws and commits the row (and its menu while open). False when it
    /// could not: it stays owed.
    pub fn draw(
        &mut self,
        shm: &WlShm,
        qh: &QueueHandle<App>,
        text: &mut Text,
        picker: &UserPicker,
        view: &UserPickerView,
        look: &Look,
    ) -> bool {
        let (Some(g), Some((painter, (scale, text_scale)))) =
            (self.geometry, self.painter.as_mut())
        else {
            return false;
        };
        let size = if picker.is_open() { g.open } else { g.shut };
        let drawn = *scale as f32 * f32::from_bits(*text_scale);
        let radius = (scootui::surface::RADIUS as f32 * drawn).round() as u32;
        self.overlay
            .draw(shm, qh, *scale, size, "the list of people", |canvas| {
                if picker.is_open() {
                    // The lab frosts what is under the menu; here the field
                    // and its message are under it, sharp, so the menu's
                    // translucent fill goes over the look's background.
                    let menu = painter.menu_rect(picker, g.anchor.0, g.anchor.1);
                    canvas.fill_rounded_gradient(
                        menu,
                        radius,
                        look.background,
                        look.background,
                        255,
                    );
                }
                painter.paint(canvas, text, picker, view, g.anchor.0, g.anchor.1);
            })
    }

    /// What the pointer at `(x, y)` (logical, on this surface) is over.
    pub fn hit(&self, text: &Text, picker: &UserPicker, x: f64, y: f64) -> Option<UserHit> {
        let (g, (painter, _)) = (self.geometry?, self.painter.as_ref()?);
        let scale = f64::from(self.overlay.scale());
        let at = ((x * scale).max(0.0) as u32, (y * scale).max(0.0) as u32);
        let (ax, ay) = g.anchor;
        if let Some(entry) = painter.entry_at(picker, ax, ay, at) {
            return Some(UserHit::Entry(entry));
        }
        let row = painter.row_rect(text, picker, ax, ay);
        let inside = (row.x..row.x + row.width).contains(&at.0)
            && (row.y..row.y + row.height).contains(&at.1);
        inside.then_some(UserHit::Row)
    }
}
