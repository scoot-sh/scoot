//! The picker's Wayland half and its loop: one overlay layer surface
//! hanging from the top of the usable area (below the bar's exclusive
//! zone, the desktop's gap in from the edges), exclusive keyboard, sized to
//! its content.
//!
//! **Opening.** The surface first commits anchored to all four edges at
//! size 0, so the first `configure` says how large the output's free area
//! is (between the other surfaces' exclusive zones, the bar's included);
//! it then anchors to the top, the left and the right, at the pane's
//! height capped by that area.
//!
//! **Nothing at idle.** Closed, there is no picker: no process. Open and at
//! rest the loop waits on its fds alone (the connection, the key repeat,
//! its socket, the thumbnail worker's pipe, a running apply's pidfd) with
//! no timeout; a clock is armed only while a preview settles or a new
//! lock picture is awaited after one, and both end.

#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use scoot_rt::print::warn;
use scootui::density::outputs::OutputScales;
use scootui::keyboard::KeyboardSeat;
use scootui::paint::Shadow;
use scootui::surfaces::{Buffers, Demand, Globals, LayerLive, LayerSpec};
use scootui::text::Text;
use wayland_client::protocol::{
    wl_compositor, wl_keyboard, wl_output, wl_pointer, wl_seat, wl_shm,
};
use wayland_client::{Connection, EventQueue, QueueHandle};
use wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1;
use wayland_protocols::wp::viewporter::client::wp_viewporter::WpViewporter;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::ZwlrLayerShellV1;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::Anchor;

use super::geometry::{Geometry, Input};
use super::inks::Inks;
use super::ipc;
use super::model::Model;
use super::paint::{Chrome, Painter, Scale, Thumbs};
use super::preview::{Debounce, Ended, Runner};
use super::thumbs::Sampler;

/// The namespace: scoot closes an exclusive surface of this namespace on
/// a press outside it, as it does the launcher's.
pub const NAMESPACE: &str = "scootlaunch";
/// How long opening waits for the compositor's round trips.
const OPEN_TIMEOUT: Duration = Duration::from_secs(2);
/// After a preview lands, when to look again for scootbg's new lock
/// picture (it is written once the new wallpaper is drawn).
const BACKDROP_CHECKS: [Duration; 4] = [
    Duration::from_millis(150),
    Duration::from_millis(600),
    Duration::from_millis(1500),
    Duration::from_millis(3000),
];
/// Watchers kept at most: a `watch` past them is refused.
pub const WATCHERS_MAX: usize = 8;

/// Where the surface stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Anchored to every edge at size 0: the first configure says the
    /// free area.
    Probing,
    /// Re-anchored to the top and sized: waiting for that configure.
    Sizing,
    Ready,
}

/// How the picker ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Exit {
    Keep,
    Cancel,
    Failed,
}

/// One bound output: its name and current mode, for the thumbnails' shape
/// and the backdrop's lock picture.
pub struct OutputInfo {
    pub proxy: wl_output::WlOutput,
    pub name: Option<String>,
    pub mode: Option<(i32, i32)>,
    pub swap: bool,
}

