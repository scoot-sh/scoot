//! `scootlaunch --switcher`: scoot's Alt+Tab window switcher, drawn.
//!
//! scoot owns the switcher -- the focus history, the cycle, every key --
//! and says what to show on its `switcher` event (see the compositor's
//! `switcher.rs`). This draws it: a centered strip of cards on an overlay
//! layer surface on the output the cycle opened on, one card per window
//! (its app icon on its app color, its title, and where it sits: the
//! workspace number and its column in the strip), the selected card lifted,
//! washed in its app's color and ringed in the color the window's own focus
//! ring takes. A click on a card commits to it.
//!
//! It takes no keyboard (keyboard interactivity none): the keys stay
//! scoot's, so the switcher works the same with this missing, crashed or
//! slow. scoot starts it on the first Alt+Tab and it stays, holding no
//! surface and no buffer between cycles, idle in `poll` on its two sockets
//! with no timeout: no wakeups while no cycle is open. One instance per
//! Wayland display (a lock file in `$XDG_RUNTIME_DIR`); a second exits 0.
//! scoot going away ends it.

mod feed;
mod model;
mod paint;

#[cfg(test)]
mod tests;

use std::fs::File;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use scoot_rt::print::warn;
use scootui::output::Size;
use scootui::outputs::Frame;
use scootui::surfaces::{Buffers, Demand, Effect, Globals, LayerLive, LayerSpec, Plan};
use scootui::text::Text;
use wayland_client::protocol::{
    wl_buffer, wl_compositor, wl_output, wl_pointer, wl_region, wl_registry, wl_seat, wl_shm,
    wl_shm_pool, wl_surface,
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

use crate::index::Entry;
use crate::look::Look;
use crate::stage::{Scene, Stage};
use model::{Change, Model};

/// The layer-shell namespace: not `scootlaunch`, which scoot closes on a
/// click outside (the launcher's dismiss).
const NAMESPACE: &str = "scootlaunch-switcher";
/// evdev `BTN_LEFT`.
const BTN_LEFT: u32 = 0x110;
/// How stale the desktop index may be when a cycle opens before it is
/// read again (for an app installed since): the cache makes a re-read a
/// stat walk, and once a minute bounds even that.
const INDEX_TTL: Duration = Duration::from_secs(60);
/// The smallest scale factor drawn at.
const MIN_FACTOR: f64 = 0.25;

/// What `--switcher` opens with: the panel options it shares.
pub struct Options {
    pub font: Option<PathBuf>,
    pub config: Option<PathBuf>,
    pub lenient: bool,
}

/// Runs the switcher UI until scoot goes away (0), or fails to start (1).
pub fn run(opts: Options) -> i32 {
    let Some(_instance) = claim_instance() else {
        // Another switcher UI already draws for this display.
        return 0;
    };
    let Some(socket) = scoot_ipc::socket_path() else {
        warn(format_args!(
            "scootlaunch: --switcher needs scoot's socket (SCOOT_SOCKET or XDG_RUNTIME_DIR)"
        ));
        return 1;
    };
    let mut feed = match feed::Feed::subscribe(&socket) {
        Ok(feed) => feed,
        Err(error) => {
            warn(format_args!(
                "scootlaunch: cannot follow scoot's switcher at {}: {error}",
                socket.display()
            ));
            return 1;
        }
    };
    let config = match &opts.config {
        Some(path) => match crate::config::load(path) {
            Ok(config) => config,
            Err(error) => {
                warn(format_args!("scootlaunch: {error}"));
                return 1;
            }
        },
        None => match std::fs::read(crate::config::default_path()) {
            Ok(bytes) => crate::config::parse(&bytes).unwrap_or_default(),
            Err(_) => crate::config::Config::default(),
        },
    };
    let config_path = opts
        .config
        .clone()
        .unwrap_or_else(crate::config::default_path);
    let (mut look, mut notes) = crate::look::load(None);
    crate::look::apply_user(&mut look, &config, &config_path, &mut notes);
    for note in &notes {
        warn(format_args!("scootlaunch: {note}"));
    }
    look.settle();
    let given = opts.font.clone().or_else(|| config.font.map(PathBuf::from));
    let spec = scootui::font::Spec {
        given: given.as_deref(),
        file: look.font_file.as_deref(),
        family: &look.font_family,
        body: look.font_weight,
        ..scootui::font::Spec::default()
    };
    let text = match scootui::font::text_with(&spec) {
        Ok((text, note)) => {
            if let Some(note) = note {
                warn(format_args!("scootlaunch: {note}"));
            }
            text
        }
        Err(error) => {
            warn(format_args!("scootlaunch: {error}"));
            return 1;
        }
    };
    let conn = match Connection::connect_to_env() {
        Ok(conn) => conn,
        Err(error) => {
            warn(format_args!(
                "scootlaunch: cannot reach the Wayland display: {error}"
            ));
            return 1;
        }
    };
    let mut queue = conn.new_event_queue();
    let qh = queue.handle();
    let _registry = conn.display().get_registry(&qh, ());
    let mut app = App::new(look, text, socket, opts.lenient);
    if queue.roundtrip(&mut app).is_err() || queue.roundtrip(&mut app).is_err() {
        warn(format_args!("scootlaunch: the Wayland connection failed"));
        return 1;
    }
    if app.compositor.is_none() || app.shm.is_none() || app.layer_shell.is_none() {
        warn(format_args!(
            "scootlaunch: --switcher needs wl_compositor, wl_shm and zwlr_layer_shell_v1"
        ));
        return 1;
    }
    app.drive(&conn, &mut queue, &mut feed)
}

/// Takes this display's switcher lock, `None` when another instance
/// holds it. Held for the process's life by the returned file.
fn claim_instance() -> Option<File> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|dir| !dir.is_empty())
        .map_or_else(std::env::temp_dir, PathBuf::from);
    let display = std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-0".into());
    let name: String = display
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let path = dir.join(format!("scootlaunch-switcher-{name}.lock"));
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .ok()?;
    rustix::fs::flock(&file, rustix::fs::FlockOperation::NonBlockingLockExclusive).ok()?;
    Some(file)
}

