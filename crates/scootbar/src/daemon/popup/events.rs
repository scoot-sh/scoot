//! The popup's events: the protocol objects' (`xdg_wm_base`'s ping, the
//! surface role's configure and `popup_done`, the buffers' release), and the
//! seat's, routed here while the popup is the pointer's or the keyboard's
//! focus.
//!
//! Each popup object carries its [`PopupId`] as user data, and every event
//! is checked against the open popup's: an event of one already destroyed
//! (a `popup_done` or a release in flight when it was closed) names nobody
//! and is dropped, whatever it was.

use wayland_client::protocol::wl_buffer::{self, WlBuffer};
use wayland_client::protocol::wl_keyboard::{self, KeyState, WlKeyboard};
use wayland_client::protocol::wl_pointer;
use wayland_client::protocol::wl_surface::{self, WlSurface};
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::xdg::shell::client::xdg_popup::{self, XdgPopup};
use wayland_protocols::xdg::shell::client::xdg_positioner::XdgPositioner;
use wayland_protocols::xdg::shell::client::xdg_surface::{self, XdgSurface};
use wayland_protocols::xdg::shell::client::xdg_wm_base::{self, XdgWmBase};

use crate::daemon::wayland::State;
use crate::density::Scale;
use crate::outputs::Size;

/// Which popup an object belongs to: a counter, never reused within a run,
/// so a stale event cannot be taken for the open popup's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PopupId(pub(super) u64);

/// `KEY_ESC` (`linux/input-event-codes.h`): matched as the code it is, so
/// no keymap is read and the daemon needs no xkb.
const KEY_ESC: u32 = 1;
/// `KEY_UP`, `KEY_DOWN`, `KEY_ENTER` and `KEY_KPENTER`: the popup list's
/// keyboard navigation, matched the same way (no keymap, no xkb).
const KEY_ENTER: u32 = 28;
const KEY_KPENTER: u32 = 96;
const KEY_UP: u32 = 103;
const KEY_DOWN: u32 = 108;
/// `BTN_LEFT`: the only button a popup answers.
const BTN_LEFT: u32 = 0x110;

/// A logical, surface-local coordinate in device pixels, signed (a drag
/// goes past the popup's edges); a non-finite one is 0.
pub(super) fn device(coordinate: f64, scale: Scale) -> i64 {
    if !coordinate.is_finite() {
        return 0;
    }
    (coordinate * scale.factor()).clamp(-1.0e9, 1.0e9) as i64
}

impl State {
    /// Closes the popup or the tooltip if it is `id`'s.
    fn close_popup_if(&mut self, id: PopupId) {
        if self.popup.open.as_ref().is_some_and(|open| open.id == id) {
            self.popup.close();
        } else if self.popup.tip.as_ref().is_some_and(|tip| tip.id == id) {
            self.popup.close_tip();
        } else if self
            .popup
            .toast
            .as_ref()
            .is_some_and(|toast| toast.id == id)
        {
            self.popup.close_toast();
        }
    }