pub struct App {
    pub compositor: Option<wl_compositor::WlCompositor>,
    pub shm: Option<wl_shm::WlShm>,
    pub layer_shell: Option<ZwlrLayerShellV1>,
    pub viewporter: Option<WpViewporter>,
    pub fractional: Option<WpFractionalScaleManagerV1>,
    pub seat_proxy: Option<wl_seat::WlSeat>,
    pub keyboard: Option<wl_keyboard::WlKeyboard>,
    pub pointer: Option<wl_pointer::WlPointer>,
    pub outputs: Vec<OutputInfo>,
    pub entered: Option<wl_output::WlOutput>,
    pub scales: OutputScales<wl_output::WlOutput>,
    pub seat: KeyboardSeat,
    pub mods: u32,
    /// Keysyms pressed without their release yet (see the panel's).
    pub pressed: Vec<u32>,
    pub pointer_in: bool,
    pub pointer_at: (f64, f64),
    pub wheel: f64,
    pub demand: Demand,
    pub buffers: Buffers,
    pub live: Option<LayerLive>,
    pub phase: Phase,
    /// The free area the probe found, logical pixels.
    pub free: Option<(u32, u32)>,
    pub configured: Option<(u32, u32)>,
    /// The surface height asked for last.
    pub asked_height: u32,
    pub dirty: bool,
    pub shown: bool,
    pub exit: Option<Exit>,
    pub model: Model,
    pub geometry: Option<Geometry>,
    pub chrome: Chrome,
    pub inks: Inks,
    pub shadow: Option<(Shadow, u32)>,
    pub shadow_style: scootui::effects::ShadowStyle,
    pub has_bold: bool,
    pub painter: Painter,
    pub thumbs: Thumbs,
    pub sampler: Option<Sampler>,
    /// The sampling size asked for last (device pixels), so a scale change
    /// asks again.
    pub sample_edge: u32,
    pub debounce: Debounce,
    pub runner: Runner,
    /// Previews run (a look is recorded and `scoot` is there).
    pub live_preview: bool,
    pub error: Option<String>,
    /// The lock picture behind the pane and its file's signature.
    pub picture: Option<scootui::icon::image::Image>,
    pub picture_sig: Option<(std::path::PathBuf, std::time::SystemTime)>,
    pub picture_gen: u64,
    pub backdrop_checks: Vec<Instant>,
    pub claim: Option<crate::socket::Claim>,
    pub watchers: Vec<std::os::unix::net::UnixStream>,
    /// Something an agent would see changed since the last watch line.
    pub watch_dirty: bool,
    /// The input region last set (the pane's logical size).
    pub region: Option<(u32, u32)>,
    /// Where the text's font came from, so a preview of a look with
    /// another font swaps it.
    pub font: FontSource,
    /// The user's launcher config, applied over every look the picker
    /// re-themes to, as at open.
    pub config: crate::config::Config,
    pub config_path: std::path::PathBuf,
}

/// The font the picker's text was built from.
pub struct FontSource {
    /// `--font` or the config's `font`: it wins over every look's.
    pub given: Option<std::path::PathBuf>,
    pub family: String,
    pub file: Option<std::path::PathBuf>,
    /// The weight plain text draws at: the launcher's `font-weight`
    /// (`fonts.ui-weight`), as on the panel.
    pub weight: u16,
    /// The applied look names another font: rebuild the text next tick.
    pub pending: bool,
}

impl FontSource {
    /// Follows the applied look's font: marks a rebuild when it names
    /// another one or another weight. A font the user named always wins,
    /// but still draws at the applied look's weight, as the panel does.
    pub fn follow(&mut self, family: String, file: Option<std::path::PathBuf>, weight: u16) {
        if self.weight != weight {
            self.weight = weight;
            self.pending = true;
        }
        if self.given.is_some() || (self.family == family && self.file == file) {
            return;
        }
        self.family = family;
        self.file = file;
        self.pending = true;
    }
}

