//! The popup stack's Wayland half: one on-demand `overlay` layer
//! surface holding the whole stack.
//!
//! The surface exists only while there is a card to show: created on the
//! first (a null output — the compositor's choice — or the configured
//! name), destroyed with its buffers unmapped when the last one leaves,
//! so an idle daemon holds no surface and no pixels. The input region is
//! the cards' union, so the gaps click through.
//!
//! Pointer and touch, no keyboard (`keyboard_interactivity: none`): a
//! left click on the body focuses the window the card came from, then
//! invokes `default` (or dismisses without one); a click on a button
//! invokes that action, on the close button dismisses; a right click
//! dismisses, a middle click dismisses all. A tap is a left click, and a
//! touch-capable seat draws the close button on every card (a finger
//! cannot hover). Dragging a card body horizontally past a slop and
//! releasing past about a third of its width, or with a flick, dismisses
//! it; under that it springs back. The pointer or a touch anywhere on the
//! stack pauses every card's expiry. A click's activation token is minted
//! from the click's button serial and emitted before `ActionInvoked`.
//!
//! A card's expiry clock starts on the `wl_surface.frame` callback for
//! the commit that first contains it (the spec's "since the display").
//! The compositor serves no frame callbacks for a hidden surface —
//! locked, output-less — so those cards wait with their clocks stopped,
//! by construction rather than by IPC. Cards already on screen keep
//! expiring through a manual lock: the timerfd keeps running.
//!
//! Input idle pauses every clock through `ext-idle-notify` v2
//! (`get_input_idle_notification`, which ignores inhibitors by design,
//! so a playing video does not count as presence).
//!
//! The cards are drawn at the compositor's scale: `wp_fractional_scale_v1`
//! (with a `wp_viewporter`), else `wl_surface.preferred_buffer_scale`, else
//! the `wl_output.scale` of the outputs the surface is on ([`scale`]). The
//! layout, the input region and the pointer stay in logical pixels at every
//! scale; the buffer is exactly the surface's logical size times the scale
//! and the viewport maps it one to one.
//!
//! No `unwrap`/`expect`/`panic` on any runtime path: a missing global, a
//! refused bind, a failed draw or a gone compositor reads as a degraded
//! mode or a clean exit, never a crash.

use std::collections::{HashMap, VecDeque};
use std::os::fd::BorrowedFd;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use scoot_rt::print::warn;
use scootui::density::Scale;
use scootui::density::outputs::OutputScales;
use scootui::frost::{Edges, Frost};
use scootui::output::Size;
use scootui::outputs::Frame;
use scootui::paint::{Canvas, Pad, Shadow};
use scootui::surfaces::{Buffers, Demand, Effect, Globals, LayerLive, LayerSpec, Plan};
use scootui::text::Text;
use wayland_client::protocol::{
    wl_buffer, wl_callback, wl_compositor, wl_output, wl_pointer, wl_region, wl_registry, wl_seat,
    wl_shm, wl_shm_pool, wl_touch,
};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum};
use wayland_protocols::ext::idle_notify::v1::client::ext_idle_notification_v1::ExtIdleNotificationV1;
use wayland_protocols::ext::idle_notify::v1::client::ext_idle_notifier_v1::ExtIdleNotifierV1;
use wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1;
use wayland_protocols::wp::viewporter::client::wp_viewport::WpViewport;
use wayland_protocols::wp::viewporter::client::wp_viewporter::WpViewporter;
use wayland_protocols::xdg::activation::v1::client::xdg_activation_token_v1::{
    self, XdgActivationTokenV1,
};
use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::XdgActivationV1;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::ZwlrLayerShellV1;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{self, Anchor};

use crate::bus::hints::Urgency;
use crate::config::{Anchor as StackAnchor, Config};
use crate::look::Look;
use crate::model::store::Notification;
use crate::view::clock::{Wall, Zone};
use crate::view::dev::Dev;
use crate::view::layout::Part;
use crate::view::layout::{self, Rect, Stack};
use crate::view::motion::Motion;
use crate::view::render::{self, Art, Hit, Hover, IconBits};
use crate::view::under::Under;

/// evdev button codes: wayland-client names no button codes.
const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;
const BTN_MIDDLE: u32 = 0x112;
/// Serves every queued press, oldest first, until the queue is empty. The
/// mint pumps the Wayland queue, so a press that lands during one token
/// wait joins the queue and is served in this same turn, never held
/// until the next Wayland event.
fn drain_clicks<S>(
    state: &mut S,
    take: fn(&mut S) -> Option<Click>,
    mint: fn(&mut S, u32) -> Option<String>,
    emit: fn(&mut S, Event),
) {
    while let Some(click) = take(state) {
        let token = mint(state, click.serial);
        let event = match click.key {
            Some(key) => Event::ClickButton {
                id: click.id,
                key,
                token,
            },
            None => Event::ClickBody {
                id: click.id,
                token,
            },
        };
        emit(state, event);
    }
}

/// How long until the stack's labels need writing again: `None` (no
/// wake owed) without a live surface (`live`) or a label that changes
/// (`relabel_ms`, CLOCK_REALTIME ms), else a little past the boundary
/// (the realtime clock the label reads and the monotonic timer can
/// disagree by a hair, and a wake a hair early would find the old label
/// and wake again), never under [`RELABEL_FLOOR`].
pub(crate) fn relabel_wait(live: bool, relabel_ms: Option<u64>, now_ms: u64) -> Option<Duration> {
    if !live {
        return None;
    }
    let at = relabel_ms?.saturating_add(RELABEL_SLACK_MS);
    Some(Duration::from_millis(at.saturating_sub(now_ms)).max(RELABEL_FLOOR))
}

/// Whether a label on the stack has reached its boundary (`relabel_ms`,
/// CLOCK_REALTIME ms) and still shows the old text: the daemon lays out
/// for it on any turn, so a stream of bus calls that change nothing (each
/// pushing the relabel timer past [`RELABEL_FLOOR`]) cannot hold a "now"
/// on screen past its minute.
pub(crate) fn relabel_due(live: bool, relabel_ms: Option<u64>, now_ms: u64) -> bool {
    live && relabel_ms.is_some_and(|at| now_ms >= at)
}

/// What the stack asks of a turn the bus alone or a frame tick started
/// (the daemon's layout gate lays such a turn out only if something does).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LayoutAsks {
    /// Cards move and nothing but Wayland woke the turn: a frame tick.
    pub frame_tick: bool,
    /// The compositor, the look, the config, the bell spots or the tether
    /// changed under the stack.
    pub refresh_due: bool,
    /// A label on screen reached its boundary ([`relabel_due`]).
    pub relabel_due: bool,
}

/// The popup's state the layout gate reads each turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StackState {
    /// The surface is up.
    pub(crate) live: bool,
    /// Cards are moving.
    pub(crate) animating: bool,
    /// A layout is owed (see [`LayoutAsks::refresh_due`]).
    pub(crate) refresh_due: bool,
    /// When the stack's next label turns (CLOCK_REALTIME ms).
    pub(crate) relabel_ms: Option<u64>,
}

impl StackState {
    /// What this state asks of a turn: `quiet` when nothing but Wayland
    /// woke it, at `now_ms` (CLOCK_REALTIME ms).
    pub(crate) fn asks(self, quiet: bool, now_ms: u64) -> LayoutAsks {
        LayoutAsks {
            frame_tick: quiet && self.animating,
            refresh_due: self.refresh_due,
            relabel_due: relabel_due(self.live, self.relabel_ms, now_ms),
        }
    }
}

/// The shortest wait for a relabel ([`Popup::relabel_at`]).
const RELABEL_FLOOR: Duration = Duration::from_millis(250);
/// How far past a label's boundary the relabel wakes, in milliseconds.
const RELABEL_SLACK_MS: u64 = 100;

/// Most presses held while one waits for its token.
const MAX_CLICKS: usize = 8;
/// How long a click waits for the compositor's token `done` before the
/// invoke goes out without one (the panel's own budget).
const TOKEN_TIMEOUT: Duration = Duration::from_millis(200);
/// The layer-shell namespace: what the surface is for.
const NAMESPACE: &str = "scootnotify";
/// How far a press may travel, in logical pixels, before it is a drag
/// rather than a tap. Below it the release is the same click a press made
/// before the gesture existed.
const DRAG_SLOP: i64 = 8;
/// The share of the card's width a drag must cross, in percent, to dismiss
/// on release.
const DRAG_DISMISS_PCT: i64 = 35;
/// A release faster than this, in logical pixels per millisecond, dismisses
/// the card wherever it is: a flick.
const DRAG_FLICK: f64 = 0.9;
/// The window a release's speed is measured over, in event-time
/// milliseconds: long enough that a 1 kHz pointer's per-event jitter does
/// not read as a flick, short enough that a slow drag is not.
const FLICK_WINDOW_MS: u32 = 50;
/// Motion samples kept for that window: 32 covers 50 ms at 640 Hz and
/// 4 ms at 8 kHz; the speed is positional, so a shorter span is still the
/// gesture's own speed, not the polling rate's.
const FLICK_SAMPLES: usize = 32;

/// What the Wayland half asks the daemon to do: the daemon owns the bus
/// connection and the store, this side owns the surface.
#[derive(Debug)]
pub enum Event {
    /// The frame callback for a commit landed: these cards are on
    /// screen, and their clocks start now.
    Presented(Vec<u32>),
    /// A left click on a card body: invoke `default`, or dismiss without
    /// one. The token (if minted) goes out before the invoke.
    ClickBody { id: u32, token: Option<String> },
    /// A left click on an action button.
    ClickButton {
        id: u32,
        key: String,
        token: Option<String>,
    },
    /// A card put away in the bar's bell landed there: the daemon sends
    /// the bell its receipt.
    Landed(u32),
    /// A right click on a card.
    Dismiss(u32),
    /// A middle click: dismiss everything on screen.
    DismissAll,
    /// The pointer came onto the stack (true) or left it (false): every
    /// card on screen pauses while it is there, and runs again after.
    /// one, resume the old one.
    Hover(bool),
    /// Input idle began (true) or ended (false): pause or resume every
    /// clock.
    Idle(bool),
}

