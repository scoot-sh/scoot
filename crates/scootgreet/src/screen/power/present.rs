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

use super::row::Chip;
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
        if let Some(row) = self.row.as_mut()
            && row.place(
                screen.scale(),
                place.text_scale,
                logical,
                place.look,
                text,
                place.sessions,
                self.refused.as_deref(),
                screen
                    .text_column()
                    .map(|text| (text.x, text.y, text.right(), text.bottom())),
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
        // Tab in the order the corner is drawn: the chip under the buttons
        // comes after them.
        let chip_last = self.row.as_ref().is_some_and(Row::chip_last);
        self.dirty |= self.control.set_chip_last(chip_last);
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
