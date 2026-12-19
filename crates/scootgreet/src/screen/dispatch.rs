//! Wayland events into [`App`], which draws afterwards. User data on
//! everything that belongs to an output is the output's registry name, so a
//! late event for one that has gone finds nothing and is dropped.
//!
//! Bound: `wl_compositor`, `wl_subcompositor`, `wl_shm`, `wl_output`,
//! `wl_seat` (the keyboard, and the pointer for the power buttons),
//! `xdg_wm_base` and, when offered,
//! `wp_presentation`. Never a text-input or input-method protocol: see
//! `scootui::auth_screen::input`.

use wayland_client::globals::GlobalListContents;
use wayland_client::protocol::{
    wl_buffer, wl_callback, wl_compositor, wl_keyboard, wl_output, wl_registry, wl_seat, wl_shm,
    wl_shm_pool, wl_subcompositor, wl_subsurface, wl_surface,
};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::wp::presentation_time::client::{wp_presentation, wp_presentation_feedback};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

use super::app::App;

/// 4 carries the output's name.
const OUTPUT_VERSION: u32 = 4;
const OUTPUT_NAME_MAX: usize = 128;

/// Binds one global this uses, from the first list or a later event.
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
        "xdg_wm_base" if app.wm_base.is_none() => {
            app.wm_base = Some(registry.bind(name, 1, &qh, ()));
        }
        "wp_presentation" if app.presentation.is_none() => {
            app.presentation = Some(registry.bind(name, 1, &qh, ()));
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

// What these say, if anything, changes nothing here.
delegate_noop!(App: ignore wl_compositor::WlCompositor);
delegate_noop!(App: ignore wl_subcompositor::WlSubcompositor);
delegate_noop!(App: ignore wl_subsurface::WlSubsurface);
delegate_noop!(App: ignore wl_shm::WlShm);
delegate_noop!(App: ignore wl_shm_pool::WlShmPool);
delegate_noop!(App: ignore wp_presentation::WpPresentation);

impl Dispatch<xdg_wm_base::XdgWmBase, ()> for App {
    fn event(
        _: &mut App,
        wm_base: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            wm_base.pong(serial);
        }
    }
}

impl Dispatch<xdg_toplevel::XdgToplevel, u32> for App {
    fn event(
        app: &mut App,
        _: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        global: &u32,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        // `close` is not taken: a login screen nobody can close is the point.
        if let xdg_toplevel::Event::Configure { width, height, .. } = event
            && let Some(output) = app.output_mut(*global)
        {
            output.asked = (width, height);
        }
    }
}

impl Dispatch<xdg_surface::XdgSurface, u32> for App {
    fn event(
        app: &mut App,
        _: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        global: &u32,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            app.configure(*global, serial);
        }
    }
}

impl Dispatch<wp_presentation_feedback::WpPresentationFeedback, u32> for App {
    fn event(
        app: &mut App,
        _: &wp_presentation_feedback::WpPresentationFeedback,
        event: wp_presentation_feedback::Event,
        global: &u32,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        if let wp_presentation_feedback::Event::Presented { .. } = event {
            app.shown(*global);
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
                output.name = Some(name.chars().take(OUTPUT_NAME_MAX).collect());
                // The settings may name it for the card.
                app.dirty_card();
            }
            wl_output::Event::Scale { factor } => output.scale = factor.clamp(1, 8),
            wl_output::Event::Mode {
                flags: WEnum::Value(flags),
                width,
                height,
                ..
            } if flags.contains(wl_output::Mode::Current) => output.mode = (width, height),
            _ => {}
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
        // The bands share the window's user data; only its own scale counts.
        if let wl_surface::Event::PreferredBufferScale { factor } = event
            && let Some(screen) = app.screen_mut(*global)
            && &screen.surface == surface
        {
            screen.prefer_scale(factor);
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
        if let wl_callback::Event::Done { .. } = event
            && let Some(screen) = app.screen_mut(*global)
        {
            screen.frame_pending = false;
            // Without `wp_presentation`, the best word there is that the
            // frame was shown.
            if app.presentation.is_none() {
                app.shown(*global);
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
        if let wl_buffer::Event::Release = event {
            if let Some(screen) = app.screen_mut(*global) {
                screen.released(buffer);
            }
            app.power.released(buffer);
            if let Some(row) = app.users_row.as_mut() {
                row.released(buffer);
            }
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
            // The pointer, for the power buttons alone.
            app.power
                .seat_capabilities(seat, caps.contains(wl_seat::Capability::Pointer), qh);
            // A keyboard may come and go: plugged in late, or after a
            // switch to another console.
            match (
                caps.contains(wl_seat::Capability::Keyboard),
                app.keyboard.take(),
            ) {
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
