//! The toast surface: one on-demand `overlay` layer surface on its own
//! connection, opened when a toast arrives and dropped when it leaves.
//!
//! Its own connection, like the notification center's: it shares no
//! dispatch state with the card stack, and closing it is dropping the
//! connection. A toast is a glance -- a few a day -- so one connect and a
//! couple of round trips per toast is the honest cost, and an idle daemon
//! holds nothing.
//!
//! The surface is anchored to its configured corner, sized to the toast
//! (the line plus its shadow room), `keyboard_interactivity: none` and
//! with an **empty input region**: every click and every key passes
//! through to what is below. It is `overlay`, so it sits above windows and
//! fullscreen alike, and reserves no space (`exclusive_zone = 0`).
//!
//! Opening does two synchronous `roundtrip`s on the daemon thread (globals,
//! then outputs) with no timeout. That is bounded in practice by the event
//! that opened it: a toast comes from scoot, so scoot is answering. A
//! wedged compositor is the same startup risk the card stack takes.
//!
//! Nothing here panics on a missing global, a refused buffer or a gone
//! compositor: the surface reports itself gone and the daemon carries on.

use std::os::fd::{AsFd, BorrowedFd};
use std::path::Path;

use scoot_ipc::{Toast, ToastPosition};
use scootui::density::{Preferred, Scale};
use scootui::output::Size;
use scootui::paint::Canvas;
use scootui::surfaces::{Buffers, Demand, Globals, LayerLive, LayerSpec, Plan};
use scootui::text::Text;
use wayland_client::protocol::{
    wl_buffer, wl_callback, wl_compositor, wl_output, wl_region, wl_registry, wl_shm, wl_shm_pool,
    wl_surface,
};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle};
use wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1;
use wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_v1::{
    self, WpFractionalScaleV1,
};
use wayland_protocols::wp::viewporter::client::wp_viewport::WpViewport;
use wayland_protocols::wp::viewporter::client::wp_viewporter::WpViewporter;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::ZwlrLayerShellV1;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{self, Anchor};

use crate::look::Look;
use crate::toast::{self, Built};
use crate::view::dev::Dev;

/// The layer-shell namespace: distinct from the stack's and the center's,
/// so the compositor (and a person reading `WAYLAND_DEBUG`) can tell them
/// apart.
pub const NAMESPACE: &str = "scootnotify-toast";

/// What went wrong opening the surface; the daemon logs it and drops the
/// toast (a confirmation is not worth a crash or a retry storm).
#[derive(Debug)]
pub struct OpenError(pub String);

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// The live toast surface.
pub struct Surface {
    conn: Connection,
    queue: EventQueue<App>,
    app: App,
}

struct App {
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    layer_shell: Option<ZwlrLayerShellV1>,
    viewporter: Option<WpViewporter>,
    fractional: Option<WpFractionalScaleManagerV1>,
    outputs: Vec<(u32, wl_output::WlOutput, i32)>,
    preferred: Preferred,
    demand: Demand,
    buffers: Buffers,
    live: Option<LayerLive>,
    configured: bool,
    frame_pending: bool,
    /// The compositor closed the surface (a lock, an output gone): close.
    closed: bool,
    gone: bool,
    text: Text,
    look: Look,
    built: Built,
    shadow: Option<scootui::paint::Shadow>,
    /// The margin last sent (the shadow's room comes out of it).
    margin_sent: [u32; 4],
    /// A draw was skipped because both buffers were held: the next release
    /// retries it. Releases otherwise never dirty the surface (a commit
    /// would release, which would redraw, which would commit: a busy loop).
    draw_skipped: bool,
    /// The configured distance from the output's edges.
    margin: u32,
    /// The corner the surface is anchored to.
    position: ToastPosition,
    /// The size last asked for, in logical pixels.
    sized: (u32, u32),

    dirty: bool,
}

