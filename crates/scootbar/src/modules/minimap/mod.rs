//! The minimap module: the current workspace's columns as small blocks in
//! a capsule, each as wide as its column, the focused one in the accent,
//! the part of the strip on screen outlined. scoot's answer to "where am I
//! on an infinite strip", always visible and tiny.
//!
//! ## Where the strip comes from
//!
//! No standard Wayland protocol carries a scrolling layout's columns, so
//! the module subscribes to scoot's own `columns` event on its control
//! socket (`$SCOOT_SOCKET`, else `scoot.sock` in `$XDG_RUNTIME_DIR`): one
//! connection, opened at start-up and held, its fd polled like any other
//! module source. scoot sends every output's snapshot right after the
//! subscription and then one per output whenever its strip changes,
//! coalesced to at most one per frame tick; nothing here polls or ticks, so
//! an idle bar wakes for nothing. Each bar draws the snapshot of its own
//! output, by `wl_output.name`, which scoot's snapshots carry.
//!
//! Without scoot (another compositor, or no socket), the module is
//! unavailable: it says why on stderr and takes no space. An older scoot
//! that knows no `columns` kind refuses the subscription; the module says
//! so once and shows nothing.
//!
//! **A dropped subscription reconnects.** scoot drops a subscriber that
//! stops reading (a bar stopped under a debugger while windows churn), and
//! the strips the module holds are then stale, as are the window ids a
//! click would send. So a close clears every strip at once (the module
//! takes no space), and the module subscribes again for a fresh baseline:
//! at once when the connection that closed had delivered a snapshot,
//! otherwise (or when that attempt fails) after a backoff of
//! [`RETRY_FIRST`], doubling to [`RETRY_MAX`], on a one-shot `timerfd` that
//! is polled only while it is armed. A connected module polls the socket
//! alone, so an idle bar still wakes for nothing; a refusal is final.
//!
//! ## Drawing
//!
//! Blocks and hit tests share one [`layout::Plan`]. The capsule is as tall
//! as the workspaces pill (its `pill-inset`, unless `[minimap] pill-inset`
//! says otherwise) and `max-width` wide; it is drawn only when the module's
//! revision moves (a snapshot that differs from the last), never per frame.
//! Each block takes its app's color (`app-colors`, on by default: the
//! shared app color of the column's focused window, from the `app_id`
//! scoot's protocol-15 events carry), opaque on the focused block and at
//! [`UNFOCUSED_APP_ALPHA`] on the others; a column with no `app_id` (or an
//! older scoot, or `app-colors = false`) falls back to the plain colors:
//! unfocused blocks are the foreground at the state ladder's `pressed`
//! step, blended over whatever the bar drew (a gradient, a translucent
//! fill); the focused block is opaque `active-color` (which also wins over
//! the app color when set); the viewport outline and the
//! overflow dots are `dim`. An empty workspace (with `show-empty`) keeps
//! the capsule's width but draws nothing in it, so the bar does not shift
//! as its first window opens or its last one closes. A column stacking
//! several windows is split into that many segments (up to
//! [`MAX_SEGMENTS`]) with `stack`.
//!
//! **A notification's source column is marked.** scootnotify sends a
//! `highlight-window` control request while a card is hovered, or a row in
//! its notification center is focused: the source window and the card's
//! app hue. The block whose column's focused window is that window fills
//! at full strength in the card's hue (the column's own app color when the
//! request names none), and with `app-colors = false` in the accent. The
//! exception is the focused column: it keeps its own fill (the configured
//! `active-color`, else its app color, else the accent), because focus is
//! the primary cue and the mark is for what is not focused. A source on
//! another workspace is not in this output's snapshot, so nothing is
//! marked there; another output's minimap has its own snapshot and marks
//! at once. Clearing the request clears the mark. It changes the module's
//! revision, so the bar redraws once and never per frame.
//!
//! ## Input
//!
//! A click on a block focuses that column, scroll moves focus a column
//! left or right: module actions (`focus N`, `previous`, `next`) that send
//! `focus_window_id` with the column's focused window to scoot, on a
//! fresh connection the way `{ scoot = "quit" }` does, whatever the strip
//! says is focused (the strip's focus is not the keyboard's: the bar's
//! output may not be focused, or a floating window may hold the keyboard).
//! The strip's own event then redraws the minimap; nothing is drawn ahead
//! of it.

