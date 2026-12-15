//! Pixel tests for rounded window corners (`[appearance] corner_radius`).
//!
//! Every test here drives a real `wayland-client` connection through a real
//! [`State`](crate::compositor::State) with a real headless backend, maps
//! real `wl_shm` windows, renders, and asserts on framebuffer bytes -- never
//! on which enum variant a path chose. Colors are exact-byte values (pure
//! red/green client buffers), except the ring and background, which are
//! sampled from the frame itself: pixman truncates where GLES rounds, so the
//! two renderers disagree by 1 LSB on colors derived from floats (see
//! `site/src/content/docs/scoot/appearance.md`), and hard-coding those bytes would fail one of
//! the two `SCOOT_TEST_RENDERER` runs.
//!
//! Window placement is read from the live arrangement, never hard-coded, so
//! these survive layout default changes that preserve the tiling contract.
//!
//! Like every other live-`State` suite, these need a writable
//! `$XDG_RUNTIME_DIR`.

use std::collections::HashMap;
use std::io::Write;
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{Receiver, Sender};

use scoot_core::{Rect, WindowId};
use wayland_client::protocol::{
    wl_buffer, wl_compositor, wl_registry, wl_shm, wl_shm_pool, wl_surface,
};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1, wp_fractional_scale_v1,
};
use wayland_protocols::wp::viewporter::client::{wp_viewport, wp_viewporter};
use wayland_protocols::xdg::decoration::zv1::client::{
    zxdg_decoration_manager_v1, zxdg_toplevel_decoration_v1,
};
use wayland_protocols::xdg::shell::client::{
    xdg_popup, xdg_positioner, xdg_surface, xdg_toplevel, xdg_wm_base,
};
use wayland_protocols_wlr::layer_shell::v1::client::{zwlr_layer_shell_v1, zwlr_layer_surface_v1};

use crate::compositor::decorations::{Appearance, ring_rects};
use crate::compositor::rounded::mask::{CornerMask, CornerProfile};
use crate::compositor::rounded::{clip_rect, cut_width, physical_radius, ring_layout};
use crate::compositor::test_support::{Harness, assert_pixel, find_color, pixel, wait_for};

mod annulus;
mod committed;
mod csd;
mod damage;
mod glow;
mod inactive_width;
mod margin;
mod shadow;
mod translucent_edge;

/// The framebuffer these tests render into.
const CANVAS: i32 = 400;

/// Pure red, opaque -- what every test window draws.
const WINDOW_BGRA: [u8; 4] = [0x00, 0x00, 0xFF, 0xFF];
/// Pure green, opaque -- the popup color.
const POPUP_BGRA: [u8; 4] = [0x00, 0xFF, 0x00, 0xFF];
/// The self-rounded test client's own corner radius, in logical pixels (see
/// `csd.rs`): past the configured 10, so the client's curve shapes the
/// corner and scoot's clip cuts nothing the client has not already made
/// transparent.
const CLIENT_RADIUS: i32 = 12;
/// Purple, opaque -- the wallpaper color. Distinct from the window, the
/// popup, the ring and the background on purpose.
const WALLPAPER_BGRA: [u8; 4] = [0x80, 0x00, 0x80, 0xFF];

type Fixture = Harness<Step, Ack>;

/// What a test tells its client to do.
#[derive(Debug)]
enum Step {
    /// Map a toplevel drawing a solid `color` buffer sized to whatever the
    /// compositor configures (like a real toolkit). Negotiates
    /// server-side decorations first, the way foot and mpv do.
    Window { color: [u8; 4] },
    /// [`Step::Window`] with an `Xrgb8888` buffer: an opaque client that
    /// sends no alpha channel, as most `wl_shm` clients and Xwayland do.
    OpaqueWindow { color: [u8; 4] },
    /// Map a toplevel that draws `shrink` logical pixels short of what it
    /// was configured to, per axis -- a terminal rounding down to whole
    /// character cells (`foot`'s default `resize-by-cells`), a fixed-size
    /// dialog, an older client. Negotiates server-side decorations like
    /// [`Step::Window`].
    ShortWindow { color: [u8; 4], shrink: (i32, i32) },
    /// Redraw the `window`-th toplevel (by creation order) `shrink` short
    /// of the size it last acked, with no new configure: a client whose
    /// next frame changes how much of its slot it fills.
    Redraw { window: usize, shrink: (i32, i32) },
    /// Map a no-grab popup parented to the first window, sized `w` x `h`,
    /// anchored to grow down-right from the parent's origin -- over the
    /// parent's top-left rounded corner.
    Popup { color: [u8; 4], w: i32, h: i32 },
    /// Map a fullscreen background-layer wallpaper drawing a solid `color`.
    Wallpaper { color: [u8; 4] },
    /// Report whether any toplevel configure so far carried a `tiled_*`
    /// state. This client binds `xdg_wm_base` at version 1, where those
    /// states do not exist.
    SawTiled,
    /// Map a toplevel drawing a full-size buffer whose corners are
    /// transparent past a client-side radius (a libadwaita dialog's shape
    /// made exact): opaque `color` inside, transparent outside. `decorate`
    /// creates a `zxdg_toplevel_decoration_v1` object for it first, the way
    /// an SSD client (foot) does and GTK never does. Plain [`Step::Window`]
    /// and [`Step::ShortWindow`] always negotiate (foot-shaped); only
    /// `SelfRounded { decorate: false }` stays unbound (GTK-shaped).
    SelfRounded { color: [u8; 4], decorate: bool },
    /// A (by default unbound, GTK-shaped) self-rounded toplevel with its own corner
    /// `radius` in logical pixels, drawn at most `max_size` logical pixels
    /// (the configured size when `None`): a client rounder than the
    /// compositor's `corner_radius`, or a window far smaller than its slot.
    SelfRoundedCustom {
        color: [u8; 4],
        radius: i32,
        max_size: Option<(i32, i32)>,
        /// Negotiate server-side decorations first (an SSD client).
        decorate: bool,
    },
    /// Ask `ClientSide` on the mapped window's decoration object (needs a
    /// prior `SelfRounded { decorate: true }`): the `prefer_no_csd = false`
    /// half of the CSD rule.
    RequestClientSide,
    /// Map a toplevel whose buffer is `margin` logical pixels larger than
    /// its `xdg_surface` window geometry on every side, the margin painted
    /// `frame` and the geometry `color` -- Chrome's custom frame (a 1px
    /// square border outside the geometry) made exact. Never negotiates
    /// decorations: Chrome ignores `prefer_no_csd`.
    Framed {
        color: [u8; 4],
        frame: [u8; 4],
        margin: i32,
        /// How the band is quantized into buffer pixels at a fractional
        /// scale: floored (wholly outside the geometry edge) or rounded
        /// (may straddle it).
        band: Band,
    },
    /// Map a no-grab popup parented to the first window that grows up and
    /// left from the window's geometry origin, `size` square: it lies
    /// wholly outside the geometry, in the margin and the layout gap.
    PopupOutside { color: [u8; 4], size: i32 },
    /// Map a toplevel and never commit a buffer to it: the ring path must
    /// draw the hollow ring but no CSD backdrop (a fill under no content
    /// would be a solid colored rect, not corner crescents).
    Uncommitted,
}

/// See [`Step::Framed`].
#[derive(Clone, Copy, Debug)]
enum Band {
    Floor,
    Round,
}

#[derive(Debug)]
enum Ack {
    Done,
    SawTiled(bool),
}

/// Which `xdg_surface` a configure belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SurfaceKind {
    Window(usize),
    Popup,
}

#[derive(Default)]
struct TestClient {
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    wm_base: Option<xdg_wm_base::XdgWmBase>,
    layer_shell: Option<zwlr_layer_shell_v1::ZwlrLayerShellV1>,
    fractional_manager: Option<wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1>,
    viewporter: Option<wp_viewporter::WpViewporter>,
    decoration_manager: Option<zxdg_decoration_manager_v1::ZxdgDecorationManagerV1>,
    /// The mapped window's decoration object, if `SelfRounded` made one.
    decoration: Option<zxdg_toplevel_decoration_v1::ZxdgToplevelDecorationV1>,
    /// `wp_fractional_scale_v1.preferred_scale`, converted from the
    /// protocol's 1/120ths to a plain factor. Fixed for the session, so one
    /// slot is enough no matter how many windows map.
    preferred_scale: Option<f64>,
    popup_serial: Option<u32>,
    /// Per-window configure state by creation order: mapping a second
    /// window re-layouts (and reconfigures) the first, so a single shared
    /// slot would let one window's configure overwrite the other's before
    /// it is acked -- acking that serial on the wrong object is a protocol
    /// error.
    window_serials: Vec<Option<u32>>,
    window_sizes: Vec<Option<(i32, i32)>>,
    layer_size: Option<(u32, u32)>,
    /// Whether any toplevel configure carried a `tiled_*` state.
    saw_tiled: bool,
}

impl Dispatch<wl_registry::WlRegistry, ()> for TestClient {
    fn event(
        client: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        else {
            return;
        };
        if interface == wl_compositor::WlCompositor::interface().name {
            // `damage_buffer` needs v4.
            client.compositor = Some(registry.bind(name, version.min(4), qh, ()));
        } else if interface == wl_shm::WlShm::interface().name {
            client.shm = Some(registry.bind(name, version.min(1), qh, ()));
        } else if interface == xdg_wm_base::XdgWmBase::interface().name {
            client.wm_base = Some(registry.bind(name, version.min(1), qh, ()));
        } else if interface == zwlr_layer_shell_v1::ZwlrLayerShellV1::interface().name {
            client.layer_shell = Some(registry.bind(name, version.min(1), qh, ()));
        } else if interface
            == wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1::interface().name
        {
            client.fractional_manager = Some(registry.bind(name, version.min(1), qh, ()));
        } else if interface == wp_viewporter::WpViewporter::interface().name {
            client.viewporter = Some(registry.bind(name, version.min(1), qh, ()));
        } else if interface == zxdg_decoration_manager_v1::ZxdgDecorationManagerV1::interface().name
        {
            client.decoration_manager = Some(registry.bind(name, version.min(1), qh, ()));
        }
    }
}

impl Dispatch<xdg_wm_base::XdgWmBase, ()> for TestClient {
    fn event(
        _: &mut Self,
        wm_base: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            wm_base.pong(serial);
        }
    }
}

impl Dispatch<xdg_surface::XdgSurface, SurfaceKind> for TestClient {
    fn event(
        client: &mut Self,
        _: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        kind: &SurfaceKind,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            match kind {
                SurfaceKind::Window(index) => {
                    if let Some(slot) = client.window_serials.get_mut(*index) {
                        *slot = Some(serial);
                    }
                }
                SurfaceKind::Popup => client.popup_serial = Some(serial),
            }
        }
    }
}

impl Dispatch<xdg_toplevel::XdgToplevel, SurfaceKind> for TestClient {
    fn event(
        client: &mut Self,
        _: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        kind: &SurfaceKind,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_toplevel::Event::Configure {
            width,
            height,
            ref states,
        } = event
        {
            client.saw_tiled |= states
                .as_chunks::<4>()
                .0
                .iter()
                .map(|bytes| u32::from_ne_bytes(*bytes))
                .any(|state| {
                    [
                        xdg_toplevel::State::TiledLeft,
                        xdg_toplevel::State::TiledRight,
                        xdg_toplevel::State::TiledTop,
                        xdg_toplevel::State::TiledBottom,
                    ]
                    .into_iter()
                    .any(|tiled| state == tiled as u32)
                });
            if width > 0
                && height > 0
                && let SurfaceKind::Window(index) = kind
                && let Some(slot) = client.window_sizes.get_mut(*index)
            {
                *slot = Some((width, height));
            }
        }
    }
}