impl Surface {
    /// Opens a surface for `toast` on the compositor and commits it with
    /// no buffer; the first frame draws after the configure. `margin` is
    /// the configured distance from the output's edges, logical pixels.
    pub fn open(
        toast: &Toast,
        look: &Look,
        font: Option<&Path>,
        margin: u32,
    ) -> Result<Self, OpenError> {
        let error = |message: &str| OpenError(message.to_owned());
        let conn = Connection::connect_to_env()
            .map_err(|error| OpenError(format!("no compositor ({error:?})")))?;
        let mut queue = conn.new_event_queue();
        let qh = queue.handle();
        let _registry = conn.display().get_registry(&qh, ());
        let text = crate::popup::build_text(font, look)
            .map_err(|error| OpenError(format!("no font ({error})")))?;
        let built = toast::layout(toast, look, &text, toast::shadow_room(look));
        let mut app = App {
            compositor: None,
            shm: None,
            layer_shell: None,
            viewporter: None,
            fractional: None,
            outputs: Vec::new(),
            preferred: Preferred::default(),
            demand: Demand::new(),
            buffers: Buffers::new(c"scootnotify-toast"),
            live: None,
            configured: false,
            frame_pending: false,
            closed: false,
            gone: false,
            text,
            look: look.clone(),
            built,
            shadow: None,
            margin_sent: [0; 4],
            draw_skipped: false,
            margin,
            position: toast.position,
            sized: (0, 0),

            dirty: true,
        };
        queue
            .roundtrip(&mut app)
            .map_err(|error| OpenError(format!("no compositor ({error:?})")))?;
        queue
            .roundtrip(&mut app)
            .map_err(|error| OpenError(format!("no compositor ({error:?})")))?;
        if app.compositor.is_none() || app.shm.is_none() || app.layer_shell.is_none() {
            return Err(error("the compositor has no shm or layer-shell"));
        }
        if app.outputs.is_empty() {
            return Err(error("the compositor has no output"));
        }
        let (width, height) = (app.built.width.max(1), app.built.height.max(1));
        let edges = toast_margin(margin, &app.built);
        app.show(&qh, toast.position, [width, height], edges)?;
        queue
            .flush()
            .map_err(|error| OpenError(format!("no compositor ({error:?})")))?;
        Ok(Self { conn, queue, app })
    }