use std::cell::Cell;
use std::fmt::Write as _;
use std::io;
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rustix::event::PollFlags;
use rustix::net::{AddressFamily, SocketAddrUnix, SocketFlags, SocketType, connect, socket_with};

use super::{
    ActionSpec, ArgKind, CustomDraw, Init, Input, InvokeError, Measure, Module, OutputView,
    Sources, Update, View,
};
use crate::action::{Action, ModuleAction, Trigger};
use crate::color::Color;
use crate::density::Scale;
use crate::print::warn;
use crate::region::Rect;
use crate::render::device;
use crate::theme::StateColors;
use scootui::app_color::Palette;

pub mod layout;
mod timer;
pub mod wire;

#[cfg(test)]
mod tests;

use layout::{Metrics, Plan};
use wire::{Line, Strip};

/// The id the layout lists name it by.
pub const ID: &str = "minimap";

/// The actions a binding may name: `focus N` (the Nth block, 1 first),
/// `previous` and `next` (a column left or right of the focused one).
pub const ACTIONS: &[ActionSpec] = &[
    ActionSpec {
        name: "focus",
        arg: ArgKind::Required,
    },
    ActionSpec {
        name: "previous",
        arg: ArgKind::None,
    },
    ActionSpec {
        name: "next",
        arg: ArgKind::None,
    },
];

/// The capsule's width when the config names none, logical pixels: about
/// 1.6 bar heights at the shipped looks' 36.
pub const DEFAULT_MAX_WIDTH: u32 = 56;
/// The narrowest and widest `max-width`.
pub const MIN_MAX_WIDTH: u32 = 16;
pub const MAX_MAX_WIDTH: u32 = 512;
/// The capsule's inset from the bar's top and bottom when neither
/// `[minimap]` nor `[workspaces]` names one: the workspaces pill's default.
#[cfg_attr(feature = "workspaces", allow(dead_code))]
pub const DEFAULT_INSET: u32 = 6;
/// The most segments a stacked column is split into.
pub const MAX_SEGMENTS: u32 = 4;

/// Outputs remembered at most. scoot has at most 8; replugs reuse their
/// name's slot, and past the bound the least recently updated is replaced.
const MAX_OUTPUTS: usize = 16;

/// The longest line read from scoot. A snapshot is about 60 bytes a column,
/// so this is past a thousand columns; a longer line is a broken peer, and
/// the connection is dropped rather than buffered without bound.
const MAX_LINE: usize = 64 * 1024;

/// The first reconnect delay after a connection that never worked (or a
/// failed reconnect), doubling up to [`RETRY_MAX`].
pub const RETRY_FIRST: Duration = Duration::from_secs(1);
pub const RETRY_MAX: Duration = Duration::from_secs(60);

/// An unfocused block's app color strength over the bar, out of 255: the
/// app reads at a glance, the focused block (opaque) still stands out.
pub const UNFOCUSED_APP_ALPHA: u8 = 128;

/// What the module asks scoot on connecting.
const SUBSCRIBE: &[u8] = b"{\"type\":\"subscribe\",\"events\":[\"columns\"]}\n";

/// The module's options (`[minimap]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// The capsule's width, logical pixels.
    pub max_width: u32,
    /// Whether an empty workspace keeps the capsule's room, drawn empty
    /// (true), or hides the module (false).
    pub show_empty: bool,
    /// Whether a column stacking several windows is drawn in segments.
    pub stack: bool,
    /// The focused block's fill, `None` for the `accent` token.
    pub active_color: Option<Color>,
    /// The capsule's inset from the bar's top and bottom; `None` follows
    /// the workspaces pill's.
    pub inset: Option<u32>,
    /// Whether each block takes its app's color (`app-colors`, on by
    /// default): the shared app color of the column's focused window.
    pub app_colors: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            max_width: DEFAULT_MAX_WIDTH,
            show_empty: true,
            stack: true,
            active_color: None,
            inset: None,
            app_colors: true,
        }
    }
}

