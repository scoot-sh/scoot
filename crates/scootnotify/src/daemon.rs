//! The daemon: one `poll(2)` loop over the bus fd, the popup's Wayland
//! fd, the control socket's listener and clients, scoot's event
//! subscription, and one timerfd while a deadline is owed.
//!
//! With a compositor the daemon shows the card stack on an on-demand
//! overlay surface (clocks start on the frame callback; hover and input
//! idle pause them); without one it stays headless (arrival is display,
//! cards wait for no surface). At idle — no cards with deadlines, no
//! surface, nothing staged — the timerfd is closed, and the loop sleeps on
//! the bus fd, the control listener and the clients, the Wayland fd (which
//! speaks only for pointer, idle and output events) and scoot's
//! subscription (toasts and reduced transparency) alone: 0 wakeups with
//! no cards. The control socket adds a poll timeout only while a stalled
//! peer's deadline or the listener's rest lapses, never at idle.
//!
//! The bar minimap's source lookup runs on one worker thread (`source`),
//! never on this loop, started by the first hover: a hover or a center
//! arrow key queues a request, and a bounded scoot query wakes the loop
//! through a socketpair with the answer. A slow or wedged scoot can delay the mark, not the cards.
//!
//! The installed icon themes are read on one worker thread too
//! (`popup::art`), never on this loop: the first card that names a theme
//! icon draws its letter tile and the icon when the read lands, which
//! wakes the loop through a pipe. `Notify` to commit does not wait for the
//! filesystem.
//!
//! Exit statuses: 0 done (only `--check` exits on its own; the daemon
//! runs until killed), 1 failed, 3 the name is owned.

use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use scoot_dbus::conn::{self, Conn, Event};
use scoot_rt::print::warn;
use scootui::control::{Claim, Server as ControlServer};

use crate::bus::server::{self, Server};
use crate::center::{self, Center};
use crate::config::{self, Config};
use crate::control::respond::{AppliedReload, Responder};
use crate::feed::Feed;
use crate::look::{self, Look};
use crate::model::store::{IdFile, Store};
use crate::popup::{self, Popup};
use crate::source::{self, Resolver};

/// Runs the daemon: owns the name, serves until killed or the bus goes
/// away. Returns the exit status (3 when the name is owned).
pub fn serve(config_path: Option<&str>, font_path: Option<&str>) -> i32 {
    let path = config_path
        .map(PathBuf::from)
        .unwrap_or_else(config::default_path);
    let mut refused = None;
    let config = match load_or_defaults(&path) {
        Ok(config) => config,
        Err(error) => {
            // A bad config at start runs on built-in defaults and
            // reports the error: an exit would restart-loop with no
            // notification daemon at all. The report is this line and,
            // once the daemon serves, a card (`refused`).
            warn(format_args!(
                "scootnotify: {error}; running on built-in defaults"
            ));
            refused = Some(crate::refused::notification(&path, config_path, &error));
            Config::default()
        }
    };
    // `look = false` in the file keeps the built-in theme whatever the
    // layer holds; the layer is not even read.
    let (mut look, mut notes) = if config.look {
        look::load(None)
    } else {
        (Look::default(), Vec::new())
    };
    // The user's own `[effects]`, `[card]` and `[title]` win over the
    // layer, `look = false` or not.
    look::apply_user(&mut look, &config, &path, &mut notes);
    for note in &notes {
        warn(format_args!("scootnotify: {note}"));
    }
    // Resolved once: every reload reads the layer from here, and tests
    // hand the responder their own.
    let look_state = look::state_dir();
    let font = font_path.map(PathBuf::from);
    let address = std::env::var_os("DBUS_SESSION_BUS_ADDRESS");
    let mut conn = match conn::bus_addr_for(address.as_deref()) {
        Ok(conn::BusAddr::Path(path)) => match conn::connect(&path) {
            Ok(conn) => conn,
            Err(error) => {
                warn(format_args!(
                    "scootnotify: cannot reach the session bus: {error}"
                ));
                return 1;
            }
        },
        Ok(conn::BusAddr::Abstract(name)) => match conn::connect_abstract(&name) {
            Ok(conn) => conn,
            Err(error) => {
                warn(format_args!(
                    "scootnotify: cannot reach the session bus: {error}"
                ));
                return 1;
            }
        },
        Err(()) => {
            warn(format_args!(
                "scootnotify: the session bus address names nothing this daemon dials"
            ));
            return 1;
        }
    };
    conn.set_max_message(server::MAX_MESSAGE);
    match server::request_name(&mut conn) {
        Ok(()) => {}
        Err(denied) => {
            warn(format_args!("scootnotify: {}", denied.report()));
            return 3;
        }
    }
    // The control socket first, so a second daemon refuses before it
    // takes the name's work: one daemon per display, like the bus name.
    let control_paths = match scootui::control::paths::from_env("scootnotify") {
        Ok(paths) => paths,
        Err(error) => {
            warn(format_args!("scootnotify: control socket: {error}"));
            return 1;
        }
    };
    let claim = match Claim::acquire(&control_paths) {
        Ok(claim) => claim,
        Err(error) => {
            warn(format_args!("scootnotify: {error}"));
            return 1;
        }
    };
    let mut control = match ControlServer::new(claim.listener()) {
        Ok(server) => server,
        Err(error) => {
            warn(format_args!("scootnotify: control socket: {error}"));
            return 1;
        }
    };
    let ids = IdFile::open(ids_path());
    let mut server = Server::new(config.clone(), ids);
    // Quiet hours read the local zone (and re-read it when its file
    // changes); the mode is applied before anything arrives.
    if let Some(problem) = server.use_local_zone() {
        warn(format_args!("scootnotify: {problem}"));
    }
    server.refresh_dnd(now_ms());
    // The bar feed baselines without sending: the startup state counts
    // as placed, so the first push waits for the first change (a bar
    // started later shows its placeholder until then).
    let mut feed = Feed::new(&config);
    feed.baseline(server.store());
    // A mark is the bar's module state and survives this daemon: clear
    // whatever a previous run left, even with nothing hovered yet.
    feed.clear_mark();
    // Ask where the bar's bell is before the first card needs it: a card
    // can only enter from (or expire into) a bell the feed has heard.
    feed.ask_layout(server.store());
    // A compositor means popups (presentation on the frame callback);
    // none means headless (arrival is display). Either way the bus
    // serves: cards without a surface wait with their clocks stopped.
    let popup = match Popup::connect(&config, &look, font.as_ref()) {
        Ok(popup) => {
            server.set_present_on_arrival(false);
            Some(popup)
        }
        Err(note) => {
            warn(format_args!("scootnotify: {note}"));
            None
        }
    };
    // A refused config says so on screen. After the popup, which decides
    // when a card counts as shown, and after the feed's baseline, so the
    // bell hears of it.
    if let Some(card) = refused {
        server.post_local(card, now_ms());
    }
    // The notification center needs a compositor as the cards do; closed
    // it holds nothing (no connection, no surface, no font).
    let center = popup
        .is_some()
        .then(|| Center::new(&config, &look, font.as_ref()));
    match run_loop(
        &mut conn,
        &mut server,
        popup,
        center,
        &mut control,
        claim.listener(),
        &path,
        look_state.as_ref(),
        &mut feed,
    ) {
        LoopEnd::BusGone => {
            warn(format_args!("scootnotify: the bus went away"));
            1
        }
        LoopEnd::CompositorGone => {
            warn(format_args!("scootnotify: the compositor went away"));
            1
        }
    }
}

