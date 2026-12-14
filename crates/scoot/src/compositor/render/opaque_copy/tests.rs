//! Real-client pixel pins for a window with no alpha channel drawn at a
//! partial alpha under pixman.
//!
//! The client maps an `xdg_toplevel` showing an `Xrgb8888` `wl_shm` buffer
//! whose padding byte is 0 -- what a client that leaves the X byte unset
//! sends -- over a light background, then fades it through
//! `wp_alpha_modifier_v1` or the open fade. Every assertion reads the
//! framebuffer a real renderer drew. The background is light on purpose:
//! over the dark default, "half the window over the background" and "half
//! the window, background thrown away" are a few levels apart, and a wide
//! color band cannot tell them apart.
//!
//! Like the other real-client suites, these need a writable
//! `$XDG_RUNTIME_DIR`.

use std::io::{Seek, SeekFrom, Write};
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use wayland_client::protocol::{
    wl_buffer, wl_compositor, wl_registry, wl_shm, wl_shm_pool, wl_surface,
};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols::wp::alpha_modifier::v1::client::{
    wp_alpha_modifier_surface_v1, wp_alpha_modifier_v1,
};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

use crate::cli::RendererKind;
use crate::compositor::animation::{Easing, Fade};
use crate::compositor::decorations::{Appearance, Color};
use crate::compositor::test_support::{Harness, contains, test_renderer, wait_for};

/// The framebuffer the tests render into: one 64x64 window's fill is
/// findable in it without room for doubt.
const CANVAS: i32 = 320;

/// The side, in pixels, of the window's buffer.
const SURFACE: i32 = 64;

/// The light background every test draws over, as 0-255 channels.
const BACKGROUND: u8 = 204;

/// Red, as the `Xrgb8888` bytes (B, G, R, X) the client writes, with the
/// padding byte left at 0.
const RED_BGRX: [u8; 4] = [0x00, 0x00, 0xFF, 0x00];

/// Blue, the same way: what a mid-fade repaint switches to.
const BLUE_BGRX: [u8; 4] = [0xFF, 0x00, 0x00, 0x00];

/// Opaque red as the framebuffer holds it.
const RED_BGRA: [u8; 4] = [0x00, 0x00, 0xFF, 0xFF];

/// Half the window's pixels: how many must show the expected blend.
const HALF_WINDOW: usize = (SURFACE * SURFACE / 2) as usize;

/// An exactly-half multiplier (a hair under 0.5 as a float).
const HALF: u32 = u32::MAX / 2;

/// How far a channel may stray from the exact blend: pixman rounds where
/// it rounds, and `HALF` is a hair under one half.
const TOLERANCE: u8 = 3;

enum Step {
    /// Map a `side`-square window showing `RED_BGRX`, and create its
    /// modifier object (at the default, fully opaque).
    MapWindow { side: i32 },
    /// `set_multiplier`, then attach, damage and commit.
    SetMultiplier { value: u32 },
    /// Attach a fresh buffer filled with `pixel`, damage it all, commit.
    Repaint { pixel: [u8; 4] },
    /// Rewrite the current buffer's pixels to `pixel` in place, then
    /// attach the same `wl_buffer` again, damage it all and commit: what a
    /// client that redraws into one buffer (Xwayland among them) does.
    RepaintInPlace { pixel: [u8; 4] },
}

enum Ack {
    Done,
}

type Fixture = Harness<Step, Ack>;

/// The appearance every test runs with: the default, over a light gray.
fn light() -> Appearance {
    let level = f32::from(BACKGROUND) / 255.0;
    Appearance {
        background_color: Color::new(level, level, level, 1.0),
        ..Appearance::default()
    }
}

impl Fixture {
    fn start() -> Self {
        Self::start_with(light())
    }

    fn start_with(appearance: Appearance) -> Self {
        let mut fixture = Harness::headless(appearance, CANVAS);
        fixture.spawn(run_client);
        fixture
    }

    /// With the open fade on, so a newly mapped window starts one.
    fn start_fading() -> Self {
        let mut fixture = Harness::headless(light(), CANVAS);
        fixture.state.animation.enabled = true;
        fixture.spawn(run_client);
        fixture
    }

