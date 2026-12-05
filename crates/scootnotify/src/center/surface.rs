//! The notification center's Wayland half: its own connection, made when
//! the panel opens and dropped when it closes.
//!
//! **Why a second connection.** The card stack keeps one connection for the
//! daemon's life (its pointer, idle notification and outputs). The center
//! is open for seconds a day, wants a keyboard the stack must never take,
//! and has its own pointer, frame and buffer life. On its own connection it
//! shares no dispatch state with the stack (no surface-identity filtering
//! between the two, no keymap held at idle), and closing it is dropping
//! the connection: the compositor destroys every object it held. The cost
//! is one connect and two round trips per open (https://linear.app/yackey-labs/document/scootnotify-design-39cab4b0ff06,
//! The notification center). Both round trips are bounded by
//! [`OPEN_TIMEOUT`]: a compositor that stops answering fails the open
//! instead of wedging the daemon.
//!
//! **Keys** are read as physical keys (evdev codes, see
//! [`Key::from_evdev`]): the panel takes navigation keys only, so the keymap
//! is never compiled and the daemon links no libxkbcommon.
//!
//! **The surface.** An `overlay` layer surface in the namespace
//! [`NAMESPACE`], with exclusive keyboard (the arrows, Enter, Delete and
//! Escape reach it however it was opened) and no reserved space. It is
//! anchored to the bar's edge (top or bottom) and one side, `margin_px`
//! from both. Its first commit anchors to both edges with height 0, so the
//! compositor's first `configure` says how tall the output's free area
//! is (between other surfaces' exclusive zones, the bar's included); the
//! panel then anchors to its edge alone, sized to its content capped at
//! that height, and scrolls past it.
//!
//! **Dismissal.** Escape closes it, as does the bell or `msg center`. A press
//! outside it: scoot sends the surface `closed` (it recognises
//! [`NAMESPACE`] as it does the launcher's), and another compositor that
//! moves keyboard focus on a click sends a keyboard leave with the pointer
//! outside the panel: both close it. A leave with the pointer over the panel
//! (a locker taking the keyboard) keeps it open.

#[cfg(test)]
mod tests;

use std::os::fd::BorrowedFd;
use std::time::{Duration, Instant};

use scootui::density::{Preferred, Scale};
use scootui::output::Size;
use scootui::paint::Canvas;
use scootui::surfaces::{Buffers, Globals, LayerLive, LayerSpec};
use wayland_client::protocol::{
    wl_buffer, wl_callback, wl_compositor, wl_keyboard, wl_output, wl_pointer, wl_region,
    wl_registry, wl_seat, wl_shm, wl_shm_pool, wl_surface,
};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum};
use wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1;
use wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_v1::{
    self, WpFractionalScaleV1,
};
use wayland_protocols::wp::viewporter::client::wp_viewport::WpViewport;
use wayland_protocols::wp::viewporter::client::wp_viewporter::WpViewporter;
use wayland_protocols::xdg::activation::v1::client::xdg_activation_token_v1::{
    self, XdgActivationTokenV1,
};
use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::XdgActivationV1;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::ZwlrLayerShellV1;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{self, Anchor};

use super::nav::Key;
use crate::config::{Edge, Side};

/// The layer-shell namespace: scoot closes an exclusive surface of this
/// namespace on a press outside it, as it does the launcher's.
pub const NAMESPACE: &str = "scootnotify-center";

const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;

/// How long a token request waits for the compositor's answer.
const TOKEN_TIMEOUT: Duration = Duration::from_millis(200);

/// How long opening waits for the compositor's two round trips (the
/// globals, then the outputs and the seat) before giving up: the daemon's
/// one thread is blocked meanwhile, so a compositor that stops answering
/// must cost a failed open, never a wedged daemon.
const OPEN_TIMEOUT: Duration = Duration::from_secs(1);

/// The user data of a `wl_display.sync` callback: a bounded round trip
/// (see [`Surface::open`]), told apart from the frame callbacks.
struct Synced;

/// Where and how wide the panel opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spec {
    pub width: u32,
    pub edge: Edge,
    pub side: Side,
    /// From the bar's edge and the side, logical pixels.
    pub margin: u32,
    /// The output to open on, by name; none (or one that is not there) is
    /// the compositor's choice.
    pub output: Option<String>,
    /// The look's shadow room around the panel: it comes out of the
    /// margin, so the panel itself (not its shadow) sits `margin` in.
    pub pad: scootui::paint::Pad,
    /// The panel's distance from its side when it opens under the bar's
    /// bell ([`super::anchor`]); none is `margin`, the configured corner.
    pub side_margin: Option<u32>,
}

