//! What one frame of [`State::render`](crate::compositor::State::render)
//! costs, printed for a human.
//!
//! CLAUDE.md asks for real before/after numbers whenever a change lands on a
//! hot path, and this is the hottest one. Asserts nothing -- a wall-clock
//! threshold in CI is a flake, not a guarantee -- so it is `#[ignore]`d like
//! `cursor/shapes/tests.rs`'s shape dump and `dmabuf/tests.rs`'s commit-sync
//! timing, and run by hand:
//!
//! ```text
//! cargo test --release -p scoot --bin scoot render_frame_cost -- --ignored --nocapture
//! ```
//!
//! ## What the scenes measure, and what they deliberately do not
//!
//! Two scenes, both driving a real renderer into a real [`CANVAS`]-square
//! framebuffer -- `PixmanRenderer` by default, or `GlesRenderer` with
//! `SCOOT_TEST_RENDERER=gpu` (see `test_support`), which is how the two are
//! compared on the same scenes rather than on two hand-written ones:
//!
//! - **empty desktop** -- no windows, no layer surfaces, no cursor: the
//!   damage tracker's clear plus `render()`'s own fixed per-frame work
//!   (output geometry, the layer-map lock, the frame-callback and cleanup
//!   pass). This is the *most sensitive* scene for a change to the frame
//!   loop's structure, because that fixed cost is the whole measurement
//!   rather than a sliver of it.
//! - **`RING_WINDOWS` windows** -- the same, plus a real `World::arrange`
//!   and the four focus-ring elements per placement that
//!   `Decorations::elements` builds from it, composited by pixman.
//!
//! The windows exist in [`scoot_core`] only: they are pushed straight into
//! the core with `WindowOpened` rather than mapped by a client, so the ring
//! is drawn for each of them while the window gather
//! (`render/elements.rs`'s `window_elements`) still finds no mapped window
//! to draw. That is deliberate -- a client surface's texture
//! import is *pixman's* cost, essentially constant against any change to how
//! the frame is assembled, and including it would bury exactly the fixed
//! overhead these numbers exist to watch. A change that claims to be free
//! has to be free here.
//!
//! [`resize_cost`] is the second measurement here, and it is about a
//! different path: [`State::resize_output`](crate::compositor::State), which
//! `--nested` reaches on every host configure that names a new size (a
//! browser window resized under webtop, a drag under a floating host). It
//! used to run once per process on that backend, so what it costs was not
//! worth knowing; now a drag can reach it per host frame, and it is.
//!
//! Like the other suites that drive a real `State`, this needs a writable
//! `$XDG_RUNTIME_DIR`.

use std::io::Write;
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use scoot_core::{Event as CoreEvent, WindowId, WindowInfo};
use wayland_client::protocol::{
    wl_buffer, wl_compositor, wl_registry, wl_shm, wl_shm_pool, wl_surface,
};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

use crate::compositor::decorations::Appearance;
use crate::compositor::headless;
use crate::compositor::test_support::{Harness, test_renderer};

mod apply;
mod columns;
mod focus;
mod glow;
mod keys;
mod outputs;
mod pointer;
mod relative;
mod switcher;
mod virtual_input;
mod workspace;

/// The framebuffer each scene renders into. 800 square, matching the
/// headless-render benchmark recorded in
/// `docs/backlog/resolved/present-skip-eats-frame-damage-done.md` so the two
/// numbers are comparable.
const CANVAS: i32 = 800;

/// Frames per timed run.
const ROUNDS: u32 = 500;

/// Timed runs per scene.
const RUNS: u32 = 5;

/// Frames rendered before timing starts, so the first-frame costs (the
/// damage tracker's full-output redraw, the pixman image faulting in) do not
/// land in the average.
const WARMUP: u32 = 50;

/// How many windows the second scene arranges.
const RING_WINDOWS: u64 = 8;

/// Resizes per timed run in [`resize_cost`]. Far fewer than [`ROUNDS`]: a
/// resize that rebuilds its renderer (every GLES resize before it was done
/// in place, and still its fallback) is milliseconds apiece rather than
/// microseconds, and the count is kept so numbers before and after compare.
const RESIZES: u32 = 40;

/// No client ever connects here, so the step/ack vocabulary is empty.
type Fixture = Harness<(), ()>;

/// A live compositor with a real headless backend and `windows` windows in
/// the core.
fn scene(windows: u64) -> Fixture {
    scene_outputs(windows, 1)
}

/// The same, with `outputs` side-by-side outputs. Windows open on the first
/// (see `shell.rs`'s `add_window`), so a two-output scene is one populated
/// strip plus empty ones -- the honest shape for the per-output scaling
/// question: what does each additional output's own frame cost when nothing
/// on it moves.
fn scene_outputs(windows: u64, outputs: i32) -> Fixture {
    let mut fixture = Harness::headless(Appearance::default(), CANVAS);
    for index in 2..=outputs {
        headless::add_output(
            &mut fixture.state,
            &format!("headless-{index}"),
            CANVAS,
            CANVAS,
        )
        .expect("another headless output");
    }
    for index in 0..windows {
        fixture.state.world.handle_event(CoreEvent::WindowOpened {
            id: WindowId(index + 1),
            info: WindowInfo {
                app_id: "bench".to_string(),
                title: "bench".to_string(),
                hints: Default::default(),
                parent: None,
            },
            output: None,
            focus: true,
        });
    }
    fixture
}

