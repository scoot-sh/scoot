//! `wayland_client::Dispatch` impls for every host-side protocol object
//! `nested.rs` creates. Split out of `nested.rs` the same way `handlers.rs`
//! holds this compositor's own (server-side) protocol handlers separately
//! from `state.rs` -- this file is purely "what happens when the host sends
//! us an event", nothing else.

use scoot_ipc::PointerButton;
use smithay::backend::input::{AxisRelativeDirection, AxisSource, InputTime, KeyState};
use smithay::input::keyboard::Keycode;
use wayland_client::WEnum;
use wayland_client::globals::GlobalListContents;
use wayland_client::protocol::wl_buffer::WlBuffer as HostBuffer;
use wayland_client::protocol::wl_compositor::WlCompositor as HostCompositor;
use wayland_client::protocol::wl_keyboard::{self, WlKeyboard as HostKeyboard};
use wayland_client::protocol::wl_pointer::{self, WlPointer as HostPointer};
use wayland_client::protocol::wl_registry::WlRegistry as HostRegistry;
use wayland_client::protocol::wl_seat::{self, WlSeat as HostSeat};
use wayland_client::protocol::wl_shm::WlShm as HostShm;
use wayland_client::protocol::wl_shm_pool::WlShmPool as HostShmPool;
use wayland_client::protocol::wl_surface::WlSurface as HostSurface;
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols::wp::pointer_gestures::zv1::client::zwp_pointer_gesture_hold_v1::{
    self as hold, ZwpPointerGestureHoldV1,
};
use wayland_protocols::wp::pointer_gestures::zv1::client::zwp_pointer_gesture_pinch_v1::{
    self as pinch, ZwpPointerGesturePinchV1,
};
use wayland_protocols::wp::pointer_gestures::zv1::client::zwp_pointer_gesture_swipe_v1::{
    self as swipe, ZwpPointerGestureSwipeV1,
};
use wayland_protocols::wp::pointer_gestures::zv1::client::zwp_pointer_gestures_v1::ZwpPointerGesturesV1;
use wayland_protocols::xdg::shell::client::xdg_surface::{self, XdgSurface as HostXdgSurface};
use wayland_protocols::xdg::shell::client::xdg_toplevel::{self, XdgToplevel as HostToplevel};
use wayland_protocols::xdg::shell::client::xdg_wm_base::{self, XdgWmBase as HostWmBase};

#[cfg(feature = "gpu-scanout")]
use wayland_protocols::wp::linux_dmabuf::zv1::client::zwp_linux_buffer_params_v1::{
    self, ZwpLinuxBufferParamsV1,
};
#[cfg(feature = "gpu-scanout")]
use wayland_protocols::wp::linux_dmabuf::zv1::client::zwp_linux_dmabuf_v1::ZwpLinuxDmabufV1;

use super::State;
#[cfg(feature = "gpu-scanout")]
use super::nested::ParamsTag;
use super::nested::gestures::HostGesture;
use super::nested::{ConfigureAction, Host, configure_action};

// Objects whose events this compositor has no use for at all: the registry
// bootstrap (handled by registry_queue_init's GlobalListContents), and two
// objects (compositor, shm pool) the protocol defines with no events.
wayland_client::delegate_noop!(State: ignore HostCompositor);
wayland_client::delegate_noop!(State: ignore HostShmPool);
wayland_client::delegate_noop!(State: ignore HostShm);
// wl_surface::Enter/Leave (which output the surface is on) matter for
// per-output scale, which is out of v1 scope -- see nested.rs's module doc.
wayland_client::delegate_noop!(State: ignore HostSurface);

impl Dispatch<HostRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &HostRegistry,
        _: wayland_client::protocol::wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // Globals arriving/leaving after startup (a host compositor
        // restarting a service) aren't handled -- scoot connects once, to
        // whatever globals exist at startup. A scope boundary about the
        // host's *globals* only: a host resizing scoot's window afterwards
        // is followed, through `xdg_surface::Configure` below.
    }
}