    /// Pins the one open fade at exactly halfway, linear, and long enough
    /// that it cannot land while the test runs.
    fn hold_fade_at_half(&mut self) {
        assert_eq!(
            self.state.fades.len(),
            1,
            "precondition: mapping the window must start its open fade"
        );
        let long = Duration::from_secs(1000);
        let fade: &mut Fade = &mut self.state.fades[0];
        fade.duration = long;
        fade.easing = Easing::Linear;
        fade.start = Instant::now() - long / 2;
    }

    /// How many `Argb8888` copies the primary output's pixman backend keeps.
    fn copies(&self) -> usize {
        let id = self
            .state
            .outputs
            .primary_id()
            .expect("a headless harness has an output");
        self.state.backends[&id].opaque_copies()
    }
}

/// `src` at `alpha` over the light background, one channel.
fn over_background(src: u8, alpha: f32) -> u8 {
    (f32::from(src) * alpha + f32::from(BACKGROUND) * (1.0 - alpha)).round() as u8
}

/// The framebuffer pixel `bgrx` blends to at `alpha` over the background:
/// opaque, since what is below it is.
fn blended(bgrx: [u8; 4], alpha: f32) -> [u8; 4] {
    [
        over_background(bgrx[0], alpha),
        over_background(bgrx[1], alpha),
        over_background(bgrx[2], alpha),
        0xFF,
    ]
}

/// How many pixels are within [`TOLERANCE`] of `expected` in every channel.
fn count_near(pixels: &[u8], expected: [u8; 4]) -> usize {
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| {
            pixel
                .iter()
                .zip(expected)
                .all(|(&got, want)| got.abs_diff(want) <= TOLERANCE)
        })
        .count()
}

/// The pixels that are not opaque, as (index, pixel), at most a few.
fn translucent(pixels: &[u8]) -> Vec<(usize, [u8; 4])> {
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .filter(|(_, pixel)| pixel[3] != 0xFF)
        .take(4)
        .map(|(index, pixel)| (index, *pixel))
        .collect()
}

/// Asserts the frame shows at least `at_least` pixels of the window as
/// `bgrx` at `alpha` over the background, and that nothing in it is
/// translucent.
fn assert_blended(pixels: &[u8], bgrx: [u8; 4], alpha: f32, at_least: usize, what: &str) {
    let expected = blended(bgrx, alpha);
    let near = count_near(pixels, expected);
    assert!(
        near >= at_least,
        "{what}: a {SURFACE}x{SURFACE} window at {alpha} should show at least {at_least} \
         {expected:?} pixels (the window over the background), found {near}"
    );
    let holes = translucent(pixels);
    assert!(
        holes.is_empty(),
        "{what}: the framebuffer must stay opaque, but these pixels are not: {holes:?}"
    );
}

/// Whether the suite is on pixman, where the copy cache lives.
fn on_pixman() -> bool {
    test_renderer() == RendererKind::Pixman
}

#[test]
fn a_half_multiplier_blends_a_window_with_no_alpha_channel_over_the_background() {
    let mut fixture = Fixture::start();
    fixture.run(Step::MapWindow { side: SURFACE });
    fixture.run(Step::SetMultiplier { value: HALF });
    assert_blended(
        &fixture.render(),
        RED_BGRX,
        0.5,
        HALF_WINDOW,
        "an Xrgb8888 window at a half multiplier",
    );
}

#[test]
fn a_window_with_no_alpha_channel_blends_halfway_through_its_open_fade() {
    let mut fixture = Fixture::start_fading();
    fixture.run(Step::MapWindow { side: SURFACE });
    fixture.hold_fade_at_half();
    assert_blended(
        &fixture.render(),
        RED_BGRX,
        0.5,
        // A focused window's glow lies under part of it while it fades in,
        // and that part blends over the glow instead: a quarter of the
        // window is still far more than the broken draw's none.
        (SURFACE * SURFACE / 4) as usize,
        "an Xrgb8888 window halfway through its open fade",
    );
}

#[test]
fn new_pixels_committed_mid_fade_show_on_the_next_frame() {
    let mut fixture = Fixture::start();
    fixture.run(Step::MapWindow { side: SURFACE });
    fixture.run(Step::SetMultiplier { value: HALF });
    assert_blended(
        &fixture.render(),
        RED_BGRX,
        0.5,
        HALF_WINDOW,
        "precondition: the red window at a half multiplier",
    );
    fixture.run(Step::Repaint { pixel: BLUE_BGRX });
    assert_blended(
        &fixture.render(),
        BLUE_BGRX,
        0.5,
        HALF_WINDOW,
        "the window repainted blue at the same multiplier",
    );
}