/// Renders `rounds` frames back to back and hands back the total.
///
/// `request_render` before each one because `render()` returns immediately
/// on a clean screen -- which is the behaviour under measurement's own
/// fast path, not something being worked around: what is being timed is the
/// cost of a frame that really draws.
fn render_frames<S, A>(fixture: &mut Harness<S, A>, rounds: u32) -> Duration {
    let started = Instant::now();
    for _ in 0..rounds {
        fixture.state.request_render();
        fixture.state.render();
    }
    started.elapsed()
}

/// What one [`State::resize_output`](crate::compositor::State) costs: a new
/// render target at the new size, a re-`arrange`d layer map, a re-published
/// output head and capture constraint set, and a full `apply()` of the core's
/// arrangement onto the windows.
///
/// Two sizes alternating, so every call really rebuilds rather than hitting
/// any same-size shortcut, and windows in the core so the `apply()` half is
/// not measured empty.
///
/// What it does **not** include, and cannot: the host-side `wl_shm` pool
/// `--nested` rebuilds alongside this (`nested::buffers::BufferPool` -- a
/// `memfd_create`, an `ftruncate`, an `mmap` and two `wl_buffer`s), which
/// needs a live host compositor to construct. Read this as the renderer-side
/// floor of a nested resize, not its total.
///
/// Measured twice: the resize alone, and the resize plus a `render()` after
/// it. Read the second as the CPU cost of *submitting* that frame, not of
/// drawing it: plain `--headless` has no presenter, so nothing reads the
/// frame back, and under GLES `GlesFrame::finish` returns a fence right
/// after `glFlush` without waiting on it (at the pinned rev), so the
/// driver's drawing -- all of it, on llvmpipe -- is never inside the timed
/// span. Nor does either half see the client re-uploads a *new* renderer
/// used to pay on that frame, since no client is mapped here (see the
/// module doc). The real per-size cost of a drag, drawing and read-back and
/// client textures included, is what `scripts/nested-drag-bench.sh`
/// measures.
#[test]
#[ignore = "prints per-resize timings for a human; asserts nothing"]
fn resize_cost() {
    let renderer = test_renderer();
    let mut fixture = scene(RING_WINDOWS);
    // Two sizes, neither of them CANVAS, so the first timed call is no
    // cheaper or dearer than the rest.
    let sizes = [(CANVAS, CANVAS + 8), (CANVAS + 16, CANVAS)];
    let resize_rounds = |fixture: &mut Fixture, rounds: u32, draw: bool| {
        let started = Instant::now();
        for round in 0..rounds {
            let (width, height) = sizes[round as usize % sizes.len()];
            assert!(
                fixture.state.resize_output(width, height),
                "a resize to {width}x{height} failed"
            );
            if draw {
                fixture.state.request_render();
                fixture.state.render();
            }
        }
        started.elapsed()
    };
    for (label, draw) in [("resize", false), ("resize + frame", true)] {
        resize_rounds(&mut fixture, 4, draw);
        let mut best = Duration::MAX;
        for run in 1..=RUNS {
            let total = resize_rounds(&mut fixture, RESIZES, draw);
            best = best.min(total);
            println!(
                "{label} [{renderer}], {RING_WINDOWS} windows: {total:?} total, {:?} per \
                 resize ({RESIZES} resizes, ~{CANVAS}x{CANVAS}, run {run}/{RUNS})",
                total / RESIZES
            );
        }
        println!(
            "{label} [{renderer}], {RING_WINDOWS} windows: BEST {:?} per resize ({RESIZES} \
             resizes, ~{CANVAS}x{CANVAS})",
            best / RESIZES
        );
    }
}

#[test]
#[ignore = "prints per-frame render timings for a human; asserts nothing"]
fn render_frame_cost() {
    // Named on every line, because `SCOOT_TEST_RENDERER=gpu` runs these
    // exact scenes through the other renderer and two sets of numbers that
    // don't say which is which are worse than none.
    let renderer = test_renderer();
    for (label, windows) in [("empty desktop", 0), ("8 windows", RING_WINDOWS)] {
        let mut fixture = scene(windows);
        render_frames(&mut fixture, WARMUP);
        // Five runs rather than one: this is a VM sharing a host's cores, so
        // a single number says nothing about whether a difference between
        // two builds is real. Compare the *minima* -- noise only ever adds
        // time, so the fastest run of each build is the one least polluted
        // by whatever else the host was doing.
        let mut best = Duration::MAX;
        for run in 1..=RUNS {
            let total = render_frames(&mut fixture, ROUNDS);
            best = best.min(total);
            println!(
                "render [{renderer}], {label}: {total:?} total, {:?} per frame ({ROUNDS} \
                 frames, {CANVAS}x{CANVAS}, run {run}/{RUNS})",
                total / ROUNDS
            );
        }
        println!(
            "render [{renderer}], {label}: BEST {:?} per frame ({ROUNDS} frames, \
         {CANVAS}x{CANVAS})",
            best / ROUNDS
        );
    }
}