pub fn init(settings: &super::Settings) -> Init {
    let Some(path) = crate::scoot::socket_path() else {
        return Init::Unavailable(
            "needs scoot's control socket: neither SCOOT_SOCKET nor XDG_RUNTIME_DIR is set".into(),
        );
    };
    let stream = match subscribe(&path) {
        Ok(stream) => stream,
        Err(error) => {
            return Init::Unavailable(format!(
                "cannot subscribe to scoot's columns at {}: {error}",
                path.display()
            ));
        }
    };
    Init::Available(Box::new(Minimap::new(settings, Some(stream), Some(path))))
}

/// Tests only: the module over a socket pair as if `init` had subscribed,
/// for the contract test on a machine with no scoot. The peer (scoot's
/// end) is held open by the module and never written, so the connection
/// stays live through every fake event the contract hands it.
#[cfg(test)]
pub fn stand_in(settings: &super::Settings) -> Box<dyn Module> {
    let (stream, peer) = UnixStream::pair().expect("a socket pair");
    stream.set_nonblocking(true).expect("non-blocking");
    let mut module = Minimap::new(settings, Some(stream), None);
    module.peer = Some(peer);
    Box::new(module)
}

/// Connects to scoot at `path` without blocking and sends the
/// subscription. The request is one short line on a fresh connection, so
/// it fits the socket buffer whole; anything less is an error.
fn subscribe(path: &Path) -> io::Result<UnixStream> {
    let address = SocketAddrUnix::new(path)?;
    let fd = socket_with(
        AddressFamily::UNIX,
        SocketType::STREAM,
        SocketFlags::CLOEXEC | SocketFlags::NONBLOCK,
        None,
    )?;
    connect(&fd, &address)?;
    let sent = rustix::io::write(&fd, SUBSCRIBE)?;
    if sent != SUBSCRIBE.len() {
        return Err(io::Error::new(
            io::ErrorKind::WriteZero,
            "the subscription did not fit the socket",
        ));
    }
    Ok(UnixStream::from(fd))
}

/// One output's last snapshot.
#[derive(Debug, Default)]
struct Entry {
    name: String,
    strip: Strip,
    /// When it was last updated, for replacing the stalest past the bound.
    stamp: u64,
}

pub struct Minimap {
    /// The subscribed connection, `None` once scoot closed it or refused.
    stream: Option<UnixStream>,
    /// Bytes read and not yet split into lines: `buf[..filled]`.
    buf: Box<[u8]>,
    filled: usize,
    outputs: Vec<Entry>,
    /// What [`wire::parse`] fills, reused.
    scratch: Strip,
    name: String,
    message: String,
    /// Bumped per snapshot, for [`Entry::stamp`].
    clock: u64,
    /// Where focus requests go; `None` in tests with no scoot.
    socket: Option<PathBuf>,
    /// The focus request line, rebuilt in place per click.
    request: String,
    max_width: u32,
    show_empty: bool,
    stack: bool,
    active_color: Option<Color>,
    inset: u32,
    app_colors: bool,
    /// The source window the bar was told to mark (a hovered card's, or a
    /// focused center row's), and the card's app hue in degrees: drawn at
    /// full strength on the column whose focused window it is. `None`
    /// marks nothing.
    highlight: Option<(u64, Option<u32>)>,
    /// The app colors on the bar's background and foreground, built on the
    /// first draw that needs them and again only when the theme moves:
    /// a draw reads a column's color as a table index.
    palette: Cell<Option<(Color, Color, Palette)>>,
    /// The reconnect timer, made on first need; polled only while `armed`.
    retry: Option<timer::Timer>,
    armed: bool,
    /// The next reconnect delay.
    backoff: Duration,
    /// Whether the current connection has delivered a snapshot: a close
    /// then reconnects at once, and the backoff starts over.
    live: bool,
    /// When the last immediate reconnect happened: a peer that delivers
    /// and closes over and over gets one a [`RETRY_FIRST`], never a spin.
    reconnected: Option<Instant>,
    /// Tests only: the stand-in's other end, held open.
    #[cfg(test)]
    peer: Option<UnixStream>,
}

