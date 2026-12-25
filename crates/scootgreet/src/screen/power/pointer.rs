//! The pointer on the corner and the pickers: hover, press and release over
//! the power buttons, a press on the session chip, its popup or the card's
//! user row (handed to the app as a [`PickPointer`]), and a press anywhere
//! else on the screen, which closes an open confirm or popup and gives the
//! field its focus back (`control`).
//!
//! Only the seat's pointer is bound, and only for this: the field takes no
//! clicks. The cursor is the compositor's: nothing here sets one.

use std::time::Instant;

use wayland_client::protocol::wl_pointer::{self, WlPointer};
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum};

use super::Power;
use super::row::CornerHit;
use crate::screen::app::App;

/// The left button (`BTN_LEFT`).
const BTN_LEFT: u32 = 0x110;

/// Which surface the pointer is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Over {
    #[default]
    Elsewhere,
    Row,
    Popup,
    Users,
}

/// A pointer event for the pickers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PickPointer {
    /// Over the user row's surface at `at` (logical px): pressed there, or
    /// moved.
    Users { at: (f64, f64), press: bool },
    /// Pressed on the session chip.
    Chip,
    /// Over the session popup's surface at `at`.
    Popup { at: (f64, f64), press: bool },
    /// Pressed anywhere else: an open popup closes.
    Away,
}

#[derive(Debug, Default)]
pub struct Pointer {
    wl: Option<WlPointer>,
    over: Over,
    /// Where on the surface it is over, logical px.
    at: (f64, f64),
}

impl Pointer {
    /// The row it was over is gone.
    pub fn off_row(&mut self) {
        if matches!(self.over, Over::Row | Over::Popup) {
            self.over = Over::Elsewhere;
        }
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
                self.pointer.over = Over::Elsewhere;
                self.dirty |= self.control.pointer_leave();
            }
            (false, None) => {}
        }
    }

    /// One pointer event at `now`; `users` is the card's user row's
    /// surface, when it shows. What it means for the pickers, if anything.
    pub fn pointer_event(
        &mut self,
        event: wl_pointer::Event,
        now: Instant,
        now_ms: u32,
        users: Option<&WlSurface>,
    ) -> Option<PickPointer> {
        match event {
            wl_pointer::Event::Enter {
                surface,
                surface_x,
                surface_y,
                ..
            } => {
                let row = self.row.as_ref();
                self.pointer.over = if row.is_some_and(|row| row.surface() == &surface) {
                    Over::Row
                } else if row.is_some_and(|row| row.popup_surface() == &surface) {
                    Over::Popup
                } else if users == Some(&surface) {
                    Over::Users
                } else {
                    Over::Elsewhere
                };
                self.pointer.at = (surface_x, surface_y);
                if self.pointer.over == Over::Row {
                    self.ask_if_stale(now);
                    self.hover();
                }
                // Not a move: a list opened by the keyboard under a resting
                // pointer keeps the row the keyboard chose until the pointer
                // moves. A press there still takes the row pressed.
                None
            }
            wl_pointer::Event::Leave { .. } => {
                if self.pointer.over == Over::Row {
                    self.dirty |= self.control.pointer_leave();
                }
                self.pointer.over = Over::Elsewhere;
                None
            }
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                self.pointer.at = (surface_x, surface_y);
                if self.pointer.over == Over::Row {
                    self.hover();
                }
                self.moved()
            }
            wl_pointer::Event::Button {
                button: BTN_LEFT,
                state,
                ..
            } => {
                let pressed = matches!(state, WEnum::Value(wl_pointer::ButtonState::Pressed));
                self.sync_busy(now);
                let at = self.pointer.at;
                match (self.pointer.over, pressed) {
                    (Over::Users, press) => {
                        if !press {
                            let effect = self.control.pointer_up(None, now_ms);
                            self.act(effect, now);
                        }
                        Some(PickPointer::Users { at, press })
                    }
                    (Over::Popup, press) => {
                        if !press {
                            let effect = self.control.pointer_up(None, now_ms);
                            self.act(effect, now);
                        }
                        Some(PickPointer::Popup { at, press })
                    }
                    (Over::Row, true) if self.corner_hit() == Some(CornerHit::Chip) => {
                        Some(PickPointer::Chip)
                    }
                    (Over::Row, true) => {
                        let effect = self.control.pointer_down(self.hit(), now_ms);
                        self.act(effect, now);
                        Some(PickPointer::Away)
                    }
                    (Over::Row, false) => {
                        let effect = self.control.pointer_up(self.hit(), now_ms);
                        self.act(effect, now);
                        None
                    }
                    (Over::Elsewhere, true) => {
                        let effect = self.control.pointer_off_row();
                        self.act(effect, now);
                        Some(PickPointer::Away)
                    }
                    (Over::Elsewhere, false) => {
                        let effect = self.control.pointer_up(None, now_ms);
                        self.act(effect, now);
                        None
                    }
                }
            }
            _ => None,
        }
    }

    /// A move over a picker's surface, for its hover.
    fn moved(&self) -> Option<PickPointer> {
        let at = self.pointer.at;
        match self.pointer.over {
            Over::Users => Some(PickPointer::Users { at, press: false }),
            Over::Popup => Some(PickPointer::Popup { at, press: false }),
            Over::Row | Over::Elsewhere => None,
        }
    }

    fn corner_hit(&self) -> Option<CornerHit> {
        if self.pointer.over != Over::Row {
            return None;
        }
        let (x, y) = self.pointer.at;
        self.row.as_ref()?.hit(x, y)
    }

    fn hit(&self) -> Option<scootui::entry::PowerHit> {
        match self.corner_hit()? {
            CornerHit::Power(hit) => Some(hit),
            CornerHit::Chip | CornerHit::Session(_) => None,
        }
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
        let users = app.users_surface();
        if let Some(pick) = app.power.pointer_event(event, now, ms, users.as_ref()) {
            app.pick_pointer(pick, now);
        }
        if focused != app.power.has_focus() {
            // The field's ring follows the focus.
            app.dirty_card();
        }
    }
}
