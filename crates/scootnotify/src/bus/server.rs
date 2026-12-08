//! The `org.freedesktop.Notifications` server: name ownership, the four
//! methods, the three signals.
//!
//! Ownership is `RequestName` with `DO_NOT_QUEUE`, never replacing and
//! never replaceable — without `ALLOW_REPLACEMENT` nobody takes the name
//! from us, without `REPLACE_EXISTING` we never take it from anyone. A
//! refusal names the owner (through `GetNameOwner`,
//! `GetConnectionUnixProcessID` and `/proc/PID/comm`) and exits 3, which
//! the unit turns into a stopped unit rather than a restart loop.
//!
//! Methods: `GetCapabilities` (body, body-markup, actions, icon-static —
//! not persistence: an expired popup's `NotificationClosed` invalidates
//! the id, and history is a local convenience that never keeps one
//! alive), `Notify` (all eight arguments, bounded), `CloseNotification`
//! (an unknown id gets the spec's empty D-Bus Error message),
//! `GetServerInformation` (`scootnotify`, `scoot`, the crate version,
//! `1.3`). Signals: `NotificationClosed` (reasons 1–4, the id
//! invalidated before the signal is sent), `ActionInvoked` (kept for the
//! control ticket's `msg invoke`; headless nothing sends it),
//! `ActivationToken` (pointer invocations only, in the popups ticket).
//! `org.freedesktop.DBus.Peer` and `Introspectable` answer as specified.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use scoot_dbus::conn::{self, Conn, Event};
use scoot_dbus::proto::{self, Reader, Writer, request, request_reply};

use crate::bus::notify::{self, NOTIFY_SIGNATURE};
use crate::config::Config;
use crate::control::protocol::{self, EventKind};
use crate::exec::{ExecRequest, Spawner};
use crate::model::dnd::{Dnd, Status};
use crate::model::store::{Closure, EntryError, IdFile, Store};
use crate::quiet::Quiet;

/// The bus name, object and interface: the spec's §2 service.
pub const BUS_NAME: &str = "org.freedesktop.Notifications";
pub const OBJECT_PATH: &str = "/org/freedesktop/Notifications";
pub const INTERFACE: &str = "org.freedesktop.Notifications";

/// The per-connection cap: 4 MiB fits a 1000x1000 RGBA `image-data`,
/// while scootbar stays at 1 MiB. Past it a call gets
/// `LimitsExceeded`, never silence.
pub const MAX_MESSAGE: usize = 4 * 1024 * 1024;

/// Sender apps remembered past `MAX_APPS`: unique names are
/// per-connection, so an unbounded map would be the flood's memory.
const MAX_APPS: usize = 1024;

/// How long one bus round trip waits: the daemon is local, and a bus
/// that never answers is a failed start, not a hang.
const ROUNDTRIP_TIMEOUT: Duration = Duration::from_secs(5);

/// The name is owned, by whom: printed, then exit 3.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Denied {
    /// The owner's unique name, or the bus name when even that failed.
    pub owner: String,
    /// The owner's pid, 0 when the bus would not say.
    pub pid: u32,
    /// `/proc/PID/comm`, empty when unreadable.
    pub comm: String,
}

impl Denied {
    /// The refusal: naming the owner, never taking over.
    pub fn report(&self) -> String {
        let who = if self.comm.is_empty() {
            self.owner.clone()
        } else {
            format!("{} (pid {})", self.comm, self.pid)
        };
        format!(
            "{BUS_NAME} is owned by {who}; scootnotify will not take it over. \
             Stop that daemon first and remove its D-Bus activation file, or it \
             will come back on the next notification."
        )
    }
}

/// Requests the name with `DO_NOT_QUEUE`: `Ok` when primary owner,
/// `Err` naming the owner otherwise. `conn` is connected but unnamed.
pub fn request_name(conn: &mut Conn) -> Result<(), Denied> {
    let mut body = Writer::new();
    body.str(BUS_NAME);
    body.u32(request::DO_NOT_QUEUE);
    let Some(arg) = body.take_body() else {
        return Err(Denied {
            owner: BUS_NAME.to_owned(),
            pid: 0,
            comm: String::new(),
        });
    };
    if conn
        .call(
            conn::BUS_NAME,
            conn::BUS_PATH,
            conn::BUS_INTERFACE,
            "RequestName",
            "su",
            &arg,
            0,
            1,
        )
        .is_err()
    {
        return Err(Denied {
            owner: BUS_NAME.to_owned(),
            pid: 0,
            comm: String::new(),
        });
    }
    let reply = wait_reply(conn, 1)?;
    if reply == request_reply::PRIMARY_OWNER {
        return Ok(());
    }
    Err(find_owner(conn))
}

/// One bus call to `reply`'s shape, or `Err` naming what failed.
///
/// Events that arrive with the reply (method calls, signals, anything
/// else) are parked back into the connection, never discarded: the
/// serve loop's first `pump` replays them.
fn wait_reply(conn: &mut Conn, token: u64) -> Result<u32, Denied> {
    let denied = || Denied {
        owner: BUS_NAME.to_owned(),
        pid: 0,
        comm: String::new(),
    };
    let start = Instant::now();
    loop {
        if conn.dead() || start.elapsed() > ROUNDTRIP_TIMEOUT {
            return Err(denied());
        }
        let (events, _) = conn.pump();
        // The reply may sit anywhere in the batch: park everything
        // else (before and after it), never discard.
        let mut parked = Vec::new();
        let mut answer = None;
        for event in events {
            match event {
                Event::Reply {
                    token: got,
                    signature,
                    body,
                } if got == token => {
                    answer = Some((signature, body));
                }
                event => parked.push(event),
            }
        }
        if let Some((signature, body)) = answer {
            conn.restash(parked);
            return proto::read_request_reply(&signature, &body).map_err(|()| denied());
        }
        conn.restash(parked);
        poll_in(conn);
    }
}