impl Minimap {
    fn new(
        settings: &super::Settings,
        stream: Option<UnixStream>,
        socket: Option<PathBuf>,
    ) -> Self {
        let own = &settings.minimap;
        #[cfg(feature = "workspaces")]
        let pill_inset = settings.workspaces.pill.inset;
        #[cfg(not(feature = "workspaces"))]
        let pill_inset = DEFAULT_INSET;
        Self {
            stream,
            buf: vec![0; MAX_LINE].into_boxed_slice(),
            filled: 0,
            outputs: Vec::with_capacity(MAX_OUTPUTS),
            scratch: Strip::default(),
            name: String::with_capacity(wire::MAX_NAME),
            message: String::new(),
            clock: 0,
            socket,
            request: String::with_capacity(64),
            max_width: own.max_width.clamp(MIN_MAX_WIDTH, MAX_MAX_WIDTH),
            show_empty: own.show_empty,
            stack: own.stack,
            active_color: own.active_color,
            inset: own.inset.unwrap_or(pill_inset),
            app_colors: own.app_colors,
            highlight: None,
            palette: Cell::new(None),
            retry: None,
            armed: false,
            backoff: RETRY_FIRST,
            live: false,
            reconnected: None,
            #[cfg(test)]
            peer: None,
        }
    }

    /// The snapshot for `output`, by name.
    fn strip_on(&self, output: &OutputView<'_>) -> Option<&Strip> {
        let name = output.name?;
        self.outputs
            .iter()
            .find(|entry| entry.name == name)
            .map(|entry| &entry.strip)
    }

    /// Whether the module takes room on `output`: a snapshot with columns,
    /// or an empty one with `show-empty`.
    fn shown_on(&self, output: &OutputView<'_>) -> Option<&Strip> {
        self.strip_on(output)
            .filter(|strip| self.show_empty || !strip.columns.is_empty())
    }

    /// Takes the parsed snapshot for the parsed name: whether it differs
    /// from what that output showed. Swapped in, never copied, so the
    /// scratch keeps the old buffers for the next line.
    fn store(&mut self) -> bool {
        self.clock = self.clock.wrapping_add(1);
        if let Some(entry) = self.outputs.iter_mut().find(|e| e.name == self.name) {
            entry.stamp = self.clock;
            if entry.strip == self.scratch {
                return false;
            }
            std::mem::swap(&mut entry.strip, &mut self.scratch);
            return true;
        }
        if self.outputs.len() < MAX_OUTPUTS {
            self.outputs.push(Entry {
                name: self.name.clone(),
                strip: std::mem::take(&mut self.scratch),
                stamp: self.clock,
            });
            return true;
        }
        // Past the bound: the stalest slot is reused, buffers and all.
        if let Some(entry) = self.outputs.iter_mut().min_by_key(|e| e.stamp) {
            entry.name.clear();
            entry.name.push_str(&self.name);
            entry.stamp = self.clock;
            std::mem::swap(&mut entry.strip, &mut self.scratch);
        }
        true
    }