impl Dispatch<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1, ()> for TestClient {
    fn event(
        client: &mut Self,
        layer: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zwlr_layer_surface_v1::Event::Configure {
            serial,
            width,
            height,
        } = event
        {
            layer.ack_configure(serial);
            if width > 0 && height > 0 {
                client.layer_size = Some((width, height));
            }
        }
    }
}

impl Dispatch<wp_fractional_scale_v1::WpFractionalScaleV1, ()> for TestClient {
    fn event(
        client: &mut Self,
        _: &wp_fractional_scale_v1::WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            // The protocol carries the scale as 1/120ths.
            client.preferred_scale = Some(f64::from(scale) / 120.0);
        }
    }
}

wayland_client::delegate_noop!(TestClient: ignore wl_compositor::WlCompositor);
wayland_client::delegate_noop!(TestClient: ignore zxdg_decoration_manager_v1::ZxdgDecorationManagerV1);
wayland_client::delegate_noop!(TestClient: ignore zxdg_toplevel_decoration_v1::ZxdgToplevelDecorationV1);
wayland_client::delegate_noop!(TestClient: ignore wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1);
wayland_client::delegate_noop!(TestClient: ignore wp_viewporter::WpViewporter);
wayland_client::delegate_noop!(TestClient: ignore wp_viewport::WpViewport);
wayland_client::delegate_noop!(TestClient: ignore wl_shm::WlShm);
wayland_client::delegate_noop!(TestClient: ignore wl_shm_pool::WlShmPool);
wayland_client::delegate_noop!(TestClient: ignore wl_buffer::WlBuffer);
wayland_client::delegate_noop!(TestClient: ignore wl_surface::WlSurface);
wayland_client::delegate_noop!(TestClient: ignore xdg_popup::XdgPopup);
wayland_client::delegate_noop!(TestClient: ignore xdg_positioner::XdgPositioner);
wayland_client::delegate_noop!(TestClient: ignore zwlr_layer_shell_v1::ZwlrLayerShellV1);

/// A `w` x `h` solid-`color` `wl_buffer` in `format` over a real memfd.
fn solid_buffer(
    shm: &wl_shm::WlShm,
    qh: &QueueHandle<TestClient>,
    (w, h): (i32, i32),
    color: [u8; 4],
    format: wl_shm::Format,
) -> wl_buffer::WlBuffer {
    let stride = w * 4;
    let len = (stride * h) as usize;
    let fd = rustix::fs::memfd_create("scoot-rounded-test", rustix::fs::MemfdFlags::CLOEXEC)
        .expect("a memfd");
    let mut file = std::fs::File::from(fd);
    let bytes: Vec<u8> = color.iter().copied().cycle().take(len).collect();
    file.write_all(&bytes).expect("a filled pool file");
    let pool = shm.create_pool(file.as_fd(), len as i32, qh, ());
    let buffer = pool.create_buffer(0, w, h, stride, format, qh, ());
    pool.destroy();
    buffer
}

/// Commits one solid `color` frame `shrink` logical pixels short of `size`
/// per axis, the way a fractional-aware toolkit draws: the viewport
/// destination at the logical size, the buffer at that size times the
/// preferred scale.
#[allow(clippy::too_many_arguments)]
fn draw_short(
    shm: &wl_shm::WlShm,
    qh: &QueueHandle<TestClient>,
    surface: &wl_surface::WlSurface,
    viewport: &wp_viewport::WpViewport,
    preferred: f64,
    size: (i32, i32),
    shrink: (i32, i32),
    (color, format): ([u8; 4], wl_shm::Format),
) {
    let (w, h) = (size.0 - shrink.0, size.1 - shrink.1);
    viewport.set_destination(w, h);
    let (bw, bh) = (
        (f64::from(w) * preferred).round() as i32,
        (f64::from(h) * preferred).round() as i32,
    );
    let buffer = solid_buffer(shm, qh, (bw, bh), color, format);
    surface.attach(Some(&buffer), 0, 0);
    surface.damage_buffer(0, 0, bw, bh);
    surface.commit();
}

