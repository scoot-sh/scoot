//! One multiplexed session-bus connection, on a poll-loop fd.
//!
//! The shape the spike decided (`https://linear.app/yackey-labs/document/d-bus-client-spike-hand-rolled-vs-zbus-vs-libdbus-f307ff997dff`):
//! a single connection per bar process, a pending-call table keyed by
//! serial (replies must be demultiplexed — server signals arrive between
//! a call and its reply), match-rule multiplexing, and central
//! `NameOwnerChanged` tracking, all with no thread and no timer. The
//! socket fd is a poll-loop source like the netlink ones; reads and
//! writes never block past what is ready.
//!
//! Two phases: `connect` does the blocking set-up (auth, `Hello`) with
//! timeouts, or [`dial`] the same set-up a step at a time on the
//! caller's `poll` ([`Dial`], for an app that must never wait on a bus),
//! then hands over a nonblocking [`Conn`]. Everything after is
//!`call` (queue a call with a caller token) and [`Conn::pump`] (flush,
//!read, and report [`Event`]s with owned data). Replies correlate by the
//! token the call carried; signals and incoming method calls arrive as
//! events for the consumer (the tray) to dispatch.
//!
//! A header that is not a message, or an I/O error, kills the connection
//! ([`Conn::dead`]); recovery (reconnect, re-acquire, re-match) belongs to
//! the consumer, which owns the retry policy. A valid message past the
//! connection's cap ([`Conn::set_max_message`], [`proto::MAX_MESSAGE`] by
//! default, up to the spec's 128 MiB) is skipped whole, and a flood is read
//! only as far as the watermark, the rest waiting in the socket: neither
//! costs the connection, since a peer, not the bus, decides what is sent.
//! While such a message is being discarded, one turn reads a bounded amount
//! (a sender that outruns the reader holds one turn, not the bar). A
//! skipped method call is answered
//! `org.freedesktop.DBus.Error.LimitsExceeded`, so its caller never hangs
//! on a reply that will not come.

use std::io::{Read, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::proto::{self, Kind, Message, Writer, check_name, frame_at, frame_header};

/// The most messages one [`Conn::pump`] reports: a storm is bounded
/// reads and bounded work per call. The consumer re-pumps while capped,
/// so a legitimate burst (thirty items answering at once) still drains
/// in its turn; a sustained flood backs up in the socket (the watermark),
/// and is worked a turn at a time, never a lost connection.
pub const MAX_EVENTS_PER_TURN: usize = 64;

/// The most calls waiting for a reply: past this `call` is refused and
/// the consumer tries again after the next turn.
pub const MAX_PENDING: usize = 64;

/// [`Event::Dropped`] with this instead of a token: the skipped reply
/// answers some call, and the table cannot say which. No flight carries
/// it (slots are small indexes), so matching on it is matching on the
/// unknown.
pub const DROPPED_UNKNOWN: u64 = u64::MAX;

/// Reads stop once this much past the connection's cap is staged,
/// leaving the rest in the kernel's socket buffer (the sender backs up,
/// not the bar): one whole capped message and a read's worth, so the
/// largest message still completes. A flood is worked a turn at a time,
/// never a lost connection.
const READ_WATERMARK_EXTRA: usize = 64 * 1024;

/// The most one [`Conn::pump`] reads while discarding a message past the
/// connection's cap: a sender that outruns the reader holds one turn this
/// long, and the rest waits in the socket (the poll is woken for it, see
/// [`Conn::has_staged_work`]). Reads of ordinary messages are still
/// bounded by the watermark alone.
const DISCARD_BUDGET_PER_PUMP: usize = 256 * 1024;

/// A message past [`proto::MAX_MESSAGE`] has its header fields read, to
/// learn what it answers, only when they are this small; a message with
/// larger fields is skipped unread.
const MAX_OVERSIZE_FIELDS: usize = 64 * 1024;

/// The whole blocking set-up (auth, `Hello`) waits this long at most, in
/// total, not per read: a daemon that is stopped, or a socket that
/// accepts and never answers, costs the bar this once per attempt and
/// never a reply at a time.
const SETUP_TIMEOUT: Duration = Duration::from_secs(2);

/// The bus's well-known name, object and interface.
pub const BUS_NAME: &str = "org.freedesktop.DBus";
pub const BUS_PATH: &str = "/org/freedesktop/DBus";
pub const BUS_INTERFACE: &str = "org.freedesktop.DBus";

/// Where the session bus listens: `DBUS_SESSION_BUS_ADDRESS` when it
/// names something this client dials (`unix:path=...` or
/// `unix:abstract=...`, `%xx` escapes decoded, parameters after `,`
/// and further `;`-separated addresses ignored), else the runtime
/// directory's `bus` when no address is set at all. A filesystem path
/// wins over an abstract name when the address names both (the rule
/// before abstract names were dialled); an address that names neither
/// (`tcp:`, `autolaunch:`) is `Err(())`: refused, never silently
/// replaced by another bus that happens to exist at the default place.
/// An abstract name that is empty or holds a NUL is no name, so it is
/// refused the same way. The argument is the address (the env lookup is
/// the caller's), so tests never touch the environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BusAddr {
    /// The socket's filesystem path.
    Path(PathBuf),
    /// The socket's Linux abstract-namespace name (without the leading
    /// NUL the kernel adds).
    Abstract(Vec<u8>),
}

pub fn bus_addr_for(address: Option<&std::ffi::OsStr>) -> Result<BusAddr, ()> {
    use std::os::unix::ffi::OsStrExt;
    let Some(address) = address.filter(|address| !address.is_empty()) else {
        return Ok(BusAddr::Path(runtime_dir().join("bus")));
    };
    let mut abstract_name: Option<Vec<u8>> = None;
    for part in address.as_encoded_bytes().split(|byte| *byte == b';') {
        let Some(unix) = part.strip_prefix(b"unix:") else {
            continue;
        };
        for param in unix.split(|byte| *byte == b',') {
            if let Some(path) = param.strip_prefix(b"path=") {
                let path = unescape(path);
                if !path.is_empty() {
                    return Ok(BusAddr::Path(PathBuf::from(std::ffi::OsStr::from_bytes(
                        &path,
                    ))));
                }
            } else if abstract_name.is_none()
                && let Some(name) = param.strip_prefix(b"abstract=")
            {
                let name = unescape(name);
                if !name.is_empty() && !name.contains(&0) {
                    abstract_name = Some(name);
                }
            }
        }
    }
    abstract_name.map(BusAddr::Abstract).ok_or(())
}