impl App {
    pub fn globals(&self) -> Option<Globals<'_>> {
        Some(Globals {
            compositor: self.compositor.as_ref()?,
            layer_shell: self.layer_shell.as_ref(),
            xdg_wm_base: None,
            viewporter: self.viewporter.as_ref(),
            fractional_scale: self.viewporter.as_ref().and(self.fractional.as_ref()),
        })
    }

    /// The output the surface is on (or the only one), by its info.
    pub fn output(&self) -> Option<&OutputInfo> {
        match &self.entered {
            Some(entered) => self.outputs.iter().find(|o| &o.proxy == entered),
            None if self.outputs.len() == 1 => self.outputs.first(),
            None => None,
        }
    }

    /// The output's shape for the thumbnails: its mode, else the free
    /// area's width over a 16:9 guess.
    pub fn aspect(&self) -> (u32, u32) {
        match self.output().and_then(|o| o.mode.map(|m| (m, o.swap))) {
            Some(((w, h), swap)) if w > 0 && h > 0 => {
                let (w, h) = (w as u32, h as u32);
                if swap { (h, w) } else { (w, h) }
            }
            _ => super::geometry::DEFAULT_ASPECT,
        }
    }

    pub fn scale(&self) -> Scale {
        Scale(self.demand.scale().factor().max(0.5))
    }

    /// Lays the picker out for the configured width.
    pub fn relayout(&mut self) {
        let Some((width, _)) = self.configured.or(self.free) else {
            return;
        };
        let max = self.free.map_or(u32::MAX, |(_, h)| {
            h.saturating_sub(2 * scootui::surface::GAP)
        });
        let geometry = Geometry::new(Input {
            pane_width: width.saturating_sub(2 * scootui::surface::GAP),
            aspect: self.aspect(),
            max_height: max,
            shown: self.model.shown().len(),
            focus: self.model.focus().unwrap_or(0),
            wallpapers: self.model.wallpaper_count(),
            wall: self.model.wall(),
        });
        self.geometry = Some(geometry);
    }

    /// The surface's logical height for the current geometry: the pane
    /// and the shadow's room under it.
    pub fn surface_height(&self) -> u32 {
        let room = self.shadow_style.spec().map_or(0, |spec| {
            let pad = Shadow::new(spec).pad();
            pad.bottom
        });
        self.geometry.map_or(1, |g| g.height + room)
    }

    /// Creates the probing surface.
    pub fn show(&mut self, qh: &QueueHandle<App>) -> Result<(), String> {
        let globals = self.globals().ok_or("no compositor to open on")?;
        let spec = LayerSpec {
            namespace: NAMESPACE,
            exclusive_keyboard: true,
            anchor: Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right,
            width: 0,
            height: 0,
            margin: [0, 0, 0, 0],
            exclusive_zone: 0,
        };
        let live = LayerLive::create(&globals, None, &spec, qh, ())
            .map_err(|error| format!("cannot open the picker: {error}"))?;
        self.live = Some(live);
        let _ = self.demand.show();
        Ok(())
    }

    /// The picker's state for an agent.
    pub fn view(&self) -> ipc::View {
        super::view::view(self)
    }

    /// Queues sampling for every look, the focused one and its neighbors
    /// first, at the thumbnail's device size.
    pub fn request_samples(&mut self) {
        let Some(g) = self.geometry else {
            return;
        };
        let Some(sampler) = &self.sampler else {
            // Nothing will ever arrive: every look shows its fill.
            for i in 0..self.thumbs.requested.len() {
                self.thumbs.settle(i);
            }
            return;
        };
        let s = self.scale();
        let edge = s
            .px(g.thumb_w.max(g.thumb_h))
            .clamp(16, super::thumbs::MAX_EDGE);
        if edge != self.sample_edge {
            self.sample_edge = edge;
            self.thumbs.restart();
        } else if self.thumbs.requested.iter().all(|r| *r) {
            return;
        }
        let looks = self.model.looks();
        let focus = self
            .model
            .focused()
            .and_then(|f| looks.iter().position(|l| l.name == f.name))
            .unwrap_or(0);
        let mut order: Vec<usize> = (0..looks.len()).collect();
        order.sort_by_key(|&i| i.abs_diff(focus));
        for i in order {
            if self.thumbs.requested.get(i).copied().unwrap_or(true) {
                continue;
            }
            if let Some(slot) = self.thumbs.requested.get_mut(i) {
                *slot = true;
            }
            match looks.get(i).and_then(|l| l.wallpaper.clone()) {
                Some(path) => sampler.request(i, path, edge),
                None => self.thumbs.settle(i),
            }
        }
    }

    /// The focus moved: preview it once it settles.
    pub fn focus_moved(&mut self) {
        self.dirty = true;
        self.watch_dirty = true;
        self.relayout();
        if !self.live_preview {
            return;
        }
        if let Some(choice) = self.model.choice() {
            self.debounce
                .focus(choice.look, choice.wallpaper, Instant::now());
        }
    }

    /// A preview (or the restore) landed: re-theme from the new look layer
    /// and look for the new lock picture.
    pub fn applied(&mut self, ended: Ended) {
        match ended {
            Ended::Applied(want) => {
                self.debounce.applied = Some(want);
                self.error = None;
                let (mut look, mut notes) = crate::look::load(None);
                crate::look::apply_user(&mut look, &self.config, &self.config_path, &mut notes);
                self.set_chrome(&look);
                self.font
                    .follow(look.font_family, look.font_file, look.font_weight);
                let now = Instant::now();
                self.backdrop_checks = BACKDROP_CHECKS.iter().map(|d| now + *d).collect();
            }
            Ended::Failed { want, error } => {
                warn(format_args!(
                    "scootlaunch: previewing `{}` failed: {error}",
                    want.look
                ));
                self.error = Some(error);
            }
        }
        self.dirty = true;
        self.watch_dirty = true;
    }

    /// Takes the picker's own colors from a launcher look.
    pub fn set_chrome(&mut self, look: &crate::look::Look) {
        let chrome = Chrome {
            surface: look.surface,
            foreground: look.theme.foreground,
            dim: look.theme.dim,
            accent: look.theme.accent,
            radius: look.radius.min(24),
        };
        if chrome != self.chrome || self.painter.backdrop_key.is_none() {
            self.chrome = chrome;
            self.inks = super::inks::inks(chrome.surface, chrome.foreground, chrome.dim);
            self.painter.backdrop_key = None;
        }
        self.shadow_style = look.shadow;
        self.shadow = None;
    }

    /// Reads the lock picture again when its file changed.
    pub fn refresh_picture(&mut self) {
        let name = self.output().and_then(|o| o.name.clone());
        let Some(dir) = super::backdrop::lock_dir() else {
            return;
        };
        let index = std::fs::read_to_string(dir.join("index")).unwrap_or_default();
        let file = super::backdrop::picture_for(&dir, &index, name.as_deref());
        let sig = file.as_ref().and_then(|f| {
            std::fs::metadata(f)
                .and_then(|m| m.modified())
                .ok()
                .map(|t| (f.clone(), t))
        });
        if sig == self.picture_sig && self.picture.is_some() == sig.is_some() {
            return;
        }
        self.picture = super::backdrop::load(name.as_deref());
        self.picture_sig = sig;
        self.picture_gen = self.picture_gen.wrapping_add(1);
        self.painter.backdrop_key = None;
        self.dirty = true;
    }
}