impl Dispatch<HostBuffer, ()> for State {
    fn event(
        state: &mut Self,
        buffer: &HostBuffer,
        event: wayland_client::protocol::wl_buffer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let wayland_client::protocol::wl_buffer::Event::Release = event else {
            return;
        };
        if let Some(host) = &mut state.host {
            host.mark_released(buffer);
        }
        // A frame skipped for want of a free buffer can go out now.
        Host::buffer_usable(state);
    }
}

// The host's dma-buf global has no events a version-4 client is sent (the
// `format`/`modifier` pair is deprecated from 4 on); its feedback is read on
// a private queue at startup (`nested/gpu/feedback.rs`).
#[cfg(feature = "gpu-scanout")]
wayland_client::delegate_noop!(State: ignore ZwpLinuxDmabufV1);

/// The host's answer to a dma-buf `create` (`nested/gpu.rs`). Either way the
/// params object has done its job and is destroyed, as the protocol asks.
#[cfg(feature = "gpu-scanout")]
impl Dispatch<ZwpLinuxBufferParamsV1, ParamsTag> for State {
    fn event(
        state: &mut Self,
        params: &ZwpLinuxBufferParamsV1,
        event: zwp_linux_buffer_params_v1::Event,
        tag: &ParamsTag,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwp_linux_buffer_params_v1::Event::Created { buffer } => {
                params.destroy();
                Host::buffer_created(state, *tag, buffer);
            }
            zwp_linux_buffer_params_v1::Event::Failed => {
                params.destroy();
                Host::buffer_failed(state, *tag);
            }
            _ => {}
        }
    }

    // `created` carries a new `wl_buffer`; it gets the same `()` user data,
    // and so the same `release` handling, as every `wl_shm` buffer.
    wayland_client::event_created_child!(State, ZwpLinuxBufferParamsV1, [
        zwp_linux_buffer_params_v1::EVT_CREATED_OPCODE => (HostBuffer, ()),
    ]);
}

impl Dispatch<HostWmBase, ()> for State {
    fn event(
        _: &mut Self,
        proxy: &HostWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // The host pings periodically to check scoot is still alive; not
        // answering gets this window (and, per some compositors, the whole
        // connection) killed as unresponsive.
        if let xdg_wm_base::Event::Ping { serial } = event {
            proxy.pong(serial);
        }
    }
}

impl Dispatch<HostXdgSurface, ()> for State {
    fn event(
        state: &mut Self,
        proxy: &HostXdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let xdg_surface::Event::Configure { serial } = event else {
            return;
        };
        // ack_configure is mandatory on every configure, acted on or not, per
        // xdg-shell -- do this before any of the decisions below, or a host
        // that sends a second configure before the first render lands would
        // never get it acked and would stall the surface.
        proxy.ack_configure(serial);
        let Some(host) = &mut state.host else {
            return;
        };
        // Taken on every configure, not only the first: the proposal has been
        // reconciled against what scoot is at once it has been compared,
        // whichever way the comparison went.
        let (width, height) = host.take_pending_size();
        let action = configure_action(host.is_configured(), (width, height), host.size());
        // Which failure policy applies is the entry point, not a flag read in
        // here: a first configure that cannot be built is fatal, a resize
        // that cannot be built keeps the session at its old size. See each
        // function's doc for why they differ. A resize is queued for the
        // next render tick rather than applied here: a drag sends a
        // configure per pixel step, and rebuilding the pool and the render
        // target per step is what `Host::drain_pending_resize` exists to
        // avoid. The render request is what gets it drained.
        match action {
            ConfigureAction::FirstConfigure => Host::apply_first_configure(state, width, height),
            ConfigureAction::Resize => {
                if let Some(host) = &mut state.host {
                    host.queue_resize(width, height);
                }
                state.request_render();
            }
            ConfigureAction::Nothing => {}
        }
    }
}