/// Where the session bus listens: `DBUS_SESSION_BUS_ADDRESS` when it
/// names a filesystem path (`unix:path=...`, `%xx` escapes decoded,
/// parameters after `,` and further `;`-separated addresses ignored),
/// else the runtime directory's `bus` when no address is set at all.
/// An address that is set but has no path (`unix:abstract=...`, `tcp:`,
/// `autolaunch:`) is `Err(())`: refused, never silently replaced by
/// another bus that happens to exist at the default place. The argument
/// is the address (the env lookup is the caller's), so tests never touch
/// the environment.
pub fn bus_path_for(address: Option<&std::ffi::OsStr>) -> Result<PathBuf, ()> {
    match bus_addr_for(address) {
        Ok(BusAddr::Path(path)) => Ok(path),
        _ => Err(()),
    }
}

/// A D-Bus address value with its `%xx` escapes decoded (a malformed
/// escape is kept as it is).
fn unescape(value: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(value.len());
    let mut at = 0;
    while at < value.len() {
        let hex = |byte: u8| char::from(byte).to_digit(16);
        if value[at] == b'%'
            && at + 2 < value.len()
            && let (Some(high), Some(low)) = (hex(value[at + 1]), hex(value[at + 2]))
        {
            out.push((high * 16 + low) as u8);
            at += 3;
            continue;
        }
        out.push(value[at]);
        at += 1;
    }
    out
}

/// The session bus's address from the environment.
pub fn bus_addr() -> Result<BusAddr, ()> {
    bus_addr_for(std::env::var_os("DBUS_SESSION_BUS_ADDRESS").as_deref())
}

/// The well-known system bus socket: what BlueZ listens on.
pub const SYSTEM_BUS_PATH: &str = "/run/dbus/system_bus_socket";

/// Where the system bus listens: `DBUS_SYSTEM_BUS_ADDRESS` when it
/// names a filesystem path (the same `unix:path=` parsing as the session
/// bus), else [`SYSTEM_BUS_PATH`]. Unlike the session bus, a set address
/// with no path falls back to the socket rather than refusing: the system
/// bus has a fixed place, and a pathless address is a stranger
/// configuration, not a refusal of another bus. The argument is the
/// address (the env lookup is the caller's), so tests never touch the
/// environment.
pub fn system_bus_path_for(address: Option<&std::ffi::OsStr>) -> PathBuf {
    let set = address.is_some_and(|address| !address.is_empty());
    if !set {
        return PathBuf::from(SYSTEM_BUS_PATH);
    }
    bus_path_for(address).unwrap_or_else(|()| PathBuf::from(SYSTEM_BUS_PATH))
}

/// The system bus's path from the environment.
pub fn system_bus_path() -> PathBuf {
    system_bus_path_for(std::env::var_os("DBUS_SYSTEM_BUS_ADDRESS").as_deref())
}

/// The runtime directory, homed where every build sees it: the leaf
/// [`scoot_rt::runtime_dir`], re-exported here so a consumer of this
/// crate reads the same directory the link waits on.
pub use scoot_rt::runtime_dir;
/// Why the set-up failed: `Refused` is the bus saying no (or speaking
/// out of turn), with what it said; `Busy` is a bus whose listen queue
/// was full when a [`dial`] came, there but taking no one now.
#[derive(Debug)]
pub enum SetupError {
    Io(std::io::Error),
    Refused(&'static str),
    Busy,
}

impl core::fmt::Display for SetupError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "bus {error}"),
            Self::Refused(why) => write!(f, "bus refused: {why}"),
            Self::Busy => write!(f, "bus busy: it is not taking connections now"),
        }
    }
}

impl From<std::io::Error> for SetupError {
    fn from(error: std::io::Error) -> Self {
        match error.kind() {
            // The socket's timeout firing: the bus did not answer, which
            // is a refusal in all but name.
            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut => {
                Self::Refused("the bus did not answer in time")
            }
            _ => Self::Io(error),
        }
    }
}

/// Bounds the next blocking read or write on `stream` by what is left of
/// `deadline`: the set-up's timeout is a total, so a bus that answers one
/// byte at a time cannot stretch it.
fn bound(stream: &UnixStream, deadline: Instant) -> Result<(), SetupError> {
    let left = deadline
        .checked_duration_since(Instant::now())
        .filter(|left| !left.is_zero())
        .ok_or(SetupError::Refused("the bus did not answer in time"))?;
    stream.set_read_timeout(Some(left))?;
    stream.set_write_timeout(Some(left))?;
    Ok(())
}

/// What `call` could not queue: the pending table is full, or the
/// message did not fit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallError {
    Full,
    TooLarge,
}

/// One turn's report: replies correlated by the caller's token, signals
/// and incoming method calls with owned data. Bodies are cloned (bus
/// traffic is rare — registrations and icon changes — never per frame),
/// header strings only where the consumer matches on them.
#[derive(Debug)]
pub enum Event {
    /// A method return for the call that carried `token`.
    Reply {
        token: u64,
        signature: String,
        body: Vec<u8>,
    },
    /// An error reply for the call that carried `token`.
    CallError { token: u64, name: String },
    /// The reply to the call that carried `token` was past
    /// [`proto::MAX_MESSAGE`], and was skipped unread: the call is
    /// answered, with nothing the client can use. The connection lives.
    ///
    /// [`DROPPED_UNKNOWN`] instead of a token: the skipped reply's header
    /// fields were past what is read (or not little-endian), so no call
    /// can be named. Some call lost its answer; the consumer re-reads or
    /// gives up.
    Dropped { token: u64 },
    /// A signal the match rules asked for.
    Signal {
        sender: String,
        path: String,
        interface: String,
        member: String,
        signature: String,
        body: Vec<u8>,
    },
    /// A method call addressed to us (the watcher object): the consumer
    /// answers with [`Conn::reply_return`] or [`Conn::reply_error`].
    MethodCall {
        sender: String,
        path: String,
        interface: String,
        member: String,
        serial: u32,
        signature: String,
        body: Vec<u8>,
    },
}

/// A call waiting for its reply: the serial it went out with, the
/// destination it was made of (a reply from anyone else is refused),
/// the consumer's token, and when it was sent (for [`Conn::expire`]).
#[derive(Debug)]
struct Pending {
    serial: u32,
    callee: std::borrow::Cow<'static, str>,
    token: u64,
    sent: Instant,
}

/// What an over-cap message (header only) is: the unknown case is
/// silent where the unreadable-fields case still drops unknown (see
/// [`Conn::unknown_reply`]) — there the serial cannot even be read,
/// while here it was read and matches nothing waiting.
#[derive(Debug, PartialEq, Eq)]
enum Oversize {
    /// The call it answers, leaving the pending table.
    Matched(u64),
    /// Its serial matches a pending call, but its sender is not the
    /// callee: refused like a normal-size forgery (warned once, flight
    /// kept), never a mass release of everything waiting.
    Refused,
    /// An over-cap method call: answered [`LIMITS_EXCEEDED`] below, so no
    /// `Dropped` event (the caller gets its error, not our loss report).
    CallAnswered,
    /// It answers nothing waiting (not a reply, no serial, or a serial
    /// matching no pending call): silent.
    Unknown,
}