/// Loads `path`, or the defaults when it is missing (a missing file is
/// the defaults, not an error): `Err` only for a present-but-bad file.
fn load_or_defaults(path: &std::path::Path) -> Result<Config, String> {
    let config = match std::fs::read(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Config::default(),
        Err(error) => return Err(format!("cannot read {}: {error}", path.display())),
        Ok(bytes) => config::parse(&bytes)?,
    };
    Ok(config.follow_gap(None))
}

/// Where the id reservation lives:
/// `$XDG_RUNTIME_DIR/scootnotify-<display>.ids`, `None` without a
/// runtime dir (ephemeral ids, said by the store). A missing
/// `WAYLAND_DISPLAY` reads as `no-display`; an unwritable directory
/// degrades inside the store, never here.
fn ids_path() -> Option<PathBuf> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").filter(|dir| !dir.is_empty())?;
    let display = std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| String::from("no-display"));
    let base = display.rsplit('/').next().unwrap_or("no-display");
    let base = if base.is_empty() { "no-display" } else { base };
    Some(PathBuf::from(dir).join(format!("scootnotify-{base}.ids")))
}

/// Why the loop ended: the daemon otherwise runs until killed.
enum LoopEnd {
    BusGone,
    CompositorGone,
}

/// The card or center row whose source column the bar's minimap marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SourceKey {
    Card(u32),
    Entry(u64),
}

/// What the minimap was last told to mark: the source it came from, the
/// window it resolved to (`None` when nothing matched, which clears the
/// mark), and its column map for the card tether. Keeping the map lets a
/// return to this source before the next answer restores its tether
/// without asking the worker again.
struct Marked {
    source: SourceKey,
    window: Option<u64>,
    map: Option<crate::origin::ColumnMap>,
}

/// What one turn's mark bookkeeping asks the caller to do.
enum Move {
    None,
    Clear,
    Request(SourceKey),
}

/// A resolution the worker has not answered yet: the source it belongs to,
/// the sequence the daemon wants, and the hue that goes with the answer.
struct Pending {
    source: SourceKey,
    seq: u64,
    hue: Option<u32>,
}

/// The mark the bar holds, the request in flight, and the sequence that
/// tells a stale answer from the current one.
#[derive(Default)]
struct Marks {
    marked: Option<Marked>,
    pending: Option<Pending>,
    seq: u64,
}

impl Marks {
    fn next_seq(&mut self) -> u64 {
        self.seq = self.seq.wrapping_add(1);
        self.seq
    }

    fn marked_source(&self) -> Option<SourceKey> {
        self.marked.as_ref().map(|marked| marked.source)
    }

    fn pending_source(&self) -> Option<SourceKey> {
        self.pending.as_ref().map(|pending| pending.source)
    }

    /// Whether `seq` is the answer the loop is still waiting for: a
    /// cancelled or replaced request's answer is dropped here.
    fn accepts(&self, seq: u64) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|pending| pending.seq == seq)
    }

    /// No visible mark and no request: what a close, a clear or a refused
    /// source leaves.
    fn clear(&mut self) {
        self.marked = None;
        self.pending = None;
        self.next_seq();
    }

    /// One turn of the mark state machine.
    ///
    /// A request for a source that is no longer wanted is invalidated
    /// before anything else, so a return to the marked source cannot be
    /// overwritten by the answer for the source in between. Only the
    /// *marked* source's disappearance clears the visible mark; a dead
    /// pending source only cancels its own request.
    fn step(&mut self, wanted: Option<SourceKey>, store: &Store) -> Move {
        if self
            .pending
            .as_ref()
            .is_some_and(|pending| Some(pending.source) != wanted)
        {
            self.pending = None;
            self.next_seq();
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|pending| !source_alive(store, pending.source))
        {
            self.pending = None;
            self.next_seq();
        }
        if self
            .marked
            .as_ref()
            .is_some_and(|marked| marked.window.is_some() && !source_alive(store, marked.source))
        {
            if let Some(marked) = self.marked.as_mut() {
                marked.window = None;
                marked.map = None;
            }
            return Move::Clear;
        }
        match wanted {
            None => {
                let had = self
                    .marked
                    .as_ref()
                    .is_some_and(|marked| marked.window.is_some())
                    || self.pending.is_some();
                self.clear();
                if had { Move::Clear } else { Move::None }
            }
            Some(source) if !source_alive(store, source) => {
                let had = self
                    .marked
                    .as_ref()
                    .is_some_and(|marked| marked.window.is_some());
                self.pending = None;
                self.marked = Some(Marked {
                    source,
                    window: None,
                    map: None,
                });
                if had { Move::Clear } else { Move::None }
            }
            Some(source) => {
                if self.marked_source() == Some(source) || self.pending_source() == Some(source) {
                    Move::None
                } else {
                    Move::Request(source)
                }
            }
        }
    }
}

/// The source the minimap marks now: the center's keyboard focus wins over
/// a card hovered under the panel.
fn wanted_source(center_entry: Option<u64>, hovered_card: Option<u32>) -> Option<SourceKey> {
    center_entry
        .map(SourceKey::Entry)
        .or(hovered_card.map(SourceKey::Card))
}

/// The tether a resolved source draws: only a card's map, never a center
/// row's, and only when the map names a real column. The bar mark still
/// uses the window for a floating source; the card tether has none.
fn tether_for(
    source: SourceKey,
    map: Option<crate::origin::ColumnMap>,
) -> Option<crate::view::layout::Tether> {
    let SourceKey::Card(card) = source else {
        return None;
    };
    let map = map?;
    (map.column >= 1 && map.column <= map.columns && map.columns >= 1).then_some(
        crate::view::layout::Tether {
            card,
            column: map.column,
            columns: map.columns,
        },
    )
}

/// The tether the popup should draw from the mark state: the marked card's
/// saved map, unless a request for another source is in flight. A request
/// keeps the old mark so the bar's minimap holds its column, but the card
/// row must not linger on a source the pointer has left.
fn current_tether(marks: &Marks) -> Option<crate::view::layout::Tether> {
    if marks.pending.is_some() {
        return None;
    }
    marks
        .marked
        .as_ref()
        .and_then(|marked| tether_for(marked.source, marked.map))
}

/// The tether a `step` movement leaves: a new request or a clear empties
/// it at once, while an unchanged mark restores the saved map — which is
/// how a return to the still-marked source before the intervening answer
/// gets its row back.
fn tether_after(marks: &Marks, movement: &Move) -> Option<crate::view::layout::Tether> {
    match movement {
        Move::None => current_tether(marks),
        Move::Request(_) | Move::Clear => None,
    }
}

/// Sources whose request data is kept: a hover, a key repeat through the
/// center, or a return through another card reuses the entry instead of
/// copying the ancestry and names again.
const MAX_SOURCE_CACHE: usize = 16;

/// The request data for `source`, or `None` when the source is gone or
/// origins are off (which clears the mark). This is the one copy of the
/// ancestry, names and socket; [`Sources`] keeps it for the next hover.
fn source_data(server: &Server, source: SourceKey) -> Option<source::Data> {
    if !server.sources_enabled() {
        return None;
    }
    let (chain, desktop_entry, app_name) = match source {
        SourceKey::Card(id) => {
            let note = server.store().get(id)?;
            (
                note.origin.clone(),
                note.desktop_entry.clone(),
                note.app_name.clone(),
            )
        }
        SourceKey::Entry(key) => {
            let entry = server.store().history().get(key)?;
            (
                entry.origin.clone(),
                entry.desktop_entry.clone(),
                entry.app_name.clone(),
            )
        }
    };
    let name = if desktop_entry.trim().is_empty() {
        app_name.as_str()
    } else {
        desktop_entry.as_str()
    };
    let hue = (!name.trim().is_empty()).then(|| scootui::app_color::app_hue(name));
    Some(source::Data {
        socket: server.source_socket(),
        chain,
        names: [desktop_entry, app_name],
        hue,
    })
}