impl Dispatch<HostToplevel, ()> for State {
    fn event(
        state: &mut Self,
        _: &HostToplevel,
        event: xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_toplevel::Event::Configure { width, height, .. } => {
                // Recorded, not acted on: the paired `xdg_surface::Configure`
                // above carries the serial to ack and is where the size is
                // applied -- xdg-shell delivers the two separately by design.
                // Which proposals are usable at all (0x0's "you choose", a
                // size out of range) is `set_pending_size`'s own decision.
                if let Some(host) = &mut state.host {
                    host.set_pending_size(width, height);
                }
            }
            xdg_toplevel::Event::Close => {
                tracing::info!("host closed scoot's window; exiting");
                state.loop_signal.stop();
            }
            _ => {}
        }
    }
}

impl Dispatch<HostSeat, ()> for State {
    fn event(
        state: &mut Self,
        seat: &HostSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        let wl_seat::Event::Capabilities { capabilities } = event else {
            return;
        };
        let capabilities = match capabilities {
            wayland_client::WEnum::Value(c) => c,
            wayland_client::WEnum::Unknown(_) => return,
        };
        let Some(host) = &mut state.host else {
            return;
        };
        let wants_keyboard = capabilities.contains(wl_seat::Capability::Keyboard);
        let wants_pointer = capabilities.contains(wl_seat::Capability::Pointer);
        tracing::debug!(wants_keyboard, wants_pointer, "host seat capabilities");
        if wants_keyboard && host.keyboard().is_none() {
            host.set_keyboard(seat.get_keyboard(qh, ()));
        }
        if wants_pointer && host.pointer().is_none() {
            host.set_pointer(seat.get_pointer(qh, ()));
            let client_gestures = state.client_gestures.is_some();
            if let Some(host) = &mut state.host {
                host.attach_gestures(client_gestures);
            }
        } else if !wants_pointer && host.pointer().is_some() {
            // The pointer is gone and its `leave` may never come: end what
            // it was doing as a `leave` does. A pointer that comes back is a
            // new object, with new gesture objects.
            state.host_pointer_lost();
            state.end_floating_grab();
            state.settle_floating_grab();
        }
    }
}

impl Dispatch<HostKeyboard, ()> for State {
    fn event(
        state: &mut Self,
        _: &HostKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // Modifiers and the host's keymap are both out of v1 scope: modifier
        // state isn't tracked separately from whatever the raw key events
        // themselves carry (fine for plain typing; a host-side modifier
        // held before scoot's window gained focus wouldn't be reflected),
        // and the keyboard this compositor sets up (state.rs) always uses
        // the default US layout rather than adopting the host's (this
        // `Keymap` event, ignored below, is how the host would offer one).
        //
        // That last point matters for how real input was bug-bashed: tools
        // like `wtype` don't use the seat's regular keyboard at all -- they
        // create a `zwp_virtual_keyboard_v1` and upload their own ad hoc xkb
        // keymap, so the host relays a real `Keymap` event carrying keycodes
        // that mean whatever that tool made up, not evdev positions. Since
        // that event is ignored here, scoot interprets the raw keycodes
        // that follow against its own default US layout instead -- garbage
        // in, garbage out, by design, not a bug in the forwarding below. A
        // real physical keyboard never uploads a keymap, so this doesn't
        // affect it; it only affects synthetic input tools until host
        // keymap adoption is implemented (still out of scope).
        // Focus, though, is tracked: the host delivers no release for a key
        // let go while its window is unfocused (an Alt+Tab keeps Alt's
        // release), so leaving releases everything scoot believes held and
        // entering presses the modifiers the host says are down. A stuck
        // modifier would otherwise stay held -- with `[floating] modifier =
        // "alt"`, every click on a floating window a drag. An open window
        // switcher is cancelled first, so that release does not commit it.
        let event = match event {
            wl_keyboard::Event::Leave { .. } => {
                state.keyboard_focus_lost();
                return;
            }
            wl_keyboard::Event::Enter { keys, .. } => {
                let evdev: Vec<u32> = keys
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|bytes| u32::from_ne_bytes(*bytes))
                    .collect();
                state.press_held_modifiers(&evdev);
                return;
            }
            other => other,
        };
        if let wl_keyboard::Event::Key {
            key,
            state: key_state,
            ..
        } = event
        {
            let pressed = matches!(
                key_state,
                wayland_client::WEnum::Value(wl_keyboard::KeyState::Pressed)
            );
            let code = Keycode::new(key + 8); // evdev -> xkb keycode offset
            let smithay_state = if pressed {
                KeyState::Pressed
            } else {
                KeyState::Released
            };
            state.key(code, smithay_state);
        }
    }
}