/// The Wayland state: bound globals, the on-demand surface and its
/// buffers, the seat and pointer, the current layout, and what the
/// compositor last said.
pub struct App {
    config: Config,
    /// The zone and format the card headers write their times in.
    wall: Wall,
    /// Where the zone comes from: re-read when its file changes, checked at
    /// each layout with cards (one `statx`, never at idle).
    zone: Zone,
    look: Look,
    /// The cards' text, held only while there are cards: loaded for the
    /// first of a burst, dropped when the emptied stack hides.
    text: Option<Text>,
    /// The `--font` file, which wins over the look's family: a look reload
    /// that changes the family rebuilds the text only without it.
    font_path: Option<PathBuf>,
    /// The last load of the text failed and was said: the next failure
    /// is quiet until one works.
    font_failed: bool,
    /// The files the text was last built from: each burst after the first
    /// reads these again instead of walking the font directories for the
    /// look's family. Forgotten when a re-theme changes the font.
    resolved: Option<scootui::font::Resolved>,
    /// The last note about the look's font that was said: the same note
    /// again (the next burst, a refresh) is not said twice.
    font_note: Option<String>,
    /// Lines said about the font (notes and failures), and directory
    /// walks made to find the look's family: what the tests count.
    font_lines: u32,
    font_walks: u32,
    /// The font directories to look for the family in; `None` is the
    /// usual list (`scootui::font::family::font_dirs`). Tests set it.
    font_dirs: Option<Vec<PathBuf>>,
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    layer_shell: Option<ZwlrLayerShellV1>,
    activation: Option<XdgActivationV1>,
    /// Bound with the fractional manager below; the manager is only handed
    /// to a surface together with it, the one way to act on a fraction.
    viewporter: Option<WpViewporter>,
    fractional: Option<WpFractionalScaleManagerV1>,
    idle_notifier: Option<ExtIdleNotifierV1>,
    idle: Option<ExtIdleNotificationV1>,
    idle_warned: bool,
    seat_proxy: Option<wl_seat::WlSeat>,
    pointer: Option<wl_pointer::WlPointer>,
    /// The touch object, bound while the seat reports the capability: a
    /// tap is the left click a pointer makes.
    touch: Option<wl_touch::WlTouch>,
    /// Whether the seat reports touch now: the close button is drawn
    /// without hover while it does (a finger cannot hover).
    touch_capable: bool,
    /// A touch is down on the stack: it counts as inside for hit-testing
    /// and pauses the cards' clocks like the pointer does.
    touch_down: bool,
    /// The touch point this stack follows; other fingers are ignored
    /// until it lifts.
    touch_id: Option<i32>,
    outputs: Vec<(u32, wl_output::WlOutput, String)>,
    /// The output the stack's surface entered: what the control socket
    /// reports so the client can make rectangles output-global.
    entered: Option<wl_output::WlOutput>,
    /// The integer scale of each output and which the surface is on: the
    /// fallback under the surface's own scale events.
    scales: OutputScales<wl_output::WlOutput>,
    named_output_warned: bool,
    button_serial: Option<u32>,
    token_done: Option<String>,
    /// The pointer is on the stack: where a press lands.
    pointer_over: bool,
    /// The pointer has moved on the stack since it came: hovering, which
    /// lights what is under it, pauses the clocks and fans a deck. An
    /// `enter` alone is not that: a card that appears under a resting
    /// pointer was not pointed at, and must still expire.
    pointer_in: bool,
    /// The pointer's distance from the edge the stack is anchored to, in
    /// logical pixels, as of its last enter or motion: what stays true
    /// while the surface grows.
    pointer_depth: i64,
    /// The height the surface keeps while hovered (`0` otherwise): the
    /// tallest it has been since. A stack that shrinks, or whose cards are
    /// still sliding, must not leave the pointer: the compositor would take
    /// the surface for left, and the clocks would run again.
    held: u32,
    /// Whether the last `Hover` event said inside: the pointer or a touch
    /// is on the stack, which pauses every card's clock.
    hover_inside: bool,
    /// The press in flight: a click waiting for its release, or a drag of
    /// the card toward the edge.
    press: Option<Press>,
    /// Why the cards that closed since the last layout left, as exits
    /// ([`crate::view::motion::exit_for`]); consumed by the next restack.
    exits: Vec<(u32, crate::view::motion::Exit)>,
    /// Where the bar's bell is, as the feed last read it, with the feed's
    /// generation for it: copied only when that changes.
    bells: Vec<crate::feed::BellSpot>,
    bells_gen: u64,
    /// The deck is fanned out into a list: the pointer is on the stack
    /// (`stack = "deck"` only; a list never collapses).
    fanned: bool,
    pointer_x: i64,
    pointer_y: i64,
    hover: Hover,
    demand: Demand,
    buffers: Buffers,
    live: Option<LayerLive>,
    configured_size: Option<Size>,
    content_size: Option<Size>,
    /// The size last passed to `set_size`: the surface converges on the
    /// content without re-asking every draw (a clamped compositor would
    /// otherwise storm configures).
    sized_to: Option<Size>,
    /// A draw skipped for lack of a free buffer: the next release
    /// retries it. Releases otherwise never dirty the surface (every
    /// commit would release, which would redraw, which would commit:
    /// a busy loop at full CPU).
    draw_skipped: bool,
    stack: Stack,
    /// The hovered card's source column map, drawn under that card alone.
    /// Set by the daemon from the resolved source; `None` at rest.
    tether: Option<layout::Tether>,
    /// Cards in flight between layouts (entrances, exits, restacks); empty
    /// and memory-free whenever the look moves nothing or nothing moves.
    motion: Motion,
    /// An animation frame callback is outstanding: a draw made meanwhile
    /// (a hover) asks for no second one, and the last animated frame asks
    /// for none at all, which is what makes an idle stack cost nothing.
    frame_pending: bool,
    /// The compositor changed something under the stack (a surface closed,
    /// an output came or went): the next turn must lay out again even when
    /// it carries no bus event.
    refresh_due: bool,
    /// The look's shadow at scale 1 (`None` for `shadow = "none"`, which
    /// builds, paints and pads nothing): the layout's room for it, in
    /// logical pixels. It paints nothing, so it holds no corner tables.
    shadow: Option<Shadow>,
    /// The same shadow at the scale the cards are drawn at, with the corner
    /// tables the repaint reads: built with the look and sized to the
    /// stack's device-pixel corner radii whenever either changes, or the
    /// scale does ([`sync_scale`](App::sync_scale)).
    shadow_at: Option<Shadow>,
    /// The scale `shadow_at` and the motion's layers were built for.
    shadow_scale: Scale,
    /// Set when the look or the config changed under a stack that may
    /// compare equal: the shadow's corner tables are rebuilt on the next
    /// refresh.
    shadow_stale: bool,
    /// The layer margins last handed to the compositor: a shadow's room
    /// comes out of the margin, so the margins follow the stack.
    margin_sent: [u32; 4],
    /// The input region's rectangles, built and sent only on a change.
    region: region::InputRegion,
    icons: HashMap<u32, Art>,
    /// Where the cards' theme icons are looked up.
    sources: art::Sources,
    urgencies: HashMap<u32, Urgency>,
    /// Cards in the last commit(s), awaiting their frame callback.
    unpresented: Vec<u32>,
    /// Cards presented on an earlier frame: a replace restarts their
    /// clocks in the store without a new presentation.
    presented: std::collections::HashSet<u32>,
    dirty: bool,
    pending: Vec<Event>,
    /// Presses waiting for their token, oldest first: a press that lands
    /// while an earlier one waits for its token queues behind it.
    clicks: VecDeque<Click>,
    gone: bool,
    /// The frosted backdrop and the reduced-transparency setting, shared
    /// with the notification center (`Popup::frost_mut`).
    frost: Frost,
    /// Whether the last frame's fills all came out opaque (the opaque
    /// region then covers the cards at rest).
    frost_opaque: bool,
}

/// Whether a re-theme from `old` to `new` builds the cards' text again: a
/// new family or resolved file (unless `--font` names the file, which a
/// look never changes), or a new `title.weight`, whose face is loaded with
/// the text (`--font` or not).
pub(crate) fn rebuilds_text(old: &Look, new: &Look, font_given: bool) -> bool {
    let family = new.font_family != old.font_family || new.font_file != old.font_file;
    (family && !font_given) || new.title_weight != old.title_weight
}

/// The cards' text: `--font`, else the look's resolved file, else its
/// family, else the default font, with the faces beside the regular one
/// that the summary (`title.weight`), `<b>` runs (bold) and `<i>` runs
/// (italic) draw. The body stays regular. A note about the look's font
/// goes to stderr.
pub(crate) fn build_text(given: Option<&Path>, look: &Look) -> Result<Text, scootui::font::Error> {
    let weights = card_weights(look);
    let (text, note) = scootui::font::text_with(&text_spec(given, look, &weights))?;
    if let Some(note) = note {
        warn(format_args!("scootnotify: {note}"));
    }
    Ok(text)
}

/// The weights the cards draw beside the body's: the summary's and bold.
fn card_weights(look: &Look) -> [u16; 2] {
    [look.title_weight, scootui::text::face::BOLD]
}

/// What [`build_text`] asks of the font loader, `weights` from
/// [`card_weights`].
fn text_spec<'a>(
    given: Option<&'a Path>,
    look: &'a Look,
    weights: &'a [u16],
) -> scootui::font::Spec<'a> {
    scootui::font::Spec {
        given,
        file: look.font_file.as_deref(),
        family: &look.font_family,
        fallbacks: &[],
        weights,
        italic: true,
        ..scootui::font::Spec::default()
    }
}

/// A click waiting for its token: resolved by the popup (which owns the
/// queue) before the daemon invokes.
#[derive(Debug, Clone)]
struct Click {
    id: u32,
    key: Option<String>,
    serial: u32,
}

/// A motion sample for the flick's speed: the event's own time (ms) and the
/// pointer's horizontal position (logical pixels, unrounded).
#[derive(Debug, Clone, Copy)]
struct Sample {
    time: u32,
    x: f64,
}

/// A press on a card, before it is known to be a tap or a drag: a body or
/// a button press becomes a click on release unless it crosses
/// [`DRAG_SLOP`] horizontally first, which makes it a drag of the card
/// toward the edge.
#[derive(Debug, Clone)]
struct Press {
    id: u32,
    /// The part pressed, `None` for the body.
    part: Option<Part>,
    /// A finger owns the press; a pointer's motion must not move it (and
    /// the reverse), so a hybrid device never fights itself.
    touch: bool,
    /// The button or touch-down serial the activation token is minted
    /// from on release.
    serial: u32,
    /// Where the press landed, in surface-local logical pixels.
    start: (f64, f64),
    /// Horizontal travel while dragging, in logical pixels (negative:
    /// left).
    offset: i64,
    /// Past [`DRAG_SLOP`] on the body: the card follows the pointer.
    dragging: bool,
    /// The recent motion samples (a ring), for the release velocity.
    samples: [Sample; FLICK_SAMPLES],
    next: usize,
    len: usize,
}

impl Press {
    /// The sample the ring writes next, the newest one.
    fn newest(&self) -> Option<Sample> {
        self.len
            .checked_sub(1)
            .map(|_| self.samples[(self.next + FLICK_SAMPLES - 1) % FLICK_SAMPLES])
    }

    /// Adds a motion sample, overwriting the oldest when full.
    fn sample(&mut self, time: u32, x: f64) {
        self.samples[self.next] = Sample { time, x };
        self.next = (self.next + 1) % FLICK_SAMPLES;
        self.len = (self.len + 1).min(FLICK_SAMPLES);
    }

    /// The horizontal speed over the last [`FLICK_WINDOW_MS`] before
    /// release, in logical pixels per millisecond. Uses the event times,
    /// so a high polling rate cannot turn a slow drag into a flick; a
    /// gesture that stopped more than the window before the release has
    /// no speed at all.
    fn speed(&self, released: u32) -> f64 {
        let Some(last) = self.newest() else {
            return 0.0;
        };
        if released.wrapping_sub(last.time) > FLICK_WINDOW_MS {
            return 0.0;
        }
        let mut first = None;
        for index in 0..self.len {
            let at = (self.next + FLICK_SAMPLES - self.len + index) % FLICK_SAMPLES;
            let sample = self.samples[at];
            if last.time.wrapping_sub(sample.time) <= FLICK_WINDOW_MS {
                first = Some(sample);
                break;
            }
        }
        let Some(first) = first else {
            return 0.0;
        };
        let millis = last.time.wrapping_sub(first.time) as f64;
        if millis <= 0.0 {
            return 0.0;
        }
        (last.x - first.x) / millis
    }
}

impl App {
    /// The state the layout gate reads (see [`StackState`]).
    fn stack_state(&self) -> StackState {
        StackState {
            live: self.live.is_some(),
            animating: self.motion.active(),
            refresh_due: self.refresh_due,
            relabel_ms: self.stack.relabel_ms,
        }
    }

    fn new(config: Config, look: Look) -> Self {
        let config_anchor = config.anchor;
        let (zone, tz, problem) = Zone::from_env();
        if let Some(problem) = problem {
            warn(format_args!("scootnotify: {problem}"));
        }
        let wall = Wall::new(tz, config.time_format);
        Self {
            wall,
            zone,
            config,
            shadow: shadow_of(&look),
            shadow_at: shadow_at(&look, Scale::Integer(1)),
            shadow_scale: Scale::Integer(1),
            shadow_stale: true,
            margin_sent: [0; 4],
            region: region::InputRegion::default(),
            motion: Motion::new(&look.motion, config_anchor),
            frame_pending: false,
            refresh_due: true,
            look,
            text: None,
            font_path: None,
            font_failed: false,
            resolved: None,
            font_note: None,
            font_lines: 0,
            font_walks: 0,
            font_dirs: None,
            compositor: None,
            shm: None,
            layer_shell: None,
            activation: None,
            viewporter: None,
            fractional: None,
            idle_notifier: None,
            idle: None,
            idle_warned: false,
            seat_proxy: None,
            pointer: None,
            touch: None,
            touch_capable: false,
            touch_down: false,
            touch_id: None,
            outputs: Vec::new(),
            entered: None,
            scales: OutputScales::default(),
            named_output_warned: false,
            button_serial: None,
            token_done: None,
            pointer_over: false,
            pointer_in: false,
            pointer_depth: 0,
            held: 0,
            hover_inside: false,
            press: None,
            fanned: false,
            exits: Vec::new(),
            bells: Vec::new(),
            bells_gen: 0,
            pointer_x: 0,
            pointer_y: 0,
            hover: None,
            demand: Demand::new(),
            buffers: Buffers::new(c"scootnotify"),
            live: None,
            configured_size: None,
            content_size: None,
            sized_to: None,
            draw_skipped: false,
            stack: Stack::empty(),
            tether: None,
            icons: HashMap::new(),
            sources: art::Sources::from_env(),
            urgencies: HashMap::new(),
            unpresented: Vec::new(),
            presented: std::collections::HashSet::new(),
            dirty: true,
            pending: Vec::new(),
            clicks: VecDeque::new(),
            gone: false,
            frost: Frost::detached(scootui::frost::Settings::OFF),
            frost_opaque: false,
        }
    }