/// Who owns the name: the owner, its pid, its comm — each step
/// best-effort, degrading to the bus name rather than failing.
fn find_owner(conn: &mut Conn) -> Denied {
    let owner = bus_string(conn, "GetNameOwner", BUS_NAME).unwrap_or_else(|| BUS_NAME.to_owned());
    let pid = bus_uint(conn, "GetConnectionUnixProcessID", &owner).unwrap_or(0);
    let comm = if pid != 0 {
        std::fs::read_to_string(format!("/proc/{pid}/comm"))
            .map(|text| text.trim().to_owned())
            .unwrap_or_default()
    } else {
        String::new()
    };
    Denied { owner, pid, comm }
}

/// The longest an arrival waits for the bus to name its sender's process
/// (a dbus-daemon answers in well under a millisecond): past it the card
/// has no origin, and a body click falls back to names.
pub const ORIGIN_TIMEOUT: Duration = Duration::from_millis(100);

/// The most closes kept for the popup between two turns (a flood of
/// closes keeps the newest).
pub const MAX_CLOSED: usize = 64;

/// One bus string call (`GetNameOwner`): `None` when the bus errored.
/// Like [`wait_reply`], anything arriving with the answer is parked
/// for the serve loop's first turn, never discarded.
fn bus_string(conn: &mut Conn, member: &str, arg: &str) -> Option<String> {
    let mut body = Writer::new();
    body.str(arg);
    let arg = body.take_body()?;
    let token = 100;
    conn.call(
        conn::BUS_NAME,
        conn::BUS_PATH,
        conn::BUS_INTERFACE,
        member,
        "s",
        &arg,
        0,
        token,
    )
    .ok()?;
    let start = Instant::now();
    loop {
        if conn.dead() || start.elapsed() > ROUNDTRIP_TIMEOUT {
            return None;
        }
        let (events, _) = conn.pump();
        let mut parked = Vec::new();
        let mut answer: Option<Option<String>> = None;
        for event in events {
            match event {
                Event::Reply {
                    token: got, body, ..
                } if got == token => {
                    answer = Some(Reader::le(&body).str().ok().map(str::to_owned));
                }
                Event::CallError { token: got, .. } if got == token => {
                    answer = Some(None);
                }
                event => parked.push(event),
            }
        }
        if let Some(answer) = answer {
            conn.restash(parked);
            return answer;
        }
        conn.restash(parked);
        poll_in(conn);
    }
}

/// One bus uint call (`GetConnectionUnixProcessID`): `None` on error.
/// Like [`wait_reply`], anything arriving with the answer is parked
/// for the serve loop's first turn, never discarded.
fn bus_uint(conn: &mut Conn, member: &str, arg: &str) -> Option<u32> {
    bus_uint_within(conn, member, arg, ROUNDTRIP_TIMEOUT)
}

/// [`bus_uint`] giving up after `timeout`.
fn bus_uint_within(conn: &mut Conn, member: &str, arg: &str, timeout: Duration) -> Option<u32> {
    let mut body = Writer::new();
    body.str(arg);
    let arg = body.take_body()?;
    let token = 101;
    conn.call(
        conn::BUS_NAME,
        conn::BUS_PATH,
        conn::BUS_INTERFACE,
        member,
        "s",
        &arg,
        0,
        token,
    )
    .ok()?;
    let start = Instant::now();
    loop {
        if conn.dead() || start.elapsed() > timeout {
            return None;
        }
        let (events, _) = conn.pump();
        let mut parked = Vec::new();
        let mut answer: Option<Option<u32>> = None;
        for event in events {
            match event {
                Event::Reply {
                    token: got, body, ..
                } if got == token => {
                    answer = Some(Reader::le(&body).u32().ok());
                }
                Event::CallError { token: got, .. } if got == token => {
                    answer = Some(None);
                }
                event => parked.push(event),
            }
        }
        if let Some(answer) = answer {
            conn.restash(parked);
            return answer;
        }
        conn.restash(parked);
        poll_in(conn);
    }
}

/// Waits for the bus fd to read, briefly: the serve loop's patience
/// between pumps.
fn poll_in(conn: &Conn) {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    let fd = conn.as_fd();
    let mut fds = [PollFd::new(&fd, PollFlags::IN)];
    let timeout = Timespec {
        tv_sec: 0,
        tv_nsec: 20_000_000,
    };
    let _ = poll(&mut fds, Some(&timeout));
}

