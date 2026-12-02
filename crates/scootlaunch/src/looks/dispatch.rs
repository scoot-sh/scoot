//! The picker's Wayland events.

use scoot_rt::print::warn;
use scootui::keyboard::{MIN_TEXT_BYTES, dispatch_keyboard, negotiate_version};
use wayland_client::protocol::{
    wl_buffer, wl_compositor, wl_keyboard, wl_output, wl_pointer, wl_region, wl_registry, wl_seat,
    wl_shm, wl_shm_pool, wl_surface,
};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum};
use wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1;
use wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_v1::{
    self, WpFractionalScaleV1,
};
use wayland_protocols::wp::viewporter::client::wp_viewport::WpViewport;
use wayland_protocols::wp::viewporter::client::wp_viewporter::WpViewporter;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::ZwlrLayerShellV1;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{
    self, Anchor, ZwlrLayerSurfaceV1,
};

use super::app::{App, Exit, OutputInfo, Phase};
use super::drive;

const BTN_LEFT: u32 = 0x110;
/// Wheel units per column step.
const WHEEL_STEP: f64 = 15.0;

macro_rules! empty_dispatch {
    ($object:ty) => {
        impl Dispatch<$object, ()> for App {
            fn event(
                _: &mut App,
                _: &$object,
                _: <$object as Proxy>::Event,
                _: &(),
                _: &Connection,
                _: &QueueHandle<App>,
            ) {
            }
        }
    };
}

empty_dispatch!(wl_compositor::WlCompositor);
empty_dispatch!(wl_shm::WlShm);
empty_dispatch!(wl_shm_pool::WlShmPool);
empty_dispatch!(wl_region::WlRegion);
empty_dispatch!(WpViewport);
empty_dispatch!(WpViewporter);
empty_dispatch!(WpFractionalScaleManagerV1);
empty_dispatch!(ZwlrLayerShellV1);

impl Dispatch<wl_registry::WlRegistry, ()> for App {
    fn event(
        app: &mut App,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<App>,
    ) {
        match event {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } => match interface.as_str() {
                "wl_compositor" => {
                    app.compositor = Some(registry.bind(name, 6.min(version), qh, ()))
                }
                "wl_shm" => app.shm = Some(registry.bind(name, 1.min(version), qh, ())),
                "wl_output" => {
                    let proxy: wl_output::WlOutput = registry.bind(name, 4.min(version), qh, ());
                    app.scales.bound(proxy.clone());
                    app.outputs.push(OutputInfo {
                        proxy,
                        name: None,
                        mode: None,
                        swap: false,
                    });
                }
                "wl_seat" => {
                    if let Some(bound) = negotiate_version(version) {
                        app.seat_proxy = Some(registry.bind(name, bound, qh, ()));
                    }
                }
                "zwlr_layer_shell_v1" => {
                    app.layer_shell = Some(registry.bind(name, 4.min(version), qh, ()))
                }
                "wp_viewporter" => {
                    app.viewporter = Some(registry.bind(name, 1.min(version), qh, ()))
                }
                "wp_fractional_scale_manager_v1" => {
                    app.fractional = Some(registry.bind(name, 1.min(version), qh, ()))
                }
                _ => {}
            },
            wl_registry::Event::GlobalRemove { .. } => {}
            _ => {}
        }
    }
}

impl Dispatch<wl_output::WlOutput, ()> for App {
    fn event(
        app: &mut App,
        output: &wl_output::WlOutput,
        event: wl_output::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        let Some(info) = app.outputs.iter_mut().find(|o| &o.proxy == output) else {
            return;
        };
        match event {
            wl_output::Event::Name { name } => {
                // The lock index's grammar: no tab, newline or control byte.
                if !name.is_empty() && name.len() <= 255 && !name.chars().any(char::is_control) {
                    info.name = Some(name);
                }
            }
            wl_output::Event::Mode {
                flags,
                width,
                height,
                ..
            } => {
                if let WEnum::Value(flags) = flags
                    && flags.contains(wl_output::Mode::Current)
                {
                    info.mode = Some((width, height));
                }
            }
            wl_output::Event::Geometry { transform, .. } => {
                info.swap = matches!(
                    transform,
                    WEnum::Value(
                        wl_output::Transform::_90
                            | wl_output::Transform::_270
                            | wl_output::Transform::Flipped90
                            | wl_output::Transform::Flipped270
                    )
                );
            }
            wl_output::Event::Scale { factor } => {
                app.scales.set_scale(output, factor);
                rescale_to(app, app.scales.current());
            }
            _ => {}
        }
    }
}