/// Whether cached data still describes `source`: a replace can change the
/// app names or add an ancestry, and the request must follow it.
fn source_data_matches(server: &Server, source: SourceKey, data: &source::Data) -> bool {
    let matches = |origin: &[u32], desktop_entry: &str, app_name: &str| {
        origin == data.chain.as_slice()
            && desktop_entry == data.names[0].as_str()
            && app_name == data.names[1].as_str()
    };
    match source {
        SourceKey::Card(id) => server
            .store()
            .get(id)
            .is_some_and(|note| matches(&note.origin, &note.desktop_entry, &note.app_name)),
        SourceKey::Entry(key) => server
            .store()
            .history()
            .get(key)
            .is_some_and(|entry| matches(&entry.origin, &entry.desktop_entry, &entry.app_name)),
    }
}

/// The request data kept per source: repeated hovers and center key repeats
/// reuse the shared copy, so only the first visit to a source allocates.
#[derive(Default)]
struct Sources {
    cache: Vec<(SourceKey, Arc<source::Data>)>,
}

impl Sources {
    fn request(&mut self, server: &Server, source: SourceKey, seq: u64) -> Option<source::Request> {
        if let Some((_, data)) = self.cache.iter().find(|(key, _)| *key == source)
            && source_data_matches(server, source, data)
        {
            return Some(source::Request {
                seq,
                data: Arc::clone(data),
            });
        }
        let data = Arc::new(source_data(server, source)?);
        self.cache.retain(|(key, _)| *key != source);
        if self.cache.len() >= MAX_SOURCE_CACHE {
            self.cache.remove(0);
        }
        self.cache.push((source, Arc::clone(&data)));
        Some(source::Request { seq, data })
    }
}

/// Whether the store still has the card or history entry `source` names.
fn source_alive(store: &Store, source: SourceKey) -> bool {
    match source {
        SourceKey::Card(id) => store.get(id).is_some(),
        SourceKey::Entry(key) => store.history().get(key).is_some(),
    }
}