    /// The Wayland fd the daemon polls beside the bus.
    pub fn fd(&self) -> BorrowedFd<'_> {
        self.conn.as_fd()
    }

    /// The scale the surface draws at.
    pub fn scale(&self) -> Scale {
        self.app.demand.scale()
    }

    /// Whether the compositor went away or closed us.
    pub fn gone(&self) -> bool {
        self.app.gone || self.app.closed
    }

    /// Whether the surface has been configured and has a draw owed.
    pub fn wants_draw(&self) -> bool {
        self.app.live.is_some() && self.app.configured && self.app.dirty
    }

    /// Prepares a read from the connection, to be consumed after the poll
    /// says the fd is readable (the documented read-after-poll shape, as
    /// the stack and the center do).
    pub fn prepare_read(&self) -> Option<wayland_client::backend::ReadEventsGuard> {
        self.queue.prepare_read()
    }

    /// Dispatches Wayland traffic. A configure acks and dirties; a close
    /// marks the surface for removal; a release unblocks a skipped draw.
    pub fn dispatch(&mut self) {
        if self.queue.dispatch_pending(&mut self.app).is_err() {
            self.app.gone = true;
        }
        if self.queue.flush().is_err() {
            self.app.gone = true;
        }
    }

    /// Retargets the one surface to a newer toast: re-lays out, asks for
    /// the new size and margin (the compositor answers with a configure),
    /// and keeps the surface where it is.
    pub fn retarget(&mut self, toast: &Toast, look: &Look) {
        let room = toast::shadow_room(look);
        let built = toast::layout(toast, look, &self.app.text, room);
        let (width, height) = (built.width.max(1), built.height.max(1));
        self.app.built = built;
        self.app.look = look.clone();
        // The layer surface's anchor is fixed when it is created: a
        // position changed by a reload under a live toast applies to the
        // next one, not by jumping this one.
        self.app.shadow = None;
        let edges = toast_margin(self.app.margin, &self.app.built);
        if let Some(live) = self.app.live.as_ref() {
            if self.app.sized != (width, height) {
                live.set_size(width, height);
                self.app.sized = (width, height);
            }
            if self.app.margin_sent != edges {
                live.set_margin(edges);
                self.app.margin_sent = edges;
            }
        }
        self.app.dirty = true;
    }

    /// Draws one frame at `offset` logical pixels (the entrance/exit slide)
    /// when a draw is owed, and asks for another frame callback while
    /// `animating`. Returns whether pixels went out.
    pub fn draw(&mut self, slide: u32, animating: bool) -> bool {
        if !self.wants_draw() {
            return false;
        }
        let qh = self.queue.handle();
        let Some(size) = self.app.demand.configured_size() else {
            return false;
        };
        let size = Size {
            width: if size.width == 0 {
                self.app.built.width
            } else {
                size.width
            },
            height: if size.height == 0 {
                self.app.built.height
            } else {
                size.height
            },
        };
        let Plan::Draw(frame) = self.app.demand.plan(Some(size), true) else {
            self.app.dirty = false;
            return false;
        };
        let Some(dims) = self.app.demand.buffer_dims(frame.size) else {
            return false;
        };
        if dims.0 == 0 || dims.1 == 0 {
            return false;
        }
        let Some(shm) = self.app.shm.clone() else {
            return false;
        };
        // The slide moves the layer surface's margin toward the screen
        // edge; the buffer never redraws for it and nothing is clipped.
        let margin = slid_margin(self.app.margin_sent, self.app.position, slide);
        let Some(live) = self.app.live.as_mut() else {
            return false;
        };
        live.set_margin(margin);
        let slot = match self
            .app
            .buffers
            .take(&shm, &qh, dims, wl_shm::Format::Argb8888, ())
        {
            Ok(Some(slot)) => slot,
            Ok(None) => {
                self.app.draw_skipped = true;
                self.app.dirty = true;
                return false;
            }
            Err(error) => {
                scoot_rt::print::warn(format_args!("scootnotify: cannot draw a toast: {error}"));
                self.app.dirty = false;
                return false;
            }
        };
        let scale = frame.scale;
        if self.app.shadow.is_none() {
            self.app.shadow = toast::shadow_at(&self.app.look, &self.app.built, scale);
        }
        {
            let Some(mut canvas) = Canvas::new(slot.pixels_mut(), dims.0, dims.1) else {
                return false;
            };
            toast::paint(
                &mut canvas,
                &self.app.built,
                &self.app.look,
                &mut self.app.text,
                self.app.shadow.as_ref(),
                Dev::new(scale),
            );
        }
        live.surface().attach(Some(slot.buffer()), 0, 0);
        live.surface()
            .damage_buffer(0, 0, dims.0 as i32, dims.1 as i32);
        live.prepare(frame.size, scale);
        if animating && !self.app.frame_pending {
            live.surface().frame(&qh, ());
            self.app.frame_pending = true;
        }
        live.surface().commit();
        slot.mark_committed();
        self.app.demand.drew(frame);
        self.app.draw_skipped = false;
        self.app.dirty = false;
        // The commit is only queued until the socket is flushed: without
        // this the first (or only) buffer can sit unsent until the next
        // unrelated turn, and a toast with `motion = "none"` only has the
        // deadline turn left.
        if self.queue.flush().is_err() {
            self.app.gone = true;
            return false;
        }
        true
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        self.app.buffers.clear();
        if let Some(live) = self.app.live.take() {
            live.destroy();
        }
        let _ = self.queue.flush();
    }
}

