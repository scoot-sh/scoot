//! Wayland events into [`App`]. Each impl only records what happened; the
//! loop draws afterwards. User data on per-output objects (the surface,
//! its lock role, its buffers and frame callbacks) is the output's
//! registry name, so a late event for an output that has gone finds
//! nothing and is dropped.
//!
//! Bound: `wl_compositor`, `wl_subcompositor` (each lock surface's band,
//! see `output.rs`), `wl_shm`, `wl_output` (v4 for its name),
//! `wl_seat` (for the keyboard only), `ext_session_lock_manager_v1` and,
//! when offered, `wp_presentation` (for the ready signal only) and
//! `zwlr_output_power_manager_v1` (read only: which panels are off, so
//! the card is never put on a dark one; never `set_mode`).
//! Never a text-input or input-method protocol: see `input.rs`.

use wayland_client::globals::GlobalListContents;
use wayland_client::protocol::{
    wl_buffer, wl_callback, wl_compositor, wl_keyboard, wl_output, wl_registry, wl_seat, wl_shm,
    wl_shm_pool, wl_subcompositor, wl_subsurface, wl_surface,
};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum};
use wayland_protocols::ext::session_lock::v1::client::{
    ext_session_lock_manager_v1, ext_session_lock_surface_v1, ext_session_lock_v1,
};
use wayland_protocols::wp::presentation_time::client::{wp_presentation, wp_presentation_feedback};
use wayland_protocols_wlr::output_power_management::v1::client::{
    zwlr_output_power_manager_v1, zwlr_output_power_v1,
};

use super::app::App;

/// The `wl_output` version bound: 4 carries `name`.
pub const OUTPUT_VERSION: u32 = 4;