/// Serves until the bus or the compositor goes away: pumps method calls
/// into the server, serves the control clients (`list`, `dismiss`,
/// `invoke`, `reload`, `subscribe`, `version`), arms one timerfd to the
/// earliest expiry, fires what is due, broadcasts the turn's control
/// events, pushes the bar feed on change, and draws the stack when dirty.
#[allow(clippy::too_many_arguments)] // The loop's one wiring: every serving half in one place.
fn run_loop(
    conn: &mut Conn,
    server: &mut Server,
    mut popup: Option<Popup>,
    mut center: Option<Center>,
    control: &mut ControlServer,
    listener: &UnixListener,
    config_path: &PathBuf,
    look_state: Option<&PathBuf>,
    feed: &mut Feed,
) -> LoopEnd {
    // The one expiry timer, open only while a deadline is owed (as quiet
    // hours' below): an idle daemon holds no timer.
    let mut timer: Option<rustix::fd::OwnedFd> = None;
    let mut hovered = false;
    // The minimap mark and the source query in flight. The query runs on
    // its own thread: this loop never waits on scoot.
    let mut marks = Marks::default();
    let mut sources = Sources::default();
    // Its worker starts with the first request: an idle daemon that was
    // never hovered holds neither the thread nor its socketpair.
    let mut resolver = Resolver::new();
    // The turn's closes, handed to the popup for its exit motion (kept
    // across turns, so a warm turn allocates nothing for it).
    let mut closed = Vec::new();
    // The center's actions, swapped with its own buffer each turn.
    let mut center_actions: Vec<center::Action> = Vec::new();
    // The control listener rests after a failed accept (see below), and
    // stalled control peers set the poll's timeout: both `None` at idle,
    // so the socket adds no wakeups.
    let mut rest_until: Option<Instant> = None;
    let mut stall_anchor: Option<Instant> = None;
    // The last poll woke on the Wayland fd alone (no bus, control, timer,
    // exec or feed traffic): while cards animate, such a turn is a frame
    // tick, and the store is exactly what the last layout saw.
    let mut wayland_only = false;
    // Whether a turn may skip the stack's layout (see `LayoutGate`).
    let mut gate = LayoutGate::default();
    // Quiet hours' boundary timer: CLOCK_REALTIME, absolute, cancelled on
    // a clock change, held only while the mode will change by itself.
    let mut dnd_timer: Option<rustix::fd::OwnedFd> = None;
    // The toast subscription and its one live surface: opened on the
    // first event, dropped with the last. A daemon with no compositor has
    // no surface to draw a toast on, so it never subscribes: scoot then
    // answers the script a `warning` and the script's OSD fallback runs
    // instead of the value being dropped.
    // The same connection carries scoot's reduced-transparency setting
    // for the popup's frost (`scoot_events`), so it is opened with the
    // popup for both.
    let mut scoot_link = popup
        .as_ref()
        .and_then(|_| crate::scoot_events::Events::connect());
    // The poll found the subscription readable: serviced at the top of the
    // next turn, never read speculatively.
    let mut events_ready = false;
    // The turn's toasts, taken off the subscription (kept across turns, so
    // a warm turn allocates nothing for it).
    let mut incoming_toasts: Vec<scoot_ipc::Toast> = Vec::new();
    let mut toast: Option<crate::toast::Showing> = None;
    let mut toast_surface: Option<crate::toast_surface::Surface> = None;
    loop {
        let tick = std::mem::take(&mut wayland_only);
        gate.begin_turn();
        let (events, capped) = conn.pump();
        if conn.dead() {
            return LoopEnd::BusGone;
        }
        let mut quiet = tick && events.is_empty() && !capped && !conn.has_staged_work();
        let now = Instant::now();
        let now_ms = now_ms();
        for event in events {
            if let Event::MethodCall {
                sender,
                path,
                interface,
                member,
                serial,
                signature,
                body,
            } = event
            {
                server.handle(
                    conn, &sender, &path, &interface, &member, serial, &signature, &body, now_ms,
                );
                if conn.dead() {
                    return LoopEnd::BusGone;
                }
            }
        }
        if let Some(popup) = popup.as_mut() {
            for event in popup.dispatch() {
                quiet = false;
                gate.stir();
                apply_popup(conn, server, feed, event, &mut hovered);
                if conn.dead() {
                    return LoopEnd::BusGone;
                }
            }
        }
        // Toasts from scoot: one surface, retargeted, never a stack. The
        // look is the stack's own (a reload swaps it), so a headless
        // daemon with no stack has nothing to draw with and drops them.
        if std::mem::take(&mut events_ready)
            && let Some(link) = scoot_link.as_mut()
        {
            quiet = false;
            gate.stir();
            // Reduced transparency turned on or off: the stack and the
            // center repaint over it.
            if let Some(reduce) = link.service(&mut incoming_toasts)
                && let Some(popup) = popup.as_mut()
            {
                popup.set_reduce_transparency(reduce);
                if let Some(center) = center.as_mut() {
                    center.frost_changed();
                }
            }
            for incoming in incoming_toasts.drain(..) {
                let Some(look) = popup.as_ref().map(Popup::look) else {
                    break;
                };
                let font = popup.as_ref().and_then(Popup::font);
                let margin = server.store().config().margin();
                match toast_surface.as_mut() {
                    Some(surface) => surface.retarget(&incoming, look),
                    None => {
                        match crate::toast_surface::Surface::open(
                            &incoming,
                            look,
                            font.map(|path| path.as_path()),
                            margin,
                        ) {
                            Ok(surface) => toast_surface = Some(surface),
                            Err(error) => {
                                warn(format_args!("scootnotify: no toast surface: {error}"));
                                continue;
                            }
                        }
                    }
                }
                let duration = u64::from(incoming.duration_ms.clamp(
                    scoot_ipc::TOAST_DURATION_MIN_MS,
                    scoot_ipc::TOAST_DURATION_MAX_MS,
                ));
                toast = Some(crate::toast::Showing {
                    opened: now,
                    until: now + Duration::from_millis(duration),
                    timing: look.motion.timing(),
                    leaving: None,
                });
            }
        }
        let toast_gone = if let Some(surface) = toast_surface.as_mut() {
            surface.dispatch();
            surface.gone()
        } else {
            false
        };
        if toast_gone {
            toast_surface = None;
            toast = None;
        }
        // Quiet hours and a lapsing manual choice: the mode as of now
        // (one comparison without either).
        if server.refresh_dnd(now_ms) {
            quiet = false;
            gate.stir();
        }
        // The notification center's input, carried out on the store like
        // the matching `msg` requests.
        // Every turn: a panel closed over the socket leaves its `Closed`
        // here to be carried out (an empty take, without a panel).
        // Carrying an action out can queue another (the close after an
        // invoke), so drain until none waits; bounded, as each round's
        // follow-ups are a close at most.
        if let Some(center) = center.as_mut() {
            for _ in 0..4 {
                center.dispatch(&mut center_actions);
                if center_actions.is_empty() {
                    break;
                }
                quiet = false;
                gate.stir();
                for action in center_actions.drain(..) {
                    apply_center(conn, server, center, feed, action, now_ms);
                }
                if !center.has_actions() {
                    break;
                }
            }
        }
        let applied = serve_control(
            control,
            listener,
            server,
            conn,
            config_path,
            look_state,
            now,
            now_ms,
            &mut rest_until,
            center.as_mut(),
            popup.as_ref(),
        );
        if let Some(applied) = applied {
            quiet = false;
            gate.stir();
            if applied.config.is_some() {
                server.reconfigure_quiet(now_ms);
            }
            apply_reload(&mut popup, center.as_mut(), feed, applied);
        }
        // Rule `exec`s fire here: spawn what the turn queued (bus and
        // control alike), then reap what exited. A spawn refusal is a
        // line on the log, never a wedge.
        for request in server.take_execs() {
            quiet = false;
            gate.stir();
            if let Err(error) = server.spawn_exec(&request) {
                warn(format_args!("scootnotify: {error}"));
            }
        }
        server.reap_exec();
        // A frame tick while cards animate changes nothing the layout reads,
        // so it skips the layout. The draw still allocates per animated frame
        // (a frame callback and a wl_region, so the input region follows the
        // cards); the step and the paint allocate nothing.
        server.take_closed(&mut closed);
        if let Some(popup) = popup.as_mut() {
            popup.set_bells(feed.bells());
            popup.note_closed(&closed);
        }
        if let Some(center) = center.as_mut() {
            center.set_bells(feed.bells());
        }
        // A flood call the rate limit refused changes nothing the stack
        // shows: a turn that only served the bus lays out (a `statx` of the
        // zone file and the whole stack) only when the live set moved.
        if let Some(popup) = popup.as_mut() {
            let revision = server.store().live_revision();
            if gate.due(revision, popup.layout_asks(quiet, now_ms)) {
                popup.refresh(&server.store().ordered(), now_ms);
                gate.laid_out(revision);
            }
        }
        server.fire_expiries(conn);
        // Open history entries the turn evicted owe their close.
        server.signal_history_closures(conn);
        // The center follows the ring and the mode (a comparison when
        // neither moved), then draws what changed.
        if let Some(center) = center.as_mut()
            && center.is_open()
        {
            // The zone is cloned into a `Wall` only when the panel lays
            // out again, never on a turn that only compares.
            let (tz, format) = (server.quiet().tz(), server.store().config().time_format);
            center.refresh(
                server.store().history(),
                server.dnd_status(),
                server.quiet().schedule(),
                || crate::view::clock::Wall::new(tz.clone(), format),
                now_ms,
                popup.as_mut().map(Popup::sources_mut),
            );
            center.draw(
                server.store().config(),
                popup.as_mut().map(Popup::frost_mut),
            );
        }
        // The turn's control events, from the bus, the pointer and `msg`
        // alike, go to this turn's subscribers. Drained every turn, so a
        // flood cannot grow the queue past one turn's worth.
        for event in server.take_control_events() {
            control.broadcast(event.kind as u8, &event.line);
        }
        let toast_departed =
            if let (Some(surface), Some(show)) = (toast_surface.as_mut(), toast.as_mut()) {
                let now = Instant::now();
                if show.leaving.is_none() && now >= show.until {
                    show.leaving = Some(now);
                }
                let animating = show.animating(now);
                surface.draw(show.slide(now), animating);
                show.departed(now)
            } else {
                false
            };
        if toast_departed {
            toast_surface = None;
            toast = None;
        }
        if let Some(popup) = popup.as_mut() {
            popup.draw();
            // A landing is known only once the frame that moved the card
            // is drawn. Carry its receipt in this same turn: waiting for
            // the next one waits for a wake an idle desktop never gets.
            for event in popup.dispatch() {
                apply_popup(conn, server, feed, event, &mut hovered);
                if conn.dead() {
                    return LoopEnd::BusGone;
                }
            }
            // Nothing frosted shows: the backdrops read so far go (the
            // watch stays), so an idle daemon holds no picture.
            if !popup.is_live() && !center.as_ref().is_some_and(Center::is_open) {
                popup.frost_mut().release();
            }
        }
        // The bar's minimap marks the source column of the card under the
        // pointer, else the center row the keyboard is on. A card or
        // entry that goes while still marked clears at once; a new source
        // is one request to the worker, never a query on this loop.
        let wanted = wanted_source(
            center.as_ref().and_then(Center::focused_entry),
            popup.as_ref().and_then(Popup::hovered_card),
        );
        let movement = marks.step(wanted, server.store());
        // The bar keeps its mark while a new source resolves; the card row
        // does not. A return to the still-marked source before the answer
        // restores the saved map here, without another query.
        if let Some(popup) = popup.as_mut() {
            popup.set_tether(tether_after(&marks, &movement));
        }
        match movement {
            Move::None => {}
            Move::Clear => feed.highlight(None, None),
            Move::Request(source) => {
                let queued =
                    sources
                        .request(server, source, marks.next_seq())
                        .and_then(|request| {
                            let pending = Pending {
                                source,
                                seq: request.seq,
                                hue: request.data.hue,
                            };
                            resolver.request(request).then_some(pending)
                        });
                match queued {
                    Some(pending) => marks.pending = Some(pending),
                    // Origins off, the source vanished, or no worker: a
                    // silent marked "no window" stops a retry every turn.
                    None => {
                        feed.highlight(None, None);
                        marks.pending = None;
                        marks.marked = Some(Marked {
                            source,
                            window: None,
                            map: None,
                        });
                        marks.next_seq();
                    }
                }
            }
        }
        // The bar feed pushes on change only: arrivals, expiries,
        // dismissals, restores, DND toggles and the landings applied just
        // above all happened before this, so the pushed state is the
        // turn's. The start never blocks (the poll set drives the push;
        // `service` advances it).
        if let Some(line) = feed.sync(server.store()) {
            warn(format_args!("{line}"));
        }
        // Advance the in-flight push and fire due re-dials here as
        // well, not only after the poll below: turns that skip the
        // poll (staged bus work or queued output, the `continue`
        // below) must still move the feed, or a full bus outbox would
        // wedge pushes behind it — supersedes piling up while nothing
        // completes. Cheap when idle (a few branches, no I/O), and the
        // watch retry still waits for the poll's verdict below.
        if let Some(line) = feed.service(server.store(), false) {
            warn(format_args!("{line}"));
        }
        // The one timer: the next expiry, or the next relative time label
        // on screen turning over, whichever is first.
        // The open center's relative times count as the cards' do.
        let relabel = next_wake(
            popup.as_ref().and_then(|popup| popup.relabel_at(now_ms)),
            center.as_ref().and_then(|center| center.relabel_at(now_ms)),
        );
        // A toast moving needs a frame; a toast waiting needs its
        // deadline. At idle neither is held.
        let toast_wake = toast.as_ref().map(|show| {
            let now = Instant::now();
            if show.animating(now) {
                now + Duration::from_millis(16)
            } else {
                show.until
            }
        });
        let deadline = next_wake(next_wake(server.earliest_deadline(), relabel), toast_wake);
        arm_timer(&mut timer, deadline);
        arm_dnd_timer(&mut dnd_timer, server.dnd_wake());
        if conn.dead() {
            return LoopEnd::BusGone;
        }
        if popup.as_ref().is_some_and(|popup| popup.gone()) {
            return LoopEnd::CompositorGone;
        }
        // A panel opened or closed over the socket this turn queued its
        // follow-up (asking the bar where the bell is, the `center`
        // event): carry it out now, not after the next wake.
        if capped
            || conn.has_staged_work()
            || conn.want_write()
            || center.as_ref().is_some_and(Center::has_actions)
        {
            gate.skipped_poll();
            continue;
        }
        let stalled = control.sweep(now);
        if stalled > 0 {
            warn(format_args!(
                "scootnotify: dropped {stalled} control connection(s) stalled past the write deadline"
            ));
        }
        // The Wayland read guard: prepared before the poll, read when
        // the fd speaks, dropped unread otherwise (the documented
        // read-after-poll shape: the next turn collects it).
        let guard = popup.as_ref().and_then(|popup| popup.prepare_read());
        let center_guard = center.as_ref().and_then(Center::prepare_read);
        let toast_guard = toast_surface
            .as_ref()
            .and_then(crate::toast_surface::Surface::prepare_read);
        let frost_fds = popup.as_ref().map_or([None, None], |popup| {
            let mut fds = popup.frost().fds();
            [fds.next(), fds.next()]
        });
        let woke = poll_turn(
            conn.as_fd(),
            timer.as_ref().map(|timer| timer.as_fd()),
            deadline,
            popup.as_ref().map(|popup| popup.fd()),
            Extra {
                center: center.as_ref().and_then(Center::fd),
                dnd: dnd_timer.as_ref().map(|timer| timer.as_fd()),
                frost: frost_fds,
                resolve: resolver.poll_fd(),
                icons: popup.as_ref().and_then(Popup::icons_fd),
                events: scoot_link
                    .as_ref()
                    .and_then(crate::scoot_events::Events::fd),
                toast_surface: toast_surface.as_ref().map(|surface| surface.fd()),
            },
            control,
            listener,
            rest_until,
            control.stall_timeout(&mut stall_anchor),
            server,
            feed,
        );
        if let Some(timer) = timer.as_ref() {
            drain_timer(timer);
        }
        if woke.dnd
            && let Some(timer) = dnd_timer.as_ref()
        {
            drain_timer(timer);
        }
        // The worker resolved a source: mark it only if its sequence is
        // still the one the loop waits for. A newer hover may have
        // replaced it while the answer was in flight.
        if woke.resolve
            && let Some(found) = resolver.take()
            && marks.accepts(found.seq)
            && let Some(pending) = marks.pending.take()
        {
            feed.highlight(found.window, pending.hue);
            marks.marked = Some(Marked {
                source: pending.source,
                window: found.window,
                map: found.map,
            });
            if let Some(popup) = popup.as_mut() {
                popup.set_tether(current_tether(&marks));
            }
        }
        // A read of the icon themes landed: the cards that showed a letter
        // tile while it ran load their icons at the next layout (this turn
        // is not a frame tick, so it runs), and draw them.
        if woke.icons
            && let Some(popup) = popup.as_mut()
        {
            popup.service_icons();
        }
        let (wayland, feed_watch) = (woke.wayland, woke.feed_watch);
        // The subscription is read at the top of the next turn.
        events_ready = woke.events;
        wayland_only = woke.only_wayland && !woke.events && !woke.toast_surface;
        gate.polled(woke.only_bus);
        if wayland && let Some(guard) = guard {
            let _ = guard.read();
        }
        if woke.center
            && let Some(guard) = center_guard
        {
            let _ = guard.read();
        }
        if woke.toast_surface
            && let Some(guard) = toast_guard
        {
            let _ = guard.read();
        }
        // A new wallpaper, or reduced transparency turned on or off: the
        // stack and the center repaint over it on the next turn.
        if woke.frost
            && let Some(popup) = popup.as_mut()
            && popup.service_frost()
            && let Some(center) = center.as_mut()
        {
            center.frost_changed();
        }
        // The bar feed advances without blocking: the in-flight push
        // moves, a due re-dial fires, or an appeared socket retries
        // the owed send. A stuck bar never stalls this loop: the bus
        // was already served above, and the push waits on the poll.
        if let Some(line) = feed.service(server.store(), feed_watch) {
            warn(format_args!("{line}"));
        }
        if conn.dead() {
            return LoopEnd::BusGone;
        }
    }
}