/// One bound output: its connector name (`wl_output` v4) and scale.
struct OutputEntry {
    /// The registry name it was bound from, which `global_remove` names.
    global: u32,
    proxy: wl_output::WlOutput,
    name: Option<String>,
    scale: i32,
    /// The current mode's width, in pixels.
    width: i32,
}

struct App {
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    layer_shell: Option<ZwlrLayerShellV1>,
    viewporter: Option<WpViewporter>,
    fractional: Option<WpFractionalScaleManagerV1>,
    seat: Option<wl_seat::WlSeat>,
    pointer: Option<wl_pointer::WlPointer>,
    outputs: Vec<OutputEntry>,

    live: Option<LayerLive>,
    demand: Demand,
    buffers: Buffers,
    stage: Option<Stage>,
    configured: Option<(u32, u32)>,
    /// The logical panel size the surface was last sized for, and the
    /// shadow's room around it.
    panel: (u32, u32),
    room: (u32, u32),
    dirty: bool,
    region_sent: bool,

    model: Model,
    range: std::ops::Range<usize>,
    look: Look,
    text: Text,
    icons: crate::icons::Cache,
    icon_bases: Vec<PathBuf>,
    apps: Vec<Entry>,
    apps_read: Option<Instant>,
    lenient: bool,
    socket: PathBuf,

    pointer_at: Option<(f64, f64)>,
}

impl App {
    fn new(look: Look, text: Text, socket: PathBuf, lenient: bool) -> Self {
        let stage = (crate::stage::room(look.shadow) != (0, 0)).then(|| Stage::new(look.shadow));
        Self {
            compositor: None,
            shm: None,
            layer_shell: None,
            viewporter: None,
            fractional: None,
            seat: None,
            pointer: None,
            outputs: Vec::new(),
            live: None,
            demand: Demand::new(),
            buffers: Buffers::new(c"scootlaunch-switcher"),
            room: crate::stage::room(look.shadow),
            stage,
            configured: None,
            panel: (0, 0),
            dirty: false,
            region_sent: false,
            model: Model::default(),
            range: 0..0,
            look,
            text,
            icons: crate::icons::Cache::default(),
            icon_bases: crate::icons::theme_bases(),
            apps: Vec::new(),
            apps_read: None,
            lenient,
            socket,
            pointer_at: None,
        }
    }