#[test]
fn new_pixels_committed_into_the_same_buffer_mid_fade_show_on_the_next_frame() {
    let mut fixture = Fixture::start();
    fixture.run(Step::MapWindow { side: SURFACE });
    fixture.run(Step::SetMultiplier { value: HALF });
    assert_blended(
        &fixture.render(),
        RED_BGRX,
        0.5,
        HALF_WINDOW,
        "precondition: the red window at a half multiplier",
    );
    // The same `wl_buffer`, so only the commit says the pixels changed.
    fixture.run(Step::RepaintInPlace { pixel: BLUE_BGRX });
    assert_blended(
        &fixture.render(),
        BLUE_BGRX,
        0.5,
        HALF_WINDOW,
        "the same buffer repainted blue at the same multiplier",
    );
}

#[test]
fn a_window_with_no_alpha_channel_at_full_alpha_draws_exactly_and_keeps_no_copy() {
    let mut fixture = Fixture::start();
    fixture.run(Step::MapWindow { side: SURFACE });
    let pixels = fixture.render();
    assert!(
        count_near(&pixels, RED_BGRA) >= (SURFACE * SURFACE / 2) as usize
            && contains(&pixels, RED_BGRA),
        "an opaque Xrgb8888 window must draw exactly its own red"
    );
    assert_eq!(
        fixture.copies(),
        0,
        "a window at full alpha takes the direct path: no copy"
    );
}

#[test]
fn the_copy_is_dropped_once_the_window_is_opaque_again() {
    let mut fixture = Fixture::start();
    fixture.run(Step::MapWindow { side: SURFACE });
    fixture.run(Step::SetMultiplier { value: HALF });
    fixture.render();
    if on_pixman() {
        assert_eq!(
            fixture.copies(),
            1,
            "precondition: a faded Xrgb8888 window is drawn from one copy"
        );
    }
    fixture.run(Step::SetMultiplier { value: u32::MAX });
    let pixels = fixture.render();
    assert!(
        contains(&pixels, RED_BGRA),
        "back at full alpha, the window draws exactly its own red"
    );
    if on_pixman() {
        assert_eq!(fixture.copies(), 0, "the copy must not outlive the fade");
    }
}

#[test]
fn a_rounded_window_with_no_alpha_channel_blends_at_a_half_multiplier() {
    let mut fixture = Fixture::start_with(Appearance {
        corner_radius: 12,
        ..light()
    });
    fixture.run(Step::MapWindow { side: SURFACE });
    fixture.run(Step::SetMultiplier { value: HALF });
    assert_blended(
        &fixture.render(),
        RED_BGRX,
        0.5,
        HALF_WINDOW,
        "a rounded Xrgb8888 window at a half multiplier",
    );
}

#[test]
fn a_capture_that_takes_the_pointer_out_redraws_the_window_blended() {
    let mut fixture = Fixture::start();
    fixture.run(Step::MapWindow { side: SURFACE });
    fixture.run(Step::SetMultiplier { value: HALF });
    let expected = blended(RED_BGRX, 0.5);
    let frame = fixture.render();
    let index = frame
        .as_chunks::<4>()
        .0
        .iter()
        .position(|pixel| {
            pixel
                .iter()
                .zip(expected)
                .all(|(&got, want)| got.abs_diff(want) <= TOLERANCE)
        })
        .expect("precondition: the window draws blended");
    let (x, y) = ((index as i32 % CANVAS), (index as i32 / CANVAS));
    // A frame that composites the pointer over the window, then a capture
    // that asks for it left out: the region under the pointer is drawn
    // again, window included, and must blend as the frame did.
    fixture.state.frame_cursor_for_test = Some(true);
    fixture
        .state
        .pointer_move(f64::from(x + 16), f64::from(y + 16));
    fixture.render();
    let id = fixture
        .state
        .outputs
        .primary_id()
        .expect("a headless harness has an output");
    let mut backend = fixture.state.take_backend(id).expect("a backend");
    let patch = fixture.state.capture_cursor_patch(&mut backend, id, false);
    fixture.state.put_backend(id, backend);
    let patch = patch.expect("the frame holds a cursor to take out");
    assert!(
        count_near(&patch.pixels, expected) > 0,
        "the patch must hold the window blended, around where the pointer was"
    );
    let holes = translucent(&patch.pixels);
    assert!(
        holes.is_empty(),
        "the patch must stay opaque, but these pixels are not: {holes:?}"
    );
}

