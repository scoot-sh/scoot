//! The pointer on the power row: hover, press and release over its
//! buttons, and a press anywhere else on the screen, which closes an open
//! confirm and gives the field its focus back (`control`).
//!
//! Only the seat's pointer is bound, and only for this: the field takes no
//! clicks. The cursor is the compositor's: nothing here sets one.

use std::time::Instant;

use wayland_client::protocol::wl_pointer::{self, WlPointer};
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum};

use super::Power;
use crate::screen::app::App;

/// The left button (`BTN_LEFT`).
const BTN_LEFT: u32 = 0x110;

#[derive(Debug, Default)]
pub struct Pointer {
    wl: Option<WlPointer>,
    /// Over the row's surface.
    on_row: bool,
    /// Where on the surface it is over, logical px.
    at: (f64, f64),
}

impl Pointer {
    /// The row it was over is gone.
    pub fn off_row(&mut self) {
        self.on_row = false;
    }
}

impl Power {
    /// The seat has a pointer (`true`) or lost it.
    pub fn seat_capabilities(&mut self, seat: &WlSeat, pointer: bool, qh: &QueueHandle<App>) {
        match (pointer, self.pointer.wl.take()) {
            (true, None) => self.pointer.wl = Some(seat.get_pointer(qh, ())),
            (true, Some(wl)) => self.pointer.wl = Some(wl),
            (false, Some(wl)) => {
                if wl.version() >= 3 {
                    wl.release();
                }
                self.pointer.on_row = false;
                self.dirty |= self.control.pointer_leave();
            }
            (false, None) => {}
        }
    }

    /// One pointer event at `now`.
    pub fn pointer_event(&mut self, event: wl_pointer::Event, now: Instant, now_ms: u32) {
        match event {
            wl_pointer::Event::Enter {
                surface,
                surface_x,
                surface_y,
                ..
            } => {
                self.pointer.on_row = self
                    .row
                    .as_ref()
                    .is_some_and(|row| row.surface() == &surface);
                self.pointer.at = (surface_x, surface_y);
                if self.pointer.on_row {
                    self.ask_if_stale(now);
                    self.hover();
                }
            }
            wl_pointer::Event::Leave { .. } => {
                if self.pointer.on_row {
                    self.dirty |= self.control.pointer_leave();
                }
                self.pointer.on_row = false;
            }
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                self.pointer.at = (surface_x, surface_y);
                if self.pointer.on_row {
                    self.hover();
                }
            }
            wl_pointer::Event::Button {
                button: BTN_LEFT,
                state,
                ..
            } => {
                let pressed = matches!(state, WEnum::Value(wl_pointer::ButtonState::Pressed));
                self.sync_busy(now);
                let hit = self.hit();
                let effect = match (self.pointer.on_row, pressed) {
                    (true, true) => self.control.pointer_down(hit, now_ms),
                    (true, false) => self.control.pointer_up(hit, now_ms),
                    (false, true) => self.control.pointer_off_row(),
                    (false, false) => self.control.pointer_up(None, now_ms),
                };
                self.act(effect, now);
            }
            _ => {}
        }
    }

    fn hit(&self) -> Option<scootui::entry::PowerHit> {
        if !self.pointer.on_row {
            return None;
        }
        let (x, y) = self.pointer.at;
        self.row.as_ref()?.hit(x, y)
    }

    fn hover(&mut self) {
        let hit = self.hit();
        self.dirty |= self.control.pointer_motion(hit);
    }
}

impl Dispatch<WlPointer, ()> for App {
    fn event(
        app: &mut App,
        _: &WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        let now = Instant::now();
        let ms = app.ms(now);
        let focused = app.power.has_focus();
        app.power.pointer_event(event, now, ms);
        if focused != app.power.has_focus() {
            // The field's ring follows the focus.
            app.dirty_card();
        }
    }
}