    /// Splits `buf[..filled]` into lines and takes each: whether any
    /// output's snapshot changed. A trailing partial line is kept for the
    /// next read.
    fn take_lines(&mut self) -> bool {
        let mut changed = false;
        let mut start = 0;
        while let Some(end) = self.buf[start..self.filled]
            .iter()
            .position(|&b| b == b'\n')
            .map(|at| start + at)
        {
            let line = &self.buf[start..end];
            start = end + 1;
            if line.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            match wire::parse(line, &mut self.scratch, &mut self.name, &mut self.message) {
                Ok(Line::Columns) => {
                    self.live = true;
                    self.backoff = RETRY_FIRST;
                    changed |= self.store();
                }
                Ok(Line::Error) => {
                    warn(format_args!(
                        "minimap: scoot refused the columns subscription ({}); \
                         the minimap needs a scoot with the columns event",
                        self.message
                    ));
                    // Final: a refusal is not retried.
                    self.stream = None;
                    self.filled = 0;
                    return self.forget() || changed;
                }
                Ok(Line::Subscribed | Line::Other) => {}
                // One bad line is skipped, not the connection: the next
                // snapshot is whole again.
                Err(error) => warn(format_args!("minimap: skipped a line from scoot: {error}")),
            }
        }
        self.buf.copy_within(start..self.filled, 0);
        self.filled -= start;
        changed
    }

    /// Forgets every strip and the source mark: whether any was shown or
    /// marked. A reconnected scoot may reuse a window id for another
    /// window, so the id kept for the mark goes with the strip that
    /// matched it.
    fn forget(&mut self) -> bool {
        let had = !self.outputs.is_empty();
        let marked = self.highlight.take().is_some();
        self.outputs.clear();
        had || marked
    }

    /// Drops the connection and every strip it delivered (stale from here
    /// on), then subscribes again: at once if this connection worked, else
    /// after the backoff. Whether a strip was shown.
    fn close(&mut self, why: &str) -> bool {
        if self.stream.take().is_some() {
            warn(format_args!("minimap: {why}; subscribing again"));
        }
        self.filled = 0;
        let had = self.forget();
        let worked = std::mem::take(&mut self.live);
        let now = Instant::now();
        let recent = self
            .reconnected
            .is_some_and(|at| now.duration_since(at) < RETRY_FIRST);
        if worked && !recent {
            self.reconnected = Some(now);
        }
        if !worked || recent || !self.reconnect() {
            self.schedule();
        }
        had
    }

    /// Subscribes again now: whether it connected.
    fn reconnect(&mut self) -> bool {
        let Some(path) = self.socket.as_deref() else {
            return false;
        };
        match subscribe(path) {
            Ok(stream) => {
                self.stream = Some(stream);
                self.armed = false;
                true
            }
            Err(_) => false,
        }
    }

    /// Arms the reconnect timer for the current backoff and doubles it. No
    /// socket (a test's module) or no timer: nothing more is tried.
    fn schedule(&mut self) {
        if self.socket.is_none() {
            return;
        }
        if self.retry.is_none() {
            match timer::Timer::new() {
                Ok(timer) => self.retry = Some(timer),
                Err(error) => {
                    warn(format_args!(
                        "minimap: no reconnect timer ({error}); the minimap stays empty"
                    ));
                    return;
                }
            }
        }
        if let Some(timer) = &self.retry
            && timer.arm(self.backoff).is_ok()
        {
            self.armed = true;
            self.backoff = self.backoff.saturating_mul(2).min(RETRY_MAX);
        }
    }

    /// The device lengths for a capsule `width` wide and `rows` tall.
    fn metrics(&self, scale: Scale, width: u32) -> (Metrics, u32) {
        let pad = device(3, scale).max(1);
        let gap = device(2, scale).max(1);
        let min_block = device(3, scale).max(2);
        (
            Metrics {
                inner: width.saturating_sub(2 * pad),
                gap,
                min_block,
                hint: min_block.saturating_add(gap),
            },
            pad,
        )
    }

    /// The capsule's rows on a bar `height` tall whose text line is `line`
    /// tall, as the workspaces pill computes its own.
    fn rows(&self, height: u32, line: u32, scale: Scale) -> (u32, u32) {
        let room = height.saturating_sub(line) / 2;
        let inset = device(self.inset, scale).min(room);
        (inset, height.saturating_sub(inset))
    }