/// What the surface tells the center.
#[derive(Debug, Clone, PartialEq)]
pub enum Input {
    /// A navigation key went down (or repeated).
    Key(Key),
    /// The pointer is at `(x, y)`, surface logical pixels.
    Pointer(f64, f64),
    /// The pointer left the panel.
    PointerLeft,
    /// A left (`primary`) or right press at `(x, y)`.
    Press {
        x: f64,
        y: f64,
        primary: bool,
        serial: u32,
    },
    /// The wheel moved the body by this many logical pixels (down
    /// positive).
    Scroll(f64),
    /// The compositor closed the panel (a press outside it, the output
    /// gone), or the keyboard left with the pointer outside: close.
    Dismissed,
    /// A frame was shown: what it showed is seen.
    Presented,
    /// A new size or scale: lay out and draw again.
    Resized,
}

/// Where the surface stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Committed spanning the edge to the other, height 0: the first
    /// configure says how tall the free area is.
    Probing,
    /// Re-anchored and sized; waiting for the configure that says so.
    Sizing,
    /// Configured at a size: draws go out.
    Ready,
}

/// The center's connection and everything on it.
pub struct Surface {
    conn: Connection,
    queue: EventQueue<App>,
    app: App,
}

struct App {
    compositor: Option<wl_compositor::WlCompositor>,
    /// Whether the panel's surface carries an opaque region now.
    opaque_set: bool,
    shm: Option<wl_shm::WlShm>,
    layer_shell: Option<ZwlrLayerShellV1>,
    seat: Option<wl_seat::WlSeat>,
    activation: Option<XdgActivationV1>,
    viewporter: Option<WpViewporter>,
    fractional: Option<WpFractionalScaleManagerV1>,
    outputs: Vec<(u32, wl_output::WlOutput, String, i32)>,
    live: Option<LayerLive>,
    buffers: Buffers,
    phase: Phase,
    spec: Spec,
    /// The free area's height the probe found (0: unknown, nothing caps).
    available: u32,
    /// The edge's margin the probe's commit carried: the probe's answer
    /// is measured below it, whatever the margin became since.
    probed_edge: u32,
    /// The size last asked of the compositor.
    asked: Option<Size>,
    /// The size the compositor configured.
    configured: Option<Size>,
    preferred: Preferred,
    /// The integer scale of the output the surface entered.
    output_scale: i32,
    /// The output the surface entered, by name.
    entered: Option<String>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    /// Whether the panel holds the keyboard (between `enter` and `leave`).
    focused: bool,
    /// Shift held: the XKB core Shift bit (`0x1`) of the depressed mask.
    shift: bool,
    pointer: Option<wl_pointer::WlPointer>,
    pointer_in: bool,
    pointer_at: (f64, f64),
    inputs: Vec<Input>,
    /// The last key press's serial: an action invoked by Enter mints its
    /// activation token from it.
    key_serial: Option<u32>,
    token_done: Option<String>,
    /// `wl_display.sync` callbacks done (the open's round trips).
    synced: u32,
    /// A draw found both buffers held: the next release retries.
    draw_skipped: bool,
    gone: bool,
}

impl Surface {
    /// Connects and creates the panel's surface: `Err` (one line for the
    /// log) when there is no compositor, no layer shell, no seat to type
    /// through or no shared memory.
    pub fn open(spec: Spec) -> Result<Self, String> {
        let conn = Connection::connect_to_env()
            .map_err(|error| format!("notification center: no compositor ({error:?})"))?;
        let mut queue = conn.new_event_queue();
        let qh = queue.handle();
        let _registry = conn.display().get_registry(&qh, ());
        let mut app = App {
            compositor: None,
            shm: None,
            layer_shell: None,
            seat: None,
            activation: None,
            viewporter: None,
            fractional: None,
            outputs: Vec::new(),
            live: None,
            buffers: Buffers::new(c"scootnotify-center"),
            phase: Phase::Probing,
            spec,
            available: 0,
            probed_edge: 0,
            asked: None,
            configured: None,
            preferred: Preferred::default(),
            output_scale: 1,
            entered: None,
            keyboard: None,
            focused: false,
            shift: false,
            pointer: None,
            pointer_in: false,
            pointer_at: (0.0, 0.0),
            inputs: Vec::new(),
            key_serial: None,
            token_done: None,
            synced: 0,
            draw_skipped: false,
            opaque_set: false,
            gone: false,
        };
        // The globals, then the outputs' names and the seat's capabilities.
        let deadline = Instant::now() + OPEN_TIMEOUT;
        for round in 1..=2 {
            conn.display().sync(&qh, Synced);
            if !wait_for(&mut queue, &mut app, deadline, |app| app.synced >= round) {
                return Err(String::from(
                    "notification center: the compositor did not answer in time",
                ));
            }
        }
        if app.compositor.is_none() || app.shm.is_none() || app.layer_shell.is_none() {
            return Err(String::from(
                "notification center: the compositor has no layer shell to draw on",
            ));
        }
        app.create(&qh)?;
        queue
            .flush()
            .map_err(|error| format!("notification center: the compositor went ({error:?})"))?;
        Ok(Self { conn, queue, app })
    }