    /// Enough to show: without a layer shell there is no surface, and
    /// the daemon stays headless (the bus still serves).
    fn ready(&self) -> bool {
        self.compositor.is_some() && self.shm.is_some() && self.layer_shell.is_some()
    }

    fn globals(&self) -> Option<Globals<'_>> {
        Some(Globals {
            compositor: self.compositor.as_ref()?,
            layer_shell: self.layer_shell.as_ref(),
            xdg_wm_base: None,
            viewporter: self.viewporter.as_ref(),
            // A fraction can only be acted on through a viewport: without a
            // viewporter the surface asks for none and follows the integer
            // scale.
            fractional_scale: self.viewporter.as_ref().and(self.fractional.as_ref()),
        })
    }

    /// The output the stack shows on: the configured name, or none (the
    /// compositor's choice). A name with no output left falls back to
    /// the compositor's choice, warned once per run.
    fn output(&mut self) -> Option<wl_output::WlOutput> {
        let want = self.config.output.as_deref()?;
        if let Some((_, output, _)) = self.outputs.iter().find(|(_, _, name)| name == want) {
            return Some(output.clone());
        }
        if !self.named_output_warned {
            self.named_output_warned = true;
            warn(format_args!(
                "scootnotify: output \"{want}\" is gone; showing on the compositor's choice"
            ));
        }
        None
    }

    /// Creates the surface for the current demand, sized to the content.
    fn show(&mut self, qh: &QueueHandle<Self>) {
        if self.live.is_some() || self.outputs.is_empty() {
            return;
        }
        match self.demand.show() {
            Effect::Create => {}
            _ => return,
        }
        let content = self.content_size.unwrap_or(Size {
            width: self.config.width_px,
            height: 1,
        });
        let margin = self.margins();
        self.margin_sent = margin;
        let spec = LayerSpec {
            namespace: NAMESPACE,
            exclusive_keyboard: false,
            anchor: anchor_of(self.config.anchor),
            width: content.width,
            height: content.height.max(1),
            margin,
            exclusive_zone: 0,
        };
        let output = self.output();
        let Some(globals) = self.globals() else {
            return;
        };
        match LayerLive::create(&globals, output.as_ref(), &spec, qh, ()) {
            Ok(live) => {
                self.live = Some(live);
                // Where the usable area is now (the bar may have come or
                // gone since): asked once per appearance, never per frame.
                self.frost.refresh_area();
                self.frost_opaque = false;
                self.region.forget();
                self.configured_size = None;
                self.dirty = true;
            }
            Err(error) => {
                warn(format_args!(
                    "scootnotify: cannot show the stack: {error:?}"
                ));
            }
        }
    }

    /// Destroys the surface and unmaps every buffer: empty holds
    /// nothing. The clocks of waiting cards stay stopped (they were
    /// never presented); shown cards keep theirs (expiry runs through
    /// anything but the surface).
    fn destroy_live(&mut self) {
        self.buffers.clear();
        if let Some(live) = self.live.take() {
            live.destroy();
        }
        self.configured_size = None;
        self.sized_to = None;
        self.draw_skipped = false;
        self.region.forget();
        // A surface that is gone is on no output; its successor's own
        // events say which.
        self.scales.leave_all();
        self.entered = None;
        // A press or a finger on a surface that is gone goes with it.
        self.cancel_press();
        self.touch_id = None;
        self.set_touch_down(false);
        // Nothing moves on a surface that is gone, and a callback for it
        // never comes.
        self.motion.reset();
        self.frame_pending = false;
    }

    /// Where the surface's top-left corner sits on its output, for the
    /// frosted backdrop: from the output's usable area (scoot's, else the
    /// whole output), the anchor, `margin` (what this frame's commit
    /// carries) and the surface's size. `None` while frosting is off or the output is not known.
    fn place(&mut self, frame: Frame, margin: [u32; 4]) -> Option<scootui::backdrop::Place> {
        if !self.frost.frosting() {
            return None;
        }
        let on = self.scales.only()?;
        // Borrowed, not cloned: this runs on every frame.
        let name = self
            .outputs
            .iter()
            .find(|(_, output, _)| output == on)
            .map(|(_, _, name)| name.as_str())
            .filter(|name| !name.is_empty())?;
        let area = self.frost.area(name)?;
        let anchor = anchor_of(self.config.anchor);
        let edges = Edges {
            top: anchor.contains(Anchor::Top),
            bottom: anchor.contains(Anchor::Bottom),
            left: anchor.contains(Anchor::Left),
            right: anchor.contains(Anchor::Right),
        };
        Some(scootui::frost::layer_place(
            edges,
            margin,
            (frame.size.width, frame.size.height),
            area,
            frame.scale.factor() as f32,
        ))
    }

    /// The layer margins: `margin_px` from the screen edge to the cards, so
    /// the shadow's room on each side comes out of it (a margin smaller
    /// than the room leaves the cards that much further in; margins cannot
    /// go negative).
    fn margins(&self) -> [u32; 4] {
        let margin = self.config.margin();
        let pad = self.stack.pad;
        [pad.top, pad.right, pad.bottom, pad.left].map(|room| margin.saturating_sub(room))
    }

    /// A motion for `tokens` and `anchor` at the scale being drawn at: what
    /// a re-theme or a new anchor starts from.
    fn new_motion(&self, tokens: &crate::look::MotionTokens, anchor: StackAnchor) -> Motion {
        let mut motion = Motion::new(tokens, anchor);
        motion.set_scale(self.shadow_scale);
        motion
    }

    /// Sizes the shadow's corner tables to the stack's cards. Allocates
    /// when a radius is new: runs when the content, the look or the config
    /// changed, never in a repaint.
    fn prepare_shadow(&mut self) {
        // An empty stack sizes no corners: keep the tables, because the
        // cards still leaving are painted with them.
        if self.stack.cards.is_empty() {
            self.shadow_stale = false;
            return;
        }
        // The tables are in device pixels: the corner radius and the cards'
        // sizes as the paint maps them (a length does not depend on where
        // the card sits).
        let dev = Dev::new(self.shadow_scale);
        if let Some(shadow) = self.shadow_at.as_mut() {
            shadow.prepare(
                dev.len(self.look.card_radius(self.config.radius)),
                self.stack
                    .cards
                    .iter()
                    .map(|card| (dev.len(card.rect.width), dev.len(card.rect.height))),
            );
        }
        self.shadow_stale = false;
    }

    /// Follows the scale the cards are drawn at: the shadow's tables and
    /// the motion's layers are built for one scale, and a different one
    /// builds them again before anything is painted with them. Runs on a
    /// change of scale only; a repaint at the same scale does nothing.
    fn sync_scale(&mut self, scale: Scale) {
        if self.shadow_scale == scale {
            return;
        }
        self.shadow_scale = scale;
        self.shadow_at = shadow_at(&self.look, scale);
        self.motion.set_scale(scale);
        self.prepare_shadow();
    }

    /// Loads the cards' text if it is not held (the first card after
    /// idle), as at start: `--font`, else the look's file, else its family,
    /// else the default font. Whether there is a text to draw with: with
    /// none, the cards wait unpresented, clocks stopped, and the next
    /// refresh tries again; the failure is said once until a load works.
    fn ensure_text(&mut self) -> bool {
        if self.text.is_some() {
            return true;
        }
        match self.load_text() {
            Ok(text) => {
                self.text = Some(text);
                self.font_failed = false;
                true
            }
            Err(error) => {
                if !self.font_failed {
                    warn(format_args!(
                        "scootnotify: cannot draw the cards, no font ({error}); they wait for one"
                    ));
                    self.font_lines += 1;
                    self.font_failed = true;
                }
                false
            }
        }
    }

    /// Builds the cards' text as [`build_text`] does, from the files the
    /// last build resolved when there are some (no directory walk), and
    /// says a note about the look's font only when it is not the one said
    /// last.
    fn load_text(&mut self) -> Result<Text, scootui::font::Error> {
        let weights = card_weights(&self.look);
        let spec = scootui::font::Spec {
            file: self
                .resolved
                .as_ref()
                .map(|resolved| resolved.regular.as_path())
                .or(self.look.font_file.as_deref()),
            bold_file: self
                .resolved
                .as_ref()
                .and_then(|resolved| resolved.bold.as_deref()),
            resolved: self.resolved.is_some(),
            ..text_spec(self.font_path.as_deref(), &self.look, &weights)
        };
        let walked = std::cell::Cell::new(false);
        let dirs = self.font_dirs.clone();
        let built = scootui::font::text_resolved_in(&spec, || {
            walked.set(true);
            dirs.unwrap_or_else(scootui::font::family::font_dirs)
        });
        self.font_walks += u32::from(walked.get());
        let (text, note, resolved) = built?;
        match note {
            Some(note) if self.font_note.as_ref() != Some(&note) => {
                warn(format_args!("scootnotify: {note}"));
                self.font_lines += 1;
                self.font_note = Some(note);
            }
            Some(_) => {}
            None => self.font_note = None,
        }
        self.resolved = Some(resolved);
        Ok(text)
    }

    /// Whether a refresh has a text to lay out with: an idle stack (no
    /// cards) loads none and has nothing to do, and the first card of a
    /// burst loads it. With no font the cards wait.
    fn text_for_refresh(&mut self, has_cards: bool) -> bool {
        self.text.is_some() || (has_cards && self.ensure_text())
    }

    /// The stack has no cards left: the surface goes once the last leaving
    /// card is gone (`advance` hides it then), and with no surface at all
    /// (no output, or the compositor closed it) there is nothing to hide,
    /// so the text goes now.
    fn emptied(&mut self) {
        if self.live.is_some() {
            if !self.motion.active() {
                self.hide();
            }
        } else {
            self.text = None;
        }
    }

    /// Hides an emptied stack: no surface, no buffers, no input region.
    fn hide(&mut self) {
        match self.demand.hide() {
            Effect::Destroy
            | Effect::None
            | Effect::Create
            | Effect::Ack(_)
            | Effect::DestroyAndGiveUp
            | Effect::DestroyAndRetry => {}
        }
        self.destroy_live();
        self.unpresented.clear();
        self.presented.clear();
        // The hover died with the surface: the daemon resumes the cards
        // (their pause was the pointer's, which is gone with the pixels).
        self.pointer_over = false;
        self.set_pointer_in(false);
        self.hover = None;
        // No card can be hovered on a surface that is gone, so its row
        // cannot carry into the next stack.
        self.tether = None;
        // Idle holds no font: the files' bytes (the whole of each where it
        // is read into the heap) and the glyph cache go, and the next card
        // loads them again (`ensure_text`). A surface the compositor
        // closed with cards left keeps the text for their re-show.
        if self.stack.cards.is_empty() {
            self.text = None;
        }
    }

    /// The surface's height in logical pixels: what the layout is drawn
    /// onto (taller than the layout while a bottom-anchored stack moves).
    fn surface_height(&self) -> u32 {
        self.content_size
            .or(self.configured_size)
            .map_or(self.stack.height, |size| size.height)
    }

    /// What the pointer is on: a laid-out card and the button or close
    /// within it, or the pill. Anywhere else on a card, the tile and meta
    /// line included, is the body: a left click there "goes" (the source
    /// window, then `default`). A card in motion is hit where it is seen,
    /// not where the layout will put it: the pointer is mapped back through
    /// the card's pose first.
    fn hit(&self) -> Hover {
        if !self.pointer_over && !self.touch_down {
            return None;
        }
        let moving = self.motion.active();
        let now = moving.then(Instant::now);
        // How far a bottom-anchored surface taller than its layout draws
        // everything below its layout place, in motion or held.
        let shift = self.motion.shift(self.surface_height(), self.stack.height);
        let at_rest = self.pointer_y.saturating_sub(i64::from(shift));
        let dragged = self
            .press
            .as_ref()
            .filter(|press| press.dragging)
            .map(|press| (press.id, press.offset));
        for card in &self.stack.cards {
            let (px, py) = match now {
                Some(now) => {
                    self.motion
                        .unproject(card, self.pointer_x, self.pointer_y, shift, now)
                }
                None => (self.pointer_x, at_rest),
            };
            // A dragged card is drawn where the finger put it: map the
            // pointer back through the same offset before hit-testing.
            let px = match dragged {
                Some((id, dx)) if id == card.id => px.saturating_sub(dx),
                _ => px,
            };
            if inside(card.rect, px, py) {
                if inside(card.close, px, py) {
                    return Some(Hit::Card(card.id, Some(Part::Close)));
                }
                for (index, button) in card.buttons.iter().enumerate() {
                    if inside(button.rect, px, py) {
                        return Some(Hit::Card(card.id, Some(Part::Button(index))));
                    }
                }
                return Some(Hit::Card(card.id, None));
            }
        }
        // The pill does not move with the cards: hit where the layout puts
        // it, and only while nothing is in motion.
        let pill = self.stack.pill.as_ref().filter(|_| !moving)?;
        inside(pill.rect, self.pointer_x, at_rest).then_some(Hit::Pill)
    }

    /// Recomputes the hover from the pointer: the hover fills redraw.
    /// Nothing is hovered until the pointer has moved (or a finger is down).
    fn rehover(&mut self) {
        let hit = if self.pointer_in || self.touch_down {
            self.hit()
        } else {
            None
        };
        if hit != self.hover {
            self.hover = hit;
            self.dirty = true;
        }
    }

    /// The pointer came onto the stack or left it: the daemon pauses or
    /// resumes every card on screen, and a deck fans out or collapses (a
    /// new layout on the next refresh). Nothing happens when nothing
    /// changed, so a motion event never re-lays out.
    fn set_pointer_in(&mut self, inside: bool) {
        if self.pointer_in == inside {
            return;
        }
        self.pointer_in = inside;
        self.held = if inside { self.surface_height() } else { 0 };
        self.refresh_inside();
    }

    /// Records where the pointer is, and how far that is from the anchored
    /// edge (see `pointer_depth`).
    fn pointer_at(&mut self, x: f64, y: f64) {
        (self.pointer_x, self.pointer_y) = (x as i64, y as i64);
        self.pointer_depth = if self.motion.bottom() {
            i64::from(self.surface_height()).saturating_sub(self.pointer_y)
        } else {
            self.pointer_y
        };
    }

    /// A touch went down or came up: it counts as inside like the pointer
    /// (a finger cannot hover), so a tap hits without a pointer enter and
    /// pauses the clocks while it is down.
    fn set_touch_down(&mut self, down: bool) {
        if !down {
            // No finger is ours to follow until the next down.
            self.touch_id = None;
        }
        if self.touch_down == down {
            return;
        }
        self.touch_down = down;
        self.refresh_inside();
    }

    /// See [`Popup::service_icons`].
    fn service_icons(&mut self) -> bool {
        let landed = self.sources.landed();
        if landed {
            self.refresh_due = true;
        }
        landed
    }

    /// Takes the bar's bell spots when their generation moved. Cards fly
    /// to and from the bell, so a move asks for a layout: the daemon lays
    /// out only when something asked.
    fn set_bells(&mut self, bells: &[crate::feed::BellSpot], generation: u64) {
        if generation != self.bells_gen {
            self.bells_gen = generation;
            self.bells.clear();
            self.bells.extend_from_slice(bells);
            self.refresh_due = true;
        }
    }

    /// Sets the tether drawn under the hovered card: a change asks for the
    /// next layout; the same map costs nothing.
    fn set_tether(&mut self, tether: Option<layout::Tether>) {
        if self.tether != tether {
            self.tether = tether;
            self.refresh_due = true;
        }
    }

    /// Pushes the inside state the pointer and any touch make, once.
    fn refresh_inside(&mut self) {
        let inside = self.pointer_in || self.touch_down;
        if inside == self.hover_inside {
            return;
        }
        self.hover_inside = inside;
        self.pending.push(Event::Hover(inside));
        let fanned = inside && self.config.stack == crate::config::StackStyle::Deck;
        if fanned != self.fanned {
            self.fanned = fanned;
            self.refresh_due = true;
        }
    }

    /// Records a press on what the pointer is over: the close box and the
    /// pill act at once, as they always have; a card body or button waits
    /// for its release, which makes it a click (or a drag, for the body).
    /// `time` is the event's own time (ms); `touch` says a finger made it.
    fn press(&mut self, hit: Hover, serial: u32, time: u32, touch: bool) {
        match hit {
            None => {}
            Some(Hit::Pill) => self.pending.push(Event::DismissAll),
            Some(Hit::Card(id, Some(Part::Close))) => self.pending.push(Event::Dismiss(id)),
            Some(Hit::Card(id, part)) => {
                let start = (self.pointer_x as f64, self.pointer_y as f64);
                let mut samples = [Sample { time: 0, x: 0.0 }; FLICK_SAMPLES];
                samples[0] = Sample { time, x: start.0 };
                self.press = Some(Press {
                    id,
                    part,
                    touch,
                    serial,
                    start,
                    offset: 0,
                    dragging: false,
                    samples,
                    next: 1,
                    len: 1,
                });
            }
        }
    }

    /// Moves the press in flight: past [`DRAG_SLOP`] on a body it becomes
    /// a drag of the card, and every later motion moves the card with the
    /// pointer. `x` is the event's unrounded position and `time` its own
    /// time (ms), so the release speed does not depend on the poll rate.
    fn press_moved(&mut self, x: f64, time: u32) {
        let Some(press) = self.press.as_mut() else {
            return;
        };
        press.sample(time, x);
        let dx = x - press.start.0;
        if !press.dragging && press.part.is_none() && dx.abs() > DRAG_SLOP as f64 {
            // A card in an entrance or exit is drawn between places; the
            // static hit and paint paths below assume it is at rest.
            if self.motion.active() {
                return;
            }
            press.dragging = true;
            self.dirty = true;
        }
        if press.dragging {
            press.offset = dx.round() as i64;
            self.dirty = true;
        }
    }

    /// Releases the press in flight: a tap queues the click it would have
    /// made on press, and a drag dismisses the card past the threshold (or
    /// with a flick), else springs back to its place.
    fn release(&mut self, time: u32) {
        let Some(press) = self.press.take() else {
            return;
        };
        if press.dragging {
            let width = self
                .stack
                .cards
                .iter()
                .find(|card| card.id == press.id)
                .map_or(0, |card| card.rect.width);
            let reach = i64::from(width).saturating_mul(DRAG_DISMISS_PCT) / 100;
            if press.offset.unsigned_abs() >= reach.unsigned_abs()
                || press.speed(time).abs() >= DRAG_FLICK
            {
                self.pending.push(Event::Dismiss(press.id));
            } else {
                self.dirty = true;
            }
            return;
        }
        match press.part {
            Some(Part::Button(index)) => {
                let key = self
                    .stack
                    .cards
                    .iter()
                    .find(|card| card.id == press.id)
                    .and_then(|card| card.buttons.get(index))
                    .map(|button| button.key.clone());
                if let Some(key) = key {
                    self.button_serial = Some(press.serial);
                    self.push_click(Click {
                        id: press.id,
                        key: Some(key),
                        serial: press.serial,
                    });
                }
            }
            Some(Part::Close) => {}
            None => {
                self.button_serial = Some(press.serial);
                self.push_click(Click {
                    id: press.id,
                    key: None,
                    serial: press.serial,
                });
            }
        }
    }

    /// Forgets the press in flight without a click: the pointer left, or
    /// the touch was cancelled.
    fn cancel_press(&mut self) {
        if self.press.take().is_some_and(|press| press.dragging) {
            self.dirty = true;
        }
    }

    /// The pointer left the stack: it does not lift a finger, but a press
    /// it made is gone with it.
    fn pointer_left(&mut self) {
        if !self.touch_down {
            self.cancel_press();
        }
        self.pointer_over = false;
        self.set_pointer_in(false);
        self.rehover();
        // The height held for the pointer goes.
        self.sync_content_size();
    }

    /// The pointer entered the stack (or another surface): record where,
    /// and whether it is ours. Not hovering yet (see `pointer_in`).
    fn pointer_enter(&mut self, ours: bool, x: f64, y: f64) {
        self.pointer_at(x, y);
        self.pointer_over = ours;
    }

    /// The pointer moved. It drives a pointer press only: a finger's drag
    /// is not the mouse's to move.
    fn pointer_motion(&mut self, x: f64, y: f64, time: u32) {
        self.pointer_at(x, y);
        self.set_pointer_in(self.pointer_over);
        if !self.press.as_ref().is_some_and(|press| press.touch) {
            self.press_moved(x, time);
        }
        self.rehover();
    }

    /// A pointer button went down.
    fn pointer_pressed(&mut self, button: u32, serial: u32, time: u32) {
        // A finger on the stack owns it until it lifts.
        if self.touch_down {
            return;
        }
        if button == BTN_MIDDLE {
            self.pending.push(Event::DismissAll);
            return;
        }
        // A click in a gap never arrives (the gaps click through); a
        // click on a card dismisses or invokes.
        if button == BTN_RIGHT {
            if let Some(id) = hovered_card(self.hit()) {
                self.pending.push(Event::Dismiss(id));
            }
            return;
        }
        if button != BTN_LEFT {
            return;
        }
        self.press(self.hit(), serial, time, false);
    }

    /// A pointer button came up: only a pointer's own press is released.
    fn pointer_released(&mut self, button: u32, time: u32) {
        if button != BTN_LEFT {
            return;
        }
        if !self.press.as_ref().is_some_and(|press| press.touch) {
            self.release(time);
            self.rehover();
        }
    }

    /// A finger went down. A previous finger that never lifted (no `Up`
    /// or `Cancel`) is started over rather than wedging every later tap.
    fn touch_down(&mut self, ours: bool, id: i32, serial: u32, x: f64, y: f64, time: u32) {
        if !ours {
            return;
        }
        if self.touch_down {
            self.cancel_press();
            self.set_touch_down(false);
        }
        if self.press.as_ref().is_some_and(|press| !press.touch) {
            return;
        }
        self.touch_id = Some(id);
        (self.pointer_x, self.pointer_y) = (x as i64, y as i64);
        self.set_touch_down(true);
        self.rehover();
        self.press(self.hit(), serial, time, true);
    }

    /// The tracked finger moved.
    fn touch_motion(&mut self, id: i32, x: f64, y: f64, time: u32) {
        if self.touch_id != Some(id) {
            return;
        }
        (self.pointer_x, self.pointer_y) = (x as i64, y as i64);
        self.press_moved(x, time);
        self.rehover();
    }

    /// The tracked finger lifted.
    fn touch_up(&mut self, id: i32, time: u32) {
        if self.touch_id != Some(id) {
            return;
        }
        self.touch_id = None;
        if self.press.as_ref().is_none_or(|press| press.touch) {
            self.release(time);
        }
        self.set_touch_down(false);
        self.rehover();
    }

    /// The compositor cancelled the touch sequence.
    fn touch_cancel(&mut self) {
        self.touch_id = None;
        self.set_touch_down(false);
        if self.press.as_ref().is_none_or(|press| press.touch) {
            self.cancel_press();
        }
        self.rehover();
    }

    /// The seat gained or lost touch. Losing it clears any gesture it
    /// owned; either way the close glyph's always-on state changed.
    fn set_touch_capable(&mut self, capable: bool) {
        self.touch_capable = capable;
        if !capable {
            if self.touch_down {
                self.set_touch_down(false);
            }
            if self.press.as_ref().is_some_and(|press| press.touch) {
                self.cancel_press();
            }
        }
        self.dirty = true;
    }

    /// A new layout moved the cards under the pointer. A drag is tied to
    /// the old one and goes; a press that is still a tap stays, because
    /// its card id and part still name what the finger pressed (a deck
    /// fans out under the tap that caused it).
    fn layout_changed(&mut self) {
        if self.press.as_ref().is_some_and(|press| press.dragging) {
            self.cancel_press();
        }
    }

    /// Moves the motion to `now`: what has landed is dropped, the surface
    /// returns to the layout's height when the last card stops, and the
    /// surface goes away once the last leaving card is gone from an empty
    /// stack. The hover follows the cards as they move under the pointer.
    fn advance(&mut self, now: Instant) {
        // Something that landed changes what is drawn (a card at rest
        // paints through the static path), so it redraws.
        if self.motion.settle(now) {
            self.dirty = true;
        }
        if self.stack.cards.is_empty() && !self.motion.active() {
            self.hide();
            return;
        }
        self.sync_content_size();
        if self.pointer_in || self.touch_down {
            self.rehover();
        }
    }

    /// Hands a restack to the motion: a stowed card heads for the bell as
    /// the surface is (the one the leaving cards are on); a new card grows
    /// out of it on the surface it is entering. The restack can change the
    /// stack's size, so each side has its own point and its own margins.
    fn restack(&mut self, stack: &mut Stack, now: Instant) {
        if !self.motion.enabled() {
            return;
        }
        let spot = |bells: &[crate::feed::BellSpot], surface: (u32, u32), margin: [u32; 4]| {
            crate::view::stow::bell_point(
                bells,
                &crate::view::stow::Placement {
                    output: self.config.output.as_deref(),
                    one_output: self.outputs.len() == 1,
                    anchor: self.config.anchor,
                    margin,
                    surface,
                },
            )
        };
        self.motion
            .set_corner(self.look.card_radius(self.config.radius));
        self.motion.set_bell(spot(
            &self.bells,
            (self.stack.width, self.stack.height),
            self.margin_sent,
        ));
        // The new stack's surface is about to be placed with the margins as
        // configured (from its own shadow pad), not the ones the old
        // surface (or none) last had.
        let margin = self.config.margin();
        let pad = stack.pad;
        let entry_margin =
            [pad.top, pad.right, pad.bottom, pad.left].map(|room| margin.saturating_sub(room));
        self.motion.retarget_exits(
            &self.stack,
            stack,
            now,
            &self.exits,
            spot(&self.bells, (stack.width, stack.height), entry_margin),
        );
        if stack.cards.is_empty() && self.motion.active() {
            // The last cards are leaving: the surface keeps the stack's
            // size until they are gone.
            stack.width = self.stack.width;
            stack.pad = self.stack.pad;
        }
    }

    /// Advances the motion one frame and hands over what landed in it.
    /// The frame that lands the last ghost asks for no next one, so the
    /// receipt must be queued here, not on a later draw.
    fn step(&mut self, now: Instant) {
        self.advance(now);
        self.drain_landed();
    }

    /// Hands the motion's landings to the daemon: a stowed card whose
    /// flight ended is the bell's receipt. Called on every draw, moving or
    /// not: a scale change can drop a ghost between two frames, and that
    /// landing must still reach the bell.
    fn drain_landed(&mut self) {
        for &id in self.motion.landed() {
            self.pending.push(Event::Landed(id));
        }
        self.motion.clear_landed();
    }

    /// The surface size the stack and the motion in flight need: the
    /// layout's, or taller while a card travels beyond it. `None` for an
    /// empty stack with nothing leaving.
    fn wanted_size(&self) -> Option<Size> {
        if self.stack.cards.is_empty() && !self.motion.active() {
            return None;
        }
        Some(Size {
            width: self.stack.width,
            height: self
                .stack
                .height
                .max(self.motion.hold())
                .max(self.held)
                .max(1),
        })
    }

    /// Follows [`wanted_size`](Self::wanted_size), redrawing when it moved.
    fn sync_content_size(&mut self) {
        let wanted = self.wanted_size();
        if let Some(size) = wanted
            && self.pointer_in
        {
            self.held = size.height;
        }
        if wanted != self.content_size {
            self.content_size = wanted;
            self.dirty = true;
        }
        self.motion.fit(wanted.map_or(0, |size| size.height));
    }

    /// Draws the stack into a pooled buffer and commits it, requesting a
    /// frame callback for cards this commit first contains.
    fn draw(&mut self, qh: &QueueHandle<Self>) {
        // Before the surface check: a teardown or a scale change can land a
        // stowed card, and the receipt is still owed.
        self.drain_landed();
        if self.live.is_none() {
            return;
        }
        // No pixels before the first configure: attaching a buffer
        // before acking the initial configure is a protocol error, and
        // the compositor kills the client for it. The configure sets
        // `dirty`, so the very next turn draws.
        if self.configured_size.is_none() {
            return;
        }
        if self.motion.active() {
            self.step(Instant::now());
            if self.live.is_none() {
                return;
            }
        }
        // The content sizes the surface (the compositor echoes explicit
        // sizes back, so resolving 0-axes against the configured size
        // would pin the first card's size forever as the stack grows).
        let size = self.content_size.or(self.configured_size);
        match self.demand.plan(size, self.dirty) {
            Plan::Draw(frame) => {
                if self.draw_frame(frame, qh) {
                    self.dirty = false;
                }
            }
            // Committed as-was (a bare ack): nothing left to draw.
            Plan::Commit => {
                if let Some(live) = self.live.as_ref() {
                    live.surface().commit();
                    self.demand.committed();
                }
                self.dirty = false;
            }
            Plan::Nothing => {
                self.dirty = false;
            }
        }
    }

    /// One frame: paints, attaches, damages, commits. Returns whether
    /// the frame went out (both buffers held retries on the next
    /// release, keeping `dirty`).
    fn draw_frame(&mut self, frame: Frame, qh: &QueueHandle<Self>) -> bool {
        let dims = match self.demand.buffer_dims(frame.size) {
            Some(dims) => dims,
            None => return false,
        };
        if dims.0 == 0 || dims.1 == 0 {
            return false;
        }
        self.sync_scale(frame.scale);
        let dev = Dev::new(frame.scale);
        // The room a shadow takes comes out of the margin: follow the
        // stack (a re-theme can change it under a live surface).
        let margin = self.margins();
        let shm = self.shm.clone();
        if self.text.is_none() {
            return false;
        }
        // The input region follows the layout, not the pixels: set it
        // before the buffer is taken (the take borrows the pools, and
        // the text borrows the glyph cache).
        self.set_input_region(qh);
        let place = self.place(frame, margin);
        let (Some(shm), Some(text)) = (shm, self.text.as_mut()) else {
            return false;
        };
        let output = self
            .scales
            .only()
            .and_then(|on| self.outputs.iter().find(|(_, output, _)| output == on))
            .map(|(_, _, name)| name.as_str())
            .filter(|name| !name.is_empty());
        let mut under = Under::new(&mut self.frost, output, place);
        let slot = match self
            .buffers
            .take(&shm, qh, dims, wl_shm::Format::Argb8888, ())
        {
            Ok(Some(slot)) => slot,
            // Both buffers held: the next release retries (and only
            // then — releases never dirty an up-to-date surface, or
            // every commit's release would redraw into the next commit
            // at full CPU).
            Ok(None) => {
                self.draw_skipped = true;
                return false;
            }
            Err(error) => {
                warn(format_args!("scootnotify: cannot draw the stack: {error}"));
                return false;
            }
        };
        let drag = self
            .press
            .as_ref()
            .filter(|press| press.dragging)
            .map(|press| (press.id, press.offset));
        {
            let Some(mut canvas) = Canvas::new(slot.pixels_mut(), dims.0, dims.1) else {
                return false;
            };
            // The layout is logical pixels at every scale and the buffer is
            // the logical size times the scale: the paint maps one to the
            // other (`dev`), so the viewport shows it one to one.
            // A surface taller than its layout (held while hovered, or the
            // compositor has not yet honored a shrink) paints through the
            // same path, so a bottom-anchored stack stays where it sits. The
            // comparison is in logical pixels: the buffer's height is not the
            // layout's.
            let close_always = self.touch_capable;
            if self.motion.active() || frame.size.height != self.stack.height {
                // Cards in flight composite from their layers; a layer
                // repaints only when its card's hover changed.
                let (config, look, urgencies, icons, shadow) = (
                    &self.config,
                    &self.look,
                    &self.urgencies,
                    &self.icons,
                    self.shadow_at.as_ref(),
                );
                self.motion
                    .paint_layers(self.hover, |card, layer, button, dev| {
                        paint_picture(
                            layer,
                            text,
                            card,
                            config,
                            look,
                            urgencies,
                            button,
                            icons,
                            shadow,
                            dev,
                            &mut under,
                            close_always,
                        );
                    });
                render::paint_moving(
                    &mut canvas,
                    text,
                    &self.stack,
                    &self.config,
                    &self.look,
                    &self.urgencies,
                    self.hover,
                    &self.icons,
                    self.shadow_at.as_ref(),
                    &self.motion,
                    Instant::now(),
                    &mut under,
                    drag,
                    close_always,
                );
            } else {
                render::paint(
                    &mut canvas,
                    text,
                    &self.stack,
                    &self.config,
                    &self.look,
                    &self.urgencies,
                    self.hover,
                    &self.icons,
                    self.shadow_at.as_ref(),
                    dev,
                    &mut under,
                    drag,
                    close_always,
                );
            }
        }
        // Opaque only at rest, with the cards where the layout puts them: a
        // card in motion fades, a dragged card is where the finger put it,
        // and a surface held taller than its layout draws them lower than
        // their rectangles say.
        let opaque = under.opaque()
            && !self.motion.active()
            && drag.is_none()
            && frame.size.height == self.stack.height;
        let Some(live) = self.live.as_mut() else {
            return false;
        };
        if margin != self.margin_sent {
            live.set_margin(margin);
            self.margin_sent = margin;
        }
        // The content sizes the surface: ask once per size (a clamped
        // compositor answers its own size, and re-asking every draw
        // would storm configures). The size rides the same commit as
        // the pixels, so they apply together.
        if let Some(content) = self.content_size
            && self.content_size != self.sized_to
        {
            live.set_size(content.width.max(1), content.height.max(1));
            self.sized_to = Some(content);
        }
        if opaque != self.frost_opaque || opaque {
            set_opaque_region(
                live,
                &self.stack,
                self.look.card_radius(self.config.radius),
                opaque,
                self.compositor.as_ref(),
                qh,
            );
            self.frost_opaque = opaque;
        }
        live.surface().attach(Some(slot.buffer()), 0, 0);
        // Full damage, every draw: the bar's shape (exact buffer rect).
        // Without it the compositor keeps showing the last presented
        // frame: the mapped first frame shows regardless, which reads
        // as "opens fine, never updates".
        live.surface()
            .damage_buffer(0, 0, dims.0 as i32, dims.1 as i32);
        live.prepare(frame.size, frame.scale);
        // The frame callback starts the clocks of the cards this commit
        // first contains, and (while cards move) paces the animation:
        // the next frame is drawn when the compositor says this one was
        // shown, one callback outstanding at a time. Steady-state
        // repaints (hover, expiry redraws) carry nothing: no request, no
        // allocation. The last animated frame asks for none, so an idle
        // stack has no timer and no callback in flight.
        let animating = self.motion.active();
        if !self.unpresented.is_empty() || (animating && !self.frame_pending) {
            let cards = std::mem::take(&mut self.unpresented);
            live.surface().frame(
                qh,
                Tick {
                    cards,
                    animation: animating && !self.frame_pending,
                },
            );
            self.frame_pending |= animating;
        }
        live.surface().commit();
        slot.mark_committed();
        self.demand.drew(frame);
        self.draw_skipped = false;
        true
    }

    /// Sets the input region to the cards' shapes and the pill's: the gaps
    /// and the corners the cards cut click through to whatever is behind. Sends
    /// nothing when the surface already has these rectangles.
    fn set_input_region(&mut self, qh: &QueueHandle<Self>) {
        let (Some(live), Some(compositor)) = (self.live.as_ref(), self.compositor.as_ref()) else {
            return;
        };
        let radius = self.look.card_radius(self.config.radius);
        let height = self.surface_height();
        let width = self.stack.width;
        let shift = self.motion.shift(height, self.stack.height);
        // The pixel under a hovering pointer, wherever the cards are: in a
        // gap one is sliding across, or past the end of a stack that has
        // just shrunk. It takes input until the pointer moves off it, so the
        // stack stays hovered until the user leaves it.
        let pointer = self.pointer_in.then(|| {
            let y = if self.motion.bottom() {
                i64::from(height).saturating_sub(self.pointer_depth)
            } else {
                self.pointer_depth
            };
            (self.pointer_x, y)
        });
        let rects = self.region.begin();
        if self.motion.active() {
            // Where the cards are seen, not where the layout will put
            // them; a card leaving takes no input.
            let now = Instant::now();
            for card in &self.stack.cards {
                self.motion
                    .push_input_rects(card, radius, shift, (width, height), now, rects);
            }
        } else {
            for card in &self.stack.cards {
                region::push_at_rest(card, radius, rects);
            }
            // The pill takes input only at rest, where it is hit-tested.
            if let Some(pill) = &self.stack.pill {
                region::push_shape(pill.rect, pill.rect.height / 2, rects);
            }
            // A held surface draws them this much lower than their layout.
            for rect in rects.iter_mut() {
                rect.y = rect.y.saturating_add(shift);
            }
        }
        if let Some((x, y)) = pointer {
            region::push_pixel(x, y, (width, height), rects);
        }
        if !self.region.stale() {
            return;
        }
        // A layer surface without a region takes input everywhere; an
        // empty stack never reaches here (it hides instead), and a list
        // with nothing on the surface is an empty region, not none.
        let wl_region = compositor.create_region(qh, ());
        for r in self.region.rects() {
            wl_region.add(r.x as i32, r.y as i32, r.width as i32, r.height as i32);
        }
        live.surface().set_input_region(Some(&wl_region));
        wl_region.destroy();
        self.region.sent();
    }

    /// Re-themes in place: the new look over the live cards, which keep
    /// their ids, clocks, hover and history.
    fn retheme(&mut self, look: Look) {
        // Same style, same tables: keep them. A new style builds its own,
        // sized at the next refresh.
        if look.shadow != self.look.shadow {
            self.shadow = shadow_of(&look);
            self.shadow_at = shadow_at(&look, self.shadow_scale);
        }
        self.shadow_stale = true;
        // A new look's motion starts from rest: whatever was in flight
        // snaps, and `none` leaves nothing behind.
        self.motion = self.new_motion(&look.motion, self.config.anchor);
        self.refresh_due = true;
        // A new family or title weight loads its own files, now and not at
        // the next draw; a text that cannot be built keeps the running one.
        let rebuild = rebuilds_text(&self.look, &look, self.font_path.is_some());
        self.look = look;
        if rebuild {
            // Another font: resolved again now (one walk, its note said),
            // even with no card showing, so the directory walk stays off
            // the next card's `Notify` path. An idle stack keeps only the
            // resolved files and lets the bytes go.
            let kept = (self.resolved.take(), self.font_note.take());
            match self.load_text() {
                Ok(text) => {
                    if self.text.is_some() {
                        self.text = Some(text);
                    }
                }
                Err(error) => {
                    // Keep drawing with the running font's files.
                    (self.resolved, self.font_note) = kept;
                    warn(format_args!("scootnotify: keeping the font: {error}"));
                }
            }
        }
        // The layout's sizes depend on the text size: force a rebuild
        // on the next refresh (the stack comparison would call equal
        // sizes equal and skip the draw).
        self.content_size = None;
        self.dirty = true;
    }

    /// Applies a reloaded config in place: the new layout under the live
    /// cards, which keep their ids, clocks and hover. Returns whether the
    /// idle period changed, so the caller can re-arm it.
    fn apply_config(&mut self, config: Config) -> bool {
        let idle_changed = self.config.pause_when_idle_secs != config.pause_when_idle_secs;
        if self.config.anchor != config.anchor {
            // The edge cards enter from moved: restart the motion there.
            self.motion = self.new_motion(&self.look.motion, config.anchor);
        }
        self.wall.set_format(config.time_format);
        self.config = config;
        self.refresh_due = true;
        // The card radius is the config's, else the look's (or the
        // pill's): the shadow's corners follow it.
        self.shadow_stale = true;
        // The layout's sizes depend on the config: force a rebuild on
        // the next refresh, as `retheme` does.
        self.content_size = None;
        self.dirty = true;
        idle_changed
    }

    /// Re-arms the idle notification after a reload changed its period:
    /// the old one goes away, and `arm_idle` arms the new period (or
    /// nothing when it disables pausing, or while no seat exists — the
    /// seat arrival arms it then).
    fn rearm_idle(&mut self, qh: &QueueHandle<Self>) {
        if let Some(idle) = self.idle.take() {
            idle.destroy();
        }
        self.arm_idle(qh);
    }

    /// Queues a press for its token; presses past [`MAX_CLICKS`] are
    /// dropped (a person cannot press that fast, a stuck button can).
    fn push_click(&mut self, click: Click) {
        if self.clicks.len() < MAX_CLICKS {
            self.clicks.push_back(click);
        }
    }

    /// Arms the idle notification once the seat exists: `pause_when_idle
    /// = 0` disables, a notifier without v2 warns once and never pauses.
    fn arm_idle(&mut self, qh: &QueueHandle<Self>) {
        if self.config.pause_when_idle_secs == 0 || self.idle.is_some() {
            return;
        }
        let (Some(notifier), Some(seat)) = (self.idle_notifier.as_ref(), self.seat_proxy.as_ref())
        else {
            return;
        };
        let secs = self.config.pause_when_idle_secs;
        let note = notifier.get_input_idle_notification(secs * 1000, seat, qh, ());
        self.idle = Some(note);
    }
}