    /// The plan for `strip` in a capsule `width` device pixels wide.
    fn plan(&self, strip: &Strip, scale: Scale, width: u32) -> (Plan, u32) {
        let (metrics, pad) = self.metrics(scale, width);
        (
            layout::plan(
                &strip.columns,
                strip.focused,
                strip.view_x,
                strip.view_width,
                strip.truncated,
                metrics,
            ),
            pad,
        )
    }

    /// The column the module action `action` means on `strip`, `steps`
    /// times for a scroll.
    fn target(strip: &Strip, action: &ModuleAction, steps: u32) -> Result<usize, InvokeError> {
        let count = strip.columns.len();
        let steps = usize::try_from(steps).unwrap_or(usize::MAX);
        match (&*action.name, action.arg) {
            ("focus", Some(n)) => usize::try_from(n)
                .ok()
                .and_then(|n| n.checked_sub(1))
                .filter(|&index| index < count)
                .ok_or(InvokeError::Refused("no such column on this output")),
            ("focus", None) => Err(InvokeError::NeedsArg),
            ("previous" | "next", Some(_)) => Err(InvokeError::NoArg),
            ("previous", None) => strip
                .focused
                .map(|f| f.saturating_sub(steps))
                .ok_or(InvokeError::Refused("no columns on this output")),
            ("next", None) => strip
                .focused
                .map(|f| f.saturating_add(steps).min(count.saturating_sub(1)))
                .ok_or(InvokeError::Refused("no columns on this output")),
            _ => Err(InvokeError::Unknown),
        }
    }
}