    /// The connection's fd, for the daemon's poll.
    pub fn fd(&self) -> BorrowedFd<'_> {
        use std::os::fd::AsFd as _;
        self.conn.as_fd()
    }

    /// Prepares a read for the daemon's poll (see the stack's
    /// [`Popup::prepare_read`](crate::popup::Popup::prepare_read)).
    pub fn prepare_read(&self) -> Option<wayland_client::backend::ReadEventsGuard> {
        self.queue.prepare_read()
    }

    /// Dispatches what arrived into `out` (cleared first) for the center.
    /// The two buffers swap, so neither allocates once both have grown.
    pub fn dispatch(&mut self, out: &mut Vec<Input>) {
        out.clear();
        if self.queue.dispatch_pending(&mut self.app).is_err() {
            self.app.gone = true;
        }
        std::mem::swap(&mut self.app.inputs, out);
    }

    /// Whether the compositor went away.
    pub fn gone(&self) -> bool {
        self.app.gone
    }

    /// The scale to draw at.
    pub fn scale(&self) -> Scale {
        self.app
            .preferred
            .scale(self.app.output_scale.max(1) as u32)
    }

    /// The free area's height the probe found: the tallest the panel may
    /// be (0 until known, or when the compositor did not say).
    pub fn available(&self) -> Option<u32> {
        match self.app.phase {
            Phase::Probing => None,
            _ => Some(self.app.available),
        }
    }

    /// The output the panel shows on, by name, once the compositor said.
    pub fn output_name(&self) -> Option<&str> {
        self.app.entered.as_deref()
    }

    /// The size the compositor configured, once it has.
    pub fn size(&self) -> Option<Size> {
        match self.app.phase {
            Phase::Ready => self.app.configured,
            _ => None,
        }
    }

    /// The edges the sized panel is anchored to (its edge and its side).
    pub fn edges(&self) -> scootui::frost::Edges {
        let anchor = edge_anchor(&self.app.spec);
        scootui::frost::Edges {
            top: anchor.contains(Anchor::Top),
            bottom: anchor.contains(Anchor::Bottom),
            left: anchor.contains(Anchor::Left),
            right: anchor.contains(Anchor::Right),
        }
    }

    /// The margins the panel is at: top, right, bottom, left.
    pub fn margins(&self) -> [u32; 4] {
        margins(&self.app.spec)
    }

    /// A new shadow room (a re-theme): the margins follow, applied with
    /// the next commit.
    pub fn set_pad(&mut self, pad: scootui::paint::Pad) {
        if self.app.spec.pad == pad {
            return;
        }
        let before = edge_margin(&self.app.spec);
        self.app.spec.pad = pad;
        self.remargin(before);
    }

    /// A new configured margin (a reload): the margins follow, applied
    /// with the next commit. Whether it changed.
    pub fn set_margin(&mut self, margin: u32) -> bool {
        if self.app.spec.margin == margin {
            return false;
        }
        let before = edge_margin(&self.app.spec);
        self.app.spec.margin = margin;
        self.remargin(before);
        true
    }

    /// Sends the spec's margins, and moves the free height the probe found
    /// by what the edge's margin moved from `before` (the probe measured
    /// it below that margin), so the panel stays inside the free area
    /// without probing again.
    fn remargin(&mut self, before: u32) {
        let after = edge_margin(&self.app.spec);
        self.app.available = moved_available(self.app.available, before, after);
        if let Some(live) = self.app.live.as_ref() {
            live.set_margin(margins(&self.app.spec));
        }
    }

    /// Puts the panel `margin` from its side (none: the configured
    /// `margin`), applied with the next commit. Whether it changed.
    pub fn set_side_margin(&mut self, margin: Option<u32>) -> bool {
        if self.app.spec.side_margin == margin {
            return false;
        }
        self.app.spec.side_margin = margin;
        if let Some(live) = self.app.live.as_ref() {
            live.set_margin(margins(&self.app.spec));
        }
        true
    }

    /// How many outputs the compositor has announced.
    pub fn output_count(&self) -> usize {
        self.app.outputs.len()
    }

    /// Asks for `size` (logical): once the probe answered, re-anchors to
    /// the edge alone; afterwards a new size is asked once, and the next
    /// configure applies it.
    pub fn ask(&mut self, size: Size) {
        if self.app.phase == Phase::Probing || self.app.asked == Some(size) {
            return;
        }
        let Some(live) = self.app.live.as_ref() else {
            return;
        };
        if self.app.asked.is_none() {
            live.role().set_anchor(edge_anchor(&self.app.spec));
        }
        live.set_size(size.width.max(1), size.height.max(1));
        live.surface().commit();
        self.app.asked = Some(size);
        if self.app.phase == Phase::Ready && self.app.configured != Some(size) {
            self.app.phase = Phase::Sizing;
        }
        if self.app.phase != Phase::Ready && self.app.configured == Some(size) {
            self.app.phase = Phase::Ready;
        }
        self.flush();
    }

    /// Whether the panel holds the keyboard (between `enter` and
    /// `leave`).
    pub fn has_keyboard(&self) -> bool {
        self.app.focused
    }

    /// The last key press's serial, for a token.
    pub fn key_serial(&self) -> Option<u32> {
        self.app.key_serial
    }

    /// The buffer dimensions a draw takes now (the configured size at the
    /// scale), once configured.
    pub fn buffer_dims(&self) -> Option<(u32, u32)> {
        self.scale().buffer(self.size()?)
    }

    /// Draws one frame at the configured size through `paint` (given the
    /// canvas, the scale, and whether `base` was copied in first: a kept
    /// frame of the buffer's exact byte size), with a frame callback, then moves the frame
    /// `entrance.0` logical pixels down (negative: up) and fades it to
    /// `entrance.1` (255 opaque): the slide from the bar's edge. `damage`
    /// names the device rows that changed (first row, count) when only
    /// those did; `None` damages the whole buffer. `false`
    /// when nothing went out: not configured yet, both buffers held (the
    /// release retries), or no memory (said by the caller's next try).
    ///
    /// `opaque`, the panel's rectangle (surface logical pixels) and corner
    /// radius, says the panel is opaque there (a frosted or opaque fill, the
    /// entrance done) when `base` wrote the kept chrome: the surface then carries that rectangle less its
    /// corners as its opaque region, so the compositor draws nothing under
    /// it. `None` clears the region.
    pub fn draw(
        &mut self,
        entrance: (i32, u8),
        base: impl FnOnce(&mut [u8]) -> bool,
        damage: Option<(u32, u32)>,
        opaque: Option<(crate::view::layout::Rect, u32)>,
        paint: impl FnOnce(&mut Canvas<'_>, Scale, bool),
    ) -> bool {
        let Some(size) = self.size() else {
            return false;
        };
        let scale = self.scale();
        let Some(dims) = scale.buffer(size) else {
            return false;
        };
        if dims.0 == 0 || dims.1 == 0 {
            return false;
        }
        let qh = self.queue.handle();
        let (Some(shm), Some(live)) = (self.app.shm.clone(), self.app.live.as_mut()) else {
            return false;
        };
        let slot = match self
            .app
            .buffers
            .take(&shm, &qh, dims, wl_shm::Format::Argb8888, ())
        {
            Ok(Some(slot)) => slot,
            Ok(None) => {
                self.app.draw_skipped = true;
                return false;
            }
            Err(error) => {
                scoot_rt::print::warn(format_args!(
                    "scootnotify: cannot draw the notification center: {error}"
                ));
                return false;
            }
        };
        // A kept base frame of this exact size goes under the paint (the
        // chrome, see `render::paint_chrome`, or the kept layers made from
        // it), when `base` writes one; the paint is told whether it did.
        let based = base(slot.pixels_mut());
        {
            let Some(mut canvas) = Canvas::new(slot.pixels_mut(), dims.0, dims.1) else {
                return false;
            };
            paint(&mut canvas, scale, based);
        }
        let (dy, alpha) = entrance;
        if dy != 0 {
            let device = scale.to_device(i64::from(dy));
            shift_rows(slot.pixels_mut(), dims.0, dims.1, device);
        }
        super::render::fade(slot.pixels_mut(), alpha);
        // Opaque only over a kept chrome: a frame painted without one has
        // the flat fill, which may be translucent.
        match (opaque.filter(|_| based), self.app.compositor.as_ref()) {
            (Some((r, radius)), Some(compositor)) => {
                let region = compositor.create_region(&qh, ());
                let corner = radius.min(r.width / 2).min(r.height / 2);
                let as_i32 = |v: u32| i32::try_from(v).unwrap_or(i32::MAX);
                region.add(
                    as_i32(r.x.saturating_add(corner)),
                    as_i32(r.y),
                    as_i32(r.width.saturating_sub(2 * corner)),
                    as_i32(r.height),
                );
                region.add(
                    as_i32(r.x),
                    as_i32(r.y.saturating_add(corner)),
                    as_i32(r.width),
                    as_i32(r.height.saturating_sub(2 * corner)),
                );
                live.surface().set_opaque_region(Some(&region));
                region.destroy();
                self.app.opaque_set = true;
            }
            _ if self.app.opaque_set => {
                live.surface().set_opaque_region(None);
                self.app.opaque_set = false;
            }
            _ => {}
        }
        live.prepare(size, scale);
        live.surface().attach(Some(slot.buffer()), 0, 0);
        // The rows that changed when the caller knows (device rows from
        // `damage`'s first, that many), else the whole buffer.
        let (y, height) = damage
            .filter(|(y, height)| *height > 0 && y.saturating_add(*height) <= dims.1)
            .unwrap_or((0, dims.1));
        live.surface().damage_buffer(
            0,
            i32::try_from(y).unwrap_or(0),
            dims.0 as i32,
            i32::try_from(height).unwrap_or(i32::MAX),
        );
        // One callback per drawn frame: the center draws only on change,
        // so nothing is in flight at rest.
        live.surface().frame(&qh, ());
        live.surface().commit();
        slot.mark_committed();
        self.app.draw_skipped = false;
        self.flush();
        true
    }

    /// Whether a draw waits on a buffer release.
    pub fn draw_skipped(&self) -> bool {
        self.app.draw_skipped
    }

    /// Mints an activation token from a press or key `serial` on the panel
    /// (`ActivationToken` before an invoked action): the compositor's
    /// answer within [`TOKEN_TIMEOUT`], else none (the invoke goes out
    /// without one).
    pub fn mint_token(&mut self, serial: u32) -> Option<String> {
        let (activation, seat, live) = (
            self.app.activation.as_ref()?,
            self.app.seat.as_ref()?,
            self.app.live.as_ref()?,
        );
        self.app.token_done = None;
        let token = activation.get_activation_token(&self.queue.handle(), ());
        token.set_serial(serial, seat);
        token.set_surface(live.surface());
        token.commit();
        let deadline = Instant::now() + TOKEN_TIMEOUT;
        let answered = wait_for(&mut self.queue, &mut self.app, deadline, |app| {
            app.token_done.is_some()
        });
        let result = if answered {
            self.app.token_done.take().filter(|done| !done.is_empty())
        } else {
            None
        };
        token.destroy();
        result
    }

    /// Flushes queued requests; a failure marks the compositor gone.
    pub fn flush(&mut self) {
        if self.queue.flush().is_err() {
            self.app.gone = true;
        }
    }
}