/// Bind one global the locker uses (from the initial list or a later
/// `global` event).
pub fn bind_global(
    app: &mut App,
    registry: &wl_registry::WlRegistry,
    name: u32,
    interface: &str,
    version: u32,
) {
    let qh = app.qh.clone();
    match interface {
        "wl_compositor" if app.compositor.is_none() => {
            app.compositor = Some(registry.bind(name, version.min(6), &qh, ()));
        }
        "wl_subcompositor" if app.subcompositor.is_none() => {
            app.subcompositor = Some(registry.bind(name, 1, &qh, ()));
        }
        "wl_shm" if app.shm.is_none() => {
            app.shm = Some(registry.bind(name, 1, &qh, ()));
        }
        "ext_session_lock_manager_v1" if app.manager.is_none() => {
            app.manager = Some(registry.bind(name, 1, &qh, ()));
        }
        "wp_presentation" if app.presentation.is_none() => {
            app.presentation = Some(registry.bind(name, 1, &qh, ()));
        }
        "zwlr_output_power_manager_v1" if app.output_power.is_none() => {
            app.output_power = Some(registry.bind(name, 1, &qh, ()));
            app.watch_all_power();
        }
        "wl_seat" if app.seat.is_none() => {
            if let Some(bound) = scootui::keyboard::negotiate_version(version) {
                app.seat = Some(registry.bind(name, bound, &qh, ()));
            }
        }
        "wl_output" => {
            let output: wl_output::WlOutput =
                registry.bind(name, version.min(OUTPUT_VERSION), &qh, name);
            app.add_output(name, output);
        }
        _ => {}
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for App {
    fn event(
        app: &mut App,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        match event {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } => bind_global(app, registry, name, &interface, version),
            wl_registry::Event::GlobalRemove { name } => app.remove_output(name),
            _ => {}
        }
    }
}

macro_rules! ignore {
    ($object:ty, $data:ty) => {
        impl Dispatch<$object, $data> for App {
            fn event(
                _: &mut App,
                _: &$object,
                _: <$object as Proxy>::Event,
                _: &$data,
                _: &Connection,
                _: &QueueHandle<App>,
            ) {
            }
        }
    };
}

ignore!(wl_compositor::WlCompositor, ());
ignore!(wl_subcompositor::WlSubcompositor, ());
ignore!(wl_subsurface::WlSubsurface, u32);
ignore!(wl_shm::WlShm, ());
ignore!(wl_shm_pool::WlShmPool, ());
ignore!(ext_session_lock_manager_v1::ExtSessionLockManagerV1, ());
ignore!(zwlr_output_power_manager_v1::ZwlrOutputPowerManagerV1, ());

impl Dispatch<zwlr_output_power_v1::ZwlrOutputPowerV1, u32> for App {
    fn event(
        app: &mut App,
        power: &zwlr_output_power_v1::ZwlrOutputPowerV1,
        event: zwlr_output_power_v1::Event,
        global: &u32,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        match event {
            zwlr_output_power_v1::Event::Mode { mode } => {
                // An unknown mode is not "off": only `off` hides a panel.
                let off = matches!(mode, WEnum::Value(zwlr_output_power_v1::Mode::Off));
                app.set_lit(*global, !off);
            }
            zwlr_output_power_v1::Event::Failed => {
                // The object is dead (the output went, or its power cannot
                // be read): forget it, and nothing says the panel is off.
                power.destroy();
                if let Some(output) = app.output_mut(*global) {
                    output.power = None;
                }
                app.set_lit(*global, true);
            }
            _ => {}
        }
    }
}
// `clock_id` only: the ready signal needs "presented", not when.
ignore!(wp_presentation::WpPresentation, ());

impl Dispatch<wp_presentation_feedback::WpPresentationFeedback, u32> for App {
    fn event(
        app: &mut App,
        _: &wp_presentation_feedback::WpPresentationFeedback,
        event: wp_presentation_feedback::Event,
        global: &u32,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        // `presented` and `discarded` each end the feedback object (the
        // compositor destroys it); `sync_output` carries nothing needed.
        if let wp_presentation_feedback::Event::Presented { .. } = event
            && let Some(lock) = app.output_mut(*global).and_then(|o| o.lock.as_mut())
        {
            lock.shown = true;
        }
    }
}

impl Dispatch<wl_output::WlOutput, u32> for App {
    fn event(
        app: &mut App,
        _: &wl_output::WlOutput,
        event: wl_output::Event,
        global: &u32,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        let Some(output) = app.output_mut(*global) else {
            return;
        };
        match event {
            wl_output::Event::Name { name } => {
                // A name that changes (or arrives after the first frame)
                // may pick another backdrop picture.
                if output.name.as_deref() != Some(name.as_str()) {
                    output.name = Some(name.chars().take(crate::cli::OUTPUT_NAME_MAX).collect());
                    if let Some(lock) = output.lock.as_mut() {
                        lock.invalidate();
                    }
                    // `--output NAME` may move the card to (or off) it.
                    if app.start_output.is_some() {
                        app.dirty_card();
                    }
                }
            }
            wl_output::Event::Scale { factor } => output.scale = factor.clamp(1, 8),
            _ => {}
        }
    }
}

impl Dispatch<ext_session_lock_v1::ExtSessionLockV1, ()> for App {
    fn event(
        app: &mut App,
        _: &ext_session_lock_v1::ExtSessionLockV1,
        event: ext_session_lock_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        match event {
            ext_session_lock_v1::Event::Locked => app.locked(),
            ext_session_lock_v1::Event::Finished => app.finished(),
            _ => {}
        }
    }
}

impl Dispatch<ext_session_lock_surface_v1::ExtSessionLockSurfaceV1, u32> for App {
    fn event(
        app: &mut App,
        _: &ext_session_lock_surface_v1::ExtSessionLockSurfaceV1,
        event: ext_session_lock_surface_v1::Event,
        global: &u32,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        if let ext_session_lock_surface_v1::Event::Configure {
            serial,
            width,
            height,
        } = event
        {
            if let Some(lock) = app.output_mut(*global).and_then(|o| o.lock.as_mut()) {
                lock.configure(serial, width, height);
            }
            // A first configure may make this the card's output.
            app.dirty_card();
        }
    }
}

impl Dispatch<wl_surface::WlSurface, u32> for App {
    fn event(
        app: &mut App,
        surface: &wl_surface::WlSurface,
        event: wl_surface::Event,
        global: &u32,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        // The bands' surfaces share the output's user data: only the lock
        // surface's own preferred scale counts (a band's could be stale
        // on a compositor that scores each surface on its own).
        if let wl_surface::Event::PreferredBufferScale { factor } = event
            && let Some(lock) = app.output_mut(*global).and_then(|o| o.lock.as_mut())
            && &lock.surface == surface
        {
            lock.prefer_scale(factor);
        }
    }
}

impl Dispatch<wl_callback::WlCallback, u32> for App {
    fn event(
        app: &mut App,
        _: &wl_callback::WlCallback,
        event: wl_callback::Event,
        global: &u32,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        let presentation = app.presentation.is_some();
        if let wl_callback::Event::Done { .. } = event
            && let Some(lock) = app.output_mut(*global).and_then(|o| o.lock.as_mut())
        {
            lock.frame_pending = false;
            // Without `wp_presentation`, the frame callback is the best
            // word a compositor gives that the frame was shown.
            if !presentation {
                lock.shown = true;
            }
        }
    }
}

impl Dispatch<wl_buffer::WlBuffer, u32> for App {
    fn event(
        app: &mut App,
        buffer: &wl_buffer::WlBuffer,
        event: wl_buffer::Event,
        global: &u32,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        if let wl_buffer::Event::Release = event
            && let Some(lock) = app.output_mut(*global).and_then(|o| o.lock.as_mut())
        {
            lock.released(buffer);
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for App {
    fn event(
        app: &mut App,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<App>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(caps),
        } = event
        {
            let has = caps.contains(wl_seat::Capability::Keyboard);
            match (has, app.keyboard.take()) {
                (true, None) => app.keyboard = Some(seat.get_keyboard(qh, ())),
                (true, Some(keyboard)) => app.keyboard = Some(keyboard),
                (false, Some(keyboard)) => {
                    if keyboard.version() >= 3 {
                        keyboard.release();
                    }
                }
                (false, None) => {}
            }
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for App {
    fn event(
        app: &mut App,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        if let wl_keyboard::Event::Enter { surface, .. } = &event {
            app.focus_surface(surface);
        }
        app.key_event(event);
    }
}