/// The introspection XML: the four methods, the three signals, and the
/// Peer/Introspectable halves.
pub const INTROSPECT_XML: &str = "<!DOCTYPE node PUBLIC \"-//freedesktop//DTD D-BUS Object Introspection 1.0//EN\" \
 \"http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd\">\n\
 <node>\n\
 <interface name=\"org.freedesktop.Notifications\">\n\
 <method name=\"GetCapabilities\"><arg direction=\"out\" type=\"as\"/></method>\n\
 <method name=\"Notify\"><arg direction=\"in\" type=\"s\"/><arg direction=\"in\" type=\"u\"/>\
 <arg direction=\"in\" type=\"s\"/><arg direction=\"in\" type=\"s\"/><arg direction=\"in\" type=\"s\"/>\
 <arg direction=\"in\" type=\"as\"/><arg direction=\"in\" type=\"a{sv}\"/><arg direction=\"in\" type=\"i\"/>\
 <arg direction=\"out\" type=\"u\"/></method>\n\
 <method name=\"CloseNotification\"><arg direction=\"in\" type=\"u\"/></method>\n\
 <method name=\"GetServerInformation\">\
 <arg direction=\"out\" type=\"s\"/><arg direction=\"out\" type=\"s\"/>\
 <arg direction=\"out\" type=\"s\"/><arg direction=\"out\" type=\"s\"/></method>\n\
 <signal name=\"NotificationClosed\"><arg type=\"u\"/><arg type=\"u\"/></signal>\n\
 <signal name=\"ActionInvoked\"><arg type=\"u\"/><arg type=\"s\"/></signal>\n\
 <signal name=\"ActivationToken\"><arg type=\"u\"/><arg type=\"s\"/></signal>\n\
 </interface>\n\
 <interface name=\"org.freedesktop.DBus.Peer\">\n\
 <method name=\"Ping\"/>\n\
 <method name=\"GetMachineId\"><arg direction=\"out\" type=\"s\"/></method>\n\
 </interface>\n\
 <interface name=\"org.freedesktop.DBus.Introspectable\">\n\
 <method name=\"Introspect\"><arg direction=\"out\" type=\"s\"/></method>\n\
 </interface>\n\
 </node>\n";

/// The server: the store, the sender-app memory for the close policy,
/// and the method routing.
pub struct Server {
    store: Store,
    /// Unique sender to its last `app_name`: `CloseNotification` carries
    /// only an id, so the same-app half of the policy reads here.
    apps: HashMap<String, String>,
    /// Each unique sender's process ancestry, asked once ([`Server::origin_of`]).
    origins: HashMap<String, Vec<u32>>,
    /// How long an arrival waits for the bus to name its sender's process.
    origin_timeout: Duration,
    /// scoot's socket for `list`'s window query; `None` reads the
    /// environment (`SCOOT_SOCKET`, else the runtime dir's), as scoot's
    /// own clients do. Set by tests to a fake scoot.
    scoot_socket: Option<std::path::PathBuf>,
    /// The closes signalled since the daemon last took them
    /// ([`Server::take_closed`]): why each card left, for its exit
    /// motion. At most [`MAX_CLOSED`].
    closed: Vec<Closure>,
    /// Whether arrival presents at once (headless: no surface to hide
    /// behind, so arrival is display). The popup daemon clears this: a
    /// card's clock starts on the frame callback for the commit that
    /// first contains it, and a card that arrives while locked or
    /// output-less waits with its clock stopped.
    present_on_arrival: bool,
    /// Control events queued where the store changes (arrivals, closes,
    /// invokes): the daemon loop drains these once a turn onto the
    /// subscribed control connections. Drained every turn, so a flood
    /// cannot grow this past one turn's worth.
    control: Vec<ControlEvent>,
    /// A rule's `exec` children, bounded at 4 and reaped by pidfd: the
    /// daemon loop polls [`Spawner::sources`] and calls
    /// [`Spawner::reap`].
    exec: Spawner,
    /// Who decides do-not-disturb (the user, quiet hours) and in which
    /// zone: the store holds the mode this decided.
    quiet: Quiet,
}

/// One queued control event: the subscriber kind it goes to, and the
/// line the daemon broadcasts.
pub struct ControlEvent {
    pub kind: EventKind,
    pub line: Vec<u8>,
}

impl Server {
    /// A server over `config`, reserving ids through `ids`.
    pub fn new(config: Config, ids: IdFile) -> Self {
        let quiet = Quiet::new(config.schedule());
        Self {
            quiet,
            store: Store::new(config, ids),
            apps: HashMap::new(),
            origins: HashMap::new(),
            origin_timeout: ORIGIN_TIMEOUT,
            scoot_socket: None,
            closed: Vec::new(),
            present_on_arrival: true,
            control: Vec::new(),
            exec: Spawner::default(),
        }
    }

    /// Drains the queued control events: the daemon loop broadcasts these
    /// once a turn, then drops what no subscriber took.
    pub fn take_control_events(&mut self) -> Vec<ControlEvent> {
        std::mem::take(&mut self.control)
    }

    /// Drains the rule `exec`s the last turn fired: the daemon loop
    /// spawns these.
    pub fn take_execs(&mut self) -> Vec<ExecRequest> {
        self.store.take_execs()
    }

    /// Spawns one rule `exec`: argv not shell, its own process group,
    /// reaped by pidfd, at most 4 running. `Err` is a line for the log.
    pub fn spawn_exec(&mut self, request: &ExecRequest) -> Result<(), String> {
        self.exec.spawn(request)
    }

    /// Reaps the rule `exec` children that exited.
    pub fn reap_exec(&mut self) {
        self.exec.reap();
    }

    /// Every running rule child's pidfd, for the poll set.
    pub fn exec_sources<'fd>(&'fd self, fds: &mut [rustix::event::PollFd<'fd>], len: &mut usize) {
        self.exec.sources(fds, len);
    }

    /// How long the loop may sleep while an exec child without a pidfd
    /// runs; `None` otherwise.
    pub fn exec_poll_timeout(&self) -> Option<std::time::Duration> {
        self.exec.poll_timeout()
    }