impl App {
    /// Creates the layer surface for `position`, sized to `(width, height)`
    /// with `margin`, and commits it with no buffer.
    fn show(
        &mut self,
        qh: &QueueHandle<Self>,
        position: ToastPosition,
        [width, height]: [u32; 2],
        margin: [u32; 4],
    ) -> Result<(), OpenError> {
        let (Some(compositor), Some(layer_shell)) =
            (self.compositor.as_ref(), self.layer_shell.as_ref())
        else {
            return Err(OpenError(String::from("the compositor has no layer shell")));
        };
        let globals = Globals {
            compositor,
            layer_shell: Some(layer_shell),
            xdg_wm_base: None,
            viewporter: self.viewporter.as_ref(),
            fractional_scale: self.fractional.as_ref(),
        };
        let spec = LayerSpec {
            namespace: NAMESPACE,
            exclusive_keyboard: false,
            anchor: anchor_of(position),
            width,
            height,
            margin,
            exclusive_zone: 0,
        };
        if self.demand.show() != scootui::surfaces::Effect::Create {
            return Ok(());
        }
        // The output is the compositor's choice (null): the output under
        // the pointer, else its primary.
        let live = LayerLive::create(&globals, None, &spec, qh, ())
            .map_err(|error| OpenError(error.to_string()))?;
        // Empty input region, set once: every click and key passes through.
        // A layer surface without a region takes input everywhere.
        let region = compositor.create_region(qh, ());
        live.surface().set_input_region(Some(&region));
        region.destroy();
        self.live = Some(live);
        self.sized = (width, height);
        self.margin_sent = margin;
        self.dirty = true;
        Ok(())
    }

    fn is_live(&self, role: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1) -> bool {
        self.live.as_ref().is_some_and(|live| live.role() == role)
    }
}

/// The margin the fill sits at: the configured distance from the edge,
/// less the shadow's room on that side so the *fill* (not its shadow) is
/// `margin` in. A side whose shadow reaches past the margin clamps to 0.
fn toast_margin(margin: u32, built: &Built) -> [u32; 4] {
    let pad = built.pad;
    [
        margin.saturating_sub(pad.top),
        margin.saturating_sub(pad.right),
        margin.saturating_sub(pad.bottom),
        margin.saturating_sub(pad.left),
    ]
}

/// [`toast_margin`] with the entrance/exit `slide` added on the anchored
/// edge: a bigger margin sits further inside, so the surface starts inside
/// and settles toward the edge. Right- and left-anchored corners both slide
/// vertically (the toast's corner is a vertical one); a bottom corner adds
/// to the bottom edge, a top corner to the top.
fn slid_margin(base: [u32; 4], position: ToastPosition, slide: u32) -> [u32; 4] {
    let [top, right, bottom, left] = base;
    match position {
        ToastPosition::TopRight | ToastPosition::TopLeft => {
            [top.saturating_add(slide), right, bottom, left]
        }
        ToastPosition::BottomRight | ToastPosition::BottomLeft => {
            [top, right, bottom.saturating_add(slide), left]
        }
    }
}

/// The anchor for a corner.
fn anchor_of(position: ToastPosition) -> Anchor {
    match position {
        ToastPosition::TopRight => Anchor::Top | Anchor::Right,
        ToastPosition::TopLeft => Anchor::Top | Anchor::Left,
        ToastPosition::BottomRight => Anchor::Bottom | Anchor::Right,
        ToastPosition::BottomLeft => Anchor::Bottom | Anchor::Left,
    }
}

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
                "wl_shm" => {
                    app.shm = Some(registry.bind(name, 1.min(version), qh, ()));
                }
                "wl_output" => {
                    let output: wl_output::WlOutput = registry.bind(name, 4.min(version), qh, ());
                    app.outputs.push((name, output, 1));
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
            wl_registry::Event::GlobalRemove { name }
                if app.outputs.iter().any(|(global, _, _)| *global == name) =>
            {
                app.outputs.retain(|(global, _, _)| *global != name);
                if app.outputs.is_empty() {
                    app.closed = true;
                }
            }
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
        let Some(slot) = app.outputs.iter_mut().find(|(_, proxy, _)| proxy == output) else {
            return;
        };
        if let wl_output::Event::Scale { factor } = event
            && factor >= 1
        {
            slot.2 = factor;
            app.preferred.set_buffer_scale(factor);
            app.shadow = None;
            app.dirty = true;
        }
    }
}