    /// A `wl_pointer` event while a popup is open: whether it was the
    /// popup's (and so is not the bar's). `enter` on the popup's surface
    /// makes it the focus; `leave` ends that; motion, buttons and scroll
    /// while it is the focus are its own (a wheel over the popup scrolls
    /// its content, never a module under the bar).
    pub fn popup_pointer(&mut self, event: &wl_pointer::Event) -> bool {
        // A tooltip has an empty input region, so the pointer should never
        // enter it; a compositor that lets it anyway has the tooltip closed
        // (and held off until the pointer leaves its module), not made the
        // pointer's focus, which would end the hover that shows it.
        if let wl_pointer::Event::Enter { surface, .. } = event {
            if self
                .popup
                .tip
                .as_ref()
                .is_some_and(|tip| tip.surface == *surface)
            {
                self.popup.close_tip();
                return true;
            }
            // A toast's input region is empty; a compositor that lets the
            // pointer in anyway closes it rather than making it the focus.
            if self
                .popup
                .toast
                .as_ref()
                .is_some_and(|toast| toast.surface == *surface)
            {
                self.popup.close_toast();
                return true;
            }
        }
        let Some(open) = self.popup.open.as_mut() else {
            return false;
        };
        match event {
            wl_pointer::Event::Enter {
                surface,
                surface_x,
                surface_y,
                ..
            } => {
                if *surface != open.surface {
                    if open.focused {
                        open.focused = false;
                        open.interaction.clear();
                        open.dirty = true;
                    }
                    return false;
                }
                open.focused = true;
                open.pointer = (*surface_x, *surface_y);
                // The bar's pointer is elsewhere: no hover, nothing armed.
                self.input.leave();
                // No hover yet: the hovered row is the keyboard's selection
                // too, and a popup that appears under a resting pointer
                // must not choose the row under it.
                true
            }
            wl_pointer::Event::Leave { surface, .. } => {
                if !open.focused || *surface != open.surface {
                    return false;
                }
                open.focused = false;
                open.dirty |= open.interaction.clear();
                true
            }
            _ if !open.focused => false,
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                open.pointer = (*surface_x, *surface_y);
                self.popup_motion();
                true
            }
            wl_pointer::Event::Button {
                button,
                state: WEnum::Value(state),
                ..
            } => {
                if *button == BTN_LEFT {
                    // A press points: the row under it is hovered now.
                    if *state == wl_pointer::ButtonState::Pressed {
                        self.popup_motion();
                    }
                    self.popup_button(*state == wl_pointer::ButtonState::Pressed);
                }
                true
            }
            // A wheel over the popup scrolls its content a row a notch (a
            // list taller than the output), grouped by frame as the bar's
            // own scroll is. Horizontal scroll is ignored, as there.
            wl_pointer::Event::Axis {
                axis: WEnum::Value(axis),
                value,
                ..
            } => {
                if *axis == wl_pointer::Axis::VerticalScroll {
                    open.wheel.axis(*value);
                    if !open.framed {
                        open.flush_wheel();
                    }
                }
                true
            }
            wl_pointer::Event::AxisDiscrete {
                axis: WEnum::Value(axis),
                discrete,
            } => {
                if *axis == wl_pointer::Axis::VerticalScroll {
                    open.wheel.axis_discrete(*discrete);
                    if !open.framed {
                        open.flush_wheel();
                    }
                }
                true
            }
            wl_pointer::Event::AxisValue120 {
                axis: WEnum::Value(axis),
                value120,
            } => {
                if *axis == wl_pointer::Axis::VerticalScroll {
                    open.wheel.axis_value120(*value120);
                    if !open.framed {
                        open.flush_wheel();
                    }
                }
                true
            }
            wl_pointer::Event::AxisStop {
                axis: WEnum::Value(axis),
                ..
            } => {
                if *axis == wl_pointer::Axis::VerticalScroll {
                    open.wheel.axis_stop();
                }
                true
            }
            wl_pointer::Event::Frame => {
                open.flush_wheel();
                true
            }
            // Axis sources and direction: ignored, as on the bar.
            _ => true,
        }
    }

    fn popup_motion(&mut self) {
        let Some(open) = self.popup.open.as_mut() else {
            return;
        };
        // Surface-local to popup-local: the popup draws at `drawn` (at rest,
        // or a slide away mid-entrance), so clicks hit where it is drawn.
        let x = device(open.pointer.0, open.scale).saturating_sub(i64::from(open.drawn.0));
        let y = device(open.pointer.1, open.scale).saturating_sub(i64::from(open.drawn.1));
        let outcome = open.interaction.motion(&open.content, &open.layout, x, y);
        open.dirty |= outcome.redraw;
        if let Some(activate) = outcome.activate {
            self.activate_popup(activate);
        }
    }

    fn popup_button(&mut self, pressed: bool) {
        let Some(open) = self.popup.open.as_mut() else {
            return;
        };
        let x = device(open.pointer.0, open.scale).saturating_sub(i64::from(open.drawn.0));
        let y = device(open.pointer.1, open.scale).saturating_sub(i64::from(open.drawn.1));
        let outcome = if pressed {
            open.interaction.press(&open.content, &open.layout, x, y)
        } else {
            open.interaction.release(&open.content, &open.layout, x, y)
        };
        open.dirty |= outcome.redraw;
        if let Some(activate) = outcome.activate {
            self.activate_popup(activate);
        }
    }

    /// A keyboard arrow on the open popup: moves the hover among its button
    /// rows, clamped at the ends, the scroll following so the hovered row
    /// stays visible. Nothing when no popup is open, when the event names a
    /// popup that is not the open one, or when the popup has no buttons.
    fn popup_key(&mut self, id: PopupId, delta: i32) {
        let Some(open) = self.popup.open.as_mut() else {
            return;
        };
        if open.id != id {
            return;
        }
        let outcome = open
            .interaction
            .move_selection(&open.content, &open.layout, delta);
        open.dirty |= outcome.redraw;
    }

    /// Enter on the open popup: activates the hovered button row, if any,
    /// with its `closes` flag honored (exactly as a release over it would).
    /// Nothing otherwise: no hover, a hover on no button, or a pointer press
    /// in flight (the pointer owns that click).
    fn popup_enter(&mut self, id: PopupId) {
        let activate = match self.popup.open.as_ref() {
            Some(open) if open.id == id => open.interaction.keyboard_enter(&open.content),
            _ => None,
        };
        if let Some(activate) = activate {
            self.activate_popup(activate);
        }
    }
}

impl Dispatch<XdgWmBase, ()> for State {
    fn event(
        _: &mut Self,
        base: &XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // A compositor that pings and hears nothing calls the client
        // unresponsive.
        if let xdg_wm_base::Event::Ping { serial } = event {
            base.pong(serial);
        }
    }
}