/// Flushes, then dispatches `queue` into `app` until `done` holds or
/// `deadline` passes, polling the connection for what is left: a blocking
/// round trip with a bound. False on the deadline or a dead connection.
fn wait_for(
    queue: &mut EventQueue<App>,
    app: &mut App,
    deadline: Instant,
    done: impl Fn(&App) -> bool,
) -> bool {
    loop {
        if queue.flush().is_err() || queue.dispatch_pending(app).is_err() {
            return false;
        }
        if done(app) {
            return true;
        }
        let Some(left) = deadline.checked_duration_since(Instant::now()) else {
            return false;
        };
        let Some(guard) = queue.prepare_read() else {
            continue;
        };
        let timespec = rustix::time::Timespec {
            tv_sec: left.as_secs().min(i64::MAX as u64) as _,
            tv_nsec: left.subsec_nanos() as _,
        };
        let fd = guard.connection_fd();
        let mut polls = [rustix::event::PollFd::new(
            &fd,
            rustix::event::PollFlags::IN,
        )];
        let _ = rustix::event::poll(&mut polls, Some(&timespec));
        if !polls[0].revents().is_empty() {
            match guard.read() {
                Ok(_) => {}
                Err(wayland_client::backend::WaylandError::Io(error))
                    if error.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(_) => return false,
            }
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // The objects die with the connection; destroying them first
        // tells the compositor in order, and unmaps the buffers now.
        self.app.buffers.clear();
        if let Some(live) = self.app.live.take() {
            live.destroy();
        }
        if let Some(keyboard) = self.app.keyboard.take()
            && keyboard.version() >= 3
        {
            keyboard.release();
        }
        if let Some(pointer) = self.app.pointer.take()
            && pointer.version() >= 3
        {
            pointer.release();
        }
        let _ = self.queue.flush();
    }
}

/// Moves a `width` × `height` BGRA frame `dy` rows down (negative: up),
/// clearing the rows it uncovers. Allocates nothing.
fn shift_rows(pixels: &mut [u8], width: u32, height: u32, dy: i64) {
    let stride = width as usize * 4;
    let rows = height as usize;
    let len = (stride * rows).min(pixels.len());
    let pixels = &mut pixels[..len];
    let n = usize::try_from(dy.unsigned_abs())
        .unwrap_or(usize::MAX)
        .min(rows);
    if n == 0 {
        return;
    }
    let moved = (rows - n) * stride;
    if dy > 0 {
        pixels.copy_within(0..moved, n * stride);
        pixels[..n * stride].fill(0);
    } else {
        pixels.copy_within(n * stride.., 0);
        pixels[moved..].fill(0);
    }
}

/// The margins for `spec`: `margin` from the bar's edge and the side,
/// less the shadow's room on those sides (the cards' rule: the panel, not
/// its shadow, sits `margin` in; margins cannot go negative).
fn margins(spec: &Spec) -> [u32; 4] {
    let m = spec.margin;
    let pad = spec.pad;
    let (top, bottom) = match spec.edge {
        Edge::Top => (m.saturating_sub(pad.top), 0),
        Edge::Bottom => (0, m.saturating_sub(pad.bottom)),
    };
    let s = spec.side_margin.unwrap_or(m);
    let (right, left) = match spec.side {
        Side::Right => (s.saturating_sub(pad.right), 0),
        Side::Left => (0, s.saturating_sub(pad.left)),
    };
    [top, right, bottom, left]
}

/// The probed free height once the edge's margin moved from `before` to
/// `after`: 0 (unknown, nothing caps) stays 0, and a known height never
/// falls to 0, which would read as unknown.
fn moved_available(available: u32, before: u32, after: u32) -> u32 {
    if available == 0 {
        return 0;
    }
    available
        .saturating_add(before)
        .saturating_sub(after)
        .max(1)
}

/// The free height a probe's configure (`height` tall) leaves the panel:
/// the probe was committed `probed_edge` from the bar's edge, and a
/// reload while it was out may have moved that margin since.
fn probe_answer(height: u32, probed_edge: u32, spec: &Spec) -> u32 {
    moved_available(height, probed_edge, edge_margin(spec))
}

/// The margin on the panel's edge (the bar's), as sent.
fn edge_margin(spec: &Spec) -> u32 {
    let [top, _, bottom, _] = margins(spec);
    match spec.edge {
        Edge::Top => top,
        Edge::Bottom => bottom,
    }
}

/// The panel's anchor once sized: its edge and its side.
fn edge_anchor(spec: &Spec) -> Anchor {
    let edge = match spec.edge {
        Edge::Top => Anchor::Top,
        Edge::Bottom => Anchor::Bottom,
    };
    let side = match spec.side {
        Side::Right => Anchor::Right,
        Side::Left => Anchor::Left,
    };
    edge | side
}

impl App {
    /// Creates the layer surface, probing the free area's height.
    fn create(&mut self, qh: &QueueHandle<App>) -> Result<(), String> {
        let output = self.spec.output.as_deref().and_then(|want| {
            self.outputs
                .iter()
                .find(|(_, _, name, _)| name == want)
                .map(|(_, output, _, _)| output.clone())
        });
        let side = match self.spec.side {
            Side::Right => Anchor::Right,
            Side::Left => Anchor::Left,
        };
        let spec = LayerSpec {
            namespace: NAMESPACE,
            exclusive_keyboard: true,
            anchor: Anchor::Top | Anchor::Bottom | side,
            width: self.spec.width.max(1),
            height: 0,
            margin: margins(&self.spec),
            exclusive_zone: 0,
        };
        let compositor = self.compositor.as_ref().ok_or("no compositor")?;
        let globals = Globals {
            compositor,
            layer_shell: self.layer_shell.as_ref(),
            xdg_wm_base: None,
            viewporter: self.viewporter.as_ref(),
            fractional_scale: self.viewporter.as_ref().and(self.fractional.as_ref()),
        };
        let live = LayerLive::create(&globals, output.as_ref(), &spec, qh, ())
            .map_err(|error| format!("notification center: cannot create the panel: {error:?}"))?;
        self.live = Some(live);
        self.probed_edge = edge_margin(&self.spec);
        Ok(())
    }

    fn is_live_surface(&self, surface: &wl_surface::WlSurface) -> bool {
        self.live.as_ref().map(|live| live.surface()) == Some(surface)
    }
}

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
empty_dispatch!(wl_region::WlRegion);
empty_dispatch!(wl_shm::WlShm);
empty_dispatch!(wl_shm_pool::WlShmPool);
empty_dispatch!(WpViewport);
empty_dispatch!(WpViewporter);
empty_dispatch!(WpFractionalScaleManagerV1);
empty_dispatch!(ZwlrLayerShellV1);
empty_dispatch!(XdgActivationV1);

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
                    let output: wl_output::WlOutput = registry.bind(name, 4.min(version), qh, ());
                    app.outputs.push((name, output, String::new(), 1));
                }
                "wl_seat" if app.seat.is_none() => {
                    app.seat = Some(registry.bind(name, 7.min(version), qh, ()));
                }
                "zwlr_layer_shell_v1" => {
                    app.layer_shell = Some(registry.bind(name, 4.min(version), qh, ()));
                }
                "xdg_activation_v1" => {
                    app.activation = Some(registry.bind(name, 1.min(version), qh, ()));
                }
                "wp_viewporter" => {
                    app.viewporter = Some(registry.bind(name, 1.min(version), qh, ()))
                }
                "wp_fractional_scale_manager_v1" => {
                    app.fractional = Some(registry.bind(name, 1.min(version), qh, ()));
                }
                _ => {}
            },
            wl_registry::Event::GlobalRemove { name } => {
                // The output the panel is on going away closes it: there is
                // nothing to re-create on, and the next open picks again.
                let gone = app
                    .outputs
                    .iter()
                    .find(|(global, _, _, _)| *global == name)
                    .map(|(_, _, output, _)| output.clone());
                app.outputs.retain(|(global, _, _, _)| *global != name);
                if let Some(gone) = gone
                    && app.entered.as_deref() == Some(gone.as_str())
                {
                    app.inputs.push(Input::Dismissed);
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
        let Some(slot) = app
            .outputs
            .iter_mut()
            .find(|(_, proxy, _, _)| proxy == output)
        else {
            return;
        };
        match event {
            wl_output::Event::Name { name } => slot.2 = name,
            wl_output::Event::Scale { factor } => {
                slot.3 = factor;
                if app.entered.as_deref() == Some(slot.2.as_str()) && factor >= 1 {
                    app.output_scale = factor;
                    app.inputs.push(Input::Resized);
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
            capabilities: WEnum::Value(caps),
        } = event
        {
            use wl_seat::Capability;
            if caps.contains(Capability::Keyboard) && app.keyboard.is_none() {
                app.keyboard = Some(seat.get_keyboard(qh, ()));
            }
            if caps.contains(Capability::Pointer) && app.pointer.is_none() {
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
        match event {
            // The keymap is not read (the keys are physical, see
            // `Key::from_evdev`): its fd closes here, as it drops.
            wl_keyboard::Event::Keymap { fd, .. } => drop(fd),
            wl_keyboard::Event::Enter { .. } => app.focused = true,
            wl_keyboard::Event::Leave { .. } => {
                let was = std::mem::replace(&mut app.focused, false);
                app.shift = false;
                // The keyboard went elsewhere with the pointer outside: a
                // click outside, on a compositor that moves focus on a
                // click. A leave with the pointer over the panel (a locker
                // taking the keyboard) keeps it open.
                if was && !app.pointer_in {
                    app.inputs.push(Input::Dismissed);
                }
            }
            wl_keyboard::Event::Modifiers { mods_depressed, .. } => {
                app.shift = mods_depressed & 0x1 != 0;
            }
            wl_keyboard::Event::Key {
                key,
                state: WEnum::Value(wl_keyboard::KeyState::Pressed),
                serial,
                ..
            } => {
                app.key_serial = Some(serial);
                if let Some(key) = Key::from_evdev(key, app.shift) {
                    app.inputs.push(Input::Key(key));
                }
            }
            _ => {}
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
                app.pointer_in = app.is_live_surface(&surface);
                if app.pointer_in {
                    app.pointer_at = (surface_x, surface_y);
                    app.inputs.push(Input::Pointer(surface_x, surface_y));
                }
            }
            wl_pointer::Event::Leave { .. } => {
                app.pointer_in = false;
                app.inputs.push(Input::PointerLeft);
            }
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                if app.pointer_in {
                    app.pointer_at = (surface_x, surface_y);
                    app.inputs.push(Input::Pointer(surface_x, surface_y));
                }
            }
            wl_pointer::Event::Button {
                button,
                state: WEnum::Value(wl_pointer::ButtonState::Pressed),
                serial,
                ..
            } if app.pointer_in && (button == BTN_LEFT || button == BTN_RIGHT) => {
                let (x, y) = app.pointer_at;
                app.inputs.push(Input::Press {
                    x,
                    y,
                    primary: button == BTN_LEFT,
                    serial,
                });
            }
            wl_pointer::Event::Axis {
                axis: WEnum::Value(wl_pointer::Axis::VerticalScroll),
                value,
                ..
            } if app.pointer_in && value.is_finite() => {
                app.inputs.push(Input::Scroll(value));
            }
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
            if app.draw_skipped {
                app.inputs.push(Input::Resized);
            }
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
                // A side past i32::MAX is a compositor's negative size: none.
                let sane = |side: u32| if i32::try_from(side).is_ok() { side } else { 0 };
                let size = Size {
                    width: sane(width),
                    height: sane(height),
                };
                match app.phase {
                    Phase::Probing => {
                        // A reload while the probe was out moved the
                        // margin past what it measured below.
                        app.available = probe_answer(size.height, app.probed_edge, &app.spec);
                        // The size the surface stands at: a later ask that
                        // lands on it exactly (content as tall as the free
                        // area) earns no new configure, and draws at once.
                        app.configured = Some(size);
                        app.phase = Phase::Sizing;
                        // Acked with no buffer: the next commit (the size
                        // asked) carries the ack.
                        if let Some(live) = app.live.as_ref() {
                            live.surface().commit();
                        }
                    }
                    Phase::Sizing | Phase::Ready => {
                        // A 0 axis is ours to choose: what we asked.
                        let asked = app.asked.unwrap_or(size);
                        let size = Size {
                            width: if size.width == 0 {
                                asked.width
                            } else {
                                size.width
                            },
                            height: if size.height == 0 {
                                asked.height
                            } else {
                                size.height
                            },
                        };
                        app.configured = Some(size);
                        if app.asked.is_some() {
                            app.phase = Phase::Ready;
                        }
                    }
                }
                app.inputs.push(Input::Resized);
            }
            zwlr_layer_surface_v1::Event::Closed => app.inputs.push(Input::Dismissed),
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
        match event {
            wl_surface::Event::PreferredBufferScale { factor } => {
                app.preferred.set_buffer_scale(factor);
                app.inputs.push(Input::Resized);
            }
            wl_surface::Event::Enter { output } => {
                if let Some((_, _, name, scale)) =
                    app.outputs.iter().find(|(_, proxy, _, _)| *proxy == output)
                {
                    app.entered = Some(name.clone());
                    if *scale >= 1 {
                        app.output_scale = *scale;
                    }
                    app.inputs.push(Input::Resized);
                }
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
            app.preferred.set_fractional(scale);
            app.inputs.push(Input::Resized);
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
            app.inputs.push(Input::Presented);
        }
    }
}

impl Dispatch<wl_callback::WlCallback, Synced> for App {
    fn event(
        app: &mut App,
        _: &wl_callback::WlCallback,
        event: wl_callback::Event,
        _: &Synced,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        if let wl_callback::Event::Done { .. } = event {
            app.synced = app.synced.saturating_add(1);
        }
    }
}

impl Dispatch<XdgActivationTokenV1, ()> for App {
    fn event(
        app: &mut App,
        _: &XdgActivationTokenV1,
        event: xdg_activation_token_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        if let xdg_activation_token_v1::Event::Done { token } = event {
            app.token_done = Some(token);
        }
    }
}