fn rescale(app: &mut App, change: impl FnOnce(&mut scootui::surfaces::Demand)) {
    let before = app.demand.scale();
    change(&mut app.demand);
    if app.demand.scale() != before {
        app.dirty = true;
        app.shadow = None;
        app.painter.backdrop_key = None;
    }
}

fn rescale_to(app: &mut App, factor: Option<i32>) {
    if let Some(factor) = factor {
        rescale(app, |demand| demand.set_output_scale(factor));
    }
}

impl Dispatch<wl_surface::WlSurface, ()> for App {
    fn event(
        app: &mut App,
        surface: &wl_surface::WlSurface,
        event: wl_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        if app.live.as_ref().map(|live| live.surface()) != Some(surface) {
            return;
        }
        match event {
            wl_surface::Event::PreferredBufferScale { factor } => {
                rescale(app, |demand| demand.prefer_buffer_scale(factor));
            }
            wl_surface::Event::Enter { output } => {
                app.scales.enter(&output);
                let changed = app.entered.as_ref() != Some(&output);
                app.entered = Some(output);
                rescale_to(app, app.scales.current());
                if changed {
                    // Its shape and its lock picture may differ.
                    app.picture_sig = None;
                    app.picture = None;
                    app.painter.backdrop_key = None;
                    app.dirty = true;
                    app.watch_dirty = true;
                }
            }
            wl_surface::Event::Leave { output } => {
                app.scales.leave(&output);
                rescale_to(app, app.scales.current());
            }
            _ => {}
        }
    }
}