/// Serves the control socket for one turn: drains the listener (unless it
/// is resting after a failed accept), then serves every client. All
/// traffic is non-blocking, so every client is served optimistically: a
/// client with nothing to say costs one refused read. Returns the turn's
/// reload for the popup, if any.
#[allow(clippy::too_many_arguments)] // The loop's one control wiring: every serving input in one place.
fn serve_control(
    control: &mut ControlServer,
    listener: &UnixListener,
    server: &mut Server,
    bus: &mut Conn,
    config_path: &PathBuf,
    look_state: Option<&PathBuf>,
    now: Instant,
    now_ms: u64,
    rest_until: &mut Option<Instant>,
    center: Option<&mut Center>,
    popup: Option<&Popup>,
) -> Option<AppliedReload> {
    use rustix::event::PollFlags;
    if rest_until.is_some_and(|until| now < until) {
        // Resting: a failed accept is retried once the poll times out
        // (see `poll_turn`), not spun on.
    } else if let Err(error) = control.accept(listener) {
        warn(format_args!(
            "scootnotify: cannot accept control clients: {error}"
        ));
        *rest_until = Some(now + LISTEN_REST);
    } else {
        *rest_until = None;
    }
    let mut responder = Responder::new(
        server,
        bus,
        config_path,
        look_state.map(PathBuf::as_path),
        now,
        now_ms,
        control.subscribers(),
    )
    .with_center(center)
    .with_stack(popup);
    // Served optimistically (see above): readiness is assumed, and the
    // non-blocking reads refuse clients with nothing to say.
    let ready = PollFlags::IN | PollFlags::OUT | PollFlags::HUP | PollFlags::ERR;
    let mut index = 0;
    while index < control.conns().len() {
        if control.service(index, ready, &mut responder) {
            index += 1;
        }
    }
    responder.applied
}