    /// The DND mode.
    pub fn dnd(&self) -> Dnd {
        self.store.dnd()
    }

    /// The user chose `dnd` at `now_ms` (CLOCK_REALTIME): it holds until
    /// quiet hours' next boundary (see [`crate::model::dnd`]). Applies it
    /// at once, queueing the event when the mode changed. Returns whether
    /// it changed.
    pub fn choose_dnd(&mut self, dnd: Dnd, now_ms: u64) -> bool {
        let now = secs(now_ms);
        self.quiet.choose(dnd, now);
        self.refresh_dnd(now_ms)
    }

    /// Re-reads the mode from its deciders at `now_ms` and applies it,
    /// queueing the event when it changed: the daemon calls this every
    /// turn (cheap without quiet hours), and before each `Notify` so a
    /// late timer never lets a card through quiet hours. Returns whether
    /// it changed.
    pub fn refresh_dnd(&mut self, now_ms: u64) -> bool {
        let status = self.quiet.refresh(secs(now_ms));
        if !self.store.set_dnd(status.dnd) {
            return false;
        }
        self.push_dnd(status);
        true
    }

    /// The mode in force, why, and until when (as last refreshed).
    pub fn dnd_status(&self) -> Status {
        self.quiet.status()
    }

    /// Quiet hours and their zone: the reply to `dnd` shows these, and a
    /// reload replaces the schedule through [`Server::reconfigure_quiet`].
    pub fn quiet(&self) -> &Quiet {
        &self.quiet
    }

    /// Reads quiet hours in the environment's zone; a problem is a line
    /// for the log.
    pub fn use_local_zone(&mut self) -> Option<String> {
        self.quiet.use_local_zone()
    }

    /// Reads quiet hours in `tz` (tests).
    pub fn set_quiet_tz(&mut self, tz: scoot_rt::tz::tzif::Tz) {
        self.quiet.set_tz(tz);
    }

    /// A reload's quiet hours: the user's manual choice survives. The
    /// mode is re-applied at once.
    pub fn reconfigure_quiet(&mut self, now_ms: u64) {
        let schedule = self.store.config().schedule();
        self.quiet.set_schedule(schedule, secs(now_ms));
        self.refresh_dnd(now_ms);
    }

    /// When the mode next changes by itself (Unix seconds), for the
    /// daemon's realtime timer.
    pub fn dnd_wake(&self) -> Option<i64> {
        self.quiet.wake()
    }

    /// Queues the `dnd` event for `status`.
    fn push_dnd(&mut self, status: Status) {
        let mut line = Vec::new();
        protocol::write_event(
            &mut line,
            &protocol::Event::Dnd {
                dnd: status.dnd.name(),
                source: status.source.name(),
                until: status.until.map(ms_of),
            },
        );
        self.control.push(ControlEvent {
            kind: EventKind::Dnd,
            line,
        });
    }

    /// Queues the `center` event: the notification center opened (its
    /// first frame is on screen) or closed.
    pub fn push_center(&mut self, open: bool) {
        let mut line = Vec::new();
        protocol::write_event(&mut line, &protocol::Event::Center { open });
        self.control.push(ControlEvent {
            kind: EventKind::Center,
            line,
        });
    }

    /// Signals the closes the store owes for open history entries a
    /// change evicted (reason 4), and queues their `close` events. The
    /// handlers call this after every change; the daemon loop calls it
    /// once a turn as well, so nothing owed waits past the turn.
    pub fn signal_history_closures(&mut self, conn: &mut Conn) {
        for closure in self.store.take_history_closures() {
            self.signal_closed(conn, closure);
            self.push_close(closure);
        }
    }

    /// Queues a `notify` event for `id`'s arrival, shown as `list` shows
    /// it. Nothing is queued when the id is already gone (it cannot be:
    /// the caller just stored it).
    fn push_notify(&mut self, id: u32, now: Instant, now_ms: u64) {
        let Some(note) = self.store.get(id) else {
            return;
        };
        let output = self.store.output_for(note);
        let mut line = Vec::new();
        protocol::write_event(
            &mut line,
            &protocol::Event::Notify {
                notification: Box::new(protocol::view(note, now, now_ms, output, None)),
            },
        );
        self.control.push(ControlEvent {
            kind: EventKind::Notify,
            line,
        });
    }

    /// Queues a `close` event for `closure`.
    fn push_close(&mut self, closure: Closure) {
        let mut line = Vec::new();
        protocol::write_event(
            &mut line,
            &protocol::Event::Close {
                id: closure.id,
                reason: closure.reason.name(),
            },
        );
        self.control.push(ControlEvent {
            kind: EventKind::Close,
            line,
        });
    }

    /// Queues an `invoke` event.
    fn push_invoke(&mut self, id: u32, action: &str) {
        let mut line = Vec::new();
        protocol::write_event(&mut line, &protocol::Event::Invoke { id, action });
        self.control.push(ControlEvent {
            kind: EventKind::Invoke,
            line,
        });
    }

    /// Stops presenting on arrival: the popup daemon calls this when it
    /// owns a surface, and presents through [`Store::presented`] on the
    /// frame callback instead.
    pub fn set_present_on_arrival(&mut self, present: bool) {
        self.present_on_arrival = present;
    }

    /// The store, for the popup daemon's layout, hover and idle rules.
    pub fn store(&self) -> &Store {
        &self.store
    }