impl Dispatch<WpFractionalScaleV1, ()> for App {
    fn event(
        app: &mut App,
        fractional: &WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        let wp_fractional_scale_v1::Event::PreferredScale { scale } = event else {
            return;
        };
        if app.live.as_ref().and_then(|live| live.fractional()) == Some(fractional) {
            rescale(app, |demand| demand.prefer_fractional(scale));
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for App {
    fn event(
        app: &mut App,
        _: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<App>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(caps),
        } = event
        {
            let Some(seat) = app.seat_proxy.as_ref() else {
                return;
            };
            if caps.contains(wl_seat::Capability::Keyboard) && app.keyboard.is_none() {
                app.keyboard = Some(seat.get_keyboard(qh, ()));
            }
            if caps.contains(wl_seat::Capability::Pointer) && app.pointer.is_none() {
                app.pointer = Some(seat.get_pointer(qh, ()));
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
        match &event {
            wl_keyboard::Event::Modifiers { mods_depressed, .. } => app.mods = *mods_depressed,
            wl_keyboard::Event::Enter { .. } | wl_keyboard::Event::Leave { .. } => {
                app.pressed.clear();
                app.watch_dirty = true;
            }
            _ => {}
        }
        let focused_before = app.seat.has_focus();
        let mut text = [0u8; MIN_TEXT_BYTES];
        match dispatch_keyboard(&mut app.seat, event, &mut text) {
            Ok(output) => {
                // A keyboard leave with the pointer outside the pane is an
                // outside click: cancel. A leave with the pointer over it
                // (a locker taking the keyboard) waits for focus.
                if !app.seat.has_focus() && focused_before && !app.pointer_in {
                    app.exit.get_or_insert(Exit::Cancel);
                    return;
                }
                let Some(output) = output else {
                    return;
                };
                let decoded = core::str::from_utf8(&text[..output.text_len]).unwrap_or("");
                if output.repeat {
                    drive::press(app, output.keysym, decoded);
                    return;
                }
                if output.text_len > 0 {
                    if !app.pressed.contains(&output.keysym) && app.pressed.len() < 32 {
                        app.pressed.push(output.keysym);
                    }
                    drive::press(app, output.keysym, decoded);
                    return;
                }
                // No text: a navigation press, or any key's release.
                if let Some(at) = app.pressed.iter().position(|held| *held == output.keysym) {
                    app.pressed.swap_remove(at);
                } else {
                    if app.pressed.len() < 32 {
                        app.pressed.push(output.keysym);
                    }
                    drive::press(app, output.keysym, decoded);
                }
            }
            Err(error) => {
                warn(format_args!(
                    "scootlaunch: the keymap refuses to load: {error}"
                ));
                app.exit = Some(Exit::Failed);
            }
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for App {
    fn event(
        app: &mut App,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        match event {
            wl_pointer::Event::Enter {
                surface,
                surface_x,
                surface_y,
                ..
            } => {
                app.pointer_in = app
                    .live
                    .as_ref()
                    .is_some_and(|live| live.surface() == &surface);
                app.pointer_at = (surface_x, surface_y);
            }
            wl_pointer::Event::Leave { .. } => app.pointer_in = false,
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => app.pointer_at = (surface_x, surface_y),
            wl_pointer::Event::Button { button, state, .. } => {
                if button != BTN_LEFT
                    || !matches!(state, WEnum::Value(wl_pointer::ButtonState::Pressed))
                {
                    return;
                }
                click(app);
            }
            wl_pointer::Event::Axis { value, .. } => {
                app.wheel += value;
                while app.wheel.abs() >= WHEEL_STEP {
                    let step = if app.wheel > 0.0 { 1 } else { -1 };
                    app.wheel -= f64::from(step) * WHEEL_STEP;
                    if app.model.move_look(step) {
                        app.focus_moved();
                    }
                }
            }
            _ => {}
        }
    }
}

/// A click on the pane: a column focuses its look (and a row its
/// wallpaper); a click on the focused column's own area keeps it.
fn click(app: &mut App) {
    let Some(g) = app.geometry else {
        return;
    };
    let x = app.pointer_at.0 - f64::from(scootui::surface::GAP);
    let y = app.pointer_at.1;
    if x < 0.0 || y < 0.0 {
        return;
    }
    let shown = app.model.shown().len();
    let focus = app.model.focus().unwrap_or(0);
    let Some((column, row)) = g.hit(x as u32, y as u32, shown, focus) else {
        return;
    };
    let model = &mut app.model;
    if column != focus {
        model.move_look(column as i32 - focus as i32);
        if let Some(k) = row {
            model.move_wall(k as i32);
        }
        app.focus_moved();
        return;
    }
    match row {
        Some(k) if k != model.wall() => {
            model.move_wall(k as i32 - model.wall() as i32);
            app.focus_moved();
        }
        _ => app.exit = Some(Exit::Keep),
    }
}

impl Dispatch<wl_buffer::WlBuffer, ()> for App {
    fn event(
        app: &mut App,
        buffer: &wl_buffer::WlBuffer,
        event: wl_buffer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        if let wl_buffer::Event::Release = event {
            app.buffers.released(buffer);
        }
    }
}

impl Dispatch<ZwlrLayerSurfaceV1, ()> for App {
    fn event(
        app: &mut App,
        role: &ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        if app.live.as_ref().map(|live| live.role()) != Some(role) {
            return;
        }
        match event {
            zwlr_layer_surface_v1::Event::Configure {
                serial,
                width,
                height,
            } => {
                if let Some(live) = app.live.as_ref() {
                    live.ack(serial);
                }
                let _ = app.demand.configure(serial, width, height);
                match app.phase {
                    Phase::Probing => {
                        // The free area: now hang from the top at the
                        // pane's height.
                        app.free = Some((width, height));
                        app.configured = Some((width, 0));
                        app.relayout();
                        let want = app.surface_height();
                        if let Some(live) = app.live.as_ref() {
                            live.role()
                                .set_anchor(Anchor::Top | Anchor::Left | Anchor::Right);
                            live.set_margin([scootui::surface::GAP, 0, 0, 0]);
                            live.set_size(0, want);
                            live.surface().commit();
                        }
                        app.asked_height = want;
                        app.phase = Phase::Sizing;
                    }
                    Phase::Sizing | Phase::Ready => {
                        app.configured = Some((width, height));
                        app.phase = Phase::Ready;
                        app.dirty = true;
                        app.watch_dirty = true;
                    }
                }
            }
            zwlr_layer_surface_v1::Event::Closed => {
                app.exit.get_or_insert(Exit::Cancel);
            }
            _ => {}
        }
    }
}