/// What a frame costs with one large `Xrgb8888` window at full alpha and at
/// a half multiplier: the before/after numbers for the copy path. Asserts
/// nothing (a wall-clock threshold is a flake), so it is ignored and run by
/// hand:
///
/// ```text
/// cargo test --release -p scoot --bin scoot xrgb_frame_cost -- --ignored --nocapture
/// ```
#[test]
#[ignore = "a timing dump, run by hand"]
fn xrgb_frame_cost() {
    const FRAMES: u32 = 300;
    const SIDE: i32 = 720;
    let mut fixture = Harness::headless(light(), 1024);
    fixture.spawn(run_client);
    fixture.run(Step::MapWindow { side: SIDE });
    let time = |fixture: &mut Fixture| {
        for _ in 0..20 {
            fixture.state.request_render();
            fixture.state.render();
        }
        let start = Instant::now();
        for _ in 0..FRAMES {
            fixture.state.request_render();
            fixture.state.render();
        }
        start.elapsed() / FRAMES
    };
    let opaque = time(&mut fixture);
    fixture.run(Step::SetMultiplier { value: HALF });
    let faded = time(&mut fixture);
    // A client that commits new pixels before every frame (a video, a
    // busy terminal) at the same multiplier: each frame pays the copy.
    // Only the render is timed, not the client's repaint.
    let mut committing = Duration::ZERO;
    for frame in 0..FRAMES {
        let pixel = if frame % 2 == 0 { BLUE_BGRX } else { RED_BGRX };
        fixture.run(Step::RepaintInPlace { pixel });
        fixture.state.request_render();
        let start = Instant::now();
        fixture.state.render();
        committing += start.elapsed();
    }
    let committing = committing / FRAMES;
    println!(
        "{SIDE}x{SIDE} Xrgb8888 window on a 1024 canvas ({:?}): full alpha {opaque:?}/frame, \
         half multiplier {faded:?}/frame, half multiplier committing every frame \
         {committing:?}/frame",
        test_renderer()
    );
}

// --- the client ------------------------------------------------------------

#[derive(Default)]
struct TestClient {
    compositor: Option<wl_compositor::WlCompositor>,
    wm_base: Option<xdg_wm_base::XdgWmBase>,
    shm: Option<wl_shm::WlShm>,
    manager: Option<wp_alpha_modifier_v1::WpAlphaModifierV1>,
    surface: Option<wl_surface::WlSurface>,
    buffer: Option<wl_buffer::WlBuffer>,
    /// The memfd behind `buffer`, for repainting it in place.
    pixels: Option<std::fs::File>,
    modifier: Option<wp_alpha_modifier_surface_v1::WpAlphaModifierSurfaceV1>,
    window_serial: Option<u32>,
    /// The mapped window's side, in pixels.
    side: i32,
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
            client.compositor = Some(registry.bind(name, version.min(1), qh, ()));
        } else if interface == xdg_wm_base::XdgWmBase::interface().name {
            client.wm_base = Some(registry.bind(name, version.min(1), qh, ()));
        } else if interface == wl_shm::WlShm::interface().name {
            client.shm = Some(registry.bind(name, version.min(1), qh, ()));
        } else if interface == wp_alpha_modifier_v1::WpAlphaModifierV1::interface().name {
            client.manager = Some(registry.bind(name, version.min(1), qh, ()));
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

impl Dispatch<xdg_surface::XdgSurface, ()> for TestClient {
    fn event(
        client: &mut Self,
        _: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            client.window_serial = Some(serial);
        }
    }
}

wayland_client::delegate_noop!(TestClient: ignore wl_compositor::WlCompositor);
wayland_client::delegate_noop!(TestClient: ignore wl_surface::WlSurface);
wayland_client::delegate_noop!(TestClient: ignore wl_shm::WlShm);
wayland_client::delegate_noop!(TestClient: ignore wl_shm_pool::WlShmPool);
wayland_client::delegate_noop!(TestClient: ignore wl_buffer::WlBuffer);
wayland_client::delegate_noop!(TestClient: ignore xdg_toplevel::XdgToplevel);
wayland_client::delegate_noop!(TestClient: ignore wp_alpha_modifier_v1::WpAlphaModifierV1);
wayland_client::delegate_noop!(TestClient: ignore wp_alpha_modifier_surface_v1::WpAlphaModifierSurfaceV1);