    /// The store, mutably: presenting, dismissing, invoking, pausing.
    pub fn store_mut(&mut self) -> &mut Store {
        &mut self.store
    }

    /// Routes one method call: replies, and queues the signals its
    /// closes emit. Never panics; a misshapen call is `InvalidArgs`, an
    /// unknown one `UnknownMethod`/`UnknownObject`. Nine arguments: a
    /// call names its sender, object, interface, member, body and time,
    /// like the protocol's own header.
    #[allow(clippy::too_many_arguments)]
    pub fn handle(
        &mut self,
        conn: &mut Conn,
        sender: &str,
        path: &str,
        interface: &str,
        member: &str,
        serial: u32,
        signature: &str,
        body: &[u8],
        now_ms: u64,
    ) {
        if path != OBJECT_PATH {
            conn.reply_error(sender, serial, "org.freedesktop.DBus.Error.UnknownObject");
            return;
        }
        match (interface, member, signature) {
            (INTERFACE, member, signature) => {
                self.handle_notify(conn, sender, member, serial, signature, body, now_ms)
            }
            ("org.freedesktop.DBus.Peer", member, signature) => {
                self.handle_peer(conn, sender, member, serial, signature);
            }
            ("org.freedesktop.DBus.Introspectable", "Introspect", "") => {
                self.answer_introspect(conn, sender, serial);
            }
            _ => {
                conn.reply_error(sender, serial, "org.freedesktop.DBus.Error.UnknownMethod");
            }
        }
        self.signal_history_closures(conn);
    }

    /// Answers `Introspect` with the interface XML.
    fn answer_introspect(&self, conn: &mut Conn, sender: &str, serial: u32) {
        let mut reply = Writer::new();
        reply.str(INTROSPECT_XML);
        let Some(arg) = reply.take_body() else {
            conn.reply_error(sender, serial, "org.freedesktop.DBus.Error.Failed");
            return;
        };
        conn.reply_return(sender, serial, "s", &arg);
    }

    /// Routes the notification interface's four methods.
    #[allow(clippy::too_many_arguments)]
    fn handle_notify(
        &mut self,
        conn: &mut Conn,
        sender: &str,
        member: &str,
        serial: u32,
        signature: &str,
        body: &[u8],
        now_ms: u64,
    ) {
        match member {
            "GetCapabilities" if signature.is_empty() => {
                let mut reply = Writer::new();
                let Some(cookie) = reply.open_array(4) else {
                    conn.reply_error(sender, serial, "org.freedesktop.DBus.Error.Failed");
                    return;
                };
                for capability in ["body", "body-markup", "actions", "icon-static"] {
                    reply.str(capability);
                }
                reply.close_array(cookie);
                let Some(arg) = reply.take_body() else {
                    conn.reply_error(sender, serial, "org.freedesktop.DBus.Error.Failed");
                    return;
                };
                conn.reply_return(sender, serial, "as", &arg);
            }
            "Notify" if signature == NOTIFY_SIGNATURE => {
                let mut reader = Reader::le(body);
                let Ok(incoming) = notify::parse(&mut reader, sender) else {
                    invalid(conn, sender, serial, "Notify needs (susssasa{sv}i)");
                    return;
                };
                self.remember_app(sender, &incoming.app_name);
                // Quiet hours decide this card: a boundary the timer has
                // not woken for yet still holds it.
                self.refresh_dnd(now_ms);
                let now = Instant::now();
                let (arrival, evicted) = self.store.notify(incoming, now, now_ms);
                // Headless arrival is display: the clock starts at once.
                // The popup daemon clears `present_on_arrival` and moves
                // this to the frame callback instead.
                if self.present_on_arrival
                    && let crate::model::store::Arrival::Shown { id, .. } = arrival
                {
                    self.store.presented(id, now, now_ms);
                }
                if let crate::model::store::Arrival::Shown { id, .. } = arrival {
                    self.push_notify(id, now, now_ms);
                    // Before the reply: the sender is still connected, so
                    // the bus can still name its process, and the process
                    // is still there to walk up from.
                    // Which window that is waits for a click or a `list`:
                    // nothing asks scoot on the way to the reply.
                    let chain = self.origin_of(conn, sender);
                    self.store.add_origin(id, chain);
                }
                // A held card (do-not-disturb, a rule's `hide`) waits in
                // the center: its click leads back to its window too.
                if let crate::model::store::Arrival::Held { id } = arrival {
                    let chain = self.origin_of(conn, sender);
                    self.store.add_held_origin(id, chain);
                }
                for closure in evicted.into_iter().chain(self.store.expired(now)) {
                    self.signal_closed(conn, closure);
                    self.push_close(closure);
                }
                let id = match arrival {
                    crate::model::store::Arrival::Shown { id, .. } => id,
                    crate::model::store::Arrival::Held { id } => id,
                    crate::model::store::Arrival::Suppressed { id } => id,
                };
                let mut reply = Writer::new();
                reply.u32(id);
                let Some(arg) = reply.take_body() else {
                    conn.reply_error(sender, serial, "org.freedesktop.DBus.Error.Failed");
                    return;
                };
                conn.reply_return(sender, serial, "u", &arg);
            }
            "CloseNotification" if signature == "u" => {
                let mut reader = Reader::le(body);
                let Ok(id) = reader.u32() else {
                    invalid(conn, sender, serial, "CloseNotification needs (u)");
                    return;
                };
                if !reader.exhausted() {
                    invalid(conn, sender, serial, "CloseNotification needs (u)");
                    return;
                }
                let app = self.apps.get(sender).map(String::as_str).unwrap_or("");
                match self.store.close(id, sender, app) {
                    Some(closure) => {
                        conn.reply_return(sender, serial, "", &[]);
                        self.signal_closed(conn, closure);
                        self.push_close(closure);
                    }
                    // The spec's empty D-Bus Error message for an id
                    // that no longer exists: a name, no body.
                    None => conn.reply_error(sender, serial, "org.freedesktop.DBus.Error.Failed"),
                }
            }
            "GetServerInformation" if signature.is_empty() => {
                let mut reply = Writer::new();
                reply.str("scootnotify");
                reply.str("scoot");
                reply.str(env!("CARGO_PKG_VERSION"));
                reply.str("1.3");
                let Some(arg) = reply.take_body() else {
                    conn.reply_error(sender, serial, "org.freedesktop.DBus.Error.Failed");
                    return;
                };
                conn.reply_return(sender, serial, "ssss", &arg);
            }
            _ => {
                if matches!(
                    member,
                    "GetCapabilities" | "Notify" | "CloseNotification" | "GetServerInformation"
                ) {
                    invalid(
                        conn,
                        sender,
                        serial,
                        "the arguments do not match the method",
                    );
                } else {
                    conn.reply_error(sender, serial, "org.freedesktop.DBus.Error.UnknownMethod");
                }
            }
        }
    }