impl Dispatch<HostPointer, ()> for State {
    fn event(
        state: &mut Self,
        _: &HostPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            // Entering carries the initial position; treat it as a motion so
            // focus-follows-pointer style clicks right after entering still
            // know where the pointer is.
            wl_pointer::Event::Enter {
                surface_x,
                surface_y,
                ..
            }
            | wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                state.pointer_move(surface_x, surface_y);
            }
            wl_pointer::Event::Button {
                button,
                state: button_state,
                ..
            } => {
                let Some(button) = linux_button(button) else {
                    return;
                };
                let pressed = matches!(
                    button_state,
                    wayland_client::WEnum::Value(wl_pointer::ButtonState::Pressed)
                );
                state.pointer_button(button, pressed);
            }
            wl_pointer::Event::Axis { axis, value, .. } => {
                let Some(horizontal) = axis_orientation(axis) else {
                    return;
                };
                let Some(host) = &mut state.host else {
                    return;
                };
                host.pending_axis_mut().push_axis(horizontal, value);
            }
            // One host frame's scroll arrives as several events and leaves
            // as one client frame (see `PendingAxis`): each of these only
            // buffers, and `Frame` below is what forwards. An unknown source
            // or direction (a newer host than this client knows) is dropped
            // rather than guessed at -- the motion still arrives, just
            // without the annotation.
            wl_pointer::Event::AxisSource { axis_source } => {
                let Some(source) = (match axis_source {
                    WEnum::Value(wl_pointer::AxisSource::Wheel) => Some(AxisSource::Wheel),
                    WEnum::Value(wl_pointer::AxisSource::Finger) => Some(AxisSource::Finger),
                    WEnum::Value(wl_pointer::AxisSource::Continuous) => {
                        Some(AxisSource::Continuous)
                    }
                    WEnum::Value(wl_pointer::AxisSource::WheelTilt) => Some(AxisSource::WheelTilt),
                    _ => None,
                }) else {
                    return;
                };
                let Some(host) = &mut state.host else {
                    return;
                };
                host.pending_axis_mut().push_source(source);
            }
            wl_pointer::Event::AxisStop { axis, .. } => {
                let Some(horizontal) = axis_orientation(axis) else {
                    return;
                };
                let Some(host) = &mut state.host else {
                    return;
                };
                host.pending_axis_mut().push_stop(horizontal);
            }
            wl_pointer::Event::AxisDiscrete { axis, discrete } => {
                let Some(horizontal) = axis_orientation(axis) else {
                    return;
                };
                let Some(host) = &mut state.host else {
                    return;
                };
                host.pending_axis_mut().push_discrete(horizontal, discrete);
            }
            wl_pointer::Event::AxisValue120 { axis, value120 } => {
                let Some(horizontal) = axis_orientation(axis) else {
                    return;
                };
                let Some(host) = &mut state.host else {
                    return;
                };
                host.pending_axis_mut().push_value120(horizontal, value120);
            }
            wl_pointer::Event::AxisRelativeDirection { axis, direction } => {
                let Some(horizontal) = axis_orientation(axis) else {
                    return;
                };
                let Some(direction) = (match direction {
                    WEnum::Value(wl_pointer::AxisRelativeDirection::Identical) => {
                        Some(AxisRelativeDirection::Identical)
                    }
                    WEnum::Value(wl_pointer::AxisRelativeDirection::Inverted) => {
                        Some(AxisRelativeDirection::Inverted)
                    }
                    _ => None,
                }) else {
                    return;
                };
                let Some(host) = &mut state.host else {
                    return;
                };
                host.pending_axis_mut()
                    .push_direction(horizontal, direction);
            }
            // The host's frame boundary is this compositor's frame boundary:
            // whatever its axis events buffered since the last one goes out
            // as a single scroll, exactly like one libinput event does on
            // `--tty`. Motion and button events above already end their own
            // pointer frame per call (see `input.rs`), so only scroll waits
            // for this.
            wl_pointer::Event::Frame => {
                let mut pending = state
                    .host
                    .as_mut()
                    .map(Host::take_pending_axis)
                    .unwrap_or_default();
                let time = InputTime::from_millis(state.millis());
                if let Some(frame) = pending.finish(time) {
                    state.emit_scroll(frame);
                }
            }
            // The pointer left scoot's window: whatever it does next the
            // host delivers elsewhere, including the release that would end
            // a floating window's drag -- so the drag ends here, as on a VT
            // switch. A scroll the host never closed with a `Frame` dies
            // with it: forwarding that now would scroll whatever still
            // holds the (stale) focus, and the protocol requires the frame.
            wl_pointer::Event::Leave { .. } => {
                if let Some(host) = &mut state.host {
                    let _ = host.take_pending_axis();
                }
                state.host_pointer_left();
                state.end_floating_grab();
                state.settle_floating_grab();
            }
            _ => {}
        }
    }
}