impl Dispatch<XdgSurface, PopupId> for State {
    fn event(
        state: &mut Self,
        xdg: &XdgSurface,
        event: xdg_surface::Event,
        id: &PopupId,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let xdg_surface::Event::Configure { serial } = event else {
            return;
        };
        let Some(open) = state.popup.find_mut(*id) else {
            return;
        };
        if &open.xdg != xdg {
            return;
        }
        xdg.ack_configure(serial);
        if open.mapped {
            return;
        }
        open.mapped = true;
        // The compositor's size wins over the one asked, once: the buffer
        // is made at it (never resized after).
        if let Some(size) = open.configured.filter(|size| {
            size.width > 0
                && size.height > 0
                && *size != open.requested
                && size.width <= super::MAX_SIDE
                && size.height <= super::MAX_SIDE
        }) && let Some(dims) = open.scale.buffer(size)
        {
            open.requested = size;
            open.dims = dims;
            open.layout.width = dims.0;
            open.layout.height = dims.1;
            open.round = open.round.resize(dims.0, dims.1);
        }
        open.dirty = true;
    }
}

impl Dispatch<XdgPopup, PopupId> for State {
    fn event(
        state: &mut Self,
        popup: &XdgPopup,
        event: xdg_popup::Event,
        id: &PopupId,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_popup::Event::Configure { width, height, .. } => {
                if let Some(open) = state.popup.find_mut(*id)
                    && &open.popup == popup
                {
                    open.configured = Some(Size {
                        width: u32::try_from(width).unwrap_or(0),
                        height: u32::try_from(height).unwrap_or(0),
                    });
                }
            }
            // A click outside, the session locking, or the compositor's own
            // decision: the popup is over.
            xdg_popup::Event::PopupDone => state.close_popup_if(*id),
            _ => {}
        }
    }
}

impl Dispatch<WlBuffer, PopupId> for State {
    fn event(
        state: &mut Self,
        buffer: &WlBuffer,
        event: wl_buffer::Event,
        id: &PopupId,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_buffer::Event::Release = event
            && let Some(open) = state.popup.find_mut(*id)
        {
            open.pool.released(buffer);
        }
    }
}

/// The popup's surface events say nothing it needs: it is drawn at the
/// scale of the bar it hangs off.
impl Dispatch<WlSurface, PopupId> for State {
    fn event(
        _: &mut Self,
        _: &WlSurface,
        _: wl_surface::Event,
        _: &PopupId,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

/// A frame callback while the entrance moves: the next animated frame is
/// owed. At rest no callback is outstanding, so nothing here fires at idle.
/// A callback for a popup already closed (a `popup_done` or Escape won the
/// race mid-entrance) names nobody and is dropped: a dismiss mid-entrance
/// closes at once and never strands input.
impl Dispatch<wayland_client::protocol::wl_callback::WlCallback, PopupId> for State {
    fn event(
        state: &mut Self,
        _: &wayland_client::protocol::wl_callback::WlCallback,
        event: wayland_client::protocol::wl_callback::Event,
        id: &PopupId,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if !matches!(
            event,
            wayland_client::protocol::wl_callback::Event::Done { .. }
        ) {
            return;
        }
        let now = std::time::Instant::now();
        let Some(open) = state.popup.find_mut(*id) else {
            return;
        };
        open.frame_pending = false;
        // While something still moves (an entrance or a toast's exit), the
        // next frame is owed; once settled, no callback is asked for again.
        let moving = match open.leaving {
            Some(start) => !crate::popup_motion::settled(&open.timing, start, now),
            None => {
                open.timing.active()
                    && open.entered.is_some_and(|start| {
                        !crate::popup_motion::settled(&open.timing, start, now)
                    })
            }
        };
        if moving {
            open.dirty = true;
        }
    }
}

/// The keyboard is taken for the popup's own keys: Escape closes it, and
/// Up/Down move the hover among its button rows (clamped at the ends, the
/// scroll following so the hovered row stays visible) with Enter activating
/// the hovered row. Whatever else is typed is ignored, and the keymap (its
/// fd is closed as the event drops) is never read. Only press events act;
/// releases are ignored, and repeats act once each, as they arrive.
impl Dispatch<WlKeyboard, PopupId> for State {
    fn event(
        state: &mut Self,
        _: &WlKeyboard,
        event: wl_keyboard::Event,
        id: &PopupId,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_keyboard::Event::Key {
            key,
            state: WEnum::Value(KeyState::Pressed),
            ..
        } = event
        {
            if key == KEY_ESC {
                state.close_popup_if(*id);
            } else if key == KEY_UP {
                state.popup_key(*id, -1);
            } else if key == KEY_DOWN {
                state.popup_key(*id, 1);
            } else if key == KEY_ENTER || key == KEY_KPENTER {
                state.popup_enter(*id);
            }
        }
    }
}

delegate_noop!(State: XdgPositioner);