    /// Routes the Peer half: `Ping` answers empty, `GetMachineId`
    /// answers the host's id.
    fn handle_peer(
        &mut self,
        conn: &mut Conn,
        sender: &str,
        member: &str,
        serial: u32,
        signature: &str,
    ) {
        match (member, signature) {
            ("Ping", "") => conn.reply_return(sender, serial, "", &[]),
            ("GetMachineId", "") => match machine_id() {
                Some(id) => {
                    let mut reply = Writer::new();
                    reply.str(&id);
                    match reply.take_body() {
                        Some(arg) => conn.reply_return(sender, serial, "s", &arg),
                        None => {
                            conn.reply_error(sender, serial, "org.freedesktop.DBus.Error.Failed")
                        }
                    }
                }
                None => invalid(conn, sender, serial, "no machine id on this host"),
            },
            _ => conn.reply_error(sender, serial, "org.freedesktop.DBus.Error.UnknownMethod"),
        }
    }

    /// The ancestry of `sender`'s process, nearest first
    /// ([`crate::origin::ancestry`]): asked of the bus once per unique name
    /// (names are never reused, so the answer is kept) and walked while the
    /// sender still waits for its `Notify` reply, so a `notify-send` that
    /// exits right after cannot race the walk. Empty when the bus does not
    /// answer within [`ORIGIN_TIMEOUT`] (or `origin_timeout` is zero).
    fn origin_of(&mut self, conn: &mut Conn, sender: &str) -> Vec<u32> {
        if let Some(chain) = self.origins.get(sender) {
            return chain.clone();
        }
        if self.origin_timeout.is_zero() {
            return Vec::new();
        }
        let chain = bus_uint_within(
            conn,
            "GetConnectionUnixProcessID",
            sender,
            self.origin_timeout,
        )
        .map(crate::origin::ancestry)
        .unwrap_or_default();
        if self.origins.len() > MAX_APPS {
            self.origins.clear();
        }
        self.origins.insert(sender.to_owned(), chain.clone());
        chain
    }

    /// The closes signalled since the last call, oldest first, drained
    /// into `out` (kept by the caller, so a turn allocates nothing once
    /// warm).
    pub fn take_closed(&mut self, out: &mut Vec<Closure>) {
        out.clear();
        out.append(&mut self.closed);
    }

    /// How long an arrival waits for its sender's pid (zero: never asks,
    /// and nothing asks scoot for a card's window either).
    pub fn set_origin_timeout(&mut self, timeout: Duration) {
        self.origin_timeout = timeout;
    }

    /// scoot's windows, asked once for a `list` reply to find each card's
    /// source in: `None` with origins off, without scoot, or past
    /// [`LOCATE_TIMEOUT`](crate::origin::LOCATE_TIMEOUT) each way.
    pub fn scoot_windows(&self) -> Option<Vec<crate::origin::Window>> {
        if self.origin_timeout.is_zero() || self.store.ordered().is_empty() {
            return None;
        }
        match &self.scoot_socket {
            Some(socket) => crate::origin::windows_at(socket, crate::origin::LOCATE_TIMEOUT),
            None => crate::origin::windows(),
        }
    }

    /// Whether origins can be resolved at all: `false` when the config
    /// turned the bus pid query off, which also turns the minimap mark off.
    pub fn sources_enabled(&self) -> bool {
        !self.origin_timeout.is_zero()
    }

    /// The scoot socket a source query uses: `None` means the
    /// environment's (`SCOOT_SOCKET`, else `XDG_RUNTIME_DIR/scoot.sock`).
    pub fn source_socket(&self) -> Option<std::path::PathBuf> {
        self.scoot_socket.clone()
    }

    /// Points `list`'s window query at `socket` instead of the
    /// environment's scoot.
    #[cfg(test)]
    pub(crate) fn set_scoot_socket(&mut self, socket: std::path::PathBuf) {
        self.scoot_socket = Some(socket);
    }