/// An over-cap method call is answered this, never silence: without it
/// the caller waits for its own timeout (libnotify's default is 25 s).
pub const LIMITS_EXCEEDED: &str = "org.freedesktop.DBus.Error.LimitsExceeded";

/// Whether a reply from `sender` may answer the call made of `callee`:
/// the bus answers its own calls, a unique name answers calls made of
/// it, and anything may answer a call made of a well-known name (who
/// holds it now is the bus's business, not this client's). The bus's own
/// name is accepted for any callee: a unique-name owner that disconnects
/// mid-call is answered by the daemon itself (measured 2026-10-03 on
/// dbus-daemon 1.16.2: an `Error.NoReply` from `org.freedesktop.DBus`),
/// and a peer cannot send as the bus — the daemon stamps `sender` itself
/// (measured the same day: a hand-framed reply claiming the bus's name
/// arrived stamped with the forger's unique name, and was refused). No
/// sender header at all (a scripted peer; never a daemon, which always
/// sets one) is nothing to check against.
fn sender_matches(callee: &str, sender: Option<&str>) -> bool {
    let Some(sender) = sender else {
        return true;
    };
    if sender == BUS_NAME {
        return true;
    }
    if callee == BUS_NAME {
        return sender == BUS_NAME;
    }
    if callee.starts_with(':') {
        return sender == callee;
    }
    true
}

/// The header fields' length of a framed message, in its own byte order:
/// the frame is validated, so the flag is `l` or `B`, and a big-endian
/// length read as little-endian is garbage.
fn fields_len(header: &[u8]) -> u32 {
    let bytes = [header[12], header[13], header[14], header[15]];
    if header[0] == b'l' {
        u32::from_le_bytes(bytes)
    } else {
        u32::from_be_bytes(bytes)
    }
}

/// The connection: the socket, the staging buffers, the pending-call
/// table. All reads and writes past `connect` are nonblocking.
#[derive(Debug)]
pub struct Conn {
    stream: UnixStream,
    unique: String,
    serial: u32,
    staged: Vec<u8>,
    outbox: Vec<u8>,
    pending: Vec<Pending>,
    dead: bool,
    /// A message past this many bytes is skipped whole (and answered
    /// [`LIMITS_EXCEEDED`] when it is a method call): [`proto::MAX_MESSAGE`]
    /// unless the consumer raised it with [`Conn::set_max_message`].
    max_message: usize,
    /// Set while the blocking set-up runs: every read and write is
    /// bounded by what is left of it.
    deadline: Option<Instant>,
    /// Bytes of a message past [`proto::MAX_MESSAGE`] still to be
    /// discarded as they arrive.
    discard: usize,
    /// Reads stopped at the watermark with more waiting in the
    /// socket: the consumer pumps again at once.
    backlog: bool,
    /// An over-cap message was said once, not per message.
    said_oversize: bool,
    /// A refused forged reply was said once, not per message.
    said_forged: bool,
    /// Signals that arrived during the blocking set-up, delivered on the
    /// first [`Conn::pump`].
    stashed: Vec<Event>,
    /// Where signals and replies are built: kept, so sending one costs
    /// no allocation once it has grown.
    scratch: Writer,
}

impl Conn {
    /// A connection on `stream` with nothing said yet.
    fn fresh(stream: UnixStream, deadline: Option<Instant>) -> Self {
        Self {
            stream,
            unique: String::new(),
            serial: 0,
            staged: Vec::new(),
            outbox: Vec::new(),
            pending: Vec::new(),
            dead: false,
            max_message: proto::MAX_MESSAGE,
            deadline,
            discard: 0,
            backlog: false,
            said_oversize: false,
            said_forged: false,
            stashed: Vec::new(),
            scratch: Writer::new(),
        }
    }

    /// Parks events back for the next [`Conn::pump`]: the name-grant
    /// round trips park the method calls (and signals, and anything
    /// else) that arrive with the reply here instead of discarding
    /// them, so the serve loop's first turn replays what it would
    /// otherwise lose silently.
    pub fn restash(&mut self, events: Vec<Event>) {
        self.stashed.extend(events);
    }

    /// The daemon's unique name for us (`:1.42`).
    pub fn unique(&self) -> &str {
        &self.unique
    }

    /// Raises (or lowers) the message cap past which a message is skipped
    /// whole: scootnotify fits a 1000x1000 RGBA `image-data` under 4 MiB,
    /// while scootbar stays at the 1 MiB default. Clamped to 64 KiB at the
    /// bottom (a smaller cap could not stage one header) and the spec's
    /// 128 MiB at the top. The watermark and the outbox bound move with
    /// it (one capped message plus a read's worth staged; twice the cap
    /// queued).
    pub fn set_max_message(&mut self, cap: usize) {
        self.max_message = cap.clamp(64 * 1024, proto::MAX_WIRE);
    }

    /// The cap [`Conn::set_max_message`] set, or [`proto::MAX_MESSAGE`].
    pub fn max_message(&self) -> usize {
        self.max_message
    }

    /// Reads stop once this much is staged (see `READ_WATERMARK_EXTRA`).
    fn read_watermark(&self) -> usize {
        self.max_message.saturating_add(READ_WATERMARK_EXTRA)
    }

    /// Queued output past this is a dead connection: a bus that
    /// stopped reading while we owe it replies (a peer flooding us with
    /// calls) must not grow the outbox without bound. Twice the
    /// connection's cap, moving with [`Conn::set_max_message`].
    fn max_outbox(&self) -> usize {
        self.max_message.saturating_mul(2)
    }

    /// Whether a refusal or an I/O error killed the connection: the
    /// consumer reconnects.
    pub fn dead(&self) -> bool {
        self.dead
    }

    /// Whether the outbox holds bytes: the consumer polls for `OUT` too.
    pub fn want_write(&self) -> bool {
        !self.outbox.is_empty()
    }