impl Module for Minimap {
    /// The socket while connected, else the reconnect timer while armed:
    /// never both, so the one source is whichever is there.
    fn sources<'fd>(&'fd self, sources: &mut Sources<'_, 'fd>) {
        if let Some(stream) = &self.stream {
            sources.add(stream.as_fd(), PollFlags::IN);
        } else if let Some(timer) = self.retry.as_ref().filter(|_| self.armed) {
            sources.add(timer.as_fd(), PollFlags::IN);
        }
    }

    fn on_ready(&mut self, _source: usize, events: PollFlags) -> Update {
        let mut changed = false;
        if self.stream.is_none() {
            let fired = self.retry.as_ref().is_some_and(timer::Timer::fired);
            if self.armed && fired {
                self.armed = false;
                if !self.reconnect() {
                    self.schedule();
                }
            }
            return Update::Unchanged;
        }
        while let Some(stream) = &self.stream {
            if self.filled == self.buf.len() {
                changed |= self.close("a line from scoot past 64 KiB; dropped the subscription");
                break;
            }
            match rustix::io::read(stream, &mut self.buf[self.filled..]) {
                Ok(0) => {
                    changed |= self.take_lines();
                    // A refusal in the last lines already ended it.
                    if self.stream.is_some() {
                        changed |= self.close("scoot closed the columns subscription");
                    }
                    break;
                }
                Ok(read) => {
                    self.filled += read;
                    changed |= self.take_lines();
                }
                Err(rustix::io::Errno::AGAIN) => break,
                Err(rustix::io::Errno::INTR) => {}
                Err(error) => {
                    changed |= self.close(&format!("reading scoot's columns: {error}"));
                    break;
                }
            }
        }
        // `POLLHUP`/`POLLERR` with nothing left to read: the read above
        // saw end of file or the error; a stray flag on a live socket
        // changes nothing.
        let _ = events;
        if changed {
            Update::Changed
        } else {
            Update::Unchanged
        }
    }

    /// No text: the capsule is drawn by [`Module::custom_draw`] and sized
    /// by [`Module::span_extra`].
    fn view(&self, _output: &OutputView<'_>, _view: &mut View) {}

    fn span_extra(&self, measure: &Measure<'_>) -> u32 {
        if self.shown_on(&measure.output).is_none() {
            return 0;
        }
        device(self.max_width, measure.scale)
    }

    fn custom_draw(&self, ctx: &mut CustomDraw<'_, '_>) -> bool {
        let Some(strip) = self.shown_on(&ctx.output) else {
            return false;
        };
        let width = device(self.max_width, ctx.scale);
        let metrics = ctx.text.metrics(ctx.em);
        let line = (metrics.ascent - metrics.descent).ceil().max(0.0) as u32;
        let (top, bottom) = self.rows(ctx.canvas.height(), line, ctx.scale);
        let height = bottom.saturating_sub(top);
        let x0 = ctx.span.x.saturating_add(ctx.padding);
        if height == 0 || width == 0 {
            return true;
        }
        let (plan, pad) = self.plan(strip, ctx.scale, width);
        let theme = ctx.theme;
        let ladder = theme
            .state
            .unwrap_or_else(|| StateColors::ladder(theme.foreground));
        let radius = device(5, ctx.scale).min(height / 2);
        let inner_radius = radius.saturating_sub(pad).max(1);
        let inner_x = x0.saturating_add(pad);
        let inner_top = top.saturating_add(pad);
        let inner_height = height.saturating_sub(2 * pad);
        let (from, to) = plan.viewport;
        let outline = Rect {
            x: x0.saturating_add(from),
            y: top,
            width: to.saturating_sub(from).saturating_add(2 * pad).min(width),
            height,
        };
        // An empty workspace outlines nothing: its capsule keeps the room
        // (so the bar does not shift) and draws nothing in it.
        if !strip.columns.is_empty() {
            let line_color = if ctx.hovered { theme.hover } else { theme.dim };
            ctx.canvas.stroke_rounded(
                outline,
                radius,
                device(1, ctx.scale).max(1),
                line_color,
                255,
            );
        }
        let segment_gap = device(1, ctx.scale).max(1);
        let palette = self
            .app_colors
            .then(|| self.palette_for(theme.background, theme.foreground));
        for block in plan.blocks() {
            let Some(column) = strip.columns.get(block.column) else {
                continue;
            };
            let focused = strip.focused == Some(block.column);
            let mark = self
                .highlight
                .filter(|(window, _)| *window == column.window);
            let app = palette
                .zip(column.hue)
                .map(|(palette, hue)| palette.of_hue(hue).fill);
            // Focus first: the mark lights another column, and a focused
            // column keeps its own fill (the configured active color, then
            // its app, then the accent) even when a card names it.
            let (color, alpha) = match (focused, mark, app) {
                (true, _, _) if self.active_color.is_some() => {
                    (self.active_color.unwrap_or(theme.accent), 255)
                }
                (true, _, Some(app)) => (app, 255),
                (true, _, None) => (theme.accent, 255),
                (false, Some(_), _) if !self.app_colors => (theme.accent, 255),
                (false, Some((_, hue)), _) => (
                    hue.and_then(|hue| palette.map(|palette| palette.of_hue(hue).fill))
                        .or(app)
                        .unwrap_or(theme.accent),
                    255,
                ),
                (false, _, Some(app)) => (app, UNFOCUSED_APP_ALPHA),
                (false, _, None) => (ladder.pressed.color, ladder.pressed.alpha),
            };
            let x = inner_x.saturating_add(block.x);
            let segments = if self.stack {
                column.windows.clamp(1, MAX_SEGMENTS)
            } else {
                1
            };
            // As many segments as fit two pixels tall each.
            let segments = segments
                .min((inner_height + segment_gap) / (2 + segment_gap))
                .max(1);
            let gaps = segment_gap * (segments - 1);
            let each = inner_height.saturating_sub(gaps) / segments;
            let mut y = inner_top;
            for index in 0..segments {
                let rows = if index + 1 == segments {
                    inner_top + inner_height - y
                } else {
                    each
                };
                ctx.canvas.fill_rounded_gradient(
                    Rect {
                        x,
                        y,
                        width: block.width,
                        height: rows,
                    },
                    inner_radius,
                    color,
                    color,
                    alpha,
                );
                y = y.saturating_add(rows + segment_gap);
            }
        }
        // A dot at each clipped side: more columns that way.
        let dot = (device(3, ctx.scale).max(2)).min(inner_height);
        let middle = inner_top + inner_height.saturating_sub(dot) / 2;
        let mut draw_dot = |x: u32| {
            ctx.canvas.fill_rounded_gradient(
                Rect {
                    x,
                    y: middle,
                    width: dot,
                    height: dot,
                },
                dot / 2,
                theme.dim,
                theme.dim,
                255,
            );
        };
        if plan.more_left {
            draw_dot(inner_x);
        }
        if plan.more_right {
            let inner_width = width.saturating_sub(2 * pad);
            draw_dot(inner_x.saturating_add(inner_width.saturating_sub(dot)));
        }
        true
    }

    fn handles_input(&self) -> bool {
        true
    }

    fn tints_on_hover(&self) -> bool {
        false
    }

    fn on_input(&self, input: &Input<'_>) -> Option<Action> {
        match input.trigger {
            Trigger::ScrollUp => return Some(Action::Module(ModuleAction::new("previous", None))),
            Trigger::ScrollDown => return Some(Action::Module(ModuleAction::new("next", None))),
            Trigger::Click => {}
            Trigger::RightClick | Trigger::MiddleClick => return None,
        }
        let at = input.at;
        let strip = self.strip_on(&at.output)?;
        let width = device(self.max_width, at.scale);
        let (plan, pad) = self.plan(strip, at.scale, width);
        let inner = at.x.checked_sub(at.padding.saturating_add(pad))?;
        let column = plan.hit(inner)?;
        let position = i32::try_from(column + 1).ok()?;
        Some(Action::Module(ModuleAction::new("focus", Some(position))))
    }

    fn invoke(
        &mut self,
        output: &OutputView<'_>,
        action: &ModuleAction,
        steps: u32,
    ) -> Result<Update, InvokeError> {
        let strip = self
            .strip_on(output)
            .ok_or(InvokeError::Refused("no columns known for this output"))?;
        let index = Self::target(strip, action, steps)?;
        let Some(column) = strip.columns.get(index).copied() else {
            return Err(InvokeError::Refused("no such column on this output"));
        };
        let Some(socket) = self.socket.as_deref() else {
            return Err(InvokeError::Refused("scoot's socket is unknown"));
        };
        self.request.clear();
        let _ = writeln!(
            self.request,
            "{{\"type\":\"action\",\"action\":\"focus_window_id\",\"id\":{}}}",
            column.window
        );
        if let Err(why) = crate::scoot::send_line(socket, &self.request, "focus-window-id") {
            warn(format_args!("minimap: {why}"));
            return Err(InvokeError::Refused("scoot did not take the focus request"));
        }
        // The strip's own event redraws once scoot has moved focus.
        Ok(Update::Unchanged)
    }

    fn highlight_window(&mut self, window: Option<u64>, hue: Option<u32>) -> Update {
        // Window 0 is no window: a request that names it clears, like
        // one that names none.
        let mark = window
            .filter(|window| *window != 0)
            .map(|window| (window, hue));
        if self.highlight == mark {
            Update::Unchanged
        } else {
            self.highlight = mark;
            Update::Changed
        }
    }

    fn value(&self, output: &OutputView<'_>) -> Option<serde_json::Value> {
        let strip = self.strip_on(output)?;
        Some(serde_json::json!({
            "workspace": strip.workspace,
            "focused": strip.focused,
            "view_x": strip.view_x,
            "view_width": strip.view_width,
            "columns": strip.columns.iter().map(|c| serde_json::json!({
                "x": c.x,
                "width": c.width,
                "windows": c.windows,
                "window": c.window,
            })).collect::<Vec<_>>(),
            "truncated": strip.truncated,
        }))
    }
}

impl Minimap {
    /// The app colors for a bar of `background` and `foreground`, from the
    /// cache when the theme has not moved since they were built.
    fn palette_for(&self, background: Color, foreground: Color) -> Palette {
        if let Some((bg, fg, palette)) = self.palette.get()
            && bg == background
            && fg == foreground
        {
            return palette;
        }
        let palette = Palette::new(background, foreground);
        self.palette.set(Some((background, foreground, palette)));
        palette
    }
}