    /// The loop: flush, draw what changed, then block in `poll` on the
    /// display and the feed with no timeout until either has something.
    fn drive(
        &mut self,
        conn: &Connection,
        queue: &mut wayland_client::EventQueue<App>,
        feed: &mut feed::Feed,
    ) -> i32 {
        let qh = queue.handle();
        loop {
            if let Err(error) = queue.dispatch_pending(self) {
                warn(format_args!(
                    "scootlaunch: the Wayland connection failed: {error}"
                ));
                return 1;
            }
            self.draw(&qh);
            match conn.flush() {
                Ok(()) => {}
                Err(wayland_client::backend::WaylandError::Io(error))
                    if error.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(error) => {
                    warn(format_args!(
                        "scootlaunch: the Wayland connection failed: {error}"
                    ));
                    return 1;
                }
            }
            let Some(guard) = queue.prepare_read() else {
                continue;
            };
            let (wayland, ipc) = {
                let wayland_fd = guard.connection_fd();
                let mut polls = [
                    rustix::event::PollFd::new(&wayland_fd, rustix::event::PollFlags::IN),
                    rustix::event::PollFd::new(feed.stream(), rustix::event::PollFlags::IN),
                ];
                let _ = rustix::event::poll(&mut polls, None);
                (
                    !polls[0].revents().is_empty(),
                    !polls[1].revents().is_empty(),
                )
            };
            if wayland {
                match guard.read() {
                    Ok(_) => {}
                    // A wakeup with nothing to read yet: the next turn.
                    Err(wayland_client::backend::WaylandError::Io(error))
                        if error.kind() == std::io::ErrorKind::WouldBlock => {}
                    Err(error) => {
                        warn(format_args!(
                            "scootlaunch: the Wayland connection failed: {error}"
                        ));
                        return 1;
                    }
                }
            } else {
                drop(guard);
            }
            if ipc {
                loop {
                    match feed.next() {
                        Ok(feed::Read::State(state)) => self.on_state(*state, &qh),
                        Ok(feed::Read::Other) => {}
                        Ok(feed::Read::Pending) => break,
                        Ok(feed::Read::Closed) | Err(_) => {
                            // scoot went away: nothing left to draw for.
                            self.hide();
                            let _ = conn.flush();
                            return 0;
                        }
                    }
                }
            }
        }
    }

    /// Folds one switcher state in and shows, redraws or hides.
    fn on_state(&mut self, state: scoot_ipc::SwitcherState, qh: &QueueHandle<App>) {
        let opening = state.open && state.cycle != self.model.cycle && state.windows.is_some();
        if opening {
            self.refresh_apps();
        }
        match self.model.apply(state, &self.apps) {
            Change::None => {}
            Change::Hide => self.hide(),
            Change::Draw => self.show(qh),
        }
    }

    /// Re-reads the desktop index when it is older than [`INDEX_TTL`]:
    /// the icons and app colors of apps installed since this started.
    fn refresh_apps(&mut self) {
        if self
            .apps_read
            .is_some_and(|read| read.elapsed() < INDEX_TTL)
        {
            return;
        }
        let env = crate::index::Env::from_env();
        let built = crate::index::build(
            &env,
            &crate::index::BuildOpts {
                use_cache: true,
                lenient_exec: self.lenient,
            },
        );
        self.apps = built.entries;
        self.apps_read = Some(Instant::now());
    }

    /// The output the cycle opened on, by connector name.
    fn output(&self) -> Option<&OutputEntry> {
        let name = self.model.output_name.as_deref()?;
        self.outputs
            .iter()
            .find(|output| output.name.as_deref() == Some(name))
    }

    /// Puts the strip on screen (creating the surface on the cycle's
    /// output) or resizes it to the cards now shown, and marks a redraw.
    fn show(&mut self, qh: &QueueHandle<App>) {
        let (output_scale, output_width) = self
            .output()
            .map_or((1, 0), |output| (output.scale.max(1), output.width));
        let logical_width = if output_width > 0 {
            (output_width / output_scale) as u32
        } else {
            u32::MAX
        };
        self.range = self.model.window(model::fit(logical_width));
        let panel = model::panel_size(self.range.len());
        let surface = (panel.0 + 2 * self.room.0, panel.1 + 2 * self.room.1);
        if self.live.is_none() {
            let effect = self.demand.show();
            if effect == Effect::Create {
                self.create(surface, output_scale, qh);
            }
        } else if panel != self.panel
            && let Some(live) = self.live.as_ref()
        {
            live.set_size(surface.0, surface.1);
            live.surface().commit();
        }
        self.panel = panel;
        self.dirty = true;
    }

    fn create(&mut self, surface: (u32, u32), output_scale: i32, qh: &QueueHandle<App>) {
        let (Some(compositor), layer_shell) = (self.compositor.as_ref(), self.layer_shell.as_ref())
        else {
            return;
        };
        let globals = Globals {
            compositor,
            layer_shell,
            xdg_wm_base: None,
            viewporter: self.viewporter.as_ref(),
            fractional_scale: self.viewporter.as_ref().and(self.fractional.as_ref()),
        };
        let output = self.output().map(|output| output.proxy.clone());
        let spec = LayerSpec {
            namespace: NAMESPACE,
            exclusive_keyboard: false,
            // No anchor: centered on the output.
            anchor: Anchor::empty(),
            width: surface.0,
            height: surface.1,
            margin: [0; 4],
            exclusive_zone: 0,
        };
        match LayerLive::create(&globals, output.as_ref(), &spec, qh, ()) {
            Ok(live) => {
                self.demand.set_output_scale(output_scale);
                self.live = Some(live);
                self.configured = None;
                self.region_sent = false;
            }
            Err(error) => warn(format_args!(
                "scootlaunch: cannot show the switcher: {error}"
            )),
        }
    }