    pub fn as_fd(&self) -> BorrowedFd<'_> {
        self.stream.as_fd()
    }

    /// Queues a method call, returning its serial. `body` is the already
    /// marshalled body with signature `body_sig`. `token` comes back on
    /// the reply event. Calls with [`proto::flag::NO_REPLY_EXPECTED`]
    /// take no pending slot (no reply arrives) and report no event.
    /// Nine arguments: a call names its destination, object, interface,
    /// member, body and reply wish, like the protocol's own header.
    #[allow(clippy::too_many_arguments)]
    pub fn call(
        &mut self,
        destination: &str,
        path: &str,
        interface: &str,
        member: &str,
        body_sig: &str,
        body: &[u8],
        flags: u8,
        token: u64,
    ) -> Result<u32, CallError> {
        if !self.pending_can_wait(flags) {
            return Err(CallError::Full);
        }
        let serial = self.next_serial();
        let mut writer = Writer::new();
        writer.begin_call(
            serial,
            destination,
            path,
            interface,
            member,
            body_sig,
            flags,
        );
        writer.raw(body);
        let message = writer.finish().ok_or(CallError::TooLarge)?;
        if self.waits_for_reply(flags) {
            self.pending.push(Pending {
                serial,
                callee: std::borrow::Cow::Owned(destination.to_owned()),
                token,
                sent: Instant::now(),
            });
        }
        self.outbox.extend_from_slice(&message);
        Ok(serial)
    }

    /// As [`Conn::call`], to a destination known when built, the message
    /// built in the buffer kept for it: no allocation once the waiting
    /// calls have had room for this one (what a call made on every key
    /// needs).
    #[allow(clippy::too_many_arguments)]
    pub fn call_static(
        &mut self,
        destination: &'static str,
        path: &str,
        interface: &str,
        member: &str,
        body_sig: &str,
        body: &[u8],
        flags: u8,
        token: u64,
    ) -> Result<u32, CallError> {
        if !self.pending_can_wait(flags) {
            return Err(CallError::Full);
        }
        let serial = self.next_serial();
        let writer = &mut self.scratch;
        writer.reset();
        writer.begin_call(
            serial,
            destination,
            path,
            interface,
            member,
            body_sig,
            flags,
        );
        writer.raw(body);
        let message = writer.finish_in_place().ok_or(CallError::TooLarge)?;
        self.outbox.extend_from_slice(message);
        if self.waits_for_reply(flags) {
            self.pending.push(Pending {
                serial,
                callee: std::borrow::Cow::Borrowed(destination),
                token,
                sent: Instant::now(),
            });
        }
        Ok(serial)
    }

    fn waits_for_reply(&self, flags: u8) -> bool {
        flags & proto::flag::NO_REPLY_EXPECTED == 0
    }

    fn pending_can_wait(&self, flags: u8) -> bool {
        !self.waits_for_reply(flags) || self.pending.len() < MAX_PENDING
    }

    /// Forgets the calls sent more than `max_age` ago and returns their
    /// tokens, so the consumer frees what it tracked under them. A peer
    /// that never answers would otherwise hold a slot for the life of
    /// the connection, and enough of them would starve every other call:
    /// no bus answers for it by default (measured: a stock dbus-daemon
    /// session.conf has no reply timeout, dbus-broker has none, and only a
    /// configured daemon limit does), and this client has no timeout of
    /// its own to fall back on.
    /// A reply that arrives late is dropped like any unknown serial.
    /// Called when the table is full, never on a timer: an idle bar
    /// stays at zero wakeups.
    pub fn expire(&mut self, max_age: Duration) -> Vec<u64> {
        let now = Instant::now();
        let mut tokens = Vec::new();
        self.pending.retain(|pending| {
            if now.saturating_duration_since(pending.sent) > max_age {
                tokens.push(pending.token);
                false
            } else {
                true
            }
        });
        tokens
    }

    /// Queues a method return for `to_serial` with a pre-marshalled body,
    /// addressed to `dest` (the call's sender): dbus-daemon 1.16.2 drops
    /// a reply with no destination silently (measured 2026-10-02: the
    /// bytes leave, nothing arrives, no error, no kick), while an
    /// addressed one arrives. An empty destination is omitted, as before.
    pub fn reply_return(&mut self, dest: &str, to_serial: u32, body_sig: &str, body: &[u8]) {
        let serial = self.next_serial();
        let writer = &mut self.scratch;
        writer.reset();
        if dest.is_empty() {
            writer.begin_return(serial, to_serial, body_sig);
        } else {
            writer.begin_return_to(serial, dest, to_serial, body_sig);
        }
        writer.raw(body);
        if let Some(message) = writer.finish_in_place() {
            self.outbox.extend_from_slice(message);
        }
    }

    /// Queues an error reply for `to_serial`, addressed to `dest` (see
    /// [`Conn::reply_return`]), with a pre-marshalled body of signature
    /// `body_sig`: what a limit or a bad argument tells the caller's user.
    /// An empty signature and body is the spec's empty D-Bus Error message
    /// (`CloseNotification` on an unknown id).
    pub fn reply_error_body(
        &mut self,
        dest: &str,
        to_serial: u32,
        name: &str,
        body_sig: &str,
        body: &[u8],
    ) {
        let serial = self.next_serial();
        let writer = &mut self.scratch;
        writer.reset();
        if dest.is_empty() {
            writer.begin_error(serial, to_serial, name, body_sig);
        } else {
            writer.begin_error_to(serial, dest, to_serial, name, body_sig);
        }
        writer.raw(body);
        if let Some(message) = writer.finish_in_place() {
            self.outbox.extend_from_slice(message);
        }
    }

    /// Queues an error reply for `to_serial`, addressed to `dest` (see
    /// [`Conn::reply_return`]).
    pub fn reply_error(&mut self, dest: &str, to_serial: u32, name: &str) {
        self.reply_error_body(dest, to_serial, name, "", &[]);
    }

    /// Bytes staged, unprocessed: a flood must never grow it past the
    /// read watermark.
    #[cfg(test)]
    pub fn staged_len(&self) -> usize {
        self.staged.len()
    }

    /// Bytes of the over-cap message still to discard: while it is
    /// nonzero the connection is mid-skip.
    #[cfg(test)]
    pub fn discard_pending(&self) -> usize {
        self.discard
    }

    /// The per-pump discard budget [`Conn::pump`] stops at.
    #[cfg(test)]
    pub const DISCARD_BUDGET: usize = DISCARD_BUDGET_PER_PUMP;

    /// The watermark reads stop at.
    #[cfg(test)]
    pub fn watermark(&self) -> usize {
        self.read_watermark()
    }

    /// Queues bytes as they are, with no framing or cap of this client's:
    /// the tests' way to send what a hostile or merely different peer
    /// would (a valid message past [`proto::MAX_MESSAGE`]). Always
    /// compiled, like the builders that call it from the apps' tests.
    pub fn queue_raw(&mut self, bytes: &[u8]) {
        self.outbox.extend_from_slice(bytes);
    }

    /// Queues a broadcast signal with a pre-marshalled body.
    pub fn signal(
        &mut self,
        path: &str,
        interface: &str,
        member: &str,
        body_sig: &str,
        body: &[u8],
    ) {
        let serial = self.next_serial();
        let writer = &mut self.scratch;
        writer.reset();
        writer.begin_signal(serial, path, interface, member, body_sig);
        writer.raw(body);
        if let Some(message) = writer.finish_in_place() {
            self.outbox.extend_from_slice(message);
        }
    }

    /// One turn on the fd: flushes the outbox, reads what is ready, and
    /// reports up to [`MAX_EVENTS_PER_TURN`] events with whether it
    /// stopped capped. Leftovers stay staged. Any refusal or I/O error
    /// past `WouldBlock` kills the connection instead of panicking it.
    pub fn pump(&mut self) -> (Vec<Event>, bool) {
        let mut events = core::mem::take(&mut self.stashed);
        if self.dead {
            return (events, false);
        }
        self.flush();
        if self.dead {
            return (events, false);
        }
        self.read_ready();
        if self.dead {
            return (events, false);
        }
        // The staged bytes are worked through a cursor and cut once at the
        // end: draining the front per message made a flood of small ones
        // quadratic (a megabyte moved for every hundred bytes read).
        let mut staged = core::mem::take(&mut self.staged);
        let mut at = 0;
        let dead = self.work_staged(&staged, &mut at, &mut events);
        staged.drain(..at);
        self.staged = staged;
        if dead {
            return (events, false);
        }
        // Capped with whole frames still staged, or reads stopped short of
        // the socket's end: the consumer re-pumps at once, so a burst
        // drains in its turn instead of stranding past what the next poll
        // wakes for.
        let capped = (events.len() >= MAX_EVENTS_PER_TURN
            && frame_at(&self.staged).ok().flatten().is_some())
            || self.backlog;
        (events, capped)
    }

    /// Turns the staged bytes from `at` on into events, up to
    /// [`MAX_EVENTS_PER_TURN`]; `at` moves past what was used. `true`
    /// when a header that is no message killed the connection.
    fn work_staged(&mut self, staged: &[u8], at: &mut usize, events: &mut Vec<Event>) -> bool {
        while events.len() < MAX_EVENTS_PER_TURN {
            if self.discard > 0 {
                let n = self.discard.min(staged.len() - *at);
                *at += n;
                self.discard -= n;
                if self.discard > 0 {
                    break;
                }
                continue;
            }
            let rest = &staged[*at..];
            let total = match frame_header(rest) {
                Ok(Some(total)) => total,
                Ok(None) => break,
                Err(()) => {
                    scoot_rt::print::warn(format_args!(
                        "{}: dbus: dropping a bus frame that is not a message",
                        crate::prog()
                    ));
                    self.dead = true;
                    return true;
                }
            };
            if total > self.max_message {
                // Valid, and more than this connection takes: skipped whole as
                // its bytes arrive. A reply says which call lost its answer;
                // a method call is answered LimitsExceeded, so its caller
                // never hangs on a reply that will not come.
                let fields = fields_len(rest) as usize;
                let prefix = 16 + fields + (8 - (16 + fields) % 8) % 8;
                let known = fields <= MAX_OVERSIZE_FIELDS;
                if known && rest.len() < prefix {
                    break;
                }
                if !self.said_oversize {
                    self.said_oversize = true;
                    scoot_rt::print::warn(format_args!(
                        "{}: dbus: skipping a {total}-byte message (more than {} are not read)",
                        crate::prog(),
                        self.max_message
                    ));
                }
                let dropped = if known {
                    match Self::oversize_message(&mut self.pending, &rest[..prefix]) {
                        Oversize::Matched(token) => Some(token),
                        // A forged over-cap reply is refused like a
                        // normal-size one (warned once, flight kept), never
                        // a mass release of everything waiting.
                        Oversize::Refused => {
                            self.refuse_forged();
                            None
                        }
                        Oversize::Unknown | Oversize::CallAnswered => None,
                    }
                } else {
                    Self::unknown_reply(&self.pending, rest[1])
                };
                if known {
                    self.answer_oversize_call(&rest[..prefix]);
                }
                self.discard = total;
                if let Some(token) = dropped {
                    events.push(Event::Dropped { token });
                }
                continue;
            }
            if rest.len() < total {
                break;
            }
            *at += total;
            if let Some(event) = self.dispatch(&rest[..total]) {
                events.push(event);
            }
        }
        false
    }

    /// Whether `pump` has more to do without the socket saying so: a whole
    /// message is staged past the events one turn takes, or reads stopped
    /// at the watermark. The consumer asks for `OUT` meanwhile, so the poll
    /// returns at once (a socket is nearly always writable) and the work
    /// goes on a turn at a time, the bar's other sources between.
    pub fn has_staged_work(&self) -> bool {
        if self.backlog {
            return true;
        }
        match frame_header(&self.staged) {
            Ok(Some(total)) => total > self.max_message || self.staged.len() >= total,
            _ => false,
        }
    }

    /// Drops as much of the message being skipped as is staged.
    fn apply_discard(&mut self) {
        let n = self.discard.min(self.staged.len());
        self.staged.drain(..n);
        self.discard -= n;
    }

    /// The token for a reply skipped unread: no call can be named, so the
    /// unknown one, and only when the skipped message answers some call
    /// still waiting (anything else — a call, a signal, or a reply to
    /// nothing waiting — answers nothing).
    fn unknown_reply(pending: &[Pending], kind: u8) -> Option<u64> {
        // MethodReturn | Error: the protocol's own codes, as
        // `proto::Kind::from_byte` reads them.
        if (kind == 2 || kind == 3) && !pending.is_empty() {
            Some(DROPPED_UNKNOWN)
        } else {
            None
        }
    }

    /// What an over-cap message (header only) is: the token of the call
    /// a reply answers, leaving the pending table, when its serial matches
    /// a pending call from its sender; [`Oversize::Refused`] when the
    /// serial matches but the sender is not the callee; [`Oversize::CallAnswered`]
    /// when it is a method call (answered [`LIMITS_EXCEEDED`] by the
    /// caller); [`Oversize::Unknown`] when it answers nothing waiting.
    fn oversize_message(pending: &mut Vec<Pending>, prefix: &[u8]) -> Oversize {
        let message = match Message::parse_header(prefix) {
            Ok(message) => message,
            Err(_) => return Oversize::Unknown,
        };
        if message.kind == Kind::MethodCall {
            return Oversize::CallAnswered;
        }
        if !matches!(message.kind, Kind::MethodReturn | Kind::Error) {
            return Oversize::Unknown;
        }
        let Some(reply_to) = message.reply_serial else {
            return Oversize::Unknown;
        };
        let Some(at) = pending
            .iter()
            .position(|waiting| waiting.serial == reply_to)
        else {
            return Oversize::Unknown;
        };
        if !sender_matches(&pending[at].callee, message.sender) {
            return Oversize::Refused;
        }
        Oversize::Matched(pending.remove(at).token)
    }

    /// Answers an over-cap method call [`LIMITS_EXCEEDED`], addressed to
    /// its sender: the daemon only delivers what is ours, so a method
    /// call in our socket is ours to answer. A call with no sender (a
    /// scripted peer, never a daemon) names nobody to answer, and stays
    /// silent. Queued for the next flush, like any reply.
    fn answer_oversize_call(&mut self, prefix: &[u8]) {
        let message = match Message::parse_header(prefix) {
            Ok(message) => message,
            Err(_) => return,
        };
        if message.kind != Kind::MethodCall {
            return;
        }
        let (Some(sender), serial) = (message.sender, message.serial) else {
            return;
        };
        if sender.is_empty() || serial == 0 {
            return;
        }
        self.reply_error(sender, serial, LIMITS_EXCEEDED);
    }

    /// Refuses a reply from anyone but the callee (dbus-daemon delivers an
    /// unsolicited one to the destination; dbus-broker does not): warned
    /// once, and the flight stays for the real answer.
    fn refuse_forged(&mut self) {
        if !self.said_forged {
            self.said_forged = true;
            scoot_rt::print::warn(format_args!(
                "{}: dbus: refusing a reply from a peer that was not called",
                crate::prog()
            ));
        }
    }

    /// Writes the outbox until it is empty or the socket would block. A
    /// real I/O error kills the connection.
    pub(crate) fn flush(&mut self) {
        while !self.outbox.is_empty() {
            match self.stream.write(&self.outbox) {
                Ok(0) => {
                    scoot_rt::print::warn(format_args!(
                        "{}: dbus: the bus closed under a write",
                        crate::prog()
                    ));
                    self.dead = true;
                    return;
                }
                Ok(n) => {
                    self.outbox.drain(..n);
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    if self.outbox.len() > self.max_outbox() {
                        scoot_rt::print::warn(format_args!(
                            "{}: dbus: the bus stopped reading; dropping the connection",
                            crate::prog()
                        ));
                        self.dead = true;
                    }
                    return;
                }
                Err(error) => {
                    scoot_rt::print::warn(format_args!(
                        "{}: dbus: bus write failed: {error}",
                        crate::prog()
                    ));
                    self.dead = true;
                    return;
                }
            }
        }
    }

    /// Reads what is ready into staging, up to the watermark, killing
    /// the connection only on a real I/O error. While a message past the
    /// cap is being discarded, one pump reads at most
    /// [`DISCARD_BUDGET_PER_PUMP`] more (a sender that outruns the reader
    /// holds one turn this long); the rest waits in the socket with
    /// `backlog` set, so the poll returns at once for it.
    fn read_ready(&mut self) {
        let mut chunk = [0u8; 8192];
        self.backlog = false;
        let mut read = 0;
        let watermark = self.read_watermark();
        loop {
            if self.staged.len() >= watermark {
                self.backlog = true;
                return;
            }
            if self.discard > 0 && read >= DISCARD_BUDGET_PER_PUMP {
                self.backlog = true;
                return;
            }
            match self.stream.read(&mut chunk) {
                Ok(0) => {
                    scoot_rt::print::warn(format_args!(
                        "{}: dbus: the bus went away",
                        crate::prog()
                    ));
                    self.dead = true;
                    return;
                }
                Ok(n) => {
                    self.staged.extend_from_slice(&chunk[..n]);
                    self.apply_discard();
                    read += n;
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => return,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(error) => {
                    scoot_rt::print::warn(format_args!(
                        "{}: dbus: bus read failed: {error}",
                        crate::prog()
                    ));
                    self.dead = true;
                    return;
                }
            }
        }
    }

    /// Sorts one frame into an event: replies by the pending table (and
    /// refused when their sender is not the callee), signals and incoming
    /// calls owned, anything else dropped. A refused frame kills the
    /// connection.
    fn dispatch(&mut self, frame: &[u8]) -> Option<Event> {
        let message = Message::parse(frame).ok()?;
        match message.kind {
            Kind::MethodReturn | Kind::Error => {
                let reply_to = message.reply_serial?;
                let at = self
                    .pending
                    .iter()
                    .position(|pending| pending.serial == reply_to)?;
                if !sender_matches(&self.pending[at].callee, message.sender) {
                    // A reply from anyone but the callee (dbus-daemon
                    // delivers an unsolicited one to the destination;
                    // dbus-broker does not): refused, and the flight stays
                    // for the real answer.
                    self.refuse_forged();
                    return None;
                }
                let token = self.pending.remove(at).token;
                if message.kind == Kind::Error {
                    return Some(Event::CallError {
                        token,
                        name: message
                            .error
                            .unwrap_or("org.freedesktop.DBus.Error.Failed")
                            .to_owned(),
                    });
                }
                Some(Event::Reply {
                    token,
                    signature: message.signature.to_owned(),
                    body: message.body.rest().to_vec(),
                })
            }
            Kind::Signal => Some(Event::Signal {
                sender: message.sender.unwrap_or("").to_owned(),
                path: message.path.unwrap_or("").to_owned(),
                interface: message.interface.unwrap_or("").to_owned(),
                member: message.member.unwrap_or("").to_owned(),
                signature: message.signature.to_owned(),
                body: message.body.rest().to_vec(),
            }),
            Kind::MethodCall => {
                // Addressed to us (the daemon only delivers what is ours:
                // our unique name or a well-known one we own, which it
                // does not rewrite). The consumer answers what is its
                // object and errors the rest.
                Some(Event::MethodCall {
                    sender: message.sender.unwrap_or("").to_owned(),
                    path: message.path.unwrap_or("").to_owned(),
                    interface: message.interface.unwrap_or("").to_owned(),
                    member: message.member.unwrap_or("").to_owned(),
                    serial: message.serial,
                    signature: message.signature.to_owned(),
                    body: message.body.rest().to_vec(),
                })
            }
        }
    }

    fn next_serial(&mut self) -> u32 {
        self.serial = self.serial.wrapping_add(1).max(1);
        self.serial
    }

    /// A blocking call for the set-up phase: queues the call and reads
    /// until its reply arrives, stashing signals and method calls for
    /// the first pump.
    /// `Err` is the error reply's name, or the set-up failure.
    pub fn roundtrip(
        &mut self,
        destination: &str,
        path: &str,
        interface: &str,
        member: &str,
        body_sig: &str,
        body: &[u8],
    ) -> Result<(String, Vec<u8>), SetupError> {
        let serial = self
            .call(destination, path, interface, member, body_sig, body, 0, 0)
            .map_err(|error| match error {
                CallError::Full => SetupError::Refused("the bus never answers"),
                CallError::TooLarge => SetupError::Refused("the set-up call does not fit"),
            })?;
        // The pending table's token is unused here (the serial is known);
        // drop the entry the blocking wait replaces.
        self.pending.pop();
        self.flush_blocking()?;
        loop {
            let frame = self.read_frame_blocking()?;
            let message =
                Message::parse(&frame).map_err(|_| SetupError::Refused("a bad set-up reply"))?;
            match message.kind {
                Kind::MethodReturn
                    if message.reply_serial == Some(serial)
                        && sender_matches(destination, message.sender) =>
                {
                    return Ok((message.signature.to_owned(), message.body.rest().to_vec()));
                }
                Kind::Error
                    if message.reply_serial == Some(serial)
                        && sender_matches(destination, message.sender) =>
                {
                    return Err(SetupError::Refused("the bus errored the set-up call"));
                }
                Kind::Signal => self.stashed.push(Event::Signal {
                    sender: message.sender.unwrap_or("").to_owned(),
                    path: message.path.unwrap_or("").to_owned(),
                    interface: message.interface.unwrap_or("").to_owned(),
                    member: message.member.unwrap_or("").to_owned(),
                    signature: message.signature.to_owned(),
                    body: message.body.rest().to_vec(),
                }),
                // A call that arrives during the set-up (nothing owns a
                // name yet, so only the scripted-bus shape reaches this)
                // is parked for the first pump, never discarded.
                Kind::MethodCall => self.stashed.push(Event::MethodCall {
                    sender: message.sender.unwrap_or("").to_owned(),
                    path: message.path.unwrap_or("").to_owned(),
                    interface: message.interface.unwrap_or("").to_owned(),
                    member: message.member.unwrap_or("").to_owned(),
                    serial: message.serial,
                    signature: message.signature.to_owned(),
                    body: message.body.rest().to_vec(),
                }),
                _ => {}
            }
        }
    }

    /// The set-up's deadline; an instant already past once it is over, so
    /// a blocking call made after it is refused, not unbounded.
    fn setup_deadline(&self) -> Instant {
        self.deadline.unwrap_or_else(Instant::now)
    }

    fn flush_blocking(&mut self) -> Result<(), SetupError> {
        while !self.outbox.is_empty() {
            bound(&self.stream, self.setup_deadline())?;
            match self.stream.write(&self.outbox) {
                Ok(0) => return Err(SetupError::Refused("the bus closed the set-up")),
                Ok(n) => {
                    self.outbox.drain(..n);
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    }

    fn read_frame_blocking(&mut self) -> Result<Vec<u8>, SetupError> {
        loop {
            match frame_at(&self.staged) {
                Ok(Some(len)) => return Ok(self.staged.drain(..len).collect()),
                Ok(None) => {}
                Err(()) => return Err(SetupError::Refused("a bad set-up frame")),
            }
            let mut chunk = [0u8; 8192];
            bound(&self.stream, self.setup_deadline())?;
            match self.stream.read(&mut chunk) {
                Ok(0) => return Err(SetupError::Refused("the bus closed the set-up")),
                Ok(n) => {
                    self.staged.extend_from_slice(&chunk[..n]);
                    if self.staged.len() > self.read_watermark() {
                        return Err(SetupError::Refused("the set-up never framed"));
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(error) => return Err(error.into()),
            }
        }
    }
}

/// Connects the session bus at `path`: dials, then runs [`setup`].
pub fn connect(path: &Path) -> Result<Conn, SetupError> {
    setup(UnixStream::connect(path)?)
}

/// Connects the session bus at the abstract name `name` (without the
/// leading NUL): dials in the Linux abstract namespace, then runs
/// [`setup`]. A name the kernel refuses (empty, NUL, too long) is a
/// refusal, said where the dial is retried.
pub fn connect_abstract(name: &[u8]) -> Result<Conn, SetupError> {
    use std::os::linux::net::SocketAddrExt;
    let addr = std::os::unix::net::SocketAddr::from_abstract_name(name)
        .map_err(|_| SetupError::Refused("a bad abstract bus name"))?;
    setup(UnixStream::connect_addr(&addr)?)
}

/// Runs the blocking set-up on an open stream: authenticates (`EXTERNAL`
/// with the empty initial response — the exact bytes `busctl` sends, per
/// the spike), says `Hello`, and returns the nonblocking connection with
/// our unique name. Blocking, bounded by timeouts: the set-up is a
/// handful of round trips on a local socket.
pub fn setup(stream: UnixStream) -> Result<Conn, SetupError> {
    let deadline = Instant::now() + SETUP_TIMEOUT;
    let mut stream = stream;
    bound(&stream, deadline)?;
    // The NUL byte starts SASL; the empty `AUTH EXTERNAL` (no hex uid)
    // is what both daemons accept.
    stream.write_all(&[0])?;
    stream.write_all(b"AUTH EXTERNAL\r\n")?;
    expect_line(&mut stream, deadline, "DATA")?;
    bound(&stream, deadline)?;
    stream.write_all(b"DATA\r\n")?;
    let ok = read_line(&mut stream, deadline)?;
    if !ok.starts_with("OK ") {
        return Err(SetupError::Refused("no OK to EXTERNAL"));
    }
    bound(&stream, deadline)?;
    stream.write_all(b"BEGIN\r\n")?;
    let mut conn = Conn::fresh(stream, Some(deadline));
    let (signature, body) = conn.roundtrip(BUS_NAME, BUS_PATH, BUS_INTERFACE, "Hello", "", &[])?;
    if signature != "s" {
        return Err(SetupError::Refused("Hello answered out of shape"));
    }
    let mut reader = proto::Reader::le(&body);
    let unique = reader
        .str()
        .map_err(|_| SetupError::Refused("Hello named nothing"))?;
    check_name(unique).map_err(|_| SetupError::Refused("Hello named badly"))?;
    conn.unique = unique.to_owned();
    conn.deadline = None;
    conn.stream.set_read_timeout(None)?;
    conn.stream.set_write_timeout(None)?;
    conn.stream.set_nonblocking(true)?;
    Ok(conn)
}

/// The token the set-up's `Hello` goes out with on a [`Dial`]: never a
/// consumer's, since the consumer has no connection until it is answered.
const HELLO_TOKEN: u64 = u64::MAX - 1;

/// A connection's set-up worked on the caller's `poll` instead of
/// blocking it: the same bytes as [`setup`] (`EXTERNAL` with the empty
/// initial response, `BEGIN`, `Hello`), sent and read as the socket is
/// ready. A bus that takes the connection and never answers costs this
/// descriptor and no wakeup; the caller's screen and keys go on meanwhile.
#[derive(Debug)]
pub struct Dial {
    conn: Conn,
    stage: Stage,
    /// The SASL line being read.
    line: Vec<u8>,
    /// The SASL bytes still to send.
    out: Vec<u8>,
}

/// Where a [`Dial`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// `AUTH EXTERNAL` sent: waiting for `DATA`.
    Data,
    /// `DATA` sent: waiting for `OK`.
    Ok,
    /// `BEGIN` and `Hello` sent: waiting for our name.
    Hello,
}

/// Dials the bus at `path` without blocking: a socket that cannot take
/// the connection now (its listen queue full) is [`SetupError::Busy`],
/// not waited on.
pub fn dial(path: &Path) -> Result<Dial, SetupError> {
    let addr = rustix::net::SocketAddrUnix::new(path)
        .map_err(|_| SetupError::Refused("a bus path too long to dial"))?;
    Dial::start(dial_unix(&addr)?)
}

/// As [`dial`], for an abstract name (without the leading NUL).
pub fn dial_abstract(name: &[u8]) -> Result<Dial, SetupError> {
    let addr = rustix::net::SocketAddrUnix::new_abstract_name(name)
        .map_err(|_| SetupError::Refused("a bad abstract bus name"))?;
    Dial::start(dial_unix(&addr)?)
}

fn dial_unix(addr: &rustix::net::SocketAddrUnix) -> Result<UnixStream, SetupError> {
    use rustix::net::{AddressFamily, SocketFlags, SocketType};
    let fd = rustix::net::socket_with(
        AddressFamily::UNIX,
        SocketType::STREAM,
        SocketFlags::CLOEXEC | SocketFlags::NONBLOCK,
        None,
    )
    .map_err(std::io::Error::from)?;
    match rustix::net::connect(&fd, addr) {
        Ok(()) => Ok(UnixStream::from(fd)),
        // A local socket connects at once or not at all: `EAGAIN` is a
        // listen queue that is full, a bus not taking anyone now.
        Err(rustix::io::Errno::AGAIN | rustix::io::Errno::INPROGRESS) => Err(SetupError::Busy),
        Err(error) => Err(std::io::Error::from(error).into()),
    }
}

impl Dial {
    /// Starts the set-up on an open stream, which becomes nonblocking.
    pub fn start(stream: UnixStream) -> Result<Self, SetupError> {
        stream.set_nonblocking(true)?;
        let mut out = Vec::with_capacity(16);
        out.push(0);
        out.extend_from_slice(b"AUTH EXTERNAL\r\n");
        Ok(Self {
            conn: Conn::fresh(stream, None),
            stage: Stage::Data,
            line: Vec::new(),
            out,
        })
    }

    pub fn as_fd(&self) -> BorrowedFd<'_> {
        self.conn.as_fd()
    }

    /// Whether bytes wait to go: the caller polls for `OUT` too.
    pub fn want_write(&self) -> bool {
        !self.out.is_empty() || self.conn.want_write()
    }

    /// Works what the socket has: `Ok(true)` once the bus has named us
    /// (take the connection with [`Dial::into_conn`]), `Ok(false)` while
    /// it has more to say, `Err` when it said no or went away.
    pub fn step(&mut self) -> Result<bool, SetupError> {
        loop {
            if self.stage == Stage::Hello {
                return self.hello();
            }
            while !self.out.is_empty() {
                match (&self.conn.stream).write(&self.out) {
                    Ok(0) => return Err(SetupError::Refused("the bus closed the set-up")),
                    Ok(n) => {
                        self.out.drain(..n);
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        return Ok(false);
                    }
                    Err(error) => return Err(SetupError::Io(error)),
                }
            }
            let mut chunk = [0u8; 128];
            match (&self.conn.stream).read(&mut chunk) {
                Ok(0) => return Err(SetupError::Refused("the bus went quiet")),
                Ok(n) => self.line.extend_from_slice(&chunk[..n]),
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => return Ok(false),
                Err(error) => return Err(SetupError::Io(error)),
            }
            let Some(end) = self.line.windows(2).position(|pair| pair == b"\r\n") else {
                if self.line.len() > 512 {
                    return Err(SetupError::Refused("a set-up line too long"));
                }
                continue;
            };
            // The bus says nothing more until we answer: bytes past the
            // line are a bus speaking out of turn.
            if self.line.len() != end + 2 {
                return Err(SetupError::Refused("the bus answered out of turn"));
            }
            self.line.truncate(end);
            let line = std::str::from_utf8(&self.line)
                .map_err(|_| SetupError::Refused("a bad set-up line"))?;
            match self.stage {
                Stage::Data => {
                    if line.starts_with("REJECTED") {
                        return Err(SetupError::Refused("the bus rejected EXTERNAL"));
                    }
                    if line != "DATA" && !line.starts_with("DATA ") {
                        return Err(SetupError::Refused("the bus answered out of turn"));
                    }
                    self.out.extend_from_slice(b"DATA\r\n");
                    self.stage = Stage::Ok;
                }
                Stage::Ok => {
                    if !line.starts_with("OK ") {
                        return Err(SetupError::Refused("no OK to EXTERNAL"));
                    }
                    self.conn.queue_raw(b"BEGIN\r\n");
                    self.conn
                        .call(
                            BUS_NAME,
                            BUS_PATH,
                            BUS_INTERFACE,
                            "Hello",
                            "",
                            &[],
                            0,
                            HELLO_TOKEN,
                        )
                        .map_err(|_| SetupError::Refused("the set-up call does not fit"))?;
                    self.stage = Stage::Hello;
                }
                Stage::Hello => {}
            }
            self.line.clear();
        }
    }

    /// The `Hello` stage: pumps the connection until our name comes.
    fn hello(&mut self) -> Result<bool, SetupError> {
        loop {
            let (events, capped) = self.conn.pump();
            let mut named = None;
            for event in events {
                match event {
                    Event::Reply {
                        token: HELLO_TOKEN,
                        signature,
                        body,
                    } => {
                        if signature != "s" {
                            return Err(SetupError::Refused("Hello answered out of shape"));
                        }
                        let mut reader = proto::Reader::le(&body);
                        let unique = reader
                            .str()
                            .map_err(|_| SetupError::Refused("Hello named nothing"))?;
                        check_name(unique).map_err(|_| SetupError::Refused("Hello named badly"))?;
                        named = Some(unique.to_owned());
                    }
                    Event::CallError {
                        token: HELLO_TOKEN, ..
                    } => return Err(SetupError::Refused("the bus errored the set-up call")),
                    // Whatever else came is the consumer's, on its first pump.
                    other => self.conn.stashed.push(other),
                }
            }
            if self.conn.dead() {
                return Err(SetupError::Refused("the bus closed the set-up"));
            }
            if let Some(unique) = named {
                self.conn.unique = unique;
                return Ok(true);
            }
            if !capped {
                return Ok(false);
            }
        }
    }

    /// The connection, once [`Dial::step`] said it is ready.
    pub fn into_conn(self) -> Conn {
        self.conn
    }
}

/// The bus's next line (to `\r\n`), bounded: a peer that never finishes
/// a line fails the set-up instead of hanging it.
fn read_line(stream: &mut UnixStream, deadline: Instant) -> Result<String, SetupError> {
    let mut line = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        bound(stream, deadline)?;
        match stream.read(&mut byte) {
            Ok(0) => return Err(SetupError::Refused("the bus went quiet")),
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error.into()),
        }
        line.push(byte[0]);
        if line.len() > 512 {
            return Err(SetupError::Refused("a set-up line too long"));
        }
        if line.len() >= 2 && line[line.len() - 2] == b'\r' && line[line.len() - 1] == b'\n' {
            line.truncate(line.len() - 2);
            return String::from_utf8(line).map_err(|_| SetupError::Refused("a bad set-up line"));
        }
    }
}

fn expect_line(stream: &mut UnixStream, deadline: Instant, prefix: &str) -> Result<(), SetupError> {
    let line = read_line(stream, deadline)?;
    if line == prefix || line.starts_with(&format!("{prefix} ")) {
        Ok(())
    } else {
        Err(SetupError::Refused("the bus answered out of turn"))
    }
}