// The host's gesture objects (`nested/gestures.rs`): each event becomes a
// `HostGesture` and goes to `State::host_gesture`, which keeps the
// begin-decides-and-end-matches rule. The manager has no events.
wayland_client::delegate_noop!(State: ignore ZwpPointerGesturesV1);

impl Dispatch<ZwpPointerGestureSwipeV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZwpPointerGestureSwipeV1,
        event: swipe::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        state.host_gesture(match event {
            swipe::Event::Begin { time, fingers, .. } => HostGesture::SwipeBegin { fingers, time },
            swipe::Event::Update { time, dx, dy } => HostGesture::SwipeUpdate { dx, dy, time },
            swipe::Event::End {
                time, cancelled, ..
            } => HostGesture::SwipeEnd {
                cancelled: cancelled != 0,
                time,
            },
            _ => return,
        });
    }
}

impl Dispatch<ZwpPointerGesturePinchV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZwpPointerGesturePinchV1,
        event: pinch::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        state.host_gesture(match event {
            pinch::Event::Begin { time, fingers, .. } => HostGesture::PinchBegin { fingers, time },
            pinch::Event::Update {
                time,
                dx,
                dy,
                scale,
                rotation,
            } => HostGesture::PinchUpdate {
                dx,
                dy,
                scale,
                rotation,
                time,
            },
            pinch::Event::End {
                time, cancelled, ..
            } => HostGesture::PinchEnd {
                cancelled: cancelled != 0,
                time,
            },
            _ => return,
        });
    }
}

impl Dispatch<ZwpPointerGestureHoldV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZwpPointerGestureHoldV1,
        event: hold::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        state.host_gesture(match event {
            hold::Event::Begin { time, fingers, .. } => HostGesture::HoldBegin { fingers, time },
            hold::Event::End {
                time, cancelled, ..
            } => HostGesture::HoldEnd {
                cancelled: cancelled != 0,
                time,
            },
            _ => return,
        });
    }
}

/// Linux input event `BTN_*` codes, matching input.rs's own `code()` in
/// reverse.
fn linux_button(code: u32) -> Option<PointerButton> {
    match code {
        0x110 => Some(PointerButton::Left),
        0x111 => Some(PointerButton::Right),
        0x112 => Some(PointerButton::Middle),
        0x115 => Some(PointerButton::Back),
        0x116 => Some(PointerButton::Forward),
        _ => None,
    }
}

/// Which scroll direction a host `axis` event is for: `true` for
/// horizontal, `false` for vertical, `None` for an axis value this
/// compositor has no name for (never sent by a real host today; dropped
/// rather than guessed at).
fn axis_orientation(axis: WEnum<wl_pointer::Axis>) -> Option<bool> {
    match axis {
        WEnum::Value(wl_pointer::Axis::HorizontalScroll) => Some(true),
        WEnum::Value(wl_pointer::Axis::VerticalScroll) => Some(false),
        _ => None,
    }
}