    /// Takes the strip off screen: the surface and its buffers go, so
    /// nothing is held between cycles.
    fn hide(&mut self) {
        let _ = self.demand.hide();
        if let Some(live) = self.live.take() {
            live.destroy();
        }
        self.buffers.clear();
        self.configured = None;
        self.pointer_at = None;
        self.dirty = false;
    }

    fn draw(&mut self, qh: &QueueHandle<App>) {
        let Some((width, height)) = self.configured else {
            return;
        };
        let wanted = (
            self.panel.0 + 2 * self.room.0,
            self.panel.1 + 2 * self.room.1,
        );
        let size = Size {
            width: if width == 0 { wanted.0 } else { width },
            height: if height == 0 { wanted.1 } else { height },
        };
        match self.demand.plan(Some(size), self.dirty) {
            Plan::Draw(frame) => self.draw_frame(frame, qh),
            Plan::Commit => {
                if let Some(live) = self.live.as_ref() {
                    live.surface().commit();
                    self.demand.committed();
                }
            }
            Plan::Nothing => {}
        }
    }

    fn draw_frame(&mut self, frame: Frame, qh: &QueueHandle<App>) {
        let Some(dims) = self.demand.buffer_dims(frame.size) else {
            return;
        };
        let Some(shm) = self.shm.as_ref() else {
            return;
        };
        let slot = match self
            .buffers
            .take(shm, qh, dims, wl_shm::Format::Argb8888, ())
        {
            Ok(Some(slot)) => slot,
            // Every buffer is held: the release wakes the loop.
            Ok(None) => return,
            Err(error) => {
                warn(format_args!(
                    "scootlaunch: cannot draw the switcher: {error}"
                ));
                self.demand.draw_failed(frame);
                return;
            }
        };
        let factor = frame.scale.factor().max(MIN_FACTOR);
        let scaled = |n: u32| (f64::from(n) * factor).round() as u32;
        let panel_dims = (scaled(self.panel.0), scaled(self.panel.1));
        let mut ctx = paint::Ctx {
            look: &self.look,
            text: &mut self.text,
            icons: &mut self.icons,
            theme: &self.look.icon_theme,
            bases: &self.icon_bases,
        };
        let (model, range) = (&self.model, self.range.clone());
        let pixels = slot.pixels_mut();
        let room = (
            dims.0.saturating_sub(panel_dims.0) / 2,
            dims.1.saturating_sub(panel_dims.1) / 2,
        );
        match self.stage.as_mut() {
            Some(stage) => {
                let scene = Scene {
                    surface: dims,
                    panel: panel_dims,
                    origin: room,
                    factor,
                    radius: scaled(self.look.radius),
                    tint: self.look.focus,
                };
                let painted = stage.compose(&scene, |panel_pixels, panel| {
                    paint::paint(panel_pixels, panel, factor, model, range, &mut ctx);
                });
                if painted {
                    stage.present(pixels, dims, crate::motion::Pose::REST);
                }
            }
            None => paint::paint(pixels, dims, factor, model, range, &mut ctx),
        }
        let Some(live) = self.live.as_mut() else {
            return;
        };
        // Clicks land on the panel only; the shadow's room passes them
        // through to whatever is under it.
        if !self.region_sent
            && let Some(compositor) = self.compositor.as_ref()
        {
            let region = compositor.create_region(qh, ());
            let side = |value: u32| i32::try_from(value).unwrap_or(i32::MAX);
            region.add(
                side(self.room.0),
                side(self.room.1),
                side(self.panel.0),
                side(self.panel.1),
            );
            live.surface().set_input_region(Some(&region));
            region.destroy();
            self.region_sent = true;
        }
        live.surface().attach(Some(slot.buffer()), 0, 0);
        live.surface()
            .damage_buffer(0, 0, dims.0 as i32, dims.1 as i32);
        live.prepare(frame.size, frame.scale);
        live.surface().commit();
        slot.mark_committed();
        self.demand.drew(frame);
        self.dirty = false;
    }