/// Re-reads the zone into `wall` when its file changed (one `statx`), only
/// for a layout with cards: an empty one (an idle transition, the last card
/// leaving) writes no time, and on a slow filesystem the `statx` sleeps, a
/// wakeup at idle. A change made meanwhile reaches the next card.
fn sync_zone(zone: &mut Zone, wall: &mut Wall, cards: bool) {
    if !cards {
        return;
    }
    if let Some(tz) = zone.changed() {
        wall.set_tz(tz);
    }
}

/// Whether `(x, y)` lies in `rect`.
fn inside(rect: Rect, x: i64, y: i64) -> bool {
    x >= i64::from(rect.x)
        && x < i64::from(rect.x) + i64::from(rect.width)
        && y >= i64::from(rect.y)
        && y < i64::from(rect.y) + i64::from(rect.height)
}

/// The shadow tables for `look`'s style (none for `shadow = "none"`).
fn shadow_of(look: &Look) -> Option<Shadow> {
    render::card_shadow(look, Dev::new(Scale::Integer(1)))
}

/// The same shadow at `scale`, for the repaint: its blur and offsets in
/// device pixels. Its corner tables come with
/// [`prepare_shadow`](App::prepare_shadow).
fn shadow_at(look: &Look, scale: Scale) -> Option<Shadow> {
    render::card_shadow(look, Dev::new(scale))
}