/// Applies a reload's popup half: the new config lays out, the new look
/// re-themes, under the live cards. Infallible: the request half already
/// validated everything, so a refused file or fragment never reaches
/// here. The warnings go to the log, as at startup.
fn apply_reload(
    popup: &mut Option<Popup>,
    center: Option<&mut Center>,
    feed: &mut Feed,
    applied: AppliedReload,
) {
    for note in &applied.notes {
        warn(format_args!("scootnotify: note: {note}"));
    }
    if let Some(config) = applied.config.as_ref() {
        feed.set_icons(config);
    }
    if let Some(center) = center {
        if let Some(config) = applied.config.as_ref() {
            center.reconfigure(config);
        }
        center.retheme(&applied.look);
    }
    if let Some(popup) = popup.as_mut() {
        if let Some(config) = applied.config {
            popup.reconfigure(config);
        }
        popup.retheme(applied.look);
    }
}

/// How long the control listener rests after a failed accept: retrying at
/// once would spin (the listener is level-triggered), exiting would take
/// the daemon with it.
const LISTEN_REST: Duration = Duration::from_secs(1);

/// Applies one popup event to the store, queueing its signals: the
/// token (if minted) always precedes its invoke.
fn apply_popup(
    conn: &mut Conn,
    server: &mut Server,
    feed: &mut Feed,
    event: popup::Event,
    hovered: &mut bool,
) {
    let now = Instant::now();
    match event {
        popup::Event::Landed(id) => {
            // The card a flight named was put away in the center: if it is
            // still unseen, the bell flashes its app's color. Seen (the
            // center showed it) or gone (evicted): no receipt.
            if let Some(hue) = server.store().receipt(id) {
                feed.received(hue);
            }
        }
        popup::Event::Presented(ids) => {
            let now_ms = now_ms();
            for id in ids {
                server.store_mut().presented(id, now, now_ms);
                // A card that lands under the pointer waits with the rest.
                if *hovered {
                    server.store_mut().pause(id, now);
                }
            }
        }
        popup::Event::ClickBody { id, token } => {
            server.go_and_signal(conn, id, token.as_deref());
        }
        popup::Event::ClickButton { id, key, token } => {
            server.invoke_and_signal(conn, id, &key, token.as_deref());
        }
        popup::Event::Dismiss(id) => {
            server.dismiss_and_signal(conn, id);
        }
        popup::Event::DismissAll => {
            server.dismiss_all_and_signal(conn);
        }
        // The pointer anywhere on the stack pauses every card on screen
        // (a card that expired under a reader's eyes is the failure WCAG
        // 2.2.1 names); leaving runs them all again.
        popup::Event::Hover(inside) => {
            if *hovered != inside {
                *hovered = inside;
                if inside {
                    server.store_mut().pause_all(now);
                } else {
                    server.store_mut().resume_all(now);
                }
            }
        }
        popup::Event::Idle(idled) => {
            if idled {
                server.store_mut().pause_all(now);
            } else {
                server.store_mut().resume_all(now);
                // The hover still holds the cards (the pointer never
                // left): re-park them after the resume-all.
                if *hovered {
                    server.store_mut().pause_all(now);
                }
            }
        }
    }
}

/// Carries out one notification-center action on the store, queueing its
/// signals as the matching `msg` request does.
fn apply_center(
    conn: &mut Conn,
    server: &mut Server,
    center: &mut Center,
    feed: &mut Feed,
    action: center::Action,
    now_ms: u64,
) {
    use crate::model::store::EntryError;
    match action {
        // A done invoke or restore closes the panel, as a launch closes
        // the launcher: the app (or the card) is what the user turns to,
        // and a panel left holding the exclusive keyboard would take the
        // keys meant for it (Backspace would clear history). The token
        // was minted before this, on the panel's connection, and outlives
        // it. A failed one (the entry gone meanwhile) leaves it open.
        center::Action::InvokeEntry { key, action, token } => {
            let done = match server.invoke_entry_and_signal(conn, key, &action, token.as_deref()) {
                Ok(_) => true,
                // The body of an entry without `default`: restore it.
                Err(EntryError::NoAction | EntryError::Closed) if action == "default" => {
                    server.restore_and_signal(conn, Some(key), now_ms).is_some()
                }
                Err(_) => false,
            };
            if done {
                center.close();
            }
        }
        center::Action::Go { key, token } => {
            if server.go_entry_and_signal(conn, key, token.as_deref(), now_ms) {
                center.close();
            }
        }
        center::Action::ClearEntry(key) => {
            server.clear_entry_and_signal(conn, key);
        }
        center::Action::ClearApp(app) => {
            server.clear_app_and_signal(conn, &app);
        }
        center::Action::ClearAll => {
            server.clear_history_and_signal(conn);
        }
        center::Action::ToggleDnd => {
            let next = server.dnd().flipped();
            server.choose_dnd(next, now_ms);
        }
        center::Action::Presented => {
            // What the panel showed is seen: the bell's count follows.
            server.store_mut().mark_all_seen();
        }
        center::Action::Shown => server.push_center(true),
        center::Action::Closed => server.push_center(false),
        // Silent and best effort: the reply moves the open panel, no
        // reply leaves it where the last one said (or in its corner).
        center::Action::LocateBell => feed.ask_layout(server.store()),
    }
}

/// CLOCK_REALTIME in ms: the JSON `created`/`shown`.
fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|left| left.as_millis().min(u128::from(u64::MAX)) as u64)
        .unwrap_or(0)
}