    /// A click on a card commits to its window.
    fn click(&mut self) {
        let Some((x, y)) = self.pointer_at else {
            return;
        };
        let (x, y) = (
            (x as u32).saturating_sub(self.room.0),
            (y as u32).saturating_sub(self.room.1),
        );
        let Some(slot) = model::slot_at(x, y, self.range.len()) else {
            return;
        };
        let Some(card) = self.model.cards.get(self.range.start + slot) else {
            return;
        };
        if let Err(error) = feed::commit(&self.socket, card.id) {
            warn(format_args!(
                "scootlaunch: the switcher click failed: {error}"
            ));
        }
    }

    fn is_live_surface(&self, surface: &wl_surface::WlSurface) -> bool {
        self.live.as_ref().map(|live| live.surface()) == Some(surface)
    }
}

// --- Wayland dispatch ---------------------------------------------------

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
                    app.compositor = Some(registry.bind(name, 6.min(version), qh, ()));
                }
                "wl_shm" => app.shm = Some(registry.bind(name, 1.min(version), qh, ())),
                "wl_output" => {
                    let proxy: wl_output::WlOutput = registry.bind(name, 4.min(version), qh, ());
                    app.outputs.push(OutputEntry {
                        global: name,
                        proxy,
                        name: None,
                        scale: 1,
                        width: 0,
                    });
                }
                "wl_seat" if app.seat.is_none() => {
                    app.seat = Some(registry.bind(name, 5.min(version), qh, ()));
                }
                "zwlr_layer_shell_v1" => {
                    app.layer_shell = Some(registry.bind(name, 4.min(version), qh, ()));
                }
                "wp_viewporter" => {
                    app.viewporter = Some(registry.bind(name, 1.min(version), qh, ()));
                }
                "wp_fractional_scale_manager_v1" => {
                    app.fractional = Some(registry.bind(name, 1.min(version), qh, ()));
                }
                _ => {}
            },
            wl_registry::Event::GlobalRemove { name } => {
                // An unplugged output: forget it. The cycle on it is
                // cancelled by scoot, which hides the strip.
                app.outputs.retain(|output| output.global != name);
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_output::WlOutput, ()> for App {
    fn event(
        app: &mut App,
        proxy: &wl_output::WlOutput,
        event: wl_output::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        let Some(output) = app.outputs.iter_mut().find(|output| &output.proxy == proxy) else {
            return;
        };
        match event {
            wl_output::Event::Name { name } => output.name = Some(name),
            wl_output::Event::Scale { factor } => output.scale = factor.max(1),
            wl_output::Event::Mode { flags, width, .. } => {
                if let WEnum::Value(flags) = flags
                    && flags.contains(wl_output::Mode::Current)
                {
                    output.width = width;
                }
            }
            _ => {}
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
            capabilities: WEnum::Value(capabilities),
        } = event
        {
            let has_pointer = capabilities.contains(wl_seat::Capability::Pointer);
            if has_pointer && app.pointer.is_none() {
                app.pointer = Some(seat.get_pointer(qh, ()));
            } else if !has_pointer
                && let Some(pointer) = app.pointer.take()
                && pointer.version() >= 3
            {
                pointer.release();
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
                app.pointer_at = app
                    .is_live_surface(&surface)
                    .then_some((surface_x, surface_y));
            }
            wl_pointer::Event::Leave { .. } => app.pointer_at = None,
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                if app.pointer_at.is_some() {
                    app.pointer_at = Some((surface_x, surface_y));
                }
            }
            wl_pointer::Event::Button {
                button,
                state: WEnum::Value(wl_pointer::ButtonState::Pressed),
                ..
            } if button == BTN_LEFT => app.click(),
            _ => {}
        }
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
        if app.live.as_ref().is_none_or(|live| live.role() != role) {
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
                app.configured = Some((width, height));
                app.dirty = true;
            }
            zwlr_layer_surface_v1::Event::Closed => {
                // The compositor took it away (its output went): drop it.
                // The next cycle that shows makes a fresh one.
                app.hide();
            }
            _ => {}
        }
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
        if !app.is_live_surface(surface) {
            return;
        }
        if let wl_surface::Event::PreferredBufferScale { factor } = event {
            let before = app.demand.scale();
            app.demand.prefer_buffer_scale(factor);
            app.dirty |= app.demand.scale() != before;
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
        if app.live.as_ref().and_then(LayerLive::fractional) == Some(fractional) {
            let before = app.demand.scale();
            app.demand.prefer_fractional(scale);
            app.dirty |= app.demand.scale() != before;
        }
    }
}