impl Dispatch<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1, ()> for App {
    fn event(
        app: &mut App,
        role: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        if !app.is_live(role) {
            return;
        }
        match event {
            zwlr_layer_surface_v1::Event::Configure {
                serial,
                width,
                height,
            } => {
                if let scootui::surfaces::Effect::Ack(serial) =
                    app.demand.configure(serial, width, height)
                    && let Some(live) = app.live.as_ref()
                {
                    live.ack(serial);
                }
                app.configured = true;
                app.dirty = true;
            }
            zwlr_layer_surface_v1::Event::Closed => {
                app.closed = true;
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
        if app.live.as_ref().map(|live| live.surface()) != Some(surface) {
            return;
        }
        if let wl_surface::Event::PreferredBufferScale { factor } = event {
            app.preferred.set_buffer_scale(factor);
            app.dirty = true;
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
            app.preferred.set_fractional(scale);
            app.shadow = None;
            app.dirty = true;
        }
    }
}

impl Dispatch<wl_callback::WlCallback, ()> for App {
    fn event(
        app: &mut App,
        _: &wl_callback::WlCallback,
        event: wl_callback::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        if let wl_callback::Event::Done { .. } = event {
            app.frame_pending = false;
            app.dirty = true;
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
            if app.draw_skipped {
                app.dirty = true;
            }
        }
    }
}

macro_rules! empty {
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

empty!(wl_compositor::WlCompositor);
empty!(wl_shm::WlShm);
empty!(wl_shm_pool::WlShmPool);
empty!(wl_region::WlRegion);
empty!(WpViewport);
empty!(WpViewporter);
empty!(WpFractionalScaleManagerV1);
empty!(ZwlrLayerShellV1);

#[cfg(test)]
mod tests {
    use super::*;
    use scoot_ipc::ToastPosition;
    use scootui::paint::Pad;

    #[test]
    fn every_corner_anchors_to_its_edge() {
        assert_eq!(
            anchor_of(ToastPosition::TopRight),
            Anchor::Top | Anchor::Right
        );
        assert_eq!(
            anchor_of(ToastPosition::TopLeft),
            Anchor::Top | Anchor::Left
        );
        assert_eq!(
            anchor_of(ToastPosition::BottomRight),
            Anchor::Bottom | Anchor::Right
        );
        assert_eq!(
            anchor_of(ToastPosition::BottomLeft),
            Anchor::Bottom | Anchor::Left
        );
    }

    #[test]
    fn the_shadow_room_comes_out_of_the_margin() {
        let mut built = crate::toast::Built {
            width: 0,
            height: 0,
            pad: Pad::ZERO,
            fill: crate::view::layout::Rect {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            },
            dot: crate::view::layout::Rect {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            },
            line: String::new(),
            x: 0,
            baseline: 0,
            bar: None,
            fill_pct: 0,
            colors: crate::toast::Colors {
                fill: (
                    scootui::color::Color { r: 0, g: 0, b: 0 },
                    scootui::color::Color { r: 0, g: 0, b: 0 },
                ),
                ring: scootui::color::Color { r: 0, g: 0, b: 0 },
                body: scootui::color::Color { r: 0, g: 0, b: 0 },
                dot: scootui::color::Color { r: 0, g: 0, b: 0 },
                bar: scootui::color::Color { r: 0, g: 0, b: 0 },
                track: scootui::color::Color { r: 0, g: 0, b: 0 },
                wash: None,
                edge: 0,
                alpha: 255,
            },
            radius: 0,
            duration: std::time::Duration::ZERO,
        };
        built.pad = Pad {
            top: 20,
            right: 4,
            bottom: 8,
            left: 4,
        };
        assert_eq!(toast_margin(12, &built), [0, 8, 4, 8]);
        // A margin bigger than the room keeps the fill margin in.
        assert_eq!(toast_margin(40, &built), [20, 36, 32, 36]);
    }

    #[test]
    fn the_slide_adds_to_the_anchored_vertical_edge_only() {
        let base = [8, 12, 16, 20];
        assert_eq!(
            slid_margin(base, ToastPosition::TopRight, 6),
            [14, 12, 16, 20]
        );
        assert_eq!(
            slid_margin(base, ToastPosition::TopLeft, 6),
            [14, 12, 16, 20]
        );
        assert_eq!(
            slid_margin(base, ToastPosition::BottomRight, 6),
            [8, 12, 22, 20]
        );
        assert_eq!(
            slid_margin(base, ToastPosition::BottomLeft, 6),
            [8, 12, 22, 20]
        );
        assert_eq!(slid_margin(base, ToastPosition::TopRight, 0), base);
    }
}
