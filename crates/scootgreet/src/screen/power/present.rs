//! The row on the card's window, each turn of the screen's loop: placed
//! before the windows draw (a new place needs the window's commit, so the
//! card is repainted to make one), drawn after them.

use scootui::auth_screen::look::Look;
use scootui::entry::{PickerKind, PowerView, SessionPicker};
use scootui::text::Text;
use wayland_client::QueueHandle;
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_compositor::WlCompositor;
use wayland_client::protocol::wl_shm::WlShm;
use wayland_client::protocol::wl_subcompositor::WlSubcompositor;

use scootui::auth_screen::surface::{ScreenSurface, Size, Toplevel};

use super::row::{self, Chip};
use super::{Power, Row};
use crate::screen::app::{App, Output};

/// What placing the row reads.
pub struct Place<'a> {
    pub compositor: Option<&'a WlCompositor>,
    pub subcompositor: Option<&'a WlSubcompositor>,
    pub qh: &'a QueueHandle<App>,
    pub look: &'a Look,
    pub text: Option<&'a Text>,
    pub text_scale: f32,
    /// The session chip's picker: the chip leads the row.
    pub sessions: Option<&'a SessionPicker>,
}

impl Power {
    /// Puts the row on `card`'s window, before the windows draw. With no
    /// font there is no row: its words could not be drawn.
    pub fn prepare(&mut self, outputs: &mut [Output], card: Option<u32>, place: &Place<'_>) {
        if !self.begun() {
            return;
        }
        let (Some(text), Some(compositor), Some(subcompositor)) =
            (place.text, place.compositor, place.subcompositor)
        else {
            self.drop_row();
            return;
        };
        let Some((global, screen)) = card.and_then(|card| {
            outputs
                .iter_mut()
                .find(|o| o.global == card)
                .and_then(|o| Some((o.global, o.screen.as_mut()?)))
        }) else {
            self.drop_row();
            return;
        };
        if self.row.as_ref().is_some_and(|row| row.parent != global) {
            self.drop_row();
        }
        let Some(logical) = screen
            .logical_size()
            .filter(|_| screen.frame_size() != (0, 0))
        else {
            return;
        };
        if self.row.is_none() {
            self.row = Some(Row::new(
                global,
                &screen.surface,
                compositor,
                subcompositor,
                place.qh,
            ));
            self.dirty = true;
        }
        let zoom = self.card_zoom(screen, logical, place, text);
        let card = |zoom: f32| {
            screen
                .text_column_at(Size::Fitted(zoom), place.look.side, place.look, text)
                .map(|text| (text.x, text.y, text.right(), text.bottom()))
        };
        if let Some(row) = self.row.as_mut()
            && row.place(
                screen.scale(),
                zoom,
                logical,
                place.look,
                text,
                place.sessions,
                self.refused.as_deref(),
                card(zoom),
            )
        {
            // The place applies with the window's next commit: this
            // turn's, once the card has something to draw.
            screen.repaint.card = true;
            self.dirty = true;
        }
        if let Some(room) = self.row.as_ref().and_then(Row::room) {
            self.roomed(room);
        }
    }

    /// The text scale the card's window draws at: greet.toml's, or less
    /// where the row has no room beside text that large. `None` before
    /// the row is placed.
    pub fn text_scale(&self) -> Option<f32> {
        self.zoom.map(|(_, zoom)| zoom)
    }

    /// The largest text scale, from greet.toml's down in steps of a
    /// quarter to 1, at which the row and its chip have room beside the
    /// card's text; else the largest with room for the buttons; else
    /// greet.toml's (no smaller text would make room). Worked out again
    /// only when the window, its scale, the setting or the chip change.
    fn card_zoom(
        &mut self,
        screen: &ScreenSurface<Toplevel>,
        logical: (u32, u32),
        place: &Place<'_>,
        text: &Text,
    ) -> f32 {
        let chip = place.sessions.filter(|picker| picker.is_shown());
        let key = (
            screen.frame_size(),
            screen.scale(),
            logical,
            place.text_scale.to_bits(),
            place.look.side as u8,
            chip.map(|picker| picker.names().len()),
        );
        if let Some((had, zoom)) = self.zoom
            && had == key
        {
            return zoom;
        }
        let zoom = row::zoom_for(place.text_scale, |zoom| {
            let card = screen
                .text_column_at(Size::Fitted(zoom), place.look.side, place.look, text)
                .map(|text| (text.x, text.y, text.right(), text.bottom()));
            row::room_rank(
                screen.scale(),
                zoom,
                logical,
                place.look,
                text,
                place.sessions,
                card,
            )
        });
        self.zoom = Some((key, zoom));
        zoom
    }

    /// The rows the session popup shows: as many as fit above the chip.
    pub fn popup_rows(&self) -> Option<usize> {
        self.row.as_ref()?.popup_rows()
    }

    /// Draws the row when it is owed, after the windows drew.
    pub fn draw(
        &mut self,
        outputs: &[Output],
        shm: &WlShm,
        qh: &QueueHandle<App>,
        text: Option<&mut Text>,
        look: &Look,
        sessions: Option<&SessionPicker>,
    ) {
        let (Some(row), Some(text)) = (self.row.as_mut(), text) else {
            return;
        };
        let parent_done = outputs
            .iter()
            .find(|o| o.global == row.parent)
            .and_then(|o| o.screen.as_ref())
            .is_some_and(|screen| !screen.wants_frame());
        if parent_done {
            row.parent_committed();
        }
        // A focus move to or from the chip changes only its ring.
        let chip_ring = self.control.picker_ring(PickerKind::Sessions);
        if !self.dirty && chip_ring == self.chip_ring {
            return;
        }
        super::tell(&mut self.told, self.control.widget());
        let view = PowerView {
            power: self.control.widget(),
            ring: self.control.ring(),
            hover: self.control.hover(),
            pressed: self.control.pressed(),
            reduced_motion: look.reduced_motion(),
        };
        let chip = sessions.map(|picker| Chip {
            picker,
            ring: chip_ring,
        });
        if row.draw(shm, qh, text, look, &view, self.refused.as_deref(), chip) {
            self.dirty = false;
            self.chip_ring = chip_ring;
        }
    }

    /// The compositor is done with `buffer`.
    pub fn released(&mut self, buffer: &WlBuffer) {
        if let Some(row) = self.row.as_mut() {
            row.released(buffer);
        }
    }

    fn drop_row(&mut self) {
        if let Some(row) = self.row.take() {
            row.destroy();
        }
        self.pointer.off_row();
        self.control.pointer_leave();
    }
}