/// A `w` x `h` `wl_buffer` with client-side rounded corners: opaque `color`
/// inside `radius`, transparent outside -- a libadwaita dialog's shape made
/// exact. The cut uses [`cut_width`] with the same pixel-center rule the
/// compositor's own staircase uses, so the test's corners are the client's
/// truth, not a copy of the compositor's math to agree with. `radius` is in
/// buffer pixels; the caller scales the logical client radius.
fn rounded_buffer(
    shm: &wl_shm::WlShm,
    qh: &QueueHandle<TestClient>,
    w: i32,
    h: i32,
    radius: i32,
    color: [u8; 4],
) -> wl_buffer::WlBuffer {
    let stride = w * 4;
    let len = (stride * h) as usize;
    let fd = rustix::fs::memfd_create("scoot-csd-test", rustix::fs::MemfdFlags::CLOEXEC)
        .expect("a memfd");
    let mut file = std::fs::File::from(fd);
    let mut bytes = Vec::with_capacity(len);
    for y in 0..h {
        let row = y.min(h - 1 - y);
        let cut = if radius > 0 && row < radius {
            cut_width(radius, row)
        } else {
            0
        };
        for x in 0..w {
            if cut <= x && x < w - cut {
                bytes.extend_from_slice(&color);
            } else {
                bytes.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    file.write_all(&bytes).expect("a filled pool file");
    let pool = shm.create_pool(file.as_fd(), len as i32, qh, ());
    let buffer = pool.create_buffer(0, w, h, stride, wl_shm::Format::Argb8888, qh, ());
    pool.destroy();
    buffer
}

/// Commits one full-`size` frame with client-side rounded corners (see
/// [`rounded_buffer`]), through the same viewport path [`draw_short`] uses.
/// The client's radius is logical, like the size: both scale into the
/// buffer.
#[allow(clippy::too_many_arguments)]
fn draw_rounded(
    shm: &wl_shm::WlShm,
    qh: &QueueHandle<TestClient>,
    surface: &wl_surface::WlSurface,
    viewport: &wp_viewport::WpViewport,
    preferred: f64,
    size: (i32, i32),
    client_radius: i32,
    color: [u8; 4],
) {
    viewport.set_destination(size.0, size.1);
    let (bw, bh) = (
        (f64::from(size.0) * preferred).round() as i32,
        (f64::from(size.1) * preferred).round() as i32,
    );
    let radius = (f64::from(client_radius) * preferred).round() as i32;
    let buffer = rounded_buffer(shm, qh, bw, bh, radius, color);
    surface.attach(Some(&buffer), 0, 0);
    surface.damage_buffer(0, 0, bw, bh);
    surface.commit();
}

/// Commits one frame whose buffer is `margin` logical pixels larger than the
/// `size` window geometry on every side: `frame` over the margin band,
/// `color` inside it. The geometry is what the compositor lays out; the band
/// is what a client's CSD draws outside it. Same viewport path as
/// [`draw_short`]; the band is `margin` scaled and floored into buffer pixels.
#[allow(clippy::too_many_arguments)]
fn draw_framed(
    shm: &wl_shm::WlShm,
    qh: &QueueHandle<TestClient>,
    surface: &wl_surface::WlSurface,
    viewport: &wp_viewport::WpViewport,
    preferred: f64,
    size: (i32, i32),
    margin: i32,
    band: Band,
    frame: [u8; 4],
    color: [u8; 4],
) {
    let (w, h) = (size.0 + 2 * margin, size.1 + 2 * margin);
    viewport.set_destination(w, h);
    let (bw, bh) = (
        (f64::from(w) * preferred).round() as i32,
        (f64::from(h) * preferred).round() as i32,
    );
    // Floored, not rounded: at a fractional scale the geometry edge falls
    // between two buffer pixels, and a toolkit draws its frame in whole
    // buffer pixels wholly outside it. The compositor rounds the edge to the
    // nearest physical pixel, so a frame band reaching past the floor would
    // straddle the edge and no clip on whole pixels could separate it.
    let band = match band {
        Band::Floor => (f64::from(margin) * preferred).floor(),
        Band::Round => (f64::from(margin) * preferred).round(),
    } as i32;
    let stride = bw * 4;
    let len = (stride * bh) as usize;
    let fd = rustix::fs::memfd_create("scoot-framed-test", rustix::fs::MemfdFlags::CLOEXEC)
        .expect("a memfd");
    let mut file = std::fs::File::from(fd);
    let mut bytes = Vec::with_capacity(len);
    for y in 0..bh {
        for x in 0..bw {
            let inside = x >= band && x < bw - band && y >= band && y < bh - band;
            bytes.extend_from_slice(if inside { &color } else { &frame });
        }
    }
    file.write_all(&bytes).expect("a filled pool file");
    let pool = shm.create_pool(file.as_fd(), len as i32, qh, ());
    let buffer = pool.create_buffer(0, bw, bh, stride, wl_shm::Format::Argb8888, qh, ());
    pool.destroy();
    surface.attach(Some(&buffer), 0, 0);
    surface.damage_buffer(0, 0, bw, bh);
    surface.commit();
}

fn run_client(stream: UnixStream, steps: Receiver<Step>, acks: Sender<Ack>) -> Result<(), String> {
    let conn = Connection::from_socket(stream).map_err(|e| e.to_string())?;
    let mut queue = conn.new_event_queue();
    let qh = queue.handle();
    let mut client = TestClient::default();
    conn.display().get_registry(&qh, ());
    queue.roundtrip(&mut client).map_err(|e| e.to_string())?;

    let compositor = client.compositor.clone().ok_or("no wl_compositor")?;
    let shm = client.shm.clone().ok_or("no wl_shm")?;
    let wm_base = client.wm_base.clone().ok_or("no xdg_wm_base")?;
    let layer_shell = client.layer_shell.clone();
    let fractional_manager = client
        .fractional_manager
        .clone()
        .ok_or("no wp_fractional_scale_manager_v1")?;
    let viewporter = client.viewporter.clone().ok_or("no wp_viewporter")?;
    // Held so every mapped surface stays alive for the run.
    let mut surfaces: Vec<wl_surface::WlSurface> = Vec::new();
    // Per toplevel, by creation order: what `Step::Redraw` needs to commit
    // a new frame -- the surface, its viewport and the size it acked.
    #[allow(clippy::type_complexity)]
    let mut toplevels: Vec<(
        wl_surface::WlSurface,
        wp_viewport::WpViewport,
        (i32, i32),
        wl_shm::Format,
    )> = Vec::new();
    let mut roles: Vec<xdg_surface::XdgSurface> = Vec::new();
    // The fractional-scale objects and viewports: dropping either could
    // release surface state the compositor still reads, so they live as
    // long as their surface does.
    let mut fractional_scales: Vec<wp_fractional_scale_v1::WpFractionalScaleV1> = Vec::new();
    let mut viewports: Vec<wp_viewport::WpViewport> = Vec::new();
    let mut parent: Option<xdg_surface::XdgSurface> = None;

    while let Ok(step) = steps.recv() {
        match step {
            Step::Window { color }
            | Step::OpaqueWindow { color }
            | Step::ShortWindow { color, .. }
            | Step::Framed { color, .. }
            | Step::SelfRounded { color, .. }
            | Step::SelfRoundedCustom { color, .. } => {
                let shrink = match step {
                    Step::ShortWindow { shrink, .. } => shrink,
                    _ => (0, 0),
                };
                let format = match step {
                    Step::OpaqueWindow { .. } => wl_shm::Format::Xrgb8888,
                    _ => wl_shm::Format::Argb8888,
                };
                // Every mapped toplevel negotiates decorations except the
                // GTK-shaped one: plain windows are foot-shaped (bound), and
                // only `SelfRounded { decorate: false }` stays unbound.
                let decorate = !matches!(
                    step,
                    Step::SelfRounded {
                        decorate: false,
                        ..
                    } | Step::SelfRoundedCustom {
                        decorate: false,
                        ..
                    } | Step::Framed { .. }
                );
                let self_rounded = matches!(
                    step,
                    Step::SelfRounded { .. } | Step::SelfRoundedCustom { .. }
                );
                let index = client.window_serials.len();
                client.window_serials.push(None);
                client.window_sizes.push(None);
                let surface = compositor.create_surface(&qh, ());
                // A modern toolkit speaks fractional scale whenever the
                // globals exist: learn the session's scale first, then size
                // the buffer from it (the `foot`/GTK shape), with the
                // viewport destination at the configured logical size.
                let fractional = fractional_manager.get_fractional_scale(&surface, &qh, ());
                let preferred = wait_for(&mut queue, &mut client, "a preferred scale", |client| {
                    client.preferred_scale
                })?;
                let xdg = wm_base.get_xdg_surface(&surface, &qh, SurfaceKind::Window(index));
                let toplevel = xdg.get_toplevel(&qh, SurfaceKind::Window(index));
                toplevel.set_title("rounded".into());
                if decorate {
                    // An SSD client negotiates decorations before its first
                    // commit; GTK never reaches this call.
                    let manager = client
                        .decoration_manager
                        .clone()
                        .ok_or("no zxdg_decoration_manager_v1")?;
                    client.decoration = Some(manager.get_toplevel_decoration(&toplevel, &qh, ()));
                }
                surface.commit();
                // A real toolkit sizes its buffer to the configure: wait for
                // one carrying a size, so the drawn window matches the
                // placement the assertions are derived from.
                let (w, h) = wait_for(&mut queue, &mut client, "a sized configure", |client| {
                    client.window_sizes[index]
                })?;
                let serial = wait_for(&mut queue, &mut client, "an xdg serial", |client| {
                    client.window_serials[index]
                })?;
                xdg.ack_configure(serial);
                let viewport = viewporter.get_viewport(&surface, &qh, ());
                if let Step::Framed {
                    frame,
                    margin,
                    band,
                    ..
                } = step
                {
                    xdg.set_window_geometry(margin, margin, w, h);
                    draw_framed(
                        &shm,
                        &qh,
                        &surface,
                        &viewport,
                        preferred,
                        (w, h),
                        margin,
                        band,
                        frame,
                        color,
                    );
                } else if self_rounded {
                    let (client_radius, size) = match step {
                        Step::SelfRoundedCustom {
                            radius, max_size, ..
                        } => match max_size {
                            Some((mw, mh)) => (radius, (w.min(mw), h.min(mh))),
                            None => (radius, (w, h)),
                        },
                        _ => (CLIENT_RADIUS, (w, h)),
                    };
                    draw_rounded(
                        &shm,
                        &qh,
                        &surface,
                        &viewport,
                        preferred,
                        size,
                        client_radius,
                        color,
                    );
                } else {
                    draw_short(
                        &shm,
                        &qh,
                        &surface,
                        &viewport,
                        preferred,
                        (w, h),
                        shrink,
                        (color, format),
                    );
                }
                queue.roundtrip(&mut client).map_err(|e| e.to_string())?;
                toplevels.push((surface.clone(), viewport.clone(), (w, h), format));
                parent = Some(xdg.clone());
                roles.push(xdg);
                surfaces.push(surface);
                fractional_scales.push(fractional);
                viewports.push(viewport);
                acks.send(Ack::Done).map_err(|e| e.to_string())?;
            }
            Step::Redraw { window, shrink } => {
                let (surface, viewport, size, format) =
                    toplevels.get(window).ok_or("no such toplevel")?;
                let preferred = client.preferred_scale.ok_or("no preferred scale")?;
                draw_short(
                    &shm,
                    &qh,
                    surface,
                    viewport,
                    preferred,
                    *size,
                    shrink,
                    (WINDOW_BGRA, *format),
                );
                queue.roundtrip(&mut client).map_err(|e| e.to_string())?;
                acks.send(Ack::Done).map_err(|e| e.to_string())?;
            }
            Step::SawTiled => {
                queue.roundtrip(&mut client).map_err(|e| e.to_string())?;
                acks.send(Ack::SawTiled(client.saw_tiled))
                    .map_err(|e| e.to_string())?;
            }
            Step::RequestClientSide => {
                let decoration = client.decoration.clone().ok_or("no decoration object")?;
                decoration.set_mode(zxdg_toplevel_decoration_v1::Mode::ClientSide);
                queue.roundtrip(&mut client).map_err(|e| e.to_string())?;
                acks.send(Ack::Done).map_err(|e| e.to_string())?;
            }
            Step::Uncommitted => {
                let index = client.window_serials.len();
                client.window_serials.push(None);
                client.window_sizes.push(None);
                let surface = compositor.create_surface(&qh, ());
                let xdg = wm_base.get_xdg_surface(&surface, &qh, SurfaceKind::Window(index));
                let toplevel = xdg.get_toplevel(&qh, SurfaceKind::Window(index));
                toplevel.set_title("rounded".into());
                // No buffer, ever: the window exists (the compositor
                // registered it at `get_toplevel`) but has drawn nothing.
                // Surface, role and toplevel stay alive on the client so the
                // window is not a disconnect cleanup.
                queue.roundtrip(&mut client).map_err(|e| e.to_string())?;
                surfaces.push(surface);
                roles.push(xdg);
                acks.send(Ack::Done).map_err(|e| e.to_string())?;
            }
            Step::PopupOutside { color, size } => {
                let parent = parent.clone().ok_or("no parent window")?;
                let surface = compositor.create_surface(&qh, ());
                let xdg = wm_base.get_xdg_surface(&surface, &qh, SurfaceKind::Popup);
                let positioner = wm_base.create_positioner(&qh, ());
                positioner.set_size(size, size);
                positioner.set_anchor_rect(0, 0, 1, 1);
                positioner.set_anchor(xdg_positioner::Anchor::TopLeft);
                positioner.set_gravity(xdg_positioner::Gravity::TopLeft);
                let popup = xdg.get_popup(Some(&parent), &positioner, &qh, ());
                drop(positioner);
                drop(popup);
                surface.commit();
                let serial = wait_for(&mut queue, &mut client, "a popup configure", |client| {
                    client.popup_serial
                })?;
                xdg.ack_configure(serial);
                let buffer = solid_buffer(&shm, &qh, (size, size), color, wl_shm::Format::Argb8888);
                surface.attach(Some(&buffer), 0, 0);
                surface.damage_buffer(0, 0, size, size);
                surface.commit();
                queue.roundtrip(&mut client).map_err(|e| e.to_string())?;
                roles.push(xdg);
                surfaces.push(surface);
                acks.send(Ack::Done).map_err(|e| e.to_string())?;
            }
            Step::Popup { color, w, h } => {
                let parent = parent.clone().ok_or("no parent window")?;
                let surface = compositor.create_surface(&qh, ());
                let xdg = wm_base.get_xdg_surface(&surface, &qh, SurfaceKind::Popup);
                let positioner = wm_base.create_positioner(&qh, ());
                positioner.set_size(w, h);
                positioner.set_anchor_rect(0, 0, 10, 10);
                positioner.set_anchor(xdg_positioner::Anchor::TopLeft);
                positioner.set_gravity(xdg_positioner::Gravity::BottomRight);
                let popup = xdg.get_popup(Some(&parent), &positioner, &qh, ());
                drop(positioner);
                drop(popup);
                surface.commit();
                let serial = wait_for(&mut queue, &mut client, "a popup configure", |client| {
                    client.popup_serial
                })?;
                xdg.ack_configure(serial);
                let buffer = solid_buffer(&shm, &qh, (w, h), color, wl_shm::Format::Argb8888);
                surface.attach(Some(&buffer), 0, 0);
                surface.damage_buffer(0, 0, w, h);
                surface.commit();
                queue.roundtrip(&mut client).map_err(|e| e.to_string())?;
                roles.push(xdg);
                surfaces.push(surface);
                acks.send(Ack::Done).map_err(|e| e.to_string())?;
            }
            Step::Wallpaper { color } => {
                let layer_shell = layer_shell.clone().ok_or("no zwlr_layer_shell_v1")?;
                let surface = compositor.create_surface(&qh, ());
                let layer = layer_shell.get_layer_surface(
                    &surface,
                    None,
                    zwlr_layer_shell_v1::Layer::Background,
                    "rounded-wallpaper".into(),
                    &qh,
                    (),
                );
                layer.set_anchor(
                    zwlr_layer_surface_v1::Anchor::Top
                        | zwlr_layer_surface_v1::Anchor::Bottom
                        | zwlr_layer_surface_v1::Anchor::Left
                        | zwlr_layer_surface_v1::Anchor::Right,
                );
                layer.set_size(CANVAS as u32, CANVAS as u32);
                layer.set_exclusive_zone(0);
                surface.commit();
                let (w, h) = wait_for(&mut queue, &mut client, "a layer configure", |client| {
                    client.layer_size
                })?;
                let buffer = solid_buffer(
                    &shm,
                    &qh,
                    (w as i32, h as i32),
                    color,
                    wl_shm::Format::Argb8888,
                );
                surface.attach(Some(&buffer), 0, 0);
                surface.damage_buffer(0, 0, w as i32, h as i32);
                surface.commit();
                queue.roundtrip(&mut client).map_err(|e| e.to_string())?;
                surfaces.push(surface);
                acks.send(Ack::Done).map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

impl Fixture {
    fn with_radius(radius: i32) -> Self {
        let mut fixture = Harness::headless(
            Appearance {
                corner_radius: radius,
                ..Appearance::default()
            },
            CANVAS,
        );
        fixture.spawn(run_client);
        fixture
    }

    /// The same at an output scale other than 1.0, with an explicit ring
    /// thickness: the ticket's `corner_radius = 10, focus_ring_width = 4`
    /// shape for the fractional-scale separation test below.
    fn with_radius_at_scale(radius: i32, thickness: i32, scale: f64) -> Self {
        let mut fixture = Harness::headless_scaled(
            Appearance {
                corner_radius: radius,
                focus_ring_width: thickness,
                ..Appearance::default()
            },
            CANVAS,
            scale,
        );
        fixture.spawn(run_client);
        fixture
    }

    /// The live arrangement's first (and here only) placement.
    fn placement(&mut self) -> Rect {
        let placements = self.placements();
        assert_eq!(placements.len(), 1, "these tests map exactly one window");
        placements[0]
    }

    /// Every live placement in arrangement order.
    fn placements(&mut self) -> Vec<Rect> {
        self.settle();
        self.state
            .world
            .arrange()
            .placements
            .iter()
            .map(|placement| placement.rect)
            .collect()
    }
}

/// Full-frame color census: how many pixels of each byte value the frame
/// holds.
fn census(pixels: &[u8]) -> HashMap<[u8; 4], usize> {
    let mut counts = HashMap::new();
    for pixel in pixels.as_chunks::<4>().0.iter() {
        *counts.entry(*pixel).or_insert(0) += 1;
    }
    counts
}

/// `corner_radius = 0` renders exactly what the square path always has: one
/// window's-worth of red, four ring bars' worth of ring color, background
/// everywhere else -- pinned as exact counts, so any future change to the
/// default path moves a number here. Rendering twice is byte-identical, so
/// the census pins a stable frame rather than a lucky one.
#[test]
fn radius_zero_renders_the_square_baseline_exactly() {
    let mut fixture = Fixture::with_radius(0);
    fixture.run(Step::Window { color: WINDOW_BGRA });
    let placement = fixture.placement();

    let first = fixture.render();
    let second = fixture.render();
    assert_eq!(first, second, "two renders of a settled frame must agree");

    let bounds = Rect::new(0, 0, CANVAS, CANVAS);
    let bars = ring_rects(placement, Appearance::default().focus_ring_width, bounds);
    let bar_area: i32 = [bars.top, bars.bottom, bars.left, bars.right]
        .into_iter()
        .flatten()
        .map(|rect| rect.w * rect.h)
        .sum();
    // The top bar's middle pixel is ring color for sure (it never touches a
    // window corner or an output edge on this scene).
    let ring_sample = [
        placement.x + placement.w / 2,
        placement.y - Appearance::default().focus_ring_width / 2 - 1,
    ];
    let counts = census(&first);
    let ring_color: [u8; 4] = first[(ring_sample[1] * CANVAS + ring_sample[0]) as usize * 4..][..4]
        .try_into()
        .expect("in bounds");
    assert_eq!(
        counts.get(&WINDOW_BGRA).copied().unwrap_or(0),
        (placement.w * placement.h) as usize,
        "every window pixel must be red"
    );
    assert_eq!(
        counts.get(&ring_color).copied().unwrap_or(0),
        bar_area as usize,
        "every ring-bar pixel must be ring color"
    );
    assert_eq!(
        counts.values().sum::<usize>(),
        (CANVAS * CANVAS) as usize,
        "the census must cover the whole frame"
    );
    assert_eq!(
        counts.len(),
        3,
        "exactly three colors on a square frame: window, ring, background"
    );
}

/// The headline: with `corner_radius = 12`, the window's extreme corner
/// pixels are background, the corner is anti-aliased against the ring, and
/// the ring hugs the rounded shape -- no square remnants on the diagonal,
/// ring on the band, a smooth outer arc. The diagonal is worked in detail;
/// every corner pixel of all four corners is checked against the model by
/// [`assert_ring_hugs_content`].
#[test]
fn rounded_corners_reveal_the_background_and_the_ring_follows() {
    const RADIUS: i32 = 12;
    let mut fixture = Fixture::with_radius(RADIUS);
    fixture.run(Step::Window { color: WINDOW_BGRA });
    let placement = fixture.placement();
    let pixels = fixture.render();

    let bg: [u8; 4] = pixels[0..4].try_into().expect("canvas corner");
    let (x, y, w, h) = (placement.x, placement.y, placement.w, placement.h);
    // The frame corner is background on this scene (the layout insets every
    // window by the gap); everything below measures against it.
    assert_ne!(
        bg, WINDOW_BGRA,
        "the test needs a non-window background sample"
    );
    let thickness = Appearance::default().focus_ring_width;
    let ring = pixel(&pixels, CANVAS, x + w / 2, y - thickness / 2 - 1);
    assert_ne!(
        ring, WINDOW_BGRA,
        "the sampled ring pixel must not be window"
    );
    assert_ne!(ring, bg, "the sampled ring pixel must not be background");

    // Diagonal through the top-left corner's center (the two curves share
    // it: the window's radius 12 around (x + 12, y + 12), the ring's outer
    // radius 15 around the same point). k steps out along the diagonal:
    // k=8 lands inside the window, k=10 on the band (k=9 is the window's
    // anti-aliased edge pixel, about half covered), k=13 past the ring.
    let (cx, cy) = (x + RADIUS, y + RADIUS);
    assert_pixel(&pixels, CANVAS, cx - 10, cy - 10, ring, "on the band");
    assert_pixel(
        &pixels,
        CANVAS,
        cx - 8,
        cy - 8,
        WINDOW_BGRA,
        "inside the window",
    );
    assert_pixel(&pixels, CANVAS, cx - 13, cy - 13, bg, "outside the ring");
    for (px, py) in [
        (x - 3, y - 3),
        (x + w + 2, y - 3),
        (x - 3, y + h + 2),
        (x + w + 2, y + h + 2),
    ] {
        assert_pixel(&pixels, CANVAS, px, py, bg, "no square corner remnant");
    }
    // Anti-aliased, not stepped: the window's edge crosses pixels that are
    // neither ring nor window, and every one of them is a blend of the two.
    let inner = CornerMask::new(RADIUS, CornerProfile::Circular);
    let blended = (0..RADIUS)
        .flat_map(|row| (inner.smooth(row)..inner.full(row)).map(move |col| (col, row)))
        .filter(|&(col, row)| {
            let got = pixel(&pixels, CANVAS, x + col, y + row);
            got != ring && got != WINDOW_BGRA
        })
        .count();
    assert!(
        blended >= RADIUS as usize,
        "only {blended} blended edge pixels"
    );

    assert_ring_hugs_content(&pixels, placement, 1.0, RADIUS, thickness);
}

/// A window with no ring around it (`focus_ring_width = 0`) keeps the
/// pixel-center staircase: nothing known lies outside its corners, so there
/// is nothing to blend toward. Its corner pixels are background, the first
/// pixel inside the staircase is pure window, and the census is the rect
/// minus exactly the four staircases -- no fringe, no blends.
#[test]
fn a_window_with_no_ring_keeps_the_staircase() {
    const RADIUS: i32 = 12;
    let mut fixture = Fixture::with_radius_at_scale(RADIUS, 0, 1.0);
    fixture.run(Step::Window { color: WINDOW_BGRA });
    let placement = fixture.placement();
    let pixels = fixture.render();
    let bg: [u8; 4] = pixels[0..4].try_into().expect("canvas corner");
    let (x, y, w, h) = (placement.x, placement.y, placement.w, placement.h);

    let cut: i32 = (0..RADIUS).map(|row| cut_width(RADIUS, row)).sum();
    let counts = census(&pixels);
    assert_eq!(
        counts.get(&WINDOW_BGRA).copied().unwrap_or(0),
        (w * h - 4 * cut) as usize,
        "the window must draw its rect minus exactly the four staircases"
    );
    assert_eq!(
        counts.len(),
        2,
        "exactly two colors with no ring: window and background"
    );
    for row in 0..RADIUS {
        let cut = cut_width(RADIUS, row);
        for py in [y + row, y + h - 1 - row] {
            if cut > 0 {
                assert_pixel(&pixels, CANVAS, x + cut - 1, py, bg, "cut, left");
                assert_pixel(&pixels, CANVAS, x + w - cut, py, bg, "cut, right");
            }
            assert_pixel(
                &pixels,
                CANVAS,
                x + cut,
                py,
                WINDOW_BGRA,
                "first kept, left",
            );
            assert_pixel(
                &pixels,
                CANVAS,
                x + w - 1 - cut,
                py,
                WINDOW_BGRA,
                "first kept, right",
            );
        }
    }
}

/// `corner_radius = 1` on the staircase path cuts nothing: the corner
/// pixel's center is still inside the unit circle, so the frame is the
/// square baseline. Pins the pixel-center rule end to end rather than just
/// in `cut_width`. With a ring, the same corner pixel is anti-aliased
/// instead: its coverage (about 79%) leaves a little ring blended in, and
/// only that one pixel per corner.
#[test]
fn radius_one_leaves_the_corner_square() {
    let mut fixture = Fixture::with_radius_at_scale(1, 0, 1.0);
    fixture.run(Step::Window { color: WINDOW_BGRA });
    let placement = fixture.placement();
    let pixels = fixture.render();
    assert_pixel(
        &pixels,
        CANVAS,
        placement.x,
        placement.y,
        WINDOW_BGRA,
        "a radius of 1 must not cut the corner pixel",
    );

    let mut fixture = Fixture::with_radius(1);
    fixture.run(Step::Window { color: WINDOW_BGRA });
    let placement = fixture.placement();
    let pixels = fixture.render();
    let (x, y, w, h) = (placement.x, placement.y, placement.w, placement.h);
    let corner = pixel(&pixels, CANVAS, x, y);
    assert_ne!(
        corner, WINDOW_BGRA,
        "a ringed radius 1 blends its corner pixel"
    );
    assert!(
        corner[2] > 0x80,
        "mostly window: the pixel is about 79% covered, got {corner:?}"
    );
    let counts = census(&pixels);
    assert_eq!(
        counts.get(&WINDOW_BGRA).copied().unwrap_or(0),
        (w * h - 4) as usize,
        "exactly one blended pixel per corner"
    );
}

/// A radius past half the window's smaller dimension clamps to a stadium:
/// no panic, no wrap, fully round ends. The extreme corners are background
/// and the middle of each edge is window.
#[test]
fn a_huge_radius_clamps_to_a_stadium() {
    let mut fixture = Fixture::with_radius(10_000);
    fixture.run(Step::Window { color: WINDOW_BGRA });
    let placement = fixture.placement();
    let pixels = fixture.render();
    let bg: [u8; 4] = pixels[0..4].try_into().expect("canvas corner");
    let (x, y, w, h) = (placement.x, placement.y, placement.w, placement.h);
    let effective = (w.min(h) / 2).max(0);
    assert!(effective > 0, "the test needs a non-degenerate window");
    for (px, py, what) in [
        (x, y, "top-left corner of a stadium"),
        (x + w - 1, y, "top-right corner of a stadium"),
        (x, y + h - 1, "bottom-left corner of a stadium"),
        (x + w - 1, y + h - 1, "bottom-right corner of a stadium"),
    ] {
        assert_pixel(&pixels, CANVAS, px, py, bg, what);
    }
    assert_pixel(
        &pixels,
        CANVAS,
        x + w / 2,
        y,
        WINDOW_BGRA,
        "top edge middle survives the clamp",
    );
    assert_pixel(
        &pixels,
        CANVAS,
        x + w / 2,
        y + h / 2,
        WINDOW_BGRA,
        "the middle survives the clamp",
    );
    assert_eq!(
        physical_radius(
            10_000,
            CornerProfile::Circular,
            clip_rect(placement, 1.0),
            1.0
        ),
        effective,
        "physical_radius must clamp before anything draws"
    );
}

/// The separation test for gh #205 ("ring and window content corners do not
/// line up at fractional output scale"): the same fractional-aware client
/// (preferred scale + viewport destination, the `foot`/GTK shape) at scale
/// 1.0, 2.0 and 1.5 with the ticket's `corner_radius = 10,
/// focus_ring_width = 4`. The ticket's hypothesis says the integer scales
/// line up and only 1.5 is wrong (the rounding-route split); if an integer
/// leg fails too, the hypothesis is falsified and the failure -- not a
/// rounding fix -- is what needs explaining.
///
/// What "lines up" means, pinned per scale: the window draws its clip rect
/// minus exactly the four staircases (red census), every corner row's first
/// and last red pixel sits exactly on the staircase the ring's inner edge is
/// painted from, and the pixel just outside each is ring color.
#[test]
fn ring_and_content_align_at_scale_one() {
    check_ring_content_alignment(1.0, 10, 4);
}

#[test]
fn ring_and_content_align_at_scale_two() {
    check_ring_content_alignment(2.0, 10, 4);
}

#[test]
fn ring_and_content_align_at_scale_one_point_five() {
    check_ring_content_alignment(1.5, 10, 4);
}

/// The drift ticket's brute-force shape applied to this fix: the same
/// alignment at the other common fractional scales, not just the ticket's
/// 1.5. One test with a fresh fixture per scale rather than three tests,
/// since these are one assertion at different render targets.
#[test]
fn ring_and_content_align_across_fractional_scales() {
    for scale in [1.25, 1.75, 4.0 / 3.0] {
        check_ring_content_alignment(scale, 10, 4);
    }
}

/// `corner_profile = "continuous"` end to end: the window, its ring and the
/// fringe all follow the superellipse, at the same per-pixel model as the
/// circle (window cut smooth, ring tiling exactly what the window leaves, an
/// anti-aliased concentric outer edge), at integer and fractional scales.
#[test]
fn a_continuous_corner_lines_up_ring_and_content() {
    for scale in [1.0, 1.5, 2.0] {
        let mut fixture = Harness::headless_scaled(
            Appearance {
                corner_radius: 10,
                corner_profile: CornerProfile::Continuous,
                focus_ring_width: 4,
                ..Appearance::default()
            },
            CANVAS,
            scale,
        );
        fixture.spawn(run_client);
        fixture.run(Step::Window { color: WINDOW_BGRA });
        let placement = fixture.placement();
        let pixels = fixture.render();
        assert_ring_hugs_content_in(&pixels, placement, scale, 10, 4, CornerProfile::Continuous);
    }
}

/// The continuous curve is really a different shape, not the circle under
/// another name: it reaches further along each edge (its extent is about
/// 1.5 radii) yet crosses the diagonal at the same place, so at the same
/// `corner_radius` the two frames differ in the corners and nowhere else.
#[test]
fn a_continuous_corner_differs_from_a_circular_one_only_in_the_corners() {
    let frame = |profile| {
        let mut fixture = Harness::headless(
            Appearance {
                corner_radius: 12,
                corner_profile: profile,
                ..Appearance::default()
            },
            CANVAS,
        );
        fixture.spawn(run_client);
        fixture.run(Step::Window { color: WINDOW_BGRA });
        (fixture.placement(), fixture.render())
    };
    let (placement, circular) = frame(CornerProfile::Circular);
    let (_, continuous) = frame(CornerProfile::Continuous);
    assert_ne!(circular, continuous, "the profile must change the frame");
    let extent = physical_radius(
        12,
        CornerProfile::Continuous,
        clip_rect(placement, 1.0),
        1.0,
    );
    assert_eq!(extent, 18, "round(12 * 1.528)");
    let thickness = Appearance::default().focus_ring_width;
    let reach = extent + thickness;
    for y in 0..CANVAS {
        for x in 0..CANVAS {
            if pixel(&circular, CANVAS, x, y) == pixel(&continuous, CANVAS, x, y) {
                continue;
            }
            let near = |edge: i32, at: i32| (at - edge).abs() <= reach;
            let corner = (near(placement.x, x) || near(placement.x + placement.w, x))
                && (near(placement.y, y) || near(placement.y + placement.h, y));
            assert!(corner, "({x}, {y}) differs outside every corner");
        }
    }
}

/// `corner_radius = 1` at scale 1.5 is a physical radius of 2, which cuts
/// exactly the corner pixel per the pixel-center rule -- the scale-1.0 "cuts
/// nothing" pin does not transfer, and this pins what replaces it: the same
/// clip-minus-staircase census and row transitions at a tiny radius.
#[test]
fn radius_one_at_fractional_scale_cuts_one_pixel() {
    check_ring_content_alignment(1.5, 1, 4);
}

/// A radius past half the window's smaller dimension clamps to a stadium at
/// fractional scale too: no panic, no wrap, extreme corners background and
/// edge middles window.
#[test]
fn huge_radius_clamps_to_a_stadium_at_fractional_scale() {
    const SCALE: f64 = 1.5;
    let mut fixture = Fixture::with_radius_at_scale(10_000, 4, SCALE);
    fixture.run(Step::Window { color: WINDOW_BGRA });
    let placement = fixture.placement();
    let pixels = fixture.render();
    let clip = clip_rect(placement, SCALE);
    let (x, y, w, h) = (clip.loc.x, clip.loc.y, clip.size.w, clip.size.h);
    let effective = physical_radius(10_000, CornerProfile::Circular, clip, SCALE);
    assert_eq!(
        effective,
        clip.size.w.min(clip.size.h) / 2,
        "the frame must use the clamped radius"
    );
    assert!(
        cut_width(effective, 0) > 0,
        "the test needs a radius that actually cuts the extreme corner"
    );
    let bg: [u8; 4] = pixels[0..4].try_into().expect("canvas corner");
    for (px, py, what) in [
        (x, y, "top-left corner of a stadium"),
        (x + w - 1, y, "top-right corner of a stadium"),
        (x, y + h - 1, "bottom-left corner of a stadium"),
        (x + w - 1, y + h - 1, "bottom-right corner of a stadium"),
    ] {
        assert_pixel(&pixels, CANVAS, px, py, bg, what);
    }
    assert_pixel(
        &pixels,
        CANVAS,
        x + w / 2,
        y,
        WINDOW_BGRA,
        "top edge middle survives the clamp",
    );
    assert_pixel(
        &pixels,
        CANVAS,
        x + w / 2,
        y + h / 2,
        WINDOW_BGRA,
        "the middle survives the clamp",
    );
}

fn check_ring_content_alignment(scale: f64, configured: i32, thickness: i32) {
    let mut fixture = Fixture::with_radius_at_scale(configured, thickness, scale);
    fixture.run(Step::Window { color: WINDOW_BGRA });
    let placement = fixture.placement();
    let pixels = fixture.render();
    assert_ring_hugs_content(&pixels, placement, scale, configured, thickness);
}

/// Everything "the ring and the content line up" means for one window whose
/// drawn rect (in logical pixels) is `drawn`, on a frame with nothing else in
/// it, under the anti-aliased model (see `rounded/fringe.rs`): the census of
/// pure window pixels, and every pixel of all eight corner squares (the
/// window's four, the ring's outer four) checked against [`corner_model`] --
/// the window cut on its smooth edge with the fringe blending ring over it,
/// the ring paint exactly filling what the window leaves, and the ring's
/// outer edge a concentric anti-aliased arc around the same corner center.
fn assert_ring_hugs_content(
    pixels: &[u8],
    drawn: Rect,
    scale: f64,
    configured: i32,
    thickness: i32,
) {
    assert_ring_hugs_content_in(
        pixels,
        drawn,
        scale,
        configured,
        thickness,
        CornerProfile::Circular,
    );
}

/// [`assert_ring_hugs_content`] for either corner profile.
fn assert_ring_hugs_content_in(
    pixels: &[u8],
    drawn: Rect,
    scale: f64,
    configured: i32,
    thickness: i32,
    profile: CornerProfile,
) {
    let clip = clip_rect(drawn, scale);
    let radius = physical_radius(configured, profile, clip, scale);
    assert!(
        radius > 1,
        "scale {scale}: the test needs a radius that cuts"
    );
    let thickness_phys = (f64::from(thickness) * scale).round() as i32;
    assert!(
        thickness_phys > 0,
        "scale {scale}: the test needs a visible ring band"
    );
    let (x, y, w, h) = (clip.loc.x, clip.loc.y, clip.size.w, clip.size.h);

    let bg: [u8; 4] = pixels[0..4].try_into().expect("canvas corner");
    assert_ne!(
        bg, WINDOW_BGRA,
        "scale {scale}: the test needs a non-window background sample"
    );
    let inner = CornerMask::new(radius, profile);

    // Census: the clip rect minus every corner pixel short of full
    // coverage (those carry some ring). Position-free, so a shifted or
    // resized content rect fails here no matter which corner it hides in.
    let partial: i32 = (0..radius).map(|row| inner.full(row)).sum();
    let counts = census(pixels);
    assert_eq!(
        counts.get(&WINDOW_BGRA).copied().unwrap_or(0),
        (w * h - 4 * partial) as usize,
        "scale {scale}: the window must draw its clip rect pure except where the curve crosses"
    );

    // The ring color, sampled from the top straight run (it never touches a
    // corner on this scene).
    let ring_sample = [x + w / 2, y - thickness_phys / 2 - 1];
    let ring = pixel(pixels, CANVAS, ring_sample[0], ring_sample[1]);
    assert_ne!(
        ring, WINDOW_BGRA,
        "scale {scale}: the sampled ring pixel must not be window"
    );
    assert_ne!(
        ring, bg,
        "scale {scale}: the sampled ring pixel must not be background"
    );
    assert_pixel(
        pixels,
        CANVAS,
        x + w / 2,
        y + h / 2,
        WINDOW_BGRA,
        &format!("scale {scale}: the window middle"),
    );

    assert_corners_match_model(
        pixels,
        drawn,
        scale,
        (radius, thickness),
        profile,
        (ring, bg),
        &format!("scale {scale} {profile:?}"),
    );
}

/// Checks every pixel of a ringed window's eight corner squares (its own
/// four and the ring's outer four) against [`CornerModel`]: `radius` is the
/// window's physical corner extent, `thickness` the logical ring width,
/// `ring` and `bg` the colors sampled from the frame.
fn assert_corners_match_model(
    pixels: &[u8],
    drawn: Rect,
    scale: f64,
    (radius, thickness): (i32, i32),
    profile: CornerProfile,
    (ring, bg): ([u8; 4], [u8; 4]),
    what: &str,
) {
    assert_corners_match_model_blending(
        pixels,
        drawn,
        scale,
        (radius, thickness),
        profile,
        (ring, bg),
        true,
        what,
    );
}

/// [`assert_corners_match_model`] for a window that, under a translucent
/// ring, blends its edge at its coverage when `at_alpha` and takes the
/// smooth cut otherwise (see [`CornerModel::at_alpha`]).
#[allow(clippy::too_many_arguments)]
fn assert_corners_match_model_blending(
    pixels: &[u8],
    drawn: Rect,
    scale: f64,
    (radius, thickness): (i32, i32),
    profile: CornerProfile,
    (ring, bg): ([u8; 4], [u8; 4]),
    at_alpha: bool,
    what: &str,
) {
    let clip = clip_rect(drawn, scale);
    let thickness_phys = (f64::from(thickness) * scale).round() as i32;
    let inner = CornerMask::new(radius, profile);
    let (ring_loc, _, canvas) = ring_layout(drawn, thickness, scale);
    let origin: Point<i32, Physical> = ring_loc.to_i32_round();
    let outer_rect = Rectangle::<i32, Physical>::new(origin, canvas);
    // The ring's outer edge is the window's curve offset by the thickness
    // (the plain larger curve for a circle; see `mask.rs`'s offset section).
    let outer = CornerMask::offset(radius, thickness_phys, profile);
    assert!(
        outer.radius() * 2 <= canvas.h.min(canvas.w),
        "{what}: the test needs a ring whose outer corners do not meet"
    );
    let model = CornerModel {
        clip,
        inner: &inner,
        outer_rect,
        outer: &outer,
        window: WINDOW_BGRA,
        ring,
        bg,
        fringe: true,
        at_alpha,
    };
    for square in corner_squares_of(outer_rect, outer.radius())
        .into_iter()
        .chain(corner_squares_of(clip, radius))
    {
        for py in square.loc.y..square.loc.y + square.size.h {
            for px in square.loc.x..square.loc.x + square.size.w {
                assert_near(pixels, px, py, model.expected(px, py), what);
            }
        }
    }
}

/// The four `side`-square corners of `rect`.
fn corner_squares_of(rect: Rectangle<i32, Physical>, side: i32) -> [Rectangle<i32, Physical>; 4] {
    let (x, y, w, h) = (rect.loc.x, rect.loc.y, rect.size.w, rect.size.h);
    let size = (side, side).into();
    [
        Rectangle::new((x, y).into(), size),
        Rectangle::new((x + w - side, y).into(), size),
        Rectangle::new((x, y + h - side).into(), size),
        Rectangle::new((x + w - side, y + h - side).into(), size),
    ]
}

/// The anti-aliased corner model, written from the design rather than from
/// the paint code: what one output pixel must read near a ringed window's
/// rounded corner, given the window's clip and corner mask, the ring's outer
/// rect and mask, and the three opaque colors involved.
///
/// - Under an opaque ring, the window draws every pixel its smooth cut
///   keeps; the fringe (when there is one) composites the ring at `255 -
///   coverage` over it.
/// - Under a translucent ring, the ring paints under the window's partly
///   covered pixels too, and the window draws each of them at its coverage
///   (in [`EDGE_LEVELS`] steps) over that: `window * coverage + (ring over
///   background) * (1 - coverage)`, whatever the background is.
/// - Everywhere else the ring paints at its outer coverage over the
///   background.
struct CornerModel<'a> {
    clip: Rectangle<i32, Physical>,
    inner: &'a CornerMask,
    outer_rect: Rectangle<i32, Physical>,
    outer: &'a CornerMask,
    window: [u8; 4],
    /// The ring color as premultiplied bytes (translucent rings included).
    ring: [u8; 4],
    bg: [u8; 4],
    /// Whether a window under an opaque ring carries a fringe (it always
    /// does in production; tests of the bare cut turn it off). A
    /// translucent ring never fringes: its window blends instead.
    fringe: bool,
    /// Whether the window can be drawn at a partial alpha. pixman cannot
    /// for a buffer with no alpha channel; under a translucent ring such a
    /// window takes the smooth cut instead: its edge pixels at least half
    /// covered whole, the rest left to the ring over the background.
    at_alpha: bool,
}

impl CornerModel<'_> {
    fn expected(&self, px: i32, py: i32) -> [u8; 4] {
        match corner_local(self.clip, self.inner.radius(), px, py) {
            Some(Some((cx, cy))) if cx >= self.inner.smooth(cy) => {
                let coverage = self.inner.coverage(cx, cy);
                if self.ring[3] < u8::MAX && coverage < u8::MAX {
                    let level = (f64::from(coverage) * f64::from(EDGE_LEVELS) / 255.0).round()
                        / f64::from(EDGE_LEVELS);
                    let level = match self.at_alpha {
                        true => level,
                        false if level >= 0.5 => 1.0,
                        false => 0.0,
                    };
                    mix(self.window, over(self.ring, self.bg), level)
                } else if self.fringe {
                    over(
                        scaled_bytes(self.ring, 255 - self.inner.coverage(cx, cy)),
                        self.window,
                    )
                } else {
                    self.window
                }
            }
            Some(None) => self.window,
            _ => {
                let coverage = match corner_local(self.outer_rect, self.outer.radius(), px, py) {
                    Some(Some((cx, cy))) => self.outer.coverage(cx, cy),
                    Some(None) => 255,
                    None => 0,
                };
                over(scaled_bytes(self.ring, coverage), self.bg)
            }
        }
    }
}

/// Where `(px, py)` sits relative to `rect` rounded by `radius`: `None`
/// outside the rect, `Some(None)` inside but in no corner square, and
/// `Some(Some((x, y)))` the corner-local coordinates (mirrored so `(0, 0)`
/// is the outermost pixel) inside a corner square.
fn corner_local(
    rect: Rectangle<i32, Physical>,
    radius: i32,
    px: i32,
    py: i32,
) -> Option<Option<(i32, i32)>> {
    let (x, y, w, h) = (rect.loc.x, rect.loc.y, rect.size.w, rect.size.h);
    if px < x || py < y || px >= x + w || py >= y + h {
        return None;
    }
    let cx = if px < x + radius {
        Some(px - x)
    } else if px >= x + w - radius {
        Some(x + w - 1 - px)
    } else {
        None
    };
    let cy = if py < y + radius {
        Some(py - y)
    } else if py >= y + h - radius {
        Some(y + h - 1 - py)
    } else {
        None
    };
    Some(cx.zip(cy))
}

/// How many coverage steps a window under a translucent ring is drawn in
/// across its partly covered corner pixels: the design's 64, so a step is
/// at most 2 levels of any channel.
const EDGE_LEVELS: u8 = 64;

/// `a * share + b * (1 - share)`, per channel, rounded: `a` drawn at
/// `share` alpha over opaque `b`.
fn mix(a: [u8; 4], b: [u8; 4], share: f64) -> [u8; 4] {
    let mut out = [0; 4];
    for (i, channel) in out.iter_mut().enumerate() {
        *channel = (f64::from(a[i]) * share + f64::from(b[i]) * (1.0 - share)).round() as u8;
    }
    out
}

/// Premultiplied bytes scaled by `alpha` / 255, rounded.
fn scaled_bytes(pixel: [u8; 4], alpha: u8) -> [u8; 4] {
    pixel.map(|c| ((u32::from(c) * u32::from(alpha) + 127) / 255) as u8)
}

/// Premultiplied source-over of `src` onto opaque `dst`.
fn over(src: [u8; 4], dst: [u8; 4]) -> [u8; 4] {
    let keep = 255 - u32::from(src[3]);
    let mut out = [0; 4];
    for (i, channel) in out.iter_mut().enumerate() {
        *channel = (u32::from(src[i]) + (u32::from(dst[i]) * keep + 127) / 255).min(255) as u8;
    }
    out
}

/// How far a composited channel may land from the model: pixman truncates
/// where GLES rounds, and each of the two layers can contribute one step.
const BLEND_TOLERANCE: u8 = 2;

/// Asserts the frame pixel at `(x, y)` is within [`BLEND_TOLERANCE`] of
/// `expected` on every channel.
fn assert_near(pixels: &[u8], x: i32, y: i32, expected: [u8; 4], what: &str) {
    let got = pixel(pixels, CANVAS, x, y);
    assert!(
        got.iter()
            .zip(expected)
            .all(|(g, e)| g.abs_diff(e) <= BLEND_TOLERANCE),
        "{what}: pixel ({x}, {y}) is {got:?}, the model says {expected:?}"
    );
}

/// A no-grab popup over the parent's rounded corner keeps its own square
/// corners: every corner of the popup's bbox is popup color, while the
/// parent's uncovered rounded corner is background. Locates the popup by
/// color rather than hard-coding the positioner's arithmetic.
#[test]
fn popups_stay_square_over_rounded_corners() {
    const RADIUS: i32 = 12;
    const POPUP_W: i32 = 80;
    const POPUP_H: i32 = 60;
    let mut fixture = Fixture::with_radius(RADIUS);
    fixture.run(Step::Window { color: WINDOW_BGRA });
    fixture.run(Step::Popup {
        color: POPUP_BGRA,
        w: POPUP_W,
        h: POPUP_H,
    });
    let placement = fixture.placement();
    let pixels = fixture.render();

    let mut min_x = CANVAS;
    let mut max_x = 0;
    let mut min_y = CANVAS;
    let mut max_y = 0;
    for y in 0..CANVAS {
        for x in 0..CANVAS {
            let base = (y * CANVAS + x) as usize * 4;
            if pixels[base..base + 4] == POPUP_BGRA {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    assert!(
        find_color(&pixels, CANVAS, POPUP_BGRA).is_some(),
        "the popup must have drawn"
    );
    assert_eq!(max_x - min_x + 1, POPUP_W, "the popup draws its full width");
    assert_eq!(
        max_y - min_y + 1,
        POPUP_H,
        "the popup draws its full height"
    );
    // It really does cover the parent's top-left corner (else the squareness
    // assertions below would be vacuous).
    assert!(
        min_x <= placement.x && min_y <= placement.y,
        "the popup must reach the parent's top-left corner, at ({min_x}, {min_y})"
    );
    // Square: all four popup corners are popup color -- a clipped popup
    // would show background at its own corners.
    for (px, py, what) in [
        (min_x, min_y, "popup top-left stays square"),
        (max_x, min_y, "popup top-right stays square"),
        (min_x, max_y, "popup bottom-left stays square"),
        (max_x, max_y, "popup bottom-right stays square"),
    ] {
        assert_pixel(&pixels, CANVAS, px, py, POPUP_BGRA, what);
    }
    let bg: [u8; 4] = pixels[0..4].try_into().expect("canvas corner");
    assert_pixel(
        &pixels,
        CANVAS,
        placement.x + placement.w - 1,
        placement.y,
        bg,
        "the parent's uncovered corner still rounds under a popup",
    );
}

/// A background-layer wallpaper behind a rounded window shows through the
/// cut corners: the reachable below-window case in a settled layout (only
/// the background layer or the clear color -- tiling keeps settled windows
/// apart, but a surface can transiently overhang its placement mid-move, as
/// the bench's own overhang scene shows, so this relies on no
/// placements-never-overlap claim: the shrunk opaque region composites
/// whatever is genuinely below, repainted through damage, which self-heals
/// rather than going stale). The ring still draws over the wallpaper.
#[test]
fn a_wallpaper_shows_through_rounded_corners() {
    const RADIUS: i32 = 12;
    let mut fixture = Fixture::with_radius(RADIUS);
    fixture.run(Step::Window { color: WINDOW_BGRA });
    fixture.run(Step::Wallpaper {
        color: WALLPAPER_BGRA,
    });
    let placement = fixture.placement();
    let pixels = fixture.render();

    let (x, y, w, h) = (placement.x, placement.y, placement.w, placement.h);
    assert_pixel(
        &pixels,
        CANVAS,
        0,
        0,
        WALLPAPER_BGRA,
        "the frame corner is wallpaper",
    );
    for (px, py, what) in [
        (x, y, "wallpaper through the top-left cut"),
        (x + w - 1, y, "wallpaper through the top-right cut"),
        (x, y + h - 1, "wallpaper through the bottom-left cut"),
        (
            x + w - 1,
            y + h - 1,
            "wallpaper through the bottom-right cut",
        ),
    ] {
        assert_pixel(&pixels, CANVAS, px, py, WALLPAPER_BGRA, what);
    }
    let thickness = Appearance::default().focus_ring_width;
    let ring: [u8; 4] = pixels[((y - thickness / 2 - 1) * CANVAS + x + w / 2) as usize * 4..][..4]
        .try_into()
        .expect("in bounds");
    assert_ne!(
        ring, WALLPAPER_BGRA,
        "the ring must draw over the wallpaper"
    );
    assert_ne!(
        ring, WINDOW_BGRA,
        "the sampled pixel must be ring, not window"
    );
    assert_pixel(
        &pixels,
        CANVAS,
        x + w / 2,
        y - thickness / 2 - 1,
        ring,
        "the top straight run over wallpaper",
    );
    assert_pixel(
        &pixels,
        CANVAS,
        x + w / 2,
        y + h / 2,
        WINDOW_BGRA,
        "the window middle",
    );
}

/// Corners track what is below across frames: render the window alone (its
/// cut corners show the clear color), map a wallpaper behind it, re-render.
/// The corners must now be wallpaper, and the window middle still window.
///
/// Under `--headless`'s always-full redraw this passes even with a stale
/// opaque claim -- pixels come out right when every frame repaints
/// everything -- so this pins the end-to-end behavior while the unit test
/// below pins the opaque half. On a damage-tracked backend this exact
/// sequence is the stale-corner artifact (the tracker trusting a full-rect
/// opaque claim never repaints what is below the cuts), so both stay.
#[test]
fn corners_track_what_is_below_across_frames() {
    const RADIUS: i32 = 12;
    let mut fixture = Fixture::with_radius(RADIUS);
    fixture.run(Step::Window { color: WINDOW_BGRA });
    let placement = fixture.placement();
    let (x, y, w, h) = (placement.x, placement.y, placement.w, placement.h);

    let first = fixture.render();
    let bg: [u8; 4] = first[0..4].try_into().expect("canvas corner");
    assert_pixel(
        &first,
        CANVAS,
        x,
        y,
        bg,
        "the cut corner over the clear color, first frame",
    );

    fixture.run(Step::Wallpaper {
        color: WALLPAPER_BGRA,
    });
    let second = fixture.render();
    for (px, py, what) in [
        (x, y, "wallpaper through the top-left cut, second frame"),
        (
            x + w - 1,
            y,
            "wallpaper through the top-right cut, second frame",
        ),
        (
            x,
            y + h - 1,
            "wallpaper through the bottom-left cut, second frame",
        ),
        (
            x + w - 1,
            y + h - 1,
            "wallpaper through the bottom-right cut, second frame",
        ),
    ] {
        assert_pixel(&second, CANVAS, px, py, WALLPAPER_BGRA, what);
    }
    assert_pixel(
        &second,
        CANVAS,
        x + w / 2,
        y + h / 2,
        WINDOW_BGRA,
        "the window middle, second frame",
    );
}

/// Moving a painted window moves its ring: the strips are cached by
/// size/shape/color, and a reorder keeps all three fixed while the origins
/// move -- so the second render below must reuse the cached buffers at new
/// origins. Pre-fix it reuses the stored origins too, and the top/bottom
/// strips draw stale while the solid side bars (rebuilt from the live rect
/// every frame) move correctly.
#[test]
fn moving_a_painted_window_moves_its_ring() {
    const RADIUS: i32 = 12;
    let mut fixture = Fixture::with_radius(RADIUS);
    fixture.run(Step::Window { color: WINDOW_BGRA });
    fixture.run(Step::Window { color: WINDOW_BGRA });
    let thickness = Appearance::default().focus_ring_width;

    let before = fixture.state.world.arrange();
    assert_eq!(before.placements.len(), 2, "two windows, two columns");
    assert_eq!(
        (before.placements[0].rect.w, before.placements[0].rect.h),
        (before.placements[1].rect.w, before.placements[1].rect.h),
        "the swap must keep both windows' sizes fixed, so the ring cache hits"
    );
    let before_rects: Vec<(scoot_core::WindowId, Rect)> = before
        .placements
        .iter()
        .map(|placement| (placement.id, placement.rect))
        .collect();
    fixture.render(); // paints (and caches) both rings

    // Focus follows the moved column, so its color and both windows' sizes
    // stay fixed.
    let focused = before.focused.expect("a focused window");
    let focused_rect = before
        .placements
        .iter()
        .find(|placement| placement.id == focused)
        .expect("the focused placement")
        .rect;
    let other_rect = before
        .placements
        .iter()
        .find(|placement| placement.id != focused)
        .expect("the other placement")
        .rect;
    let direction = if focused_rect.x < other_rect.x {
        scoot_ipc::Horizontal::Right
    } else {
        scoot_ipc::Horizontal::Left
    };
    let response =
        fixture
            .state
            .handle_request(scoot_ipc::Request::Action(scoot_ipc::Action::MoveColumn {
                direction,
            }));
    assert!(
        matches!(response, scoot_ipc::Response::Ok { .. }),
        "move-column was not served"
    );
    fixture.settle();

    let after = fixture.state.world.arrange();
    assert_eq!(
        after.focused,
        Some(focused),
        "focus follows the moved column"
    );

    let pixels = fixture.render();
    // Solid bars rebuild from the live rect every frame, so the left bar's
    // color is right either way; the top straight run is a cached strip and
    // must match it. A strip drawn at a stale origin would leave the other
    // window's strip or background there.
    let mut moved_any = false;
    for placement in &after.placements {
        let (rect, old) = (
            placement.rect,
            before_rects
                .iter()
                .find(|(id, _)| *id == placement.id)
                .expect("the same window from before the move")
                .1,
        );
        assert_eq!(
            (rect.w, rect.h),
            (old.w, old.h),
            "sizes stay fixed: the ring cache must hit"
        );
        if rect.x == old.x && rect.y == old.y {
            continue;
        }
        moved_any = true;
        let ring = pixel(
            &pixels,
            CANVAS,
            rect.x - thickness / 2 - 1,
            rect.y + rect.h / 2,
        );
        assert_pixel(
            &pixels,
            CANVAS,
            rect.x + rect.w / 2,
            rect.y - thickness / 2 - 1,
            ring,
            "the top run follows its window after a move",
        );
    }
    assert!(moved_any, "the move must actually relocate a window");
}

use super::*;
use smithay::utils::Rectangle;
use smithay::utils::{Logical, Physical, Point, Scale, Size};

#[test]
fn a_zero_config_stays_zero() {
    assert_eq!(effective_radius(0, 800, 600), 0);
}

#[test]
fn a_negative_config_becomes_zero() {
    assert_eq!(effective_radius(-12, 800, 600), 0);
}

#[test]
fn a_small_radius_passes_through() {
    assert_eq!(effective_radius(12, 800, 600), 12);
}

#[test]
fn a_radius_past_half_the_height_clamps_to_it() {
    assert_eq!(effective_radius(400, 800, 600), 300);
}

#[test]
fn a_radius_past_half_the_width_clamps_to_it() {
    assert_eq!(effective_radius(500, 800, 1200), 400);
}

#[test]
fn an_absurd_radius_clamps_rather_than_overflowing() {
    assert_eq!(effective_radius(i32::MAX, 800, 600), 300);
}

#[test]
fn a_zero_size_window_rounds_nothing() {
    assert_eq!(effective_radius(12, 0, 600), 0);
    assert_eq!(effective_radius(12, 800, 0), 0);
    assert_eq!(effective_radius(12, 0, 0), 0);
}

/// The independent oracle: pixel `(px, py)` of the top-left `radius`
/// square draws iff its center is inside the quarter circle around
/// `(radius, radius)`.
fn covers(px: i32, py: i32, radius: i32) -> bool {
    let r = f64::from(radius);
    let dx = f64::from(px) + 0.5 - r;
    let dy = f64::from(py) + 0.5 - r;
    dx * dx + dy * dy <= r * r
}

/// `cut_width` is exactly the per-pixel rule, on every radius that fits
/// in the test's time plus spot larges. There are no on-circle ties to
/// disagree on (see `cut_width`'s doc), so any mismatch here is a formula
/// bug, not float noise.
#[test]
fn cut_width_matches_the_pixel_rule_on_every_small_radius() {
    for radius in 0..=64 {
        for row in 0..radius {
            let cut = cut_width(radius, row);
            let expected = (0..radius)
                .take_while(|px| !covers(*px, row, radius))
                .count() as i32;
            assert_eq!(
                cut, expected,
                "radius {radius} row {row}: formula says {cut}, pixels say {expected}"
            );
            assert!(
                (0..=radius).contains(&cut),
                "radius {radius} row {row}: cut {cut} outside 0..=radius"
            );
        }
    }
}

#[test]
fn cut_width_matches_the_pixel_rule_on_large_radii() {
    for radius in [100, 256, 1000, 4096, 16383] {
        for row in [0, 1, radius / 2, radius - 1] {
            let cut = cut_width(radius, row);
            let expected = (0..radius)
                .take_while(|px| !covers(*px, row, radius))
                .count() as i32;
            assert_eq!(
                cut, expected,
                "radius {radius} row {row}: formula says {cut}, pixels say {expected}"
            );
        }
    }
}

#[test]
fn radius_one_cuts_nothing() {
    assert_eq!(cut_width(1, 0), 0);
}

#[test]
fn radius_two_cuts_one_pixel_off_the_first_row_only() {
    assert_eq!(cut_width(2, 0), 1);
    assert_eq!(cut_width(2, 1), 0);
}

#[test]
fn middle_rows_cut_nothing() {
    assert_eq!(row_cut(12, 12, 100), 0);
    assert_eq!(row_cut(12, 50, 100), 0);
    assert_eq!(row_cut(12, 87, 100), 0);
}

#[test]
fn top_and_bottom_rows_mirror() {
    for radius in [2, 8, 12, 30] {
        let h = 4 * radius + 10;
        for row in 0..radius {
            assert_eq!(
                row_cut(radius, row, h),
                cut_width(radius, row),
                "top row {row} at radius {radius}"
            );
            assert_eq!(
                row_cut(radius, h - 1 - row, h),
                cut_width(radius, row),
                "bottom row {row} at radius {radius}"
            );
        }
    }
}

#[test]
fn a_zero_radius_cuts_no_row() {
    assert_eq!(row_cut(0, 0, 100), 0);
}

#[test]
fn clip_rect_is_the_identity_at_scale_one() {
    let placement = Rect::new(100, 80, 800, 600);
    assert_eq!(
        clip_rect(placement, 1.0),
        Rectangle::new((100, 80).into(), (800, 600).into())
    );
}

#[test]
fn clip_rect_doubles_cleanly_at_scale_two() {
    let placement = Rect::new(100, 80, 800, 600);
    assert_eq!(
        clip_rect(placement, 2.0),
        Rectangle::new((200, 160).into(), (1600, 1200).into())
    );
}

#[test]
fn physical_radius_is_the_identity_at_scale_one() {
    let clip = Rectangle::new((0, 0).into(), (800, 600).into());
    assert_eq!(physical_radius(12, CornerProfile::Circular, clip, 1.0), 12);
}

#[test]
fn physical_radius_scales_and_clamps_to_the_clip() {
    let clip = Rectangle::new((0, 0).into(), (800, 600).into());
    assert_eq!(physical_radius(12, CornerProfile::Circular, clip, 2.0), 24);
    // 400 logical px at scale 2 is 800 physical -- past half the 600px
    // height, so the clip wins.
    assert_eq!(
        physical_radius(400, CornerProfile::Circular, clip, 2.0),
        300
    );
}

#[test]
fn physical_radius_saturates_rather_than_overflowing() {
    let clip = Rectangle::new((0, 0).into(), (800, 600).into());
    assert_eq!(
        physical_radius(i32::MAX, CornerProfile::Circular, clip, 4.0),
        300
    );
}

struct Stub;

#[test]
fn the_constructor_clamps_an_oversize_radius_to_the_clip() {
    let clip = Rectangle::new((0, 0).into(), (800, 600).into());
    let wrapped = Rounded::new(Stub, clip, 10_000);
    assert_eq!(wrapped.radius(), 300);
}

#[test]
fn the_constructor_keeps_a_fitting_radius() {
    let clip = Rectangle::new((0, 0).into(), (800, 600).into());
    let wrapped = Rounded::new(Stub, clip, 12);
    assert_eq!(wrapped.radius(), 12);
}

#[test]
fn ring_layout_is_exact_at_scale_one() {
    let (loc, logical, canvas) = ring_layout(Rect::new(100, 80, 200, 150), 4, 1.0);
    assert_eq!(loc, Point::<f64, Physical>::from((96.0, 76.0)));
    assert_eq!(logical, Size::<i32, Logical>::from((208, 158)));
    assert_eq!(canvas, Size::<i32, Physical>::from((208, 158)));
}

#[test]
fn ring_layout_doubles_cleanly_at_scale_two() {
    let (loc, logical, canvas) = ring_layout(Rect::new(100, 80, 200, 150), 4, 2.0);
    assert_eq!(loc, Point::<f64, Physical>::from((192.0, 152.0)));
    assert_eq!(logical, Size::<i32, Logical>::from((208, 158)));
    assert_eq!(canvas, Size::<i32, Physical>::from((416, 316)));
}

#[test]
fn ring_layout_at_a_fractional_scale_stays_sane() {
    // Best-effort territory (see the module doc): what matters is no
    // panic, positive canvas, and the canvas covering the scaled size.
    let (loc, logical, canvas) = ring_layout(Rect::new(100, 80, 200, 150), 4, 1.5);
    assert_eq!(logical, Size::<i32, Logical>::from((208, 158)));
    assert!(
        canvas.w > 0 && canvas.h > 0,
        "a degenerate canvas paints nothing"
    );
    assert_eq!((loc.x, loc.y), (144.0, 114.0));
    assert!(
        canvas.w >= (208.0f64 * 1.5) as i32 - 1 && canvas.w <= (208.0f64 * 1.5) as i32 + 1,
        "canvas {canvas:?} disagrees with the scaled size by more than rounding"
    );
}

const RING: [u8; 4] = [0x61, 0x59, 0x59, 0xff];
const CLEAR: [u8; 4] = [0, 0, 0, 0];

fn painted(
    canvas: (i32, i32),
    inner: Rectangle<i32, Physical>,
    radius_inner: i32,
    radius_outer: i32,
) -> Vec<u8> {
    let mut pixels = vec![0; canvas.0 as usize * canvas.1 as usize * 4];
    let outer = Rectangle::new((0, 0).into(), (canvas.0, canvas.1).into());
    let outer_mask = CornerMask::new(radius_outer, CornerProfile::Circular);
    let inner_mask = CornerMask::new(radius_inner, CornerProfile::Circular);
    paint_ring(
        &mut pixels,
        &RingPaint {
            canvas: (canvas.0, canvas.1).into(),
            outer,
            outer_mask: &outer_mask,
            inner,
            inner_mask: &inner_mask,
        },
        RING,
    );
    pixels
}

fn at(pixels: &[u8], canvas_w: i32, x: i32, y: i32) -> [u8; 4] {
    let base = (y * canvas_w + x) as usize * 4;
    pixels[base..base + 4].try_into().expect("in bounds")
}

/// A square ring paints exactly the four bars: top/bottom span the full
/// width, left/right only the window height -- the same decomposition
/// `ring_rects` uses, so a zero inner radius agrees with the rect path.
#[test]
fn a_square_ring_paints_the_four_bars() {
    let inner = Rectangle::new((4, 4).into(), (200, 150).into());
    let pixels = painted((208, 158), inner, 0, 4);
    assert_eq!(at(&pixels, 208, 100, 0), RING);
    assert_eq!(at(&pixels, 208, 100, 157), RING);
    assert_eq!(at(&pixels, 208, 0, 80), RING);
    assert_eq!(at(&pixels, 208, 207, 80), RING);
    assert_eq!(at(&pixels, 208, 100, 80), CLEAR);
    assert_eq!(at(&pixels, 208, 100, 3), RING);
    assert_eq!(at(&pixels, 208, 3, 80), RING);
    // The window's own corners are transparent (square: the corner pixel
    // of the inner rect is window, not ring).
    assert_eq!(at(&pixels, 208, 4, 4), CLEAR);
}

/// A rounded ring cuts the outer corners and bites the inner ones: the
/// extreme corner pixel stays transparent, the straight runs paint, and the
/// outer arc is anti-aliased -- its corner pixels carry the ring color
/// scaled by their coverage, so the edge against the gap is smooth.
#[test]
fn a_rounded_ring_cuts_both_corner_sets() {
    let inner = Rectangle::new((12, 12).into(), (200, 150).into());
    // thickness 12, inner radius 8, outer radius 20.
    let pixels = painted((224, 174), inner, 8, 20);
    assert_eq!(at(&pixels, 224, 112, 0), RING, "top straight run");
    assert_eq!(at(&pixels, 224, 0, 87), RING, "left straight run");
    assert_eq!(at(&pixels, 224, 0, 0), CLEAR, "outer corner");
    let outer = CornerMask::new(20, CornerProfile::Circular);
    for y in 0..20 {
        for x in 0..20 {
            if x >= 12 && y >= 12 {
                continue;
            }
            assert_eq!(
                at(&pixels, 224, x, y),
                fringe::scaled(RING, outer.coverage(x, y)),
                "outer arc ({x}, {y})"
            );
        }
    }
    // The arc is smooth, not stepped: row 0 holds partly covered pixels.
    assert!(
        (0..20).any(|x| {
            let pixel = at(&pixels, 224, x, 0);
            pixel != CLEAR && pixel != RING
        }),
        "the outer arc must be anti-aliased"
    );
    // The window's own corner square is cut away, and that cut zone is
    // ring, not background: (12, 12) is window-relative (0, 0), outside
    // the window's curve but inside the outer span.
    assert_eq!(at(&pixels, 224, 12, 12), RING, "cut zone paints");
    // ...but the ring stops where the window starts drawing: at the
    // window's smooth cut, not the staircase.
    let inner_mask = CornerMask::new(8, CornerProfile::Circular);
    let inner_cut = inner_mask.smooth(0);
    assert!(inner_cut > 0, "radius 8 cuts row 0");
    assert_eq!(at(&pixels, 224, 12 + inner_cut - 1, 12), RING);
    assert_eq!(at(&pixels, 224, 12 + inner_cut, 12), CLEAR);
}

/// The ring's inner edge is the window clip's smooth edge: on every row
/// crossing the window, the ring paints exactly up to the window's smooth
/// cut and nothing from there on -- so the window (which draws from that
/// cut) and the ring tile the row with no gap and no overlap. Walks the
/// whole inner boundary rather than spot-checking corners.
#[test]
fn the_ring_inner_edge_matches_the_window_cut() {
    for (radius_inner, radius_outer) in [(8, 20), (8, 10), (30, 33), (1, 3)] {
        let thickness = radius_outer - radius_inner;
        let inner = Rectangle::new((thickness, thickness).into(), (200, 150).into());
        let canvas = (200 + 2 * thickness, 150 + 2 * thickness);
        let pixels = painted(canvas, inner, radius_inner, radius_outer);
        let mask = CornerMask::new(radius_inner, CornerProfile::Circular);
        for y in thickness..thickness + 150 {
            let yi = y - thickness;
            let corner_row = if yi < radius_inner {
                Some(yi)
            } else if yi >= 150 - radius_inner {
                Some(149 - yi)
            } else {
                None
            };
            let cut = corner_row.map_or(0, |row| mask.smooth(row));
            if cut > 0 {
                assert_ne!(
                    at(&pixels, canvas.0, thickness + cut - 1, y),
                    CLEAR,
                    "r{radius_inner}/{radius_outer} row {y}: the pixel left of the window's cut must be ring"
                );
                assert_ne!(
                    at(&pixels, canvas.0, thickness + 200 - cut, y),
                    CLEAR,
                    "r{radius_inner}/{radius_outer} row {y}: the pixel right of the window's cut must be ring"
                );
            }
            for x in thickness + cut..thickness + 200 - cut {
                assert_eq!(
                    at(&pixels, canvas.0, x, y),
                    CLEAR,
                    "r{radius_inner}/{radius_outer} ({x}, {y}): the ring must not paint under the window"
                );
            }
        }
    }
}

/// The CSD backdrop's corner squares are clipped to the outer arc with the
/// same anti-aliasing as the ring's own edge: where a square reaches past
/// the arc, it writes the identical coverage-scaled pixel the ring does, so
/// no staircase reappears at a self-decorated window's corners.
#[test]
fn the_backdrop_follows_the_anti_aliased_outer_arc() {
    // A thin ring (2) around a radius-20 window: the window's corner point
    // lies outside the outer arc, so a 24px backdrop square pokes past it.
    let inner = Rectangle::new((2, 2).into(), (200, 150).into());
    let outer = Rectangle::new((0, 0).into(), (204, 154).into());
    let outer_mask = CornerMask::new(22, CornerProfile::Circular);
    let inner_mask = CornerMask::new(20, CornerProfile::Circular);
    let paint = RingPaint {
        canvas: (204, 154).into(),
        outer,
        outer_mask: &outer_mask,
        inner,
        inner_mask: &inner_mask,
    };
    let mut pixels = vec![0; 204 * 154 * 4];
    paint_ring(&mut pixels, &paint, RING);
    paint_backdrop_corners(&mut pixels, &paint, 24, RING);
    // Band and square alike: the ring color at the outer arc's coverage,
    // whether the ring paint or the backdrop wrote it. Without the square,
    // pixels inside the window's rect past its smooth cut would be clear.
    for y in 0..26 {
        for x in 0..26 {
            assert_eq!(
                at(&pixels, 204, x, y),
                fringe::scaled(RING, outer_mask.coverage(x, y)),
                "({x}, {y})"
            );
        }
    }
}

/// A window element claiming its whole rect opaque -- what a client surface
/// reports before [`Rounded`] cuts it.
struct OpaqueStub {
    id: Id,
    geom: Rectangle<i32, Physical>,
}

impl Element for OpaqueStub {
    fn id(&self) -> &Id {
        &self.id
    }

    fn current_commit(&self) -> CommitCounter {
        CommitCounter::default()
    }

    fn src(&self) -> Rectangle<f64, BufferSpace> {
        Rectangle::from_size((f64::from(self.geom.size.w), f64::from(self.geom.size.h)).into())
    }

    fn geometry(&self, _scale: Scale<f64>) -> Rectangle<i32, Physical> {
        self.geom
    }

    fn opaque_regions(&self, _scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        OpaqueRegions::from_slice(&[Rectangle::new((0, 0).into(), self.geom.size)])
    }
}

/// The atomicity half the pixel tests cannot see: [`Rounded`] shrinks the
/// opaque region in the same construction that clips the draw, so the two
/// cannot drift apart. A draw-clip-only version (opaque untouched) renders
/// identical pixels under `--headless`'s always-full redraw -- every pixel
/// test above passes either way -- while on a damage-tracked backend the
/// tracker trusts the full-rect claim and never repaints what is below the
/// cut corners: persistent stale pixels. This test fails against that
/// neuter (the region stays the full rect); the two-frame pixel test above
/// pins the end-to-end behavior both share.
#[test]
fn the_opaque_region_shrinks_with_the_draw_clip() {
    const RADIUS: i32 = 12;
    const W: i32 = 200;
    const H: i32 = 150;
    let clip = Rectangle::<i32, Physical>::new((40, 30).into(), (W, H).into());
    let wrapped = Rounded::new(
        OpaqueStub {
            id: Id::new(),
            geom: clip,
        },
        clip,
        RADIUS,
    );
    let opaque: Vec<Rectangle<i32, Physical>> =
        wrapped.opaque_regions(1.0.into()).into_iter().collect();
    // Whole corner squares subtracted (the conservative superset of the
    // staircase -- see `corner_squares`), nothing else.
    let area: i32 = opaque.iter().map(|rect| rect.size.w * rect.size.h).sum();
    assert_eq!(
        area,
        W * H - 4 * RADIUS * RADIUS,
        "the opaque region must lose exactly the four corner squares"
    );
    let covers = |x: i32, y: i32| {
        opaque.iter().any(|rect| {
            x >= rect.loc.x
                && x < rect.loc.x + rect.size.w
                && y >= rect.loc.y
                && y < rect.loc.y + rect.size.h
        })
    };
    // Element-relative: the stub sits exactly on the clip, so the offset is
    // zero and these are output coordinates minus (40, 30).
    assert!(!covers(0, 0), "the cut corner must not be opaque");
    assert!(!covers(W - 1, 0), "the cut corner must not be opaque");
    assert!(!covers(0, H - 1), "the cut corner must not be opaque");
    assert!(!covers(W - 1, H - 1), "the cut corner must not be opaque");
    assert!(covers(W / 2, 0), "the top edge middle stays opaque");
    assert!(covers(W / 2, H / 2), "the window middle stays opaque");
}