/// A `side`-square `Xrgb8888` buffer filled with `pixel`, over a real
/// memfd.
fn xrgb_buffer(
    shm: &wl_shm::WlShm,
    qh: &QueueHandle<TestClient>,
    side: i32,
    pixel: [u8; 4],
) -> Result<(wl_buffer::WlBuffer, std::fs::File), String> {
    let stride = side * 4;
    let len = (stride * side) as usize;
    let fd = rustix::fs::memfd_create("scoot-xrgb-test", rustix::fs::MemfdFlags::CLOEXEC)
        .map_err(|e| e.to_string())?;
    let mut file = std::fs::File::from(fd);
    file.write_all(&pixel.repeat(len / 4))
        .map_err(|e| e.to_string())?;
    let pool = shm.create_pool(file.as_fd(), len as i32, qh, ());
    let buffer = pool.create_buffer(0, side, side, stride, wl_shm::Format::Xrgb8888, qh, ());
    pool.destroy();
    Ok((buffer, file))
}

fn commit_window(client: &TestClient) -> Result<(), String> {
    let surface = client.surface.clone().ok_or("no mapped window")?;
    let buffer = client.buffer.clone().ok_or("no buffer to commit")?;
    surface.attach(Some(&buffer), 0, 0);
    surface.damage(0, 0, client.side, client.side);
    surface.commit();
    Ok(())
}

fn run_client(stream: UnixStream, steps: Receiver<Step>, acks: Sender<Ack>) -> Result<(), String> {
    let conn = Connection::from_socket(stream).map_err(|e| e.to_string())?;
    let mut queue = conn.new_event_queue();
    let qh = queue.handle();
    let mut client = TestClient::default();
    conn.display().get_registry(&qh, ());
    queue.roundtrip(&mut client).map_err(|e| e.to_string())?;
    queue.roundtrip(&mut client).map_err(|e| e.to_string())?;

    while let Ok(step) = steps.recv() {
        queue.roundtrip(&mut client).map_err(|e| e.to_string())?;
        match step {
            Step::MapWindow { side } => {
                client.side = side;
                let compositor = client.compositor.clone().ok_or("no wl_compositor")?;
                let wm_base = client.wm_base.clone().ok_or("no xdg_wm_base")?;
                let shm = client.shm.clone().ok_or("no wl_shm")?;
                let manager = client.manager.clone().ok_or("no wp_alpha_modifier_v1")?;
                let surface = compositor.create_surface(&qh, ());
                let xdg = wm_base.get_xdg_surface(&surface, &qh, ());
                let toplevel = xdg.get_toplevel(&qh, ());
                toplevel.set_title("xrgb".into());
                surface.commit();
                let serial = wait_for(&mut queue, &mut client, "an xdg configure", |client| {
                    client.window_serial
                })?;
                xdg.ack_configure(serial);
                let (buffer, pixels) = xrgb_buffer(&shm, &qh, side, RED_BGRX)?;
                client.pixels = Some(pixels);
                surface.attach(Some(&buffer), 0, 0);
                surface.damage(0, 0, side, side);
                surface.commit();
                queue.roundtrip(&mut client).map_err(|e| e.to_string())?;
                client.modifier = Some(manager.get_surface(&surface, &qh, ()));
                client.surface = Some(surface);
                client.buffer = Some(buffer);
            }
            Step::SetMultiplier { value } => {
                let modifier = client.modifier.clone().ok_or("no modifier object")?;
                modifier.set_multiplier(value);
                commit_window(&client)?;
                queue.roundtrip(&mut client).map_err(|e| e.to_string())?;
            }
            Step::Repaint { pixel } => {
                let shm = client.shm.clone().ok_or("no wl_shm")?;
                let (buffer, pixels) = xrgb_buffer(&shm, &qh, client.side, pixel)?;
                client.buffer = Some(buffer);
                client.pixels = Some(pixels);
                commit_window(&client)?;
                queue.roundtrip(&mut client).map_err(|e| e.to_string())?;
            }
            Step::RepaintInPlace { pixel } => {
                let file = client.pixels.as_mut().ok_or("no buffer to repaint")?;
                let len = (client.side * client.side) as usize;
                file.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
                file.write_all(&pixel.repeat(len))
                    .map_err(|e| e.to_string())?;
                commit_window(&client)?;
                queue.roundtrip(&mut client).map_err(|e| e.to_string())?;
            }
        }
        acks.send(Ack::Done).map_err(|e| e.to_string())?;
    }
    Ok(())
}