/// What each additional output costs per frame: the same scenes as
/// [`render_frame_cost`] with a second (empty) output beside the first.
///
/// One populated strip plus one empty one (see [`scene_outputs`]): the
/// honest scaling shape for a compositor whose extra screens usually show
/// their own windows -- an empty second output is the floor, not the
/// ceiling, and a second populated one can only cost more compositing, never
/// more frame-loop structure. Alternates one- and two-output scenes within
/// each run so drift lands on both alike.
#[test]
#[ignore = "prints per-frame render timings for a human; asserts nothing"]
fn render_frame_cost_multi_output() {
    let renderer = test_renderer();
    for (label, windows) in [("empty desktop", 0), ("8 windows", RING_WINDOWS)] {
        let mut single = scene_outputs(windows, 1);
        let mut double = scene_outputs(windows, 2);
        render_frames(&mut single, WARMUP);
        render_frames(&mut double, WARMUP);
        let mut best_single = Duration::MAX;
        let mut best_double = Duration::MAX;
        for run in 1..=RUNS {
            let one = render_frames(&mut single, ROUNDS);
            let two = render_frames(&mut double, ROUNDS);
            best_single = best_single.min(one);
            best_double = best_double.min(two);
            println!(
                "render [{renderer}], {label}: one output {one:?} total, {:?} per frame; \
                 two outputs {two:?} total, {:?} per frame \
                 ({ROUNDS} frames, {CANVAS}x{CANVAS}, run {run}/{RUNS})",
                one / ROUNDS,
                two / ROUNDS,
            );
        }
        println!(
            "render [{renderer}], {label}: BEST one {:?} vs two {:?} per frame",
            best_single / ROUNDS,
            best_double / ROUNDS,
        );
    }
}

// ---------------------------------------------------------------------------
// Rounded corners: what `corner_radius` costs per frame
// ---------------------------------------------------------------------------

/// Frames per timed run in [`rounded_corners_cost`]. Fewer than [`ROUNDS`]:
/// every frame here composites real client textures at full damage, so one
/// frame costs milliseconds, not microseconds.
const ROUNDED_ROUNDS: u32 = 200;

/// Timed runs per tier. Tiers alternate within a run (square, rounded,
/// square, rounded, ...) so a thermal or noisy-neighbor drift lands on both
/// tiers alike instead of flattering whichever ran first.
const ROUNDED_RUNS: u32 = 12;

/// Frames after a radius switch before timing starts: the switch repaints
/// every ring buffer once, and that one-off must not land in the average.
const ROUNDED_WARMUP: u32 = 30;

/// The radius under test: a value people actually configure.
const ROUNDED_RADIUS: i32 = 12;

/// What the bench client can be told to do.
#[derive(Debug)]
enum RoundedStep {
    /// Map a toplevel (no buffer yet) and report its index.
    Map,
    /// Attach a `w` x `h` solid-`color` buffer to the `index`th surface and
    /// commit, so the drawn window is exactly that size at its placement.
    Attach {
        index: usize,
        w: i32,
        h: i32,
        color: [u8; 4],
    },
}

#[derive(Debug)]
enum RoundedAck {
    Done,
}

#[derive(Default)]
struct RoundedClient {
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    wm_base: Option<xdg_wm_base::XdgWmBase>,
    serial: Option<u32>,
}

impl Dispatch<wl_registry::WlRegistry, ()> for RoundedClient {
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
            client.compositor = Some(registry.bind(name, version.min(4), qh, ()));
        } else if interface == wl_shm::WlShm::interface().name {
            client.shm = Some(registry.bind(name, version.min(1), qh, ()));
        } else if interface == xdg_wm_base::XdgWmBase::interface().name {
            client.wm_base = Some(registry.bind(name, version.min(1), qh, ()));
        }
    }
}

impl Dispatch<xdg_wm_base::XdgWmBase, ()> for RoundedClient {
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

impl Dispatch<xdg_surface::XdgSurface, ()> for RoundedClient {
    fn event(
        client: &mut Self,
        surface: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            surface.ack_configure(serial);
            client.serial = Some(serial);
        }
    }
}

wayland_client::delegate_noop!(RoundedClient: ignore wl_compositor::WlCompositor);
wayland_client::delegate_noop!(RoundedClient: ignore wl_shm::WlShm);
wayland_client::delegate_noop!(RoundedClient: ignore wl_shm_pool::WlShmPool);
wayland_client::delegate_noop!(RoundedClient: ignore wl_buffer::WlBuffer);
wayland_client::delegate_noop!(RoundedClient: ignore wl_surface::WlSurface);
wayland_client::delegate_noop!(RoundedClient: ignore xdg_toplevel::XdgToplevel);