/// Runs the open picker to its exit, then restores or keeps. Prints the
/// outcome line on stdout (see `scoot look pick`) and returns the code.
pub fn run(conn: Connection, mut queue: EventQueue<App>, mut app: App, text: &mut Text) -> i32 {
    let qh = queue.handle();
    if let Err(error) = app.show(&qh) {
        warn(format_args!("scootlaunch: {error}"));
        return 1;
    }
    let started = Instant::now();
    loop {
        if queue.flush().is_err() || queue.dispatch_pending(&mut app).is_err() {
            app.exit.get_or_insert(Exit::Failed);
        }
        if app.phase != Phase::Ready && started.elapsed() > OPEN_TIMEOUT && app.configured.is_none()
        {
            warn(format_args!(
                "scootlaunch: the compositor never configured the picker"
            ));
            app.exit.get_or_insert(Exit::Failed);
        }
        super::serve::serve(&mut app);
        super::drive::tick(&mut app, &qh, text);
        if app.exit.is_some() {
            break;
        }
        if queue.flush().is_err() {
            app.exit = Some(Exit::Failed);
            break;
        }
        let Some(guard) = queue.prepare_read() else {
            continue;
        };
        let timeout = super::drive::timeout(&app);
        super::drive::wait(&app, guard, timeout);
    }
    let exit = app.exit.clone().unwrap_or(Exit::Cancel);
    super::drive::finish(conn, queue, app, exit)
}