/// The layer-shell anchor for the configured corner.
fn anchor_of(anchor: StackAnchor) -> Anchor {
    match anchor {
        StackAnchor::TopLeft => Anchor::Top | Anchor::Left,
        StackAnchor::TopRight => Anchor::Top | Anchor::Right,
        StackAnchor::BottomLeft => Anchor::Bottom | Anchor::Left,
        StackAnchor::BottomRight => Anchor::Bottom | Anchor::Right,
    }
}

/// The popup: the Wayland connection, the queue, and the app. The daemon
/// drives it beside the bus: `refresh` on content change, `dispatch` on
/// Wayland traffic, `draw` when dirty.
pub struct Popup {
    conn: Connection,
    queue: EventQueue<App>,
    app: App,
}

impl Popup {
    /// Connects to the compositor and binds the globals the stack
    /// needs. `Err` (no display, no compositor, no layer shell, no
    /// font) means headless: the bus still serves, and cards wait with
    /// their clocks stopped.
    pub fn connect(
        config: &Config,
        look: &Look,
        font_path: Option<&PathBuf>,
    ) -> Result<Self, String> {
        let conn = Connection::connect_to_env()
            .map_err(|error| format!("no compositor ({error:?}): headless"))?;
        let mut queue = conn.new_event_queue();
        let qh = queue.handle();
        let _registry = conn.display().get_registry(&qh, ());
        let mut app = App::new(config.clone(), look.clone());
        queue
            .roundtrip(&mut app)
            .map_err(|error| format!("no compositor ({error:?}): headless"))?;
        queue
            .roundtrip(&mut app)
            .map_err(|error| format!("no compositor ({error:?}): headless"))?;
        if !app.ready() {
            return Err(String::from("no layer surface to draw on: headless"));
        }
        app.font_path = font_path.cloned();
        // A font is checked now, so a daemon with none says so at start
        // and serves headless, but not held: the first card loads it.
        if let Err(error) = app.load_text() {
            return Err(format!("no font ({error}): headless"));
        }
        app.arm_idle(&qh);
        if let Err(error) = queue.flush() {
            return Err(format!("no compositor ({error:?}): headless"));
        }
        // Frosting reads scootbg's backdrops and follows scoot's reduced
        // transparency only with a compositor to show cards on. The
        // setting comes over the daemon's one scoot subscription
        // (`scoot_events`), not a connection of the frost's own.
        app.frost = Frost::unlinked(look.frost);
        Ok(Self { conn, queue, app })
    }