fn run_rounded_client(
    stream: UnixStream,
    steps: Receiver<RoundedStep>,
    acks: Sender<RoundedAck>,
) -> Result<(), String> {
    let conn = Connection::from_socket(stream).map_err(|e| e.to_string())?;
    let mut queue = conn.new_event_queue();
    let qh = queue.handle();
    let mut client = RoundedClient::default();
    conn.display().get_registry(&qh, ());
    queue.roundtrip(&mut client).map_err(|e| e.to_string())?;

    let compositor = client.compositor.clone().ok_or("no wl_compositor")?;
    let shm = client.shm.clone().ok_or("no wl_shm")?;
    let wm_base = client.wm_base.clone().ok_or("no xdg_wm_base")?;
    let mut surfaces: Vec<wl_surface::WlSurface> = Vec::new();
    // Per surface, the buffer it shows: destroyed once the next one is
    // committed, as a real client does, so a scene that re-attaches every
    // frame does not pile up buffers (and their fds) past the per-client
    // bound.
    let mut shown: Vec<Option<wl_buffer::WlBuffer>> = Vec::new();

    while let Ok(step) = steps.recv() {
        match step {
            RoundedStep::Map => {
                let surface = compositor.create_surface(&qh, ());
                let xdg = wm_base.get_xdg_surface(&surface, &qh, ());
                let toplevel = xdg.get_toplevel(&qh, ());
                toplevel.set_title("rounded-bench".into());
                surface.commit();
                queue.roundtrip(&mut client).map_err(|e| e.to_string())?;
                surfaces.push(surface);
                shown.push(None);
                acks.send(RoundedAck::Done).map_err(|e| e.to_string())?;
            }
            RoundedStep::Attach { index, w, h, color } => {
                let stride = w * 4;
                let len = (stride * h) as usize;
                let fd = rustix::fs::memfd_create(
                    "scoot-rounded-bench",
                    rustix::fs::MemfdFlags::CLOEXEC,
                )
                .expect("a memfd");
                let mut file = std::fs::File::from(fd);
                let bytes: Vec<u8> = color.iter().copied().cycle().take(len).collect();
                file.write_all(&bytes).expect("a filled pool file");
                let pool = shm.create_pool(file.as_fd(), len as i32, &qh, ());
                let buffer = pool.create_buffer(0, w, h, stride, wl_shm::Format::Argb8888, &qh, ());
                pool.destroy();
                let surface = &surfaces[index];
                surface.attach(Some(&buffer), 0, 0);
                surface.damage_buffer(0, 0, w, h);
                surface.commit();
                if let Some(previous) = shown[index].replace(buffer) {
                    previous.destroy();
                }
                queue.roundtrip(&mut client).map_err(|e| e.to_string())?;
                acks.send(RoundedAck::Done).map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

type RoundedFixture = Harness<RoundedStep, RoundedAck>;

/// Maps `windows` clients and sizes each buffer to its live placement (or a
/// multiple of it for the overhang scene), so the drawn content and the
/// rounding clip agree exactly as they do in a production session.
fn rounded_scene(windows: usize, overhang: i32) -> RoundedFixture {
    let mut fixture = RoundedFixture::headless(Appearance::default(), CANVAS);
    fixture.spawn(run_rounded_client);
    for _ in 0..windows {
        fixture.run(RoundedStep::Map);
    }
    let arrangement = fixture.state.world.arrange();
    assert_eq!(
        arrangement.placements.len(),
        windows,
        "every mapped client must have a placement"
    );
    // Distinct opaque colors per window, so occlusion (or its absence) is
    // what the pixels say, not an assumption.
    let colors: [[u8; 4]; 3] = [
        [0x00, 0x00, 0xFF, 0xFF],
        [0x00, 0xFF, 0x00, 0xFF],
        [0xFF, 0x00, 0x00, 0xFF],
    ];
    for (index, placement) in arrangement.placements.iter().enumerate() {
        fixture.run(RoundedStep::Attach {
            index,
            w: placement.rect.w * overhang,
            h: placement.rect.h * overhang,
            color: colors[index % colors.len()],
        });
    }
    fixture
}

/// Times `rounds` frames at `radius`, after a warmup that absorbs the ring
/// repaints the switch caused.
fn time_rounded_tier(fixture: &mut RoundedFixture, radius: i32, rounds: u32) -> Duration {
    fixture.state.appearance.corner_radius = radius;
    render_frames(fixture, ROUNDED_WARMUP);
    render_frames(fixture, rounds)
}

/// What one frame costs with square vs rounded windows, on scenes with real
/// client content:
///
/// - **single**: one window. Nothing is behind it, so this isolates the
///   clip-filter overhead (damage rects minus the corner staircases, plus
///   the extra composite ops) from any opacity effect.
/// - **tiled3**: three windows tiling the output. The realistic session:
///   adjacent windows, gaps, one painted ring each.
/// - **overhang3**: the same three windows with double-size buffers, the
///   shape a shrink still in flight has (content bleeding past its
///   placement into the neighbor). The bleed draws on both tiers -- the
///   rounded clip cuts only the corner staircases, at the placement's
///   corners (a window's committed size is clamped to its slot before it
///   becomes the clip; see `drawn.rs`) -- so this scene prices the clip on
///   content that overlaps its neighbors.
/// - **float1**: the three tiled windows with the last one floated
///   (`toggle-floating`) at the size it drew: a painted ring drawn over the
///   windows beneath it, the floating layer's interleaved ring path (see
///   `render/elements.rs`). Not in trees before floating windows existed.
///
/// Tiers alternate per run and the table reports min/median/max per tier:
/// this is a VM sharing a host's cores (see `render_frame_cost`), so a
/// single number per tier says nothing about whether a delta is real.
#[test]
#[ignore = "prints per-frame render timings for a human; asserts nothing"]
fn rounded_corners_cost() {
    let renderer = test_renderer();
    for (label, windows, overhang, float) in [
        ("single", 1, 1, false),
        ("tiled3", 3, 1, false),
        ("overhang3", 3, 2, false),
        ("float1", 3, 1, true),
    ] {
        let mut fixture = rounded_scene(windows, overhang);
        if float {
            fixture.state.act(scoot_core::Action::ToggleFloating);
            fixture.settle();
            assert!(
                fixture
                    .state
                    .world
                    .arrange()
                    .placements
                    .iter()
                    .any(|p| p.floating && p.visible),
                "the float1 scene has no visible floating window"
            );
        }
        let mut square: Vec<Duration> = Vec::with_capacity(ROUNDED_RUNS as usize);
        let mut rounded: Vec<Duration> = Vec::with_capacity(ROUNDED_RUNS as usize);
        // Paired deltas: each run's rounded batch minus its own square
        // batch, so a drift between runs cannot flatter either tier. The
        // median of these is the number to compare against the medians'
        // delta below; when they disagree, the paired one is honest.
        let mut paired: Vec<f64> = Vec::with_capacity(ROUNDED_RUNS as usize);
        for _ in 0..ROUNDED_RUNS {
            let square_total = time_rounded_tier(&mut fixture, 0, ROUNDED_ROUNDS);
            let rounded_total = time_rounded_tier(&mut fixture, ROUNDED_RADIUS, ROUNDED_ROUNDS);
            paired.push(rounded_total.as_nanos() as f64 / square_total.as_nanos() as f64 - 1.0);
            square.push(square_total);
            rounded.push(rounded_total);
        }
        let summarize = |samples: &mut Vec<Duration>| {
            samples.sort();
            let median = samples[samples.len() / 2] / ROUNDED_ROUNDS;
            (
                samples[0] / ROUNDED_ROUNDS,
                median,
                samples[samples.len() - 1] / ROUNDED_ROUNDS,
            )
        };
        let (square_min, square_med, square_max) = summarize(&mut square);
        let (round_min, round_med, round_max) = summarize(&mut rounded);
        let delta = round_med.as_nanos() as f64 / square_med.as_nanos() as f64 - 1.0;
        paired.sort_by(|a, b| a.total_cmp(b));
        let paired_med = paired[paired.len() / 2];
        let paired_min = paired[0];
        let paired_max = paired[paired.len() - 1];
        println!(
            "rounded [{renderer}], {label}: square min/median/max {square_min:?}/{square_med:?}/{square_max:?} \
             vs radius {ROUNDED_RADIUS} {round_min:?}/{round_med:?}/{round_max:?} \
             per frame ({ROUNDED_ROUNDS} frames x {ROUNDED_RUNS} alternating runs, {CANVAS}x{CANVAS}); \
             median delta {:+.1}%, paired min/median/max {:+.1}%/{:+.1}%/{:+.1}%",
            delta * 100.0,
            paired_min * 100.0,
            paired_med * 100.0,
            paired_max * 100.0
        );
    }
}

// ---------------------------------------------------------------------------
// A client that changes its committed size every frame
// ---------------------------------------------------------------------------

/// Frames per timed batch in [`rounded_resize_churn_cost`]. Each one is a
/// client commit of a fresh full-window buffer plus a frame, so batches are
/// small.
const CHURN_FRAMES: u32 = 60;

/// The painted ring's key includes the size the window *drew*
/// (`drawn.rs`), so a client whose committed size changes on every commit
/// -- a video changing resolution, a toolkit mid interactive resize, or a
/// client doing it on purpose -- repaints and re-imports its two ring strips
/// on every such commit, where on `main` only a layout change could. This
/// prices that against the same client committing the same size each
/// frame: both tiers pay for a fresh full-window client buffer per frame (the
/// client's own cost, which it pays for every frame it changes anything),
/// and differ only in whether the ring's key changes.
#[test]
#[ignore = "prints per-frame render timings for a human; asserts nothing"]
fn rounded_resize_churn_cost() {
    let renderer = test_renderer();
    let mut fixture = rounded_scene(1, 1);
    fixture.state.appearance.corner_radius = ROUNDED_RADIUS;
    let slot = fixture.state.world.arrange().placements[0].rect;
    let color = [0x00, 0x00, 0xFF, 0xFF];
    let batch = |fixture: &mut RoundedFixture, alternate: bool| {
        let start = Instant::now();
        for frame in 0..CHURN_FRAMES {
            let shrink = if alternate && frame % 2 == 1 { 7 } else { 0 };
            fixture.run(RoundedStep::Attach {
                index: 0,
                w: slot.w - shrink,
                h: slot.h - shrink,
                color,
            });
            render_frames(fixture, 1);
        }
        start.elapsed() / CHURN_FRAMES
    };
    batch(&mut fixture, true);
    let mut steady: Vec<Duration> = Vec::new();
    let mut churn: Vec<Duration> = Vec::new();
    let mut paired: Vec<f64> = Vec::new();
    for _ in 0..ROUNDED_RUNS {
        let same = batch(&mut fixture, false);
        let alternating = batch(&mut fixture, true);
        paired.push(alternating.as_nanos() as f64 / same.as_nanos() as f64 - 1.0);
        steady.push(same);
        churn.push(alternating);
    }
    steady.sort();
    churn.sort();
    paired.sort_by(|a, b| a.total_cmp(b));
    let median = |v: &[Duration]| v[v.len() / 2];
    println!(
        "resize churn [{renderer}], one window radius {ROUNDED_RADIUS}: same size every commit \
         min/median {:?}/{:?} vs a different size every commit {:?}/{:?} per commit+frame \
         ({CHURN_FRAMES} x {ROUNDED_RUNS} alternating runs, {CANVAS}x{CANVAS}); paired \
         min/median/max {:+.1}%/{:+.1}%/{:+.1}%",
        steady[0],
        median(&steady),
        churn[0],
        median(&churn),
        paired[0] * 100.0,
        paired[paired.len() / 2] * 100.0,
        paired[paired.len() - 1] * 100.0,
    );
}

// ---------------------------------------------------------------------------
// Look layer (live-looks wave 2): the reload without `apply()`, and the D15
// rounded-corner verdict at 1, 10 and 50 windows
// ---------------------------------------------------------------------------

/// What a ring-only reload costs with the old path (`apply()`, which
/// re-arranges and reconfigures every window) against the new one (a redraw:
/// every ring/background reader takes `State::appearance` live). Times the
/// compositor-side work only -- no client round trips, since no client is
/// mapped here (see the module doc) -- plus the frame that draws the new
/// ring. Run by hand like the rest of this file:
///
/// ```text
/// cargo test --release -p scoot --bin scoot look_reload_ring_cost -- --ignored --nocapture
/// ```
#[test]
#[ignore = "prints reload timings for a human; asserts nothing"]
fn look_reload_ring_cost() {
    use crate::compositor::reload::LookLayerState;

    let renderer = test_renderer();
    for windows in [1u64, 10, 50] {
        let mut with_apply: Vec<Duration> = Vec::new();
        let mut with_redraw: Vec<Duration> = Vec::new();
        for _ in 0..RUNS {
            // The old path: mutate the ring, then `apply()` and draw.
            let mut fixture = scene(windows);
            render_frames(&mut fixture, WARMUP);
            let started = Instant::now();
            fixture.state.appearance.focus_ring_active_color =
                crate::compositor::decorations::Color::new(1.0, 0.0, 0.0, 1.0);
            fixture.state.apply();
            render_frames(&mut fixture, 1);
            with_apply.push(started.elapsed());

            // The new path: the same mutation through a real reload, which
            // redraws without `apply()`.
            let mut fixture = scene(windows);
            render_frames(&mut fixture, WARMUP);
            let layer = crate::compositor::look_layer::Fragment {
                text: "[appearance]\nfocus_ring_active_color = \"#FF0000\"\n".to_owned(),
                identity: crate::compositor::look_layer::LookIdentity {
                    name: Some("bench".to_owned()),
                    source_hash: "bench".to_owned(),
                },
            };
            let started = Instant::now();
            let response = fixture
                .state
                .reload_with_state(LookLayerState::Present(layer));
            render_frames(&mut fixture, 1);
            with_redraw.push(started.elapsed());
            debug_assert!(
                matches!(response, scoot_ipc::Response::Reloaded { .. }),
                "the bench reload applied: {response:?}"
            );
        }
        with_apply.sort();
        with_redraw.sort();
        let median = |v: &[Duration]| v[v.len() / 2];
        println!(
            "look reload [{renderer}], {windows} windows: ring change + apply + frame \
             min/median {:?}/{:?} vs reload (redraw, no apply) + frame {:?}/{:?} \
             ({RUNS} runs, {CANVAS}x{CANVAS})",
            with_apply[0],
            median(&with_apply),
            with_redraw[0],
            median(&with_redraw),
        );
    }
}

/// D15's condition: the per-frame cost of rounded corners on the default CPU
/// (pixman) renderer at 1, 10 and 50 windows, with real client content (see
/// [`rounded_corners_cost`] for the scene shapes and the alternating-tier
/// method). The shipped looks carry a nonzero radius only if this is
/// acceptable.
#[test]
#[ignore = "prints per-frame render timings for a human; asserts nothing"]
fn look_rounded_corners_cost_windows() {
    let renderer = test_renderer();
    for windows in [1usize, 10, 50] {
        let mut fixture = rounded_scene(windows, 1);
        let mut square: Vec<Duration> = Vec::with_capacity(ROUNDED_RUNS as usize);
        let mut rounded: Vec<Duration> = Vec::with_capacity(ROUNDED_RUNS as usize);
        let mut paired: Vec<f64> = Vec::with_capacity(ROUNDED_RUNS as usize);
        for _ in 0..ROUNDED_RUNS {
            let square_total = time_rounded_tier(&mut fixture, 0, ROUNDED_ROUNDS);
            let rounded_total = time_rounded_tier(&mut fixture, ROUNDED_RADIUS, ROUNDED_ROUNDS);
            paired.push(rounded_total.as_nanos() as f64 / square_total.as_nanos() as f64 - 1.0);
            square.push(square_total);
            rounded.push(rounded_total);
        }
        let summarize = |samples: &mut Vec<Duration>| {
            samples.sort();
            (
                samples[0] / ROUNDED_ROUNDS,
                samples[samples.len() / 2] / ROUNDED_ROUNDS,
                samples[samples.len() - 1] / ROUNDED_ROUNDS,
            )
        };
        let (square_min, square_med, square_max) = summarize(&mut square);
        let (round_min, round_med, round_max) = summarize(&mut rounded);
        paired.sort_by(|a, b| a.total_cmp(b));
        println!(
            "look rounded [{renderer}], {windows} windows: square min/median/max \
             {square_min:?}/{square_med:?}/{square_max:?} vs radius {ROUNDED_RADIUS} \
             {round_min:?}/{round_med:?}/{round_max:?} per frame ({ROUNDED_ROUNDS} frames x \
             {ROUNDED_RUNS} alternating runs, {CANVAS}x{CANVAS}); paired min/median/max \
             {:+.1}%/{:+.1}%/{:+.1}%",
            paired[0] * 100.0,
            paired[paired.len() / 2] * 100.0,
            paired[paired.len() - 1] * 100.0,
        );
    }
}

/// The translucent-bar compositor-cost micro-bench: what the pixman tier
/// pays to composite the bar's own strip, opaque vs translucent, at 1x and
/// 2x. A measurement, not a check (`#[ignore]`): it asserts nothing about
/// speed, it prints `strip` timing lines. Run it against the build that
/// is being measured, release (a debug build says nothing about a blend):
///
/// ```sh
/// taskset -c 2 cargo test -p scoot --release --bin scoot -- --ignored --nocapture translucent_strip
/// ```
///
/// Under `cargo test`, not nextest: blend timing wants one process left
/// alone, the way the headless frame benches above run under `cargo test`
/// for the same reason.
///
/// What path this benches, verified against the pinned Smithay source
/// (fork rev `b65cbc5`, `src/backend/renderer/pixman/mod.rs`
/// `render_texture_from_to`): the pixman backend picks `OVER` vs `SRC`
/// solely from the source image's format (`has_alpha`: `Argb8888` blends,
/// `Xrgb8888` blits) and ignores the `_opaque_regions` parameter. The
/// opaque region still matters one layer up: the damage tracker
/// (`src/backend/renderer/damage/mod.rs`) skips elements fully occluded by
/// opaque regions above them, so an opaque bar lets the compositor skip
/// what is behind it while a translucent one blends over it. This bench
/// drives the real `render_texture_from_to` entry with the real formats
/// scootbar commits (`daemon/canvas.rs`: `Argb8888` when
/// `Style::translucent()`, else `Xrgb8888`) and the real opaque regions
/// scootbar sets (`daemon/canvas.rs` `set_opaque_region`: the whole strip
/// when opaque, `None` when translucent), over a 1920x40 strip at 1x and
/// 2x. The damage-occlusion half is covered by the headless live run in
/// `crates/scootbar/tests/translucent_cost_bench.rs`, where a floating
/// window moves under the bar: no in-process timer can see culling.
#[test]
#[ignore = "a measurement: run it with --ignored only"]
fn translucent_strip_blend_cost() {
    use smithay::backend::allocator::Fourcc;
    use smithay::backend::renderer::pixman::PixmanRenderer;
    use smithay::backend::renderer::{Bind, Frame, ImportMem, Offscreen, Renderer};
    use smithay::utils::{Buffer, Physical, Rectangle, Transform};

    fn median_and_p5(samples: &mut [Duration]) -> (Duration, Duration) {
        samples.sort_unstable();
        (samples[samples.len() / 2], samples[samples.len() / 20])
    }

    // The bar's committed color (#102030) as little-endian bytes:
    // XRGB8888 for the opaque bar, premultiplied ARGB8888 at alpha 179
    // (0.70, the lowest shipped look opacity) for the translucent one.
    const BAR_R: u8 = 0x10;
    const BAR_G: u8 = 0x20;
    const BAR_B: u8 = 0x30;
    const ALPHA: u16 = 179;
    let premul = |c: u8| ((u16::from(c) * ALPHA + 127) / 255) as u8;
    let (pr, pg, pb) = (premul(BAR_R), premul(BAR_G), premul(BAR_B));
    // BGRA byte order (little-endian Argb8888/Xrgb8888).
    let opaque_px = [BAR_B, BAR_G, BAR_R, 0xFF];
    let transl_px = [pb, pg, pr, ALPHA as u8];

    let iters = 300usize;
    let per_round = 20usize;
    let rounds = iters / per_round;
    let passes = 2u32;
    println!(
        "scenario scale format surface-px median-us(best of {passes} passes) p5-us(best of {passes} passes)"
    );
    for (tag, w, h) in [("1x", 1920, 40), ("2x", 3840, 80)] {
        let pixels = w as u64 * h as u64;
        let output_size: smithay::utils::Size<i32, Physical> = (w, h).into();
        let mut opaque_best: Option<(Duration, Duration)> = None;
        let mut transl_best: Option<(Duration, Duration)> = None;
        for _ in 0..passes {
            let mut renderer = PixmanRenderer::new().expect("a pixman renderer");
            let mut image = renderer
                .create_buffer(Fourcc::Argb8888, (w, h).into())
                .expect("a target image");
            let mut target = renderer.bind(&mut image).expect("a framebuffer");
            let opaque_data = opaque_px.repeat((w * h) as usize);
            let transl_data = transl_px.repeat((w * h) as usize);
            let opaque_tex = renderer
                .import_memory(&opaque_data, Fourcc::Xrgb8888, (w, h).into(), false)
                .expect("an opaque strip texture");
            let transl_tex = renderer
                .import_memory(&transl_data, Fourcc::Argb8888, (w, h).into(), false)
                .expect("a translucent strip texture");
            let src = Rectangle::<f64, Buffer>::from_size((w as f64, h as f64).into());
            let dst = Rectangle::<i32, Physical>::from_size((w, h).into());
            let damage = [dst];
            // What scootbar actually sets: the whole strip opaque when the
            // bar is opaque, none of it when translucent.
            let opaque_regions = [dst];
            let no_regions: [Rectangle<i32, Physical>; 0] = [];
            // Warm both paths before timing (fault pages, fill caches).
            for _ in 0..10 {
                {
                    let mut frame = renderer
                        .render(&mut target, output_size, Transform::Normal)
                        .expect("a frame");
                    frame
                        .render_texture_from_to(
                            &opaque_tex,
                            src,
                            dst,
                            &damage,
                            &opaque_regions,
                            Transform::Normal,
                            1.0,
                        )
                        .expect("an opaque blit");
                }
                {
                    let mut frame = renderer
                        .render(&mut target, output_size, Transform::Normal)
                        .expect("a frame");
                    frame
                        .render_texture_from_to(
                            &transl_tex,
                            src,
                            dst,
                            &damage,
                            &no_regions,
                            Transform::Normal,
                            1.0,
                        )
                        .expect("a translucent blend");
                }
            }
            let mut opaque_samples = Vec::with_capacity(iters);
            let mut transl_samples = Vec::with_capacity(iters);
            for round in 0..rounds {
                // Rotate who goes first each round so a frequency swing
                // lands on both configs instead of biasing one.
                for slot in 0..2 {
                    let slot = (slot + round) % 2;
                    for _ in 0..per_round {
                        let start = Instant::now();
                        {
                            let mut frame = renderer
                                .render(&mut target, output_size, Transform::Normal)
                                .expect("a frame");
                            if slot == 0 {
                                frame
                                    .render_texture_from_to(
                                        &opaque_tex,
                                        src,
                                        dst,
                                        &damage,
                                        &opaque_regions,
                                        Transform::Normal,
                                        1.0,
                                    )
                                    .expect("an opaque blit");
                            } else {
                                frame
                                    .render_texture_from_to(
                                        &transl_tex,
                                        src,
                                        dst,
                                        &damage,
                                        &no_regions,
                                        Transform::Normal,
                                        1.0,
                                    )
                                    .expect("a translucent blend");
                            }
                        }
                        let elapsed = start.elapsed();
                        if slot == 0 {
                            opaque_samples.push(elapsed);
                        } else {
                            transl_samples.push(elapsed);
                        }
                    }
                }
            }
            let opaque = median_and_p5(&mut opaque_samples);
            let transl = median_and_p5(&mut transl_samples);
            opaque_best =
                Some(opaque_best.map_or(opaque, |(m, p)| (m.min(opaque.0), p.min(opaque.1))));
            transl_best =
                Some(transl_best.map_or(transl, |(m, p)| (m.min(transl.0), p.min(transl.1))));
        }
        let (om, op) = opaque_best.expect("measured");
        let (tm, tp) = transl_best.expect("measured");
        println!(
            "strip {tag} opaque(XRGB8888/SRC) {pixels} {:.1} {:.1}",
            om.as_secs_f64() * 1e6,
            op.as_secs_f64() * 1e6,
        );
        println!(
            "strip {tag} translucent(ARGB8888/OVER) {pixels} {:.1} {:.1}",
            tm.as_secs_f64() * 1e6,
            tp.as_secs_f64() * 1e6,
        );
    }
}

// ---------------------------------------------------------------------------
// Chrome cross-fade: what a frame costs while a look change fades the rings
// ---------------------------------------------------------------------------

/// Frames per timed run in [`chrome_fade_frame_cost`]: a 500 ms fade at
/// 60 Hz is 30 of them.
const FADE_FRAMES: u32 = 30;

/// What one frame costs while the window chrome cross-fades, against a
/// steady frame and against recoloring every ring every frame by writing
/// `State::appearance` directly (the per-frame work a fade has to pay at
/// minimum: what a ring color change cost before the in-place recolor).
/// Rounded rings (radius 12, the shipped looks' shape) at 1, 10 and 50
/// windows, so the painted path, the one a recolor repaints, is measured;
/// each glow off and at 0.35 (the shipped looks' `focus_ring_glow`), where
/// every fade frame also repaints the glow's eight tiles (in its scratch
/// set; the direct-write recolor paints and caches a set per frame).
///
/// ```text
/// cargo test --release -p scoot --bin scoot chrome_fade_frame_cost -- --ignored --nocapture
/// ```
#[test]
#[ignore = "prints per-frame render timings for a human; asserts nothing"]
fn chrome_fade_frame_cost() {
    use crate::compositor::chrome_fade::{Chrome, ChromeFade};
    use crate::compositor::decorations::Color;

    let renderer = test_renderer();
    for (windows, glow) in [1u64, 10, 50]
        .into_iter()
        .flat_map(|windows| [(windows, 0.0f32), (windows, 0.35)])
    {
        let mut fixture = scene(windows);
        fixture.state.appearance.corner_radius = 12;
        fixture.state.appearance.focus_ring_glow = glow;
        render_frames(&mut fixture, WARMUP);
        let mut steady = Vec::new();
        let mut recolor = Vec::new();
        let mut fading = Vec::new();
        for _ in 0..RUNS {
            steady.push(render_frames(&mut fixture, FADE_FRAMES) / FADE_FRAMES);

            let started = Instant::now();
            for frame in 0..FADE_FRAMES {
                let v = frame as f32 / FADE_FRAMES as f32;
                fixture.state.appearance.focus_ring_active_color = Color::new(v, 0.4, 1.0 - v, 1.0);
                fixture.state.appearance.focus_ring_inactive_color = Color::new(0.3, v, 0.3, 1.0);
                fixture.state.request_render();
                fixture.state.render();
            }
            recolor.push(started.elapsed() / FADE_FRAMES);

            // Each frame at its own point of a 500 ms fade, as a 60 Hz
            // fade lands one: a fresh `ChromeFade` started that far back
            // (its four OKLab conversions are inside the timing).
            let from = Chrome::of(&fixture.state.appearance);
            let to = Chrome {
                active: Color::new(0.2, 0.33, 0.6, 1.0),
                inactive: Color::new(0.11, 0.14, 0.2, 1.0),
                tint: 0.0,
                glow,
            };
            let paper = [
                Color::new(0.08, 0.09, 0.08, 1.0),
                Color::new(0.97, 0.95, 0.92, 1.0),
            ];
            let fade =
                scoot_rt::fade::Fade::new(500, scoot_rt::fade::Easing::Linear).expect("a fade");
            let started = Instant::now();
            for frame in 0..FADE_FRAMES {
                let back = Duration::from_millis(u64::from(frame) * 500 / u64::from(FADE_FRAMES));
                fixture.state.chrome_fade =
                    ChromeFade::new(from, to, paper, fade, Instant::now() - back);
                fixture.state.request_render();
                fixture.state.render();
            }
            fading.push(started.elapsed() / FADE_FRAMES);
            fixture.state.chrome_fade = None;
        }
        for samples in [&mut steady, &mut recolor, &mut fading] {
            samples.sort();
        }
        let median = |v: &[Duration]| v[v.len() / 2];
        println!(
            "chrome fade [{renderer}], {windows} windows, radius 12, glow {glow}: steady min/median {:?}/{:?}, \
             ring recolor every frame {:?}/{:?}, fade frame {:?}/{:?} per frame \
             ({FADE_FRAMES} frames x {RUNS} runs, {CANVAS}x{CANVAS})",
            steady[0],
            median(&steady),
            recolor[0],
            median(&recolor),
            fading[0],
            median(&fading),
        );
    }
}