    /// "Go" to card `id`: the window it came from is focused and scrolled
    /// into view (the compositor's part; nothing happens without scoot or a
    /// match), then the notification's `default` action is invoked (the
    /// app's part, with `token` before it when the pointer minted one), or,
    /// without one, the card is dismissed. Returns whether the card was
    /// live.
    pub fn go_and_signal(&mut self, conn: &mut Conn, id: u32, token: Option<&str>) -> bool {
        let Some(note) = self.store.get(id) else {
            return false;
        };
        // (Not when origins are off, as in the tests: nothing asks scoot.)
        if !self.origin_timeout.is_zero() {
            let names = [note.desktop_entry.as_str(), note.app_name.as_str()];
            crate::origin::focus_source(&note.origin, &names);
        }
        let has_default = note.actions.iter().any(|pair| pair.key == "default");
        if has_default {
            self.invoke_and_signal(conn, id, "default", token);
        } else {
            self.dismiss_and_signal(conn, id);
        }
        true
    }

    /// "Go" to history entry `key` (a click on its body in the notification
    /// center, Enter on it): the window it came from is focused and scrolled
    /// into view (the compositor's part; nothing happens without scoot or a
    /// match), then an open entry's `default` action is invoked (the app's
    /// part, with `token` before it). When neither happened (no window
    /// found, no `default`), the entry is re-shown as a card instead, so a
    /// click always does something. Returns whether anything did.
    pub fn go_entry_and_signal(
        &mut self,
        conn: &mut Conn,
        key: u64,
        token: Option<&str>,
        now_ms: u64,
    ) -> bool {
        let Some(entry) = self.store.history().get(key) else {
            return false;
        };
        let has_default = entry.open && entry.actions.iter().any(|pair| pair.key == "default");
        // (Not when origins are off, as in the tests: nothing asks scoot.)
        let focused = !self.origin_timeout.is_zero() && {
            let names = [entry.desktop_entry.as_str(), entry.app_name.as_str()];
            crate::origin::focus_source(&entry.origin, &names).is_some()
        };
        if has_default
            && self
                .invoke_entry_and_signal(conn, key, "default", token)
                .is_ok()
        {
            return true;
        }
        if focused {
            return true;
        }
        self.restore_and_signal(conn, Some(key), now_ms).is_some()
    }

    /// Fires due expiries: invalidated first, signalled after.
    pub fn fire_expiries(&mut self, conn: &mut Conn) {
        for closure in self.store.expired(Instant::now()) {
            self.signal_closed(conn, closure);
            self.push_close(closure);
        }
    }

    /// Invokes `action` on `id` for a pointer click: the token (if any)
    /// first, then `ActionInvoked`, then the close the invoke caused
    /// (none for `resident` cards). Unknown ids and unknown keys invoke
    /// nothing. Returns whether anything went out.
    pub fn invoke_and_signal(
        &mut self,
        conn: &mut Conn,
        id: u32,
        action: &str,
        token: Option<&str>,
    ) -> bool {
        let Some(invocation) = self.store.invoke(id, action) else {
            return false;
        };
        self.push_invoke(invocation.id, &invocation.action);
        self.signal_action(conn, invocation.id, &invocation.action, token);
        if let Some(closure) = invocation.closed {
            self.signal_closed(conn, closure);
            self.push_close(closure);
        }
        true
    }

    /// Dismisses `id` for a right click or a body click without a
    /// `default` action (reason 2). Returns whether anything went out.
    pub fn dismiss_and_signal(&mut self, conn: &mut Conn, id: u32) -> bool {
        let Some(closure) = self.store.dismiss(id) else {
            return false;
        };
        self.signal_closed(conn, closure);
        self.push_close(closure);
        true
    }

    /// Dismisses everything on screen for a middle click (reason 2 each).
    /// Returns how many went out.
    pub fn dismiss_all_and_signal(&mut self, conn: &mut Conn) -> usize {
        let ids = self.store.live_ids();
        let mut out = 0;
        for id in ids {
            if let Some(closure) = self.store.dismiss(id) {
                self.signal_closed(conn, closure);
                self.push_close(closure);
                out += 1;
            }
        }
        out
    }

    /// Re-shows the newest history entry as a new card with a new id
    /// (`msg restore`), presenting at once where headless. Returns the
    /// new id, or `None` when history is empty. Like a fresh arrival it
    /// queues the `notify` event and any eviction's close.
    pub fn restore_and_signal(
        &mut self,
        conn: &mut Conn,
        key: Option<u64>,
        now_ms: u64,
    ) -> Option<u32> {
        let now = Instant::now();
        let (id, evicted) = self.store.restore(key, now, now_ms)?;
        if self.present_on_arrival {
            self.store.presented(id, now, now_ms);
        }
        self.push_notify(id, now, now_ms);
        if let Some(closure) = evicted {
            self.signal_closed(conn, closure);
            self.push_close(closure);
        }
        self.signal_history_closures(conn);
        Some(id)
    }

    /// Invokes `action` on the open history entry `key` (the
    /// notification center's button, `msg invoke --entry`): the token (if
    /// any) first, then `ActionInvoked` for the id the client still
    /// holds, then the close it causes (none for `resident`). A closed
    /// entry, an unknown key or an unknown action sends nothing.
    pub fn invoke_entry_and_signal(
        &mut self,
        conn: &mut Conn,
        key: u64,
        action: &str,
        token: Option<&str>,
    ) -> Result<u32, EntryError> {
        let invocation = self.store.invoke_entry(key, action)?;
        self.push_invoke(invocation.id, &invocation.action);
        self.signal_action(conn, invocation.id, &invocation.action, token);
        if let Some(closure) = invocation.closed {
            self.signal_closed(conn, closure);
            self.push_close(closure);
        }
        Ok(invocation.id)
    }