    /// The look the stack currently draws with (a reload swaps it).
    pub fn look(&self) -> &Look {
        &self.app.look
    }

    /// The `--font` file, which wins over the look's family.
    pub fn font(&self) -> Option<&std::path::PathBuf> {
        self.app.font_path.as_ref()
    }

    /// The frost, for its fds.
    pub fn frost(&self) -> &Frost {
        &self.app.frost
    }

    /// The frosted backdrop and the reduced-transparency setting: the
    /// notification center paints with the same one.
    pub fn frost_mut(&mut self) -> &mut Frost {
        &mut self.app.frost
    }

    /// Takes what the frost's fds have (see `scootui::frost`), and
    /// repaints the stack when a backdrop or the setting changed. Returns
    /// whether anything did, so the center repaints too.
    pub fn service_frost(&mut self) -> bool {
        let changed = self.app.frost.service();
        if changed {
            self.app.dirty = true;
        }
        changed
    }

    /// Takes scoot's reduced-transparency setting from the daemon's
    /// subscription and repaints the stack over it.
    pub fn set_reduce_transparency(&mut self, reduce: bool) {
        self.app.frost.set_reduce_transparency(reduce);
        self.app.dirty = true;
    }

    /// The icon lookup the cards use, which the notification center draws
    /// its group tiles with: one worker and one read of the themes serve
    /// both.
    pub(crate) fn sources_mut(&mut self) -> &mut art::Sources {
        &mut self.app.sources
    }