/// The one timer's deadline: the earlier of the next expiry and the next
/// relabel on screen, or `None`, which disarms it, when neither is owed.
fn next_wake(expiry: Option<Instant>, relabel: Option<Instant>) -> Option<Instant> {
    match (expiry, relabel) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// Arms `timer` to `deadline`: one timer for the earliest expiry across
/// all cards, re-armed on change, created on first need and closed when
/// nothing is owed (`None`), so an idle daemon holds no timer. A timer
/// that cannot be made (out of fds) stays `None`, and the poll keeps the
/// deadline instead ([`expiry_fallback`]).
pub(crate) fn arm_timer(timer: &mut Option<rustix::fd::OwnedFd>, deadline: Option<Instant>) {
    use rustix::time::{
        Itimerspec, TimerfdClockId, TimerfdFlags, TimerfdTimerFlags, Timespec, timerfd_create,
        timerfd_settime,
    };
    let Some(at) = deadline else {
        *timer = None;
        return;
    };
    if timer.is_none() {
        *timer = timerfd_create(
            TimerfdClockId::Monotonic,
            TimerfdFlags::CLOEXEC | TimerfdFlags::NONBLOCK,
        )
        .ok();
    }
    let Some(fd) = timer.as_ref() else {
        return;
    };
    let to_spec = |left: Duration| {
        let secs = left.as_secs().min(i64::MAX as u64) as i64;
        Itimerspec {
            it_interval: Timespec {
                tv_sec: 0,
                tv_nsec: 0,
            },
            it_value: Timespec {
                tv_sec: secs,
                tv_nsec: i64::from(left.subsec_nanos()),
            },
        }
    };
    let left = at.saturating_duration_since(Instant::now());
    // A zero arm would disarm: the loop fires what is due before it
    // waits, so a millisecond's arm never strands an expiry.
    let spec = to_spec(left.max(Duration::from_millis(1)));
    let _ = timerfd_settime(fd, TimerfdTimerFlags::empty(), &spec);
}

/// The poll timeout that stands in for the expiry timer when it could not
/// be made: the time to `deadline` (zero once past), and nothing while the
/// timer holds the deadline or none is owed.
pub(crate) fn expiry_fallback(
    timer_held: bool,
    deadline: Option<Instant>,
    now: Instant,
) -> Option<Duration> {
    if timer_held {
        return None;
    }
    deadline.map(|at| at.saturating_duration_since(now))
}

/// Arms quiet hours' timer to `wake` (Unix seconds, CLOCK_REALTIME,
/// absolute, cancelled when the clock is set so a change re-evaluates at
/// once), creating it on first need and dropping it when nothing will
/// change by itself: an idle daemon without quiet hours holds no timer.
fn arm_dnd_timer(timer: &mut Option<rustix::fd::OwnedFd>, wake: Option<i64>) {
    use rustix::time::{
        Itimerspec, TimerfdClockId, TimerfdFlags, TimerfdTimerFlags, Timespec, timerfd_create,
        timerfd_settime,
    };
    let Some(wake) = wake else {
        *timer = None;
        return;
    };
    if timer.is_none() {
        *timer = timerfd_create(
            TimerfdClockId::Realtime,
            TimerfdFlags::CLOEXEC | TimerfdFlags::NONBLOCK,
        )
        .ok();
    }
    let Some(fd) = timer.as_ref() else {
        return;
    };
    let spec = Itimerspec {
        it_interval: Timespec {
            tv_sec: 0,
            tv_nsec: 0,
        },
        // A past instant fires at once (an absolute arm in the past).
        it_value: Timespec {
            tv_sec: wake.max(1),
            tv_nsec: 0,
        },
    };
    let _ = timerfd_settime(
        fd,
        TimerfdTimerFlags::ABSTIME | TimerfdTimerFlags::CANCEL_ON_SET,
        &spec,
    );
}

/// The poll's fds past the daemon's own: the notification center's
/// connection (only while open) and quiet hours' timer (only while the
/// mode will change by itself).
struct Extra<'fd> {
    center: Option<BorrowedFd<'fd>>,
    dnd: Option<BorrowedFd<'fd>>,
    /// The frost's backdrop watch and scoot subscription, while each is
    /// open (`scootui::frost`): readable only on a wallpaper or setting
    /// change.
    frost: [Option<BorrowedFd<'fd>>; 2],
    /// The source resolver's socketpair, once a hover started its worker;
    /// readable when the worker has finished a request.
    resolve: Option<BorrowedFd<'fd>>,
    /// The icon reader's answer pipe, once a card has asked for a theme
    /// icon; readable when a read of the themes has finished.
    icons: Option<BorrowedFd<'fd>>,
    /// scoot's event subscription (toasts and reduced transparency),
    /// while it lives.
    events: Option<BorrowedFd<'fd>>,
    /// The toast surface's Wayland fd, while one is up.
    toast_surface: Option<BorrowedFd<'fd>>,
}

/// What one poll found.
struct Woke {
    wayland: bool,
    feed_watch: bool,
    only_wayland: bool,
    /// The bus fd spoke and nothing else did.
    only_bus: bool,
    center: bool,
    dnd: bool,
    frost: bool,
    resolve: bool,
    icons: bool,
    events: bool,
    toast_surface: bool,
}

/// Polls the bus fd, the timerfd (while one is open; without one, a
/// deadline it could not hold bounds the timeout), the Wayland fd (when
/// there is one),
/// the bar feed's in-flight push and socket watch (a push only while
/// one is owed, the watch only while a send is owed and no push or
/// re-dial waits), the
/// control listener (unless it is resting after a failed accept)
/// and its clients, and the rule-exec pidfds, with a timeout only while
/// a stalled peer's deadline, an exec child without a pidfd, the
/// listener's rest, or the feed's push deadline or re-dial lapses.
/// Returns whether the Wayland fd spoke,
/// whether the feed's watch did, and whether the Wayland fd spoke alone. The feed sets no timeout at idle or
/// while owed-with-no-bar (the watch alone): an idle daemon sleeps
/// until the fds speak (all poll level-triggered). While a push is in
/// flight or a re-dial is scheduled, its deadline bounds the sleep —
/// one wakeup per change, never a stall: the bus is served every turn
/// meanwhile.
#[allow(clippy::too_many_arguments)] // The loop's one poll wiring: every fd and timeout in one place.
fn poll_turn(
    bus: BorrowedFd<'_>,
    timer: Option<BorrowedFd<'_>>,
    deadline: Option<Instant>,
    wayland: Option<BorrowedFd<'_>>,
    extra: Extra<'_>,
    control: &ControlServer,
    listener: &UnixListener,
    rest_until: Option<Instant>,
    stall: Option<Duration>,
    server: &Server,
    feed: &Feed,
) -> Woke {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    // Upper bound over every fd this poll can add: the bus and timer, the
    // optional Wayland fd, up to MAX_CHILDREN rule pidfds, the listener,
    // the control clients, the feed's push and watch, the center, quiet
    // hours, the two frost fds, the source resolver, the icon reader,
    // scoot's subscription and the toast surface. A poll never
    // reallocates.
    let mut fds = Vec::with_capacity(19 + control.conns().len());
    fds.push(PollFd::new(&bus, PollFlags::IN));
    let timer_fd = timer.unwrap_or(bus);
    if timer.is_some() {
        fds.push(PollFd::new(&timer_fd, PollFlags::IN));
    }
    // Unwrapped beside the bus: the binding lives for the poll, and the
    // index records whether it is the Wayland fd or a second bus slot.
    let wayland_fd = wayland.unwrap_or(bus);
    let wayland_at = if wayland.is_some() {
        fds.push(PollFd::new(&wayland_fd, PollFlags::IN));
        Some(fds.len() - 1)
    } else {
        None
    };
    // Rule children that exited wake the loop through their pidfds, so
    // no zombie outlives its exit by more than a turn.
    let mut len = fds.len();
    fds.resize_with(fds.capacity(), || PollFd::new(&bus, PollFlags::empty()));
    server.exec_sources(&mut fds, &mut len);
    fds.truncate(len);
    // The listener rests after a failed accept: it keeps no slot, so a
    // connection it cannot accept does not keep the level-triggered poll
    // returning (no spin). The poll's timeout re-arms it.
    if rest_until.is_none_or(|until| Instant::now() >= until) {
        fds.push(PollFd::new(listener, PollFlags::IN));
    }
    for conn in control.conns() {
        fds.push(PollFd::new(conn.stream(), conn.interest()));
    }
    // The feed's in-flight push, if any: the non-blocking bar push
    // waits here beside the bus (`OUT` while connecting or writing,
    // `IN` while reading the reply), so a stuck bar never stalls the
    // loop.
    let pending = feed.pending_poll();
    let pending_fd = pending.map(|(fd, _)| fd).unwrap_or(bus);
    let pending_interest = pending
        .map(|(_, interest)| interest)
        .unwrap_or(PollFlags::empty());
    if pending.is_some() {
        fds.push(PollFd::new(&pending_fd, pending_interest));
    }
    // The feed's socket watch, only while a send is owed and nothing
    // else waits: a bar started later wakes this poll once, and an idle
    // daemon holds no watch at all.
    let feed_fd = feed.poll_fd().unwrap_or(bus);
    let feed_at = if feed.poll_fd().is_some() {
        fds.push(PollFd::new(&feed_fd, PollFlags::IN));
        Some(fds.len() - 1)
    } else {
        None
    };
    let center_fd = extra.center.unwrap_or(bus);
    let dnd_fd = extra.dnd.unwrap_or(bus);
    let mut center_at = None;
    if extra.center.is_some() {
        fds.push(PollFd::new(&center_fd, PollFlags::IN));
        center_at = Some(fds.len() - 1);
    }
    let mut dnd_at = None;
    if extra.dnd.is_some() {
        fds.push(PollFd::new(&dnd_fd, PollFlags::IN));
        dnd_at = Some(fds.len() - 1);
    }
    let frost_fds = extra.frost.map(|fd| fd.unwrap_or(bus));
    let mut frost_at = [None, None];
    for (slot, (fd, wanted)) in frost_at.iter_mut().zip(frost_fds.iter().zip(extra.frost)) {
        if wanted.is_some() {
            fds.push(PollFd::new(fd, PollFlags::IN));
            *slot = Some(fds.len() - 1);
        }
    }
    let resolve_fd = extra.resolve.unwrap_or(bus);
    let mut resolve_at = None;
    if extra.resolve.is_some() {
        fds.push(PollFd::new(&resolve_fd, PollFlags::IN));
        resolve_at = Some(fds.len() - 1);
    }
    let icons_fd = extra.icons.unwrap_or(bus);
    let mut icons_at = None;
    if extra.icons.is_some() {
        fds.push(PollFd::new(&icons_fd, PollFlags::IN));
        icons_at = Some(fds.len() - 1);
    }
    let events_fd = extra.events.unwrap_or(bus);
    let mut events_at = None;
    if extra.events.is_some() {
        fds.push(PollFd::new(&events_fd, PollFlags::IN));
        events_at = Some(fds.len() - 1);
    }
    let toast_surface_fd = extra.toast_surface.unwrap_or(bus);
    let mut toast_surface_at = None;
    if extra.toast_surface.is_some() {
        fds.push(PollFd::new(&toast_surface_fd, PollFlags::IN));
        toast_surface_at = Some(fds.len() - 1);
    }
    let rest = rest_until.and_then(|until| until.checked_duration_since(Instant::now()));
    let timeout = poll_timeout(
        [stall, server.exec_poll_timeout(), rest, feed.poll_timeout()],
        timer.is_some(),
        deadline,
        Instant::now(),
    );
    let timespec = timeout.map(|left| Timespec {
        tv_sec: left.as_secs() as _,
        tv_nsec: left.subsec_nanos() as _,
    });
    let _ = poll(&mut fds, timespec.as_ref());
    let spoke = wayland_at.is_some_and(|at| !fds[at].revents().is_empty());
    // Only the Wayland fd: every other source stayed quiet.
    let alone = wayland_at.is_some_and(|at| spoke_alone(&fds, at));
    let toast_surface = toast_surface_at.is_some_and(|at| !fds[at].revents().is_empty());
    let fired = |at: Option<usize>| at.is_some_and(|at| !fds[at].revents().is_empty());
    Woke {
        wayland: spoke,
        feed_watch: fired(feed_at),
        only_wayland: alone,
        only_bus: spoke_alone(&fds, 0),
        center: fired(center_at),
        dnd: fired(dnd_at),
        frost: frost_at.into_iter().any(fired),
        resolve: fired(resolve_at),
        icons: fired(icons_at),
        events: fired(events_at),
        toast_surface,
    }
}

/// The poll's timeout: the soonest of `waits` (a stalled control peer's
/// deadline, a rule child without a pidfd, the listener's rest, the bar
/// feed's push or re-dial) and, when no expiry timer is held, the time to
/// `deadline` itself ([`expiry_fallback`]): the next expiry or relabel
/// still wakes a daemon that could not make its timerfd. `None` (sleep
/// until an fd speaks) when nothing is due.
pub(crate) fn poll_timeout(
    waits: [Option<Duration>; 4],
    timer_held: bool,
    deadline: Option<Instant>,
    now: Instant,
) -> Option<Duration> {
    waits
        .into_iter()
        .chain([expiry_fallback(timer_held, deadline, now)])
        .flatten()
        .min()
}

/// Whether the poll entry at `at` spoke and no other did.
fn spoke_alone(fds: &[rustix::event::PollFd<'_>], at: usize) -> bool {
    fds.get(at).is_some_and(|fd| !fd.revents().is_empty())
        && fds
            .iter()
            .enumerate()
            .all(|(other, fd)| other == at || fd.revents().is_empty())
}

/// What a turn knows when it decides whether to lay the stack out.
#[derive(Debug, Clone, Copy)]
struct LayoutInputs {
    /// Only the bus spoke (or the turn skipped the poll for the bus's
    /// staged work), and no other source did work.
    bus_only: bool,
    /// A Wayland-only wake while cards animate: a frame tick.
    frame_tick: bool,
    /// The store's live revision moved since the last layout.
    live_moved: bool,
    /// The popup asked for a layout (the compositor, the look, the
    /// config, the bell spots or the tether changed under it).
    refresh_due: bool,
    /// A time label on screen reached its boundary. The relabel timer is
    /// re-armed every turn with a floor, so a steady stream of bus calls
    /// could otherwise hold it off forever.
    relabel_due: bool,
}

/// The loop's memory for the layout decision: whether the turn being
/// served was started by the bus alone, whether another source did work
/// in it, and the live revision the stack was last laid out from.
#[derive(Debug, Default)]
struct LayoutGate {
    /// Set by the last poll (only the bus fd spoke) or a skipped poll
    /// (the bus's staged work); read by the next turn.
    next_bus_only: bool,
    /// This turn was started by the bus alone.
    bus_turn: bool,
    /// A source other than the bus did work this turn.
    stirred: bool,
    /// The live revision of the last layout (`None`: never laid out).
    laid_out: Option<u64>,
}

impl LayoutGate {
    /// A turn starts: it is the bus's alone if the last poll (or skipped
    /// poll) said so.
    fn begin_turn(&mut self) {
        self.bus_turn = std::mem::take(&mut self.next_bus_only);
        self.stirred = false;
    }

    /// A source other than the bus (the popup, toasts, the center, the
    /// control socket, quiet hours, a rule exec) did work this turn.
    fn stir(&mut self) {
        self.stirred = true;
    }

    /// The poll returned: the next turn is the bus's alone only if the bus
    /// fd spoke and nothing else did (a timeout, the timer or any other fd
    /// lays out).
    fn polled(&mut self, only_bus: bool) {
        self.next_bus_only = only_bus;
    }

    /// The turn skipped the poll for the bus's staged work or queued
    /// output: the next turn serves only the bus.
    fn skipped_poll(&mut self) {
        self.next_bus_only = true;
    }

    /// Whether this turn lays the stack out (see [`stack_layout_due`]),
    /// given the live `revision` and what the popup asks of the turn.
    fn due(&self, revision: u64, asks: crate::popup::LayoutAsks) -> bool {
        stack_layout_due(LayoutInputs {
            bus_only: self.bus_turn && !self.stirred,
            frame_tick: asks.frame_tick,
            live_moved: self.laid_out != Some(revision),
            refresh_due: asks.refresh_due,
            relabel_due: asks.relabel_due,
        })
    }

    /// The stack was laid out from `revision`.
    fn laid_out(&mut self, revision: u64) {
        self.laid_out = Some(revision);
    }
}

/// Whether the stack is laid out again this turn: always, unless the
/// turn was the bus's alone or a frame tick and neither the live set nor
/// the popup asked. The layout reads nothing else that a bus call or a
/// frame tick can change.
fn stack_layout_due(turn: LayoutInputs) -> bool {
    turn.live_moved || turn.refresh_due || turn.relabel_due || !(turn.bus_only || turn.frame_tick)
}

/// Reads a fired timerfd back to disarmed: edge-triggered peace.
fn drain_timer(timer: &rustix::fd::OwnedFd) {
    use rustix::io::read;
    let mut buf = [0u8; 8];
    let _ = read(timer, &mut buf);
}

#[cfg(test)]
mod tests;