    /// Clears the history entry `key`, closing it (reason 2) when it was
    /// open. Returns whether there was such an entry.
    pub fn clear_entry_and_signal(&mut self, conn: &mut Conn, key: u64) -> bool {
        match self.store.clear_entry(key) {
            None => false,
            Some(closure) => {
                if let Some(closure) = closure {
                    self.signal_closed(conn, closure);
                    self.push_close(closure);
                }
                true
            }
        }
    }

    /// Clears every history entry of `app`, closing the open ones
    /// (reason 2). Returns how many went.
    pub fn clear_app_and_signal(&mut self, conn: &mut Conn, app: &str) -> usize {
        let mut closed = Vec::new();
        let count = self.store.clear_app(app, &mut closed);
        for closure in closed {
            self.signal_closed(conn, closure);
            self.push_close(closure);
        }
        count
    }

    /// Clears the whole history ring, closing the open entries (reason
    /// 2). Returns how many went.
    pub fn clear_history_and_signal(&mut self, conn: &mut Conn) -> usize {
        let mut closed = Vec::new();
        let count = self.store.clear_history(&mut closed);
        for closure in closed {
            self.signal_closed(conn, closure);
            self.push_close(closure);
        }
        count
    }

    /// The earliest running deadline: the timerfd arms to this.
    pub fn earliest_deadline(&self) -> Option<Instant> {
        self.store.earliest_deadline()
    }

    /// Stores a card of the daemon's own (a refused config), as a
    /// `Notify` is stored: it shows, expires and enters history alike. For
    /// startup, with nothing live, so it can evict nothing.
    pub(crate) fn post_local(&mut self, incoming: notify::Incoming, now_ms: u64) {
        let now = Instant::now();
        let (arrival, _) = self.store.notify(incoming, now, now_ms);
        if let crate::model::store::Arrival::Shown { id, .. } = arrival {
            if self.present_on_arrival {
                self.store.presented(id, now, now_ms);
            }
            self.push_notify(id, now, now_ms);
        }
    }

    /// Remembers a sender's app for the close policy, pruning idle
    /// senders past the bound.
    fn remember_app(&mut self, sender: &str, app: &str) {
        if self.apps.len() > MAX_APPS {
            self.apps.clear();
        }
        self.apps.insert(sender.to_owned(), app.to_owned());
    }

    /// Queues `NotificationClosed(id, reason)`: the id is already
    /// invalidated, as the spec requires.
    fn signal_closed(&mut self, conn: &mut Conn, closure: Closure) {
        // The popup reads why each card left, for its exit motion.
        if self.closed.len() >= MAX_CLOSED {
            self.closed.remove(0);
        }
        self.closed.push(closure);
        let mut body = Writer::new();
        body.u32(closure.id);
        body.u32(closure.reason.code());
        if let Some(arg) = body.take_body() {
            conn.signal(OBJECT_PATH, INTERFACE, "NotificationClosed", "uu", &arg);
        }
    }

    /// Queues a pointer invocation's signals: the `ActivationToken`
    /// first, then `ActionInvoked`, as §9.2.3 orders them ("can be
    /// emitted before a ActionInvoked signal"). Without a minted token
    /// (no activation global, the compositor never answered) the invoke
    /// still goes out: the token is a may, the action is the click.
    pub fn signal_action(&self, conn: &mut Conn, id: u32, action: &str, token: Option<&str>) {
        if let Some(token) = token {
            let mut body = Writer::new();
            body.u32(id);
            body.str(token);
            if let Some(arg) = body.take_body() {
                conn.signal(OBJECT_PATH, INTERFACE, "ActivationToken", "us", &arg);
            }
        }
        let mut body = Writer::new();
        body.u32(id);
        body.str(action);
        if let Some(arg) = body.take_body() {
            conn.signal(OBJECT_PATH, INTERFACE, "ActionInvoked", "us", &arg);
        }
    }
}

/// An `InvalidArgs` error with a body: what the argument was, for the
/// client's user.
fn invalid(conn: &mut Conn, sender: &str, serial: u32, what: &str) {
    let mut body = Writer::new();
    body.str(what);
    match body.take_body() {
        Some(arg) => conn.reply_error_body(
            sender,
            serial,
            "org.freedesktop.DBus.Error.InvalidArgs",
            "s",
            &arg,
        ),
        None => conn.reply_error(sender, serial, "org.freedesktop.DBus.Error.InvalidArgs"),
    }
}

/// The host's machine id: `/etc/machine-id`, else the D-Bus one.
fn machine_id() -> Option<String> {
    for path in ["/etc/machine-id", "/var/lib/dbus/machine-id"] {
        if let Ok(text) = std::fs::read_to_string(path) {
            let id = text.lines().next().unwrap_or("").trim().to_owned();
            if !id.is_empty() {
                return Some(id);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests;

/// CLOCK_REALTIME ms to Unix seconds (floor), saturating.
fn secs(ms: u64) -> i64 {
    i64::try_from(ms / 1000).unwrap_or(i64::MAX)
}

/// Unix seconds to ms, for the wire (negative instants read as 0).
fn ms_of(secs: i64) -> u64 {
    u64::try_from(secs).unwrap_or(0).saturating_mul(1000)
}