    /// The fd that speaks when a read of the icon themes is ready, once a
    /// card has asked for one: the daemon polls it beside the Wayland fd.
    pub fn icons_fd(&self) -> Option<BorrowedFd<'_>> {
        self.app.sources.poll_fd()
    }

    /// Takes a finished read of the icon themes. True when cards waiting
    /// for it load again at the next layout (which this asks for, and which
    /// draws what changed): the card showed its letter tile until now.
    pub fn service_icons(&mut self) -> bool {
        self.app.service_icons()
    }

    /// The Wayland fd: the daemon polls this beside the bus and the
    /// timerfd, and sleeps at idle with nothing staged.
    pub fn fd(&self) -> BorrowedFd<'_> {
        use std::os::fd::AsFd as _;
        self.conn.as_fd()
    }

    /// Whether the surface is up.
    pub fn is_live(&self) -> bool {
        self.app.live.is_some()
    }

    /// What the stack asks of this turn's layout gate: a frame tick while
    /// cards move (`quiet`: nothing but Wayland woke the turn), a layout
    /// the compositor, look or config owes, or a label at its boundary
    /// (a relative "now" due to read "1m"), at `now_ms` (CLOCK_REALTIME).
    pub fn layout_asks(&self, quiet: bool, now_ms: u64) -> LayoutAsks {
        self.app.stack_state().asks(quiet, now_ms)
    }

    /// Sets the source column map drawn under the hovered card, or clears
    /// it. A change asks for the next layout; the same map costs nothing.
    pub fn set_tether(&mut self, tether: Option<layout::Tether>) {
        self.app.set_tether(tether);
    }

    /// Whether the compositor went away: the daemon exits 1 (the unit
    /// goes with the session), like the bus-gone path.
    pub fn gone(&self) -> bool {
        self.app.gone
    }

    /// Rebuilds the layout from the live set: redraws on change, shows
    /// on the first card, hides on the last close. Decodes icons for
    /// new cards (once, at arrival scale). Pure cost on content change;
    /// the repaint stays allocation-free.
    pub fn refresh(&mut self, live: &[&Notification], now_ms: u64) {
        let app = &mut self.app;
        // The tables and layers below are built for the scale the cards are
        // about to be drawn at.
        let scale = app.demand.scale();
        app.sync_scale(scale);
        let em = app.look.font_size_px;
        // The text lives while cards do (`App::hide` drops it): an idle
        // stack with nothing to lay out has nothing to do, and the first
        // card of a burst loads it. With no font the cards wait.
        if !app.text_for_refresh(!live.is_empty()) {
            app.refresh_due = false;
            return;
        }
        // The italic face loads at the first card with an italic run (a
        // content change, never a frame); until then nothing holds it.
        if let Some(text) = app.text.as_mut()
            && text.italic_pending()
            && live
                .iter()
                .any(|note| crate::markup::has_italic(&note.body))
        {
            text.load_italic();
        }
        let text = match app.text.as_ref() {
            Some(text) => text,
            None => return,
        };
        app.refresh_due = false;
        sync_zone(&mut app.zone, &mut app.wall, !live.is_empty());
        let pad = app.shadow.as_ref().map_or(Pad::ZERO, Shadow::pad);
        let list = layout::layout_with_tether(
            live,
            &app.config,
            text,
            em,
            now_ms,
            &app.look,
            &app.wall,
            app.tether,
        );
        let deck = app.config.stack == crate::config::StackStyle::Deck;
        let list = if deck && !app.fanned {
            let critical = |id: u32| {
                live.iter()
                    .any(|note| note.id == id && note.urgency == Urgency::Critical)
            };
            crate::view::deck::collapse(list, critical, &app.config, &app.look, text, em)
        } else {
            list
        };
        let mut stack = layout::inset(list, pad);
        // A fanned deck takes the pointer across its gaps too: a pointer
        // passing between two cards must not collapse the deck under it.
        if deck && app.fanned && !stack.cards.is_empty() {
            stack.input = vec![Rect {
                x: pad.left,
                y: pad.top,
                width: stack.width.saturating_sub(pad.left + pad.right),
                height: stack.height.saturating_sub(pad.top + pad.bottom),
            }];
        }
        // Two empty stacks are the same stack, whatever their widths.
        let changed = if stack.cards.is_empty() && app.stack.cards.is_empty() {
            false
        } else {
            stack != app.stack
        };
        // Urgencies follow the live set (the paint reads them per card).
        // Those of cards that just left stay until the pictures of those
        // cards are painted below.
        app.urgencies
            .extend(live.iter().map(|note| (note.id, note.urgency)));
        // Load the cards' pictures (arrival-priced, once), at the size the
        // scale draws them: a replace, a new icon theme or a change of
        // scale loads again.
        let (tile_side, image_side) = (render::icon_side(scale), render::image_side(scale));
        for note in live {
            let art = app.icons.entry(note.id).or_default();
            // A replace can change a picture and nothing the layout
            // compares: draw it.
            app.dirty |= app
                .sources
                .load(art, note, &app.look.icon_theme, tile_side, image_side);
        }
        // The tiles' halos, once per card color and scale (a blit per
        // repaint after this).
        let glow_side = render::tile_glow_side(scale);
        let light = app.look.surface.luminance() >= crate::view::layout::EDGE_LIGHT_MAX_LUMINANCE;
        let card_radius = app.look.card_radius(app.config.radius);
        for card in &stack.cards {
            let art = app.icons.entry(card.id).or_default();
            // A capsule's 24 px tile has no halo; drop any the card had
            // before it shrunk, and build it again if it grows back.
            if card.capsule.is_some() {
                art.glow = None;
                art.glow_color = None;
                continue;
            }
            let fresh = art.glow_color == Some(card.accent.fill)
                && art.glow.as_ref().is_some_and(|glow| glow.side == glow_side);
            if !fresh {
                art.glow = Some(render::tile_glow(
                    card.accent.fill,
                    light,
                    card_radius,
                    Dev::new(scale),
                ));
                art.glow_color = Some(card.accent.fill);
            }
        }
        if changed {
            app.restack(&mut stack, Instant::now());
            app.stack = stack;
            app.exits.clear();
            app.dirty = true;
            // A drag belongs to the layout it started on: a new one moved
            // the card under the pointer. A press that is still a tap
            // survives (its card id is all the release needs, and a deck
            // fans out under the finger that tapped it).
            app.layout_changed();
        }
        // Whatever moved the size (this layout, a re-theme that dropped
        // the held height, a new look): the surface follows the stack and
        // the motion in flight, and tells the motion how tall it is.
        app.sync_content_size();
        if app.motion.active() && app.press.as_ref().is_some_and(|press| press.dragging) {
            // A card in flight is drawn from its layer, not from the
            // static paint the drag offset steers.
            app.cancel_press();
        }
        if changed || app.shadow_stale {
            app.prepare_shadow();
        }
        // Paint the pictures of the cards that now move or leave, while
        // the leaving cards' urgencies and icons are still known.
        // Where the surface sits, for a frosted layer: the cards in motion
        // carry the backdrop under their rest place (cheap: painted once
        // per layer, not per frame).
        let place = match app.configured_size.or(app.content_size) {
            Some(size) if app.motion.active() => {
                let margin = app.margins();
                app.place(
                    Frame {
                        size,
                        scale: app.shadow_scale,
                    },
                    margin,
                )
            }
            _ => None,
        };
        if app.motion.active()
            && let Some(text) = app.text.as_mut()
        {
            let (config, look, urgencies, icons, shadow, hover) = (
                &app.config,
                &app.look,
                &app.urgencies,
                &app.icons,
                app.shadow_at.as_ref(),
                app.hover,
            );
            let output = app
                .scales
                .only()
                .and_then(|on| app.outputs.iter().find(|(_, output, _)| output == on))
                .map(|(_, _, name)| name.as_str())
                .filter(|name| !name.is_empty());
            let mut under = Under::new(&mut app.frost, output, place);
            let close_always = app.touch_capable;
            app.motion.paint_layers(hover, |card, layer, button, dev| {
                paint_picture(
                    layer,
                    text,
                    card,
                    config,
                    look,
                    urgencies,
                    button,
                    icons,
                    shadow,
                    dev,
                    &mut under,
                    close_always,
                );
            });
        }
        // Forget what left (a close frees its pixels with its card,
        // and drops its presentation: a re-arrival presents afresh).
        app.urgencies
            .retain(|id, _| live.iter().any(|note| note.id == *id));
        app.icons
            .retain(|id, _| live.iter().any(|note| note.id == *id));
        app.unpresented
            .retain(|id| live.iter().any(|note| note.id == *id));
        app.presented
            .retain(|id| live.iter().any(|note| note.id == *id));
        let qh = self.queue.handle();
        if app.stack.cards.is_empty() {
            app.emptied();
            return;
        }
        if app.outputs.is_empty() {
            // Zero outputs: cards wait, clocks stopped, no surface.
            if app.live.is_some() {
                app.destroy_live();
            }
            return;
        }
        if app.live.is_none() {
            app.show(&qh);
            // Everything on screen needs its first presentation: the
            // commit below carries them all.
            app.unpresented.clear();
            app.unpresented.extend(
                app.stack
                    .cards
                    .iter()
                    .map(|card| card.id)
                    .filter(|id| !app.presented.contains(id)),
            );
        } else {
            // New cards join the unpresented set; shown cards (a replace
            // restarts their clocks in the store already) need no new
            // presentation.
            for card in &app.stack.cards {
                if !app.presented.contains(&card.id) && !app.unpresented.contains(&card.id) {
                    app.unpresented.push(card.id);
                }
            }
        }
    }

    /// Takes the feed's bell spots when they changed (`generation` differs
    /// from the last one taken): a clone then, a comparison otherwise.
    pub fn set_bells(&mut self, (bells, generation): (&[crate::feed::BellSpot], u64)) {
        self.app.set_bells(bells, generation);
    }

    /// Notes why cards closed, so the next restack sends each the right way
    /// out (dismissed: to the edge; expired: up toward the bar). Bounded: a
    /// flood keeps the newest [`crate::bus::server::MAX_CLOSED`].
    pub fn note_closed(&mut self, closed: &[crate::model::store::Closure]) {
        let look = self.app.look.motion.exit;
        for closure in closed {
            if self.app.exits.len() >= crate::bus::server::MAX_CLOSED {
                self.app.exits.remove(0);
            }
            self.app.exits.push((
                closure.id,
                crate::view::motion::exit_for(closure.reason, look),
            ));
        }
    }

    /// When the stack on screen next needs its time labels written again
    /// (a relative "now" turning "1m"): the daemon arms its timer no later
    /// than this. `None` without a surface or a label that changes, so an
    /// idle daemon, or one showing only absolute times, never wakes for it.
    /// A time already past waits at least [`RELABEL_FLOOR`], so a turn that
    /// skipped its layout (cards in motion) cannot spin the loop.
    pub fn relabel_at(&self, now_ms: u64) -> Option<Instant> {
        let wait = relabel_wait(self.app.live.is_some(), self.app.stack.relabel_ms, now_ms)?;
        Instant::now().checked_add(wait)
    }

    /// Draws when dirty, then flushes: the daemon calls this after
    /// `refresh` and after Wayland traffic. Marks the compositor gone
    /// when the flush fails (the daemon exits 1).
    pub fn draw(&mut self) {
        let qh = self.queue.handle();
        self.app.draw(&qh);
        if self.queue.flush().is_err() {
            self.app.gone = true;
        }
    }

    /// Dispatches Wayland traffic into daemon events: pointer hits (with
    /// tokens minted before the daemon invokes), presentations, idle,
    /// hover pauses.
    pub fn dispatch(&mut self) -> Vec<Event> {
        if self.queue.dispatch_pending(&mut self.app).is_err() {
            self.app.gone = true;
        }
        let _ = self.queue.flush();
        // A click waits for its token here (the queue is ours to pump):
        // the token signal precedes the invoke because the daemon
        // invokes only after this returns.
        drain_clicks(
            self,
            |popup| popup.app.clicks.pop_front(),
            Popup::mint_token,
            |popup, event| popup.app.pending.push(event),
        );
        std::mem::take(&mut self.app.pending)
    }

    /// Mints one activation token from a click's button serial: the
    /// compositor answers `done` with the token, or nothing within the
    /// budget (then the invoke goes out without one).
    fn mint_token(&mut self, serial: u32) -> Option<String> {
        let (activation, seat, live) = (
            self.app.activation.as_ref()?,
            self.app.seat_proxy.as_ref()?,
            self.app.live.as_ref()?,
        );
        self.app.token_done = None;
        let token = activation.get_activation_token(&self.queue.handle(), ());
        token.set_serial(serial, seat);
        token.set_surface(live.surface());
        token.commit();
        if self.queue.flush().is_err() {
            token.destroy();
            return None;
        }
        let deadline = Instant::now() + TOKEN_TIMEOUT;
        loop {
            if self.queue.dispatch_pending(&mut self.app).is_err() {
                token.destroy();
                return None;
            }
            if let Some(done) = self.app.token_done.take() {
                token.destroy();
                return if done.is_empty() { None } else { Some(done) };
            }
            if Instant::now() >= deadline {
                token.destroy();
                return None;
            }
            if self.queue.flush().is_err() {
                token.destroy();
                return None;
            }
            let Some(guard) = self.queue.prepare_read() else {
                continue;
            };
            let wait = deadline
                .checked_duration_since(Instant::now())
                .unwrap_or(Duration::ZERO);
            let timespec = rustix::time::Timespec {
                tv_sec: wait.as_secs() as _,
                tv_nsec: wait.subsec_nanos() as _,
            };
            let wayland = guard.connection_fd();
            let mut polls = [rustix::event::PollFd::new(
                &wayland,
                rustix::event::PollFlags::IN,
            )];
            let _ = rustix::event::poll(&mut polls, Some(&timespec));
            if !polls[0].revents().is_empty() {
                let _ = guard.read();
            }
        }
    }

    /// Prepares a Wayland read for the daemon's poll: `None` while
    /// dispatched-but-unread events wait (then the daemon skips the
    /// read and `dispatch` collects them). The daemon polls the fd from
    /// [`Popup::fd`] beside the bus and the timerfd, reads the guard
    /// when it speaks, and drops it unread otherwise (the documented
    /// read-after-poll shape: the next turn collects it).
    pub fn prepare_read(&self) -> Option<wayland_client::backend::ReadEventsGuard> {
        self.queue.prepare_read()
    }

    /// Flushes queued requests: false when the compositor went away.
    pub fn flush(&mut self) -> bool {
        if self.queue.flush().is_err() {
            self.app.gone = true;
            return false;
        }
        true
    }

    /// Re-themes in place: the new look over the live cards, which keep
    /// their ids, clocks, hover and history. The control ticket's `msg
    /// reload` (with `scope = "look"`) calls this; refused fragments
    /// never reach it (the caller keeps the last good).
    pub fn retheme(&mut self, look: Look) {
        self.app.frost.set_settings(look.frost);
        self.app.frost.refresh_area();
        self.app.retheme(look);
    }

    /// Applies a reloaded config in place: the new layout under the live
    /// cards, which keep their ids, clocks and hover, with the look
    /// unchanged. The control ticket's plain `msg reload` calls this; a
    /// refused file never reaches it (the caller keeps the last good).
    pub fn reconfigure(&mut self, config: Config) {
        // Where the stack sits is asked again by the retheme every reload
        // ends with (`daemon::apply_reload`), once.
        if self.app.apply_config(config) {
            let qh = self.queue.handle();
            self.app.rearm_idle(&qh);
        }
    }
}

/// Paints one moving card into its layer: the card, its shadow and its
/// icon, with the urgency its notification has (or had, for a card that is
/// leaving).
#[allow(clippy::too_many_arguments)]
fn paint_picture(
    layer: &mut scootui::paint::Layer,
    text: &mut Text,
    card: &layout::Card,
    config: &Config,
    look: &Look,
    urgencies: &HashMap<u32, Urgency>,
    part: Option<Part>,
    icons: &HashMap<u32, Art>,
    shadow: Option<&Shadow>,
    dev: Dev,
    under: &mut Under<'_>,
    close_always: bool,
) {
    let Some(mut canvas) = layer.canvas() else {
        return;
    };
    let urgency = urgencies.get(&card.id).copied().unwrap_or(Urgency::Normal);
    render::paint_layer(
        &mut canvas,
        text,
        card,
        config,
        look,
        urgency,
        part,
        icons,
        shadow,
        dev,
        under,
        close_always,
    );
}

/// Says which part of the stack is opaque: the cards at rest, each less
/// its corners (two rectangles, the band between the corner rows and the
/// band between the corner columns), when every fill came out opaque; no
/// region otherwise. The compositor then skips what is under the cards.
fn set_opaque_region(
    live: &LayerLive,
    stack: &Stack,
    radius: u32,
    opaque: bool,
    compositor: Option<&wl_compositor::WlCompositor>,
    qh: &QueueHandle<App>,
) {
    let Some(compositor) = compositor else {
        return;
    };
    if !opaque {
        live.surface().set_opaque_region(None);
        return;
    }
    let region = compositor.create_region(qh, ());
    for card in &stack.cards {
        let r = card.rect;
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
    }
    live.surface().set_opaque_region(Some(&region));
    region.destroy();
}

/// The card the pointer is over, if it is over one: what pauses.
fn hovered_card(hover: Hover) -> Option<u32> {
    match hover {
        Some(Hit::Card(id, _)) => Some(id),
        Some(Hit::Pill) | None => None,
    }
}

/// The PNG at `path` fitted into a `side` square, read through the tray's
/// icon discipline (regular files only, `O_NONBLOCK`, size caps).
fn decode_file(path: &std::path::Path, side: u32) -> Option<IconBits> {
    let image = scootui::icon::image::load(path).ok()?;
    let mut pixels = vec![0u8; side as usize * side as usize * 4];
    image.scale_into(side, &mut pixels);
    Some(IconBits { side, pixels })
}

/// Decodes what the sender gave: `image-data` is premultiplied and fitted
/// into the decoded square, a path reads through [`decode_file`]. A theme
/// name is [`art`]'s to look up first (`None` here). Never fails loudly:
/// a refused image is a tile, not an error.
fn decode_icon(icon: &crate::model::store::Icon, side: u32) -> Option<IconBits> {
    match icon {
        crate::model::store::Icon::None => None,
        crate::model::store::Icon::Name(_) => None,
        crate::model::store::Icon::Path(path) => decode_file(std::path::Path::new(path), side),
        crate::model::store::Icon::Data(image) => {
            let side_px = side;
            let side = side as usize;
            let src_w = image.width as usize;
            let src_h = image.height as usize;
            if src_w == 0 || src_h == 0 || src_w > 4096 || src_h > 4096 {
                return None;
            }
            if image.pixels.len() < src_w * src_h * 4 {
                return None;
            }
            // Straight RGBA into premultiplied BGRA (the sample filter
            // reads premultiplied rows).
            let mut rgba = vec![0u8; src_w * src_h * 4];
            for (dst, src) in rgba
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(image.pixels.as_chunks::<4>().0.iter())
            {
                let a = u32::from(src[3]);
                dst[0] = ((u32::from(src[2]) * a + 127) / 255).min(255) as u8;
                dst[1] = ((u32::from(src[1]) * a + 127) / 255).min(255) as u8;
                dst[2] = ((u32::from(src[0]) * a + 127) / 255).min(255) as u8;
                dst[3] = a.min(255) as u8;
            }
            let mut pixels = vec![0u8; side * side * 4];
            scootui::icon::sample::scale_into(&rgba, src_w, src_h, side_px, &mut pixels);
            Some(IconBits {
                side: side_px,
                pixels,
            })
        }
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
empty_dispatch!(ExtIdleNotifierV1);

impl Dispatch<XdgActivationTokenV1, ()> for App {
    fn event(
        app: &mut App,
        _: &XdgActivationTokenV1,
        event: <XdgActivationTokenV1 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        if let xdg_activation_token_v1::Event::Done { token } = event {
            app.token_done = Some(token);
        }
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
                    app.scales.bound(output.clone());
                    app.outputs.push((name, output, String::new()));
                    app.refresh_due = true;
                }
                "wl_seat" => {
                    app.seat_proxy = Some(registry.bind(name, 7.min(version), qh, ()));
                    // A seat that appears after connect arms the idle
                    // pause too (a no-op when already armed).
                    app.arm_idle(qh);
                }
                "zwlr_layer_shell_v1" => {
                    app.layer_shell = Some(registry.bind(name, 4.min(version), qh, ()));
                }
                "xdg_activation_v1" => {
                    app.activation = Some(registry.bind(name, 1.min(version), qh, ()));
                }
                "wp_viewporter" => {
                    app.viewporter = Some(registry.bind(name, 1.min(version), qh, ()));
                }
                "wp_fractional_scale_manager_v1" => {
                    app.fractional = Some(registry.bind(name, 1.min(version), qh, ()));
                }
                "ext_idle_notifier_v1" => {
                    if version >= 2 {
                        app.idle_notifier = Some(registry.bind(name, 2, qh, ()));
                        app.arm_idle(qh);
                    } else if !app.idle_warned {
                        app.idle_warned = true;
                        warn(format_args!(
                            "scootnotify: the compositor's idle notifier is v1: expiry never pauses for idle"
                        ));
                    }
                }
                _ => {}
            },
            wl_registry::Event::GlobalRemove { name } => {
                // An output going away: the stack moves (a null output
                // follows the compositor; a named one falls back), and
                // with zero outputs the cards wait.
                let gone: Vec<wl_output::WlOutput> = app
                    .outputs
                    .iter()
                    .filter(|(global, _, _)| *global == name)
                    .map(|(_, output, _)| output.clone())
                    .collect();
                app.outputs.retain(|(global, _, _)| *global != name);
                for output in &gone {
                    app.scales.remove(output);
                }
                app.rescale_to_outputs();
                app.refresh_due = true;
                if app.outputs.is_empty() && app.live.is_some() {
                    app.destroy_live();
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
        match event {
            // The v4 name: what `output = "NAME"` pins.
            wl_output::Event::Name { name } => {
                if let Some(slot) = app.outputs.iter_mut().find(|(_, proxy, _)| proxy == output) {
                    slot.2 = name;
                }
            }
            // The integer scale: the fallback under the surface's own.
            wl_output::Event::Scale { factor } => {
                app.scales.set_scale(output, factor);
                app.rescale_to_outputs();
            }
            _ => {}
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
        if let wl_seat::Event::Capabilities { capabilities } = event
            && let WEnum::Value(caps) = capabilities
        {
            use wl_seat::Capability;
            let Some(seat) = app.seat_proxy.as_ref() else {
                return;
            };
            if caps.contains(Capability::Pointer) && app.pointer.is_none() {
                app.pointer = Some(seat.get_pointer(qh, ()));
            }
            if caps.contains(Capability::Touch) {
                if app.touch.is_none() {
                    app.touch = Some(seat.get_touch(qh, ()));
                }
                app.set_touch_capable(true);
            } else {
                if let Some(touch) = app.touch.take()
                    && touch.version() >= 3
                {
                    touch.release();
                }
                app.set_touch_capable(false);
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
                let ours = app
                    .live
                    .as_ref()
                    .is_some_and(|live| live.surface() == &surface);
                app.pointer_enter(ours, surface_x, surface_y);
            }
            wl_pointer::Event::Leave { .. } => app.pointer_left(),
            wl_pointer::Event::Motion {
                time,
                surface_x,
                surface_y,
                ..
            } => app.pointer_motion(surface_x, surface_y, time),
            wl_pointer::Event::Button {
                button,
                state,
                serial,
                time,
                ..
            } => match state {
                WEnum::Value(wl_pointer::ButtonState::Pressed) => {
                    app.pointer_pressed(button, serial, time)
                }
                WEnum::Value(wl_pointer::ButtonState::Released) => {
                    app.pointer_released(button, time)
                }
                _ => {}
            },
            _ => {}
        }
    }
}

impl Dispatch<wl_touch::WlTouch, ()> for App {
    fn event(
        app: &mut App,
        _: &wl_touch::WlTouch,
        event: wl_touch::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        match event {
            wl_touch::Event::Down {
                surface,
                serial,
                time,
                x,
                y,
                id,
                ..
            } => {
                let ours = app
                    .live
                    .as_ref()
                    .is_some_and(|live| live.surface() == &surface);
                app.touch_down(ours, id, serial, x, y, time);
            }
            wl_touch::Event::Motion { time, id, x, y, .. } => app.touch_motion(id, x, y, time),
            wl_touch::Event::Up { time, id, .. } => app.touch_up(id, time),
            wl_touch::Event::Cancel => app.touch_cancel(),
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
            // A skipped draw retries on the next release. Any other
            // release frees its slot and nothing more: dirtying here
            // would redraw every commit's release into the next commit
            // at full CPU.
            if app.draw_skipped {
                app.dirty = true;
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
        qh: &QueueHandle<App>,
    ) {
        // Stale configures for a destroyed surface are dropped by the
        // role comparison, as the surfaces contract asks.
        let live = app.live.as_ref().is_some_and(|live| live.role() == role);
        match event {
            zwlr_layer_surface_v1::Event::Configure {
                serial,
                width,
                height,
            } => {
                if !live {
                    return;
                }
                // Every configure is acked at receipt, exactly once: the
                // compositor treats a second ack as a protocol error.
                if let Some(live) = app.live.as_ref() {
                    live.ack(serial);
                }
                match app.demand.configure(serial, width, height) {
                    Effect::Ack(_) | Effect::None | Effect::Create => {}
                    Effect::Destroy | Effect::DestroyAndGiveUp | Effect::DestroyAndRetry => {
                        app.destroy_live();
                        app.refresh_due = true;
                    }
                }
                app.configured_size = Some(Size { width, height });
                app.dirty = true;
            }
            zwlr_layer_surface_v1::Event::Closed => {
                if !live {
                    return;
                }
                // A fresh start, not a retry: `hide` forgets the closed
                // surface, so the next refresh shows again while cards
                // remain (a compositor that closes in a loop paces this
                // at its own event rate, like every other client it
                // closes). The panel exits here instead; the daemon
                // runs until killed, so it re-shows.
                app.refresh_due = true;
                match app.demand.closed() {
                    Effect::DestroyAndRetry | Effect::DestroyAndGiveUp | Effect::Destroy => {
                        app.hide();
                    }
                    Effect::Ack(_) | Effect::None | Effect::Create => {}
                }
                let _ = qh;
            }
            _ => {}
        }
    }
}

/// What a `wl_surface.frame` callback carries: the cards its commit first
/// showed, and whether it also paces the animation.
pub struct Tick {
    cards: Vec<u32>,
    animation: bool,
}

impl Dispatch<wl_callback::WlCallback, Tick> for App {
    fn event(
        app: &mut App,
        _: &wl_callback::WlCallback,
        event: wl_callback::Event,
        tick: &Tick,
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        // The commit was shown: draw the next animated frame, if cards
        // are still moving (and none otherwise: nothing more is asked).
        if let wl_callback::Event::Done { .. } = event
            && tick.animation
        {
            app.frame_pending = false;
            if app.motion.active() {
                app.dirty = true;
            }
        }
        // The commit's cards are on screen: their clocks start now (a
        // card that left meanwhile presents to nothing — the daemon's
        // call is a no-op for unknown ids).
        if let wl_callback::Event::Done { .. } = event {
            let shown: Vec<u32> = tick.cards.clone();
            app.unpresented.retain(|id| !shown.contains(id));
            app.presented.extend(shown.iter().copied());
            if !shown.is_empty() {
                app.pending.push(Event::Presented(shown));
            }
        }
    }
}

impl Dispatch<ExtIdleNotificationV1, ()> for App {
    fn event(
        app: &mut App,
        _: &ExtIdleNotificationV1,
        event: <ExtIdleNotificationV1 as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<App>,
    ) {
        match event {
            <ExtIdleNotificationV1 as Proxy>::Event::Idled => {
                app.pending.push(Event::Idle(true));
            }
            <ExtIdleNotificationV1 as Proxy>::Event::Resumed => {
                app.pending.push(Event::Idle(false));
            }
            _ => {}
        }
    }
}

pub(crate) mod art;
mod region;
mod scale;
pub mod view;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod text_tests;
