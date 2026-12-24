//! The bar feed: native push to the bar's `notifications` push module.
//!
//! On every change of DND or of the unread count, and only then, the
//! daemon connects to the bar's control socket
//! (`$XDG_RUNTIME_DIR/scootbar-<display>.sock`) and sends
//! `set notifications <payload>`. The payload is the shape
//! `scoot-notify-sync` sends (`nix/modules/notifications-home.nix`):
//!
//! - DND: `{text: "DND n" | "DND", class: "muted", tooltip, icon?}`;
//! - unread: `{text: "n", class: "urgent" | "normal", tooltip, icon?}`,
//!   where `urgent` means at least one counted critical;
//! - idle: `{text: ""}`;
//! - the bell's additions: `count`, `dnd`, `latest-hue` (the newest
//!   arrival's app hue) and, when a card lands in the bell,
//!   `received` (a sequence) with `received-hue` (its app's hue).
//!
//! The counted `n` is live cards plus unseen history: a card on screen
//! counts live; one held by DND or a rule, and one that expired rather than
//! being read, counts unseen. Icons ride
//! per update from `bar_icon_unread` / `bar_icon_dnd` (empty sends
//! none, leaving the key out, exactly as the script does).
//!
//! Beside the count, the bar's minimap is told which column a card comes
//! from: `highlight-window` with the source window and the card's app hue
//! while a card is hovered or a notification center row is focused, and
//! without a window to clear. It is best effort on its own non-blocking
//! connection (one line, no reply awaited), so a missing or wedged bar
//! costs the loop nothing; a failure goes again when the count push next
//! reaches the bar or the watch fires.
//!
//! A bar that is not running fails the send, and the owed send is
//! retried: by the socket watch when the bar is absent (nothing polls),
//! and by a bounded, capped re-dial while the bar stays reachable but
//! unanswering. Only the bar's own socket name counts on the watch.
//!
//! A bar restarted while a send is owed is not missed: the watch is read
//! only while no push is in flight and no re-dial is scheduled, so its
//! event stays in the kernel's queue through either wait. With nothing owed
//! there is no watch (it would wake the loop for every file in the runtime
//! directory), so each reply is checked against the socket file that was
//! dialed: a bar replaced before it answered leaves the send owed to the
//! new one. A bar restarted after that hears the next change.
//!
//! The push itself never blocks the loop: `sync` opens the
//! socket non-blocking and queues the line, the daemon's poll set drives
//! the in-flight push (connect, write, reply) beside the bus under a
//! deadline that clears loaded turn periods, so a stuck bar costs one fd and one wakeup per
//! change, never a stall of the bus service. A module that is not
//! placed answers an error, and the daemon logs the guidance once per
//! run. No `unwrap`, `expect` or panic on any path: every refusal
//! degrades to a line and an owed send.

use std::fmt::Write as _;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rustix::event::PollFlags;

use crate::model::dnd::Dnd;
use crate::model::store::Store;

/// The bar module the feed writes: the `push` module id the Nix side
/// places (`nix/modules/scootbar.nix`), unchanged by this ticket.
pub const MODULE_ID: &str = "notifications";

/// How long one in-flight push waits on the bar (connect, write and
/// reply) before the loop reaps it owed: long enough that a
/// slow-but-healthy bar converges on the first attempt (a 3 s-delayed
/// reply still lands), short enough that a stuck bar holds one fd for
/// a bounded spell. It never stalls the loop: the push rides the
/// existing poll set beside the bus, so expiries, control and the bus
/// are served every turn while it waits.
///
/// Thirty seconds, not five: the deadline must clear the loop's worst
/// turn period under load, not its median. CI showed control-plane
/// round trips past 5 s on loaded runners (the bus `until` allows 10 s
/// for the same reason); a shorter deadline reaps pushes whose reply
/// is already on its way, and no retry schedule converges while every
/// attempt outlives the same bound. Async makes the length free: a
/// stuck bar holds one fd and costs one wakeup, never a stall. The
/// scale mirrors the control server's `STALL_DEADLINE`.
const PUSH_DEADLINE: Duration = Duration::from_secs(30);

/// How soon an owed-but-reachable send re-dials: a transient push
/// failure (a past-deadline reply under load) converges on its own,
/// without waiting for the next change. Bounded by `RETRY_CAP`, so a
/// silent bar costs about one wakeup a second for a bounded spell,
/// then parks on the watch until it rebinds or the next change.
const RETRY_AFTER: Duration = Duration::from_secs(1);

/// Timer re-dials per owed spell past the first attempt: a silent bar
/// is retried this often, then left to the watch and the next change.
/// Every re-dial is silent and at least `RETRY_AFTER` apart: no log,
/// no spin. Four, not more: with a 30 s deadline each cycle is half a
/// minute, so four already covers a two-minute wedge; transients need
/// one or two.
const RETRY_CAP: u32 = 4;

/// Grace past a refused dial before the race re-dial: binds create
/// the socket file before they listen, so the first dial can lose
/// that race. One silent re-dial closes it; a second refusal is a
/// stale socket, owed on the watch. A poll timeout, never a sleep:
/// the loop serves everything else meanwhile.
const RACE_AFTER: Duration = Duration::from_millis(25);

/// Timings for the unit-test pins below: the same machine with a fast
/// retry, so the pins run in about a second rather than a minute. The
/// deadline stays long enough that a loaded machine's late reply is not a
/// failed attempt; a pin that needs an attempt to expire forces it.
#[cfg(test)]
const TEST_DEADLINE: Duration = Duration::from_secs(10);
#[cfg(test)]
const TEST_RETRY_AFTER: Duration = Duration::from_millis(50);
#[cfg(test)]
const TEST_RETRY_CAP: u32 = 2;

/// The longest `layout` reply read: the bar's own bound on any reply.
const MAX_LAYOUT: u64 = 512 * 1024;

/// The `layout` request sent behind a placed push.
const LAYOUT_LINE: &[u8] = b"{\"protocol\":1,\"type\":\"layout\"}\n";

/// The bar's bell on one output, as its `layout` reply says, in the
/// compositor's global logical pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BellSpot {
    /// The output's name, when the bar knows it.
    pub output: Option<String>,
    /// The output's top-left.
    pub origin: (i32, i32),
    /// The output's logical size, from a bar that reports it.
    pub size: Option<(u32, u32)>,
    /// The bar's rectangle: `x`, `y`, width, height.
    pub bar: (i32, i32, u32, u32),
    /// The bell's rectangle, the same way.
    pub bell: (i32, i32, u32, u32),
}

/// The longest control reply read. Replies are one line (`ok` or an
/// error); this only bounds a daemon gone wrong.
const MAX_REPLY: u64 = 64 * 1024;

/// What the feed counts: the mode plus the bar-visible numbers. The
/// daemon pushes on a change of this, and only then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    /// Do-not-disturb: changes the payload's shape, not just its count.
    pub dnd: Dnd,
    /// Live cards plus unseen history.
    pub unread: usize,
    /// Whether any counted card is critical.
    pub critical: bool,
    /// The newest live card's app hue, for the bell's arrival flash.
    pub latest_hue: Option<u32>,
    /// The last card the bell received, for its landing flash.
    pub receipt: Option<Receipt>,
}

/// One card landing in the bell: a sequence that changes with every receipt
/// (the bell flashes on a new one) and the app's hue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Receipt {
    pub seq: u64,
    pub hue: u32,
}

/// The minimap mark the daemon wants on the bar: the source window of the
/// hovered card or focused center row, and that card's app hue in degrees.
/// `window` `None` clears. Best effort: sent on its own non-blocking
/// connection and never waited on, so a wedged bar costs no push.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Highlight {
    pub window: Option<u64>,
    pub hue: Option<u32>,
}

/// Where a feed's receipt sequence starts: the wall clock, so a daemon
/// restart cannot reuse a sequence the bar already flashed, plus a counter
/// so two feeds in one process (the tests) still differ.
fn receipt_seed() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let wall = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|daemon| daemon.as_nanos() as u64)
        .unwrap_or(0);
    wall.wrapping_add(NEXT.fetch_add(1, Ordering::Relaxed))
}

impl State {
    /// Reads the bar-visible numbers from the store. No allocation:
    /// the daemon calls this every turn.
    pub fn of(store: &Store) -> Self {
        Self {
            dnd: store.dnd(),
            unread: store.feed_count(),
            critical: store.feed_has_critical(),
            latest_hue: store.feed_latest_hue(),
            receipt: None,
        }
    }
}

/// Builds the exact `scoot-notify-sync` payload for `state`: the
/// script's `jq` shape, key for key. Empty icons leave the key out, as
/// the script's `with_icon` does. No I/O; allocates only the returned
/// value (called on change, never per frame).
pub fn payload(state: State, icon_unread: &str, icon_dnd: &str) -> serde_json::Value {
    use serde_json::{Map, Value};
    let mut object = Map::new();
    if state.dnd.holds() {
        object.insert(
            "text".to_owned(),
            Value::String(if state.unread > 0 {
                format!("DND {}", state.unread)
            } else {
                String::from("DND")
            }),
        );
        object.insert("class".to_owned(), Value::String(String::from("muted")));
        object.insert(
            "tooltip".to_owned(),
            Value::String(if state.unread > 0 {
                format!(
                    "{} notifications held by do-not-disturb -- click to let them through",
                    state.unread
                )
            } else {
                String::from("do-not-disturb is on -- click to let notifications through")
            }),
        );
        if !icon_dnd.is_empty() {
            object.insert("icon".to_owned(), Value::String(icon_dnd.to_owned()));
        }
    } else if state.unread > 0 {
        object.insert(
            "text".to_owned(),
            Value::String(format!("{}", state.unread)),
        );
        object.insert(
            "class".to_owned(),
            Value::String(String::from(if state.critical {
                "urgent"
            } else {
                "normal"
            })),
        );
        object.insert(
            "tooltip".to_owned(),
            Value::String(format!(
                "{} notifications -- click to hold them with do-not-disturb",
                state.unread
            )),
        );
        if !icon_unread.is_empty() {
            object.insert("icon".to_owned(), Value::String(icon_unread.to_owned()));
        }
    } else {
        object.insert("text".to_owned(), Value::String(String::new()));
    }
    object.insert("count".to_owned(), Value::from(state.unread as u64));
    object.insert("dnd".to_owned(), Value::Bool(state.dnd.holds()));
    // The newest card's app hue: the bell flashes its badge in that app's
    // color when the count rises.
    // Only while something is counted: at 0 there is nothing to flash.
    if state.unread > 0
        && let Some(hue) = state.latest_hue
    {
        object.insert("latest-hue".to_owned(), Value::from(hue));
    }
    // The card that just landed in the bell: its sequence says "new since
    // the last update", its hue paints the badge. Only while it is still
    // counted there (an unseen entry): a seen one is no receipt.
    if state.unread > 0
        && let Some(receipt) = state.receipt
    {
        object.insert("received".to_owned(), Value::from(receipt.seq));
        object.insert("received-hue".to_owned(), Value::from(receipt.hue));
    }
    Value::Object(object)
}

/// Where the bar's socket lives: the environment's, or a fixed path
/// the tests hand over (a scratch socket, never the process
/// environment).
#[derive(Debug)]
enum Target {
    Env,
    /// The unit tests hand over a scratch socket, never the process
    /// environment.
    #[cfg_attr(not(test), allow(dead_code))]
    Fixed(PathBuf),
}

/// The feed: the last state placed on the bar, whether a send is
/// owed, the in-flight non-blocking push, and the one-shot watch for
/// the bar's socket appearing.
pub struct Feed {
    target: Target,
    icon_unread: String,
    icon_dnd: String,
    /// The last state placed (or refused as not-placed): `None` until
    /// the startup baseline, which counts as placed without sending.
    last: Option<State>,
    /// A send is owed: the last attempt found no bar, or the bar went
    /// quiet past the connect. Retried on the next change, when the
    /// watch fires, or on the bounded timer while reachable.
    owed: bool,
    /// The not-placed guidance already logged this run.
    placed_logged: bool,
    /// The inotify watch on the runtime dir, armed only while owed,
    /// with the socket file name it scans for. Polled and drained only
    /// while neither `pending` nor `redial` waits.
    watch: Option<Watch>,
    /// The in-flight push, opened without blocking and driven by
    /// `service` on later turns. At most one: a newer change
    /// supersedes it (last-wins; the bar converges on the latest).
    pending: Option<Pending>,
    /// A scheduled re-dial while owed: the race grace or the bounded
    /// retry. Sets the poll timeout; `None` while nothing is owed and
    /// while owed-with-no-bar (the watch alone: zero wakeups).
    redial: Option<Redial>,
    /// Timer re-dials used in the current owed spell (the race grace
    /// and event-driven starts never consume it).
    retries: u32,
    /// The last failure saw a socket (past the connect, a write, or
    /// an unanswering bar) rather than an absence: only then does a
    /// timer re-dial make sense (an absent bar can only reappear,
    /// which the watch reports).
    reachable: bool,
    /// The last landing sent, and the sequence it got: a new one rides
    /// the next push even when the count did not change, and the bell
    /// flashes only on a sequence it has not seen.
    receipt: Option<Receipt>,
    /// Bumped per receipt. It starts from the wall clock, so a daemon
    /// restart never repeats a sequence the bar has already flashed; a bar
    /// that started late seeds the first one it hears, and a retry cannot
    /// flash twice.
    receipt_seq: u64,
    /// The minimap mark wanted now, and the one the bar was last told:
    /// `None` before any message, so a clear is sent when it is first
    /// asked for. A bar found absent clears the sent record: a restarted
    /// bar starts unmarked, and the wanted mark goes again when the feed
    /// next reaches it.
    highlight: Option<Highlight>,
    highlight_sent: Option<Highlight>,
    /// The push deadline, retry interval and cap: the production
    /// constants above, compressed under test so the pins run fast.
    push_deadline: Duration,
    retry_after: Duration,
    retry_cap: u32,
    /// Where the bar's bell is, per output, as of the last `layout`
    /// reply; emptied when the bar is gone or shows no bell.
    bells: Vec<BellSpot>,
    /// Bumped whenever `bells` changes, so the popup re-reads it only
    /// then.
    bells_gen: u64,
}

/// The socket a push dialed, as the file system had it then: what tells
/// whether the bar that answers is still the one published there.
struct Dialed {
    path: PathBuf,
    /// Device, inode and change time; `None` when there was nothing to stat.
    file: Option<(u64, u64, i64, i64)>,
}

impl Dialed {
    /// Opens `path` with `open`, having taken the socket there first: a bar
    /// published while it opens then reads as a replacement, never as the
    /// one dialed.
    fn dial<T>(path: PathBuf, open: impl FnOnce(&Path) -> T) -> (Self, T) {
        let file = socket_file(&path);
        let opened = open(&path);
        (Self { path, file }, opened)
    }

    /// Whether the socket has been removed, or another put in its place.
    fn replaced(&self) -> bool {
        socket_file(&self.path) != self.file
    }
}

/// Which directory is at `path`, if one is.
fn directory(path: &Path) -> Option<(u64, u64)> {
    std::fs::metadata(path)
        .ok()
        .filter(std::fs::Metadata::is_dir)
        .map(|dir| (dir.dev(), dir.ino()))
}

/// Which file is at `path`. The change time tells a new socket from an old
/// one whose inode it reuses.
fn socket_file(path: &Path) -> Option<(u64, u64, i64, i64)> {
    std::fs::metadata(path)
        .ok()
        .map(|file| (file.dev(), file.ino(), file.ctime(), file.ctime_nsec()))
}

/// One armed watch: the inotify fd plus the socket file name it listens for.
struct Watch {
    fd: OwnedFd,
    /// The socket's final component, as bytes.
    name: Vec<u8>,
    /// The watched directory's path, and which directory was there when it
    /// was watched.
    dir: PathBuf,
    watched: (u64, u64),
}

/// An in-flight push: opened without blocking, driven by `drive` on
/// later turns, reaped past `deadline`. Never blocks the loop: the
/// bus is served every turn while this waits.
struct Pending {
    stream: UnixStream,
    /// What `stream` was dialed at.
    dialed: Dialed,
    /// The request bytes and how many went out.
    line: Vec<u8>,
    written: usize,
    phase: Phase,
    /// The reply bytes so far (up to the first newline).
    read: Vec<u8>,
    /// Give up at: the bar stayed reachable but unanswering.
    deadline: Instant,
    /// This attempt speaks for its change: its failure logs. Only the
    /// spell's first attempt (and the race grace it spawns) is loud;
    /// every scheduled re-dial is silent.
    loud: bool,
    /// This attempt is the race grace: a refusal parks rather than
    /// scheduling another.
    race: bool,
    /// The `layout` request sent behind a placed push, on the same
    /// connection: best effort and silent. Whatever ends it, the push it
    /// follows stays placed and nothing is owed.
    layout: bool,
}

/// Where one push waits: the daemon's poll interest follows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Connect,
    Write,
    Read,
}

/// A scheduled re-dial while owed.
enum Redial {
    /// The bind-listen race grace: one silent re-dial past a refused
    /// dial, at `RACE_AFTER`. A second refusal retries bounded like
    /// any reachable failure (a slow bind, a full accept backlog, or
    /// a stale socket — the socket exists either way). Also a re-dial
    /// due at once, where no watch event is sure to come: the bar that
    /// answered has been replaced, or one bound as the watch was armed.
    Race(Instant),
    /// The bounded retry while the bar stays reachable but
    /// unanswering, at `retry_after`. Capped by `retry_cap`, then the
    /// spell parks on the watch.
    Retry(Instant),
}

/// One non-blocking step of the in-flight push.
enum Step {
    /// It would block: sleep until the poll (or the deadline) says more.
    Wait,
    /// Forward progress (a phase advanced, bytes moved): keep driving.
    More,
    /// The attempt finished.
    Done(Outcome),
}

impl Feed {
    /// A feed pushing to the environment's bar socket, with `config`'s
    /// icons.
    pub fn new(config: &crate::config::Config) -> Self {
        Self {
            target: Target::Env,
            icon_unread: config.bar_icon_unread.clone(),
            icon_dnd: config.bar_icon_dnd.clone(),
            last: None,
            owed: false,
            placed_logged: false,
            watch: None,
            pending: None,
            redial: None,
            retries: 0,
            reachable: false,
            receipt: None,
            receipt_seq: receipt_seed(),
            highlight: None,
            highlight_sent: None,
            push_deadline: PUSH_DEADLINE,
            retry_after: RETRY_AFTER,
            retry_cap: RETRY_CAP,
            bells: Vec::new(),
            bells_gen: 0,
        }
    }

    /// A feed pushing to `socket` (the unit tests' fake bar), with the
    /// given icons.
    #[cfg(test)]
    pub fn for_test(socket: PathBuf, icon_unread: &str, icon_dnd: &str) -> Self {
        Self {
            target: Target::Fixed(socket),
            icon_unread: icon_unread.to_owned(),
            icon_dnd: icon_dnd.to_owned(),
            last: None,
            owed: false,
            placed_logged: false,
            watch: None,
            pending: None,
            redial: None,
            retries: 0,
            reachable: false,
            receipt: None,
            receipt_seq: receipt_seed(),
            highlight: None,
            highlight_sent: None,
            push_deadline: TEST_DEADLINE,
            retry_after: TEST_RETRY_AFTER,
            retry_cap: TEST_RETRY_CAP,
            bells: Vec::new(),
            bells_gen: 0,
        }
    }

    /// Takes `config`'s icons (`msg reload`): the next change pushes
    /// with them.
    pub fn set_icons(&mut self, config: &crate::config::Config) {
        self.icon_unread.clone_from(&config.bar_icon_unread);
        self.icon_dnd.clone_from(&config.bar_icon_dnd);
    }

    /// Baselines without sending: the startup state counts as placed,
    /// so the first push waits for the first change (a bar started
    /// later shows its placeholder until then).
    pub fn baseline(&mut self, store: &Store) {
        self.last = Some(self.current(store));
    }

    /// The bar-visible state, with the receipt this feed holds: the store
    /// knows the counts, only the feed knows what just landed. A count of
    /// zero drops the receipt: it has nothing left to mean, and sending it
    /// again when the next card raises the count would let that card wear
    /// the old landing's color.
    fn current(&mut self, store: &Store) -> State {
        let mut state = State::of(store);
        if state.unread == 0 {
            self.receipt = None;
        }
        state.receipt = self.receipt;
        state
    }

    /// Where the bar's bell is, per output, and a generation that changes
    /// with it.
    pub fn bells(&self) -> (&[BellSpot], u64) {
        (&self.bells, self.bells_gen)
    }

    /// Notes a landing: the bell flashes `hue` on the next push. A receipt
    /// alone forces one even when the count did not change.
    pub fn received(&mut self, hue: u32) {
        self.receipt_seq = self.receipt_seq.wrapping_add(1);
        self.receipt = Some(Receipt {
            seq: self.receipt_seq,
            hue: hue % 360,
        });
    }

    /// Marks the minimap's source column on the bar (a card's source
    /// window and its app hue), or clears the mark when `window` is
    /// `None`. Best effort: one non-blocking connection and one line, no
    /// reply awaited, so neither a slow nor a missing bar ever stalls the
    /// loop. A change goes at once; a failure leaves it owed until the
    /// count push next reaches the bar, the watch fires, or a re-dial
    /// lands. Repeating the same mark sends nothing.
    pub fn highlight(&mut self, window: Option<u64>, hue: Option<u32>) {
        let wanted = Highlight {
            window,
            hue: window.and(hue),
        };
        if self.highlight == Some(wanted) {
            return;
        }
        self.highlight = Some(wanted);
        self.send_highlight(false);
    }

    /// Puts the wanted mark on the bar when a non-blocking write takes
    /// it whole, and otherwise leaves it for the next retry edge. Never
    /// waits, never logs: a bar with no minimap (or a build without it)
    /// answers an error that nothing reads. `force` re-sends a mark the
    /// feed already believes placed: a cleanly restarted bar has lost it,
    /// and only a placed count push tells the feed the bar answered. A
    /// clear is never forced: a fresh bar already has no mark.
    fn send_highlight(&mut self, force: bool) {
        let Some(wanted) = self.highlight else {
            return;
        };
        let force = force && wanted.window.is_some();
        if !force && self.highlight_sent == Some(wanted) {
            return;
        }
        let Some(socket) = self.socket_path() else {
            return;
        };
        let (Dial::Connected(stream) | Dial::Connecting(stream)) = dial(&socket) else {
            return;
        };
        let line = highlight_line(wanted);
        if let Ok(written) = rustix::io::write(stream.as_fd(), line.as_bytes())
            && written == line.len()
        {
            self.highlight_sent = Some(wanted);
        }
    }

    /// Clears a mark a previous daemon left on the bar: the bar keeps the
    /// mark as module state, so a restarted daemon must say so even
    /// though it has nothing hovered yet. Best effort like
    /// [`Feed::highlight`]: with the bar running it goes at once; a
    /// missing bar drops it (a bar started later has no mark to clear),
    /// and the next source change or placed count push sends the current
    /// state again.
    pub fn clear_mark(&mut self) {
        self.highlight(None, None);
    }

    /// Whether a push is owed: the last attempt found no bar.
    pub fn owed(&self) -> bool {
        self.owed
    }

    /// The watch fd for the daemon's poll set: `None` unless a send is
    /// owed, and while a push is in flight or a re-dial is scheduled. An
    /// event arriving then stays queued and wakes the poll that follows
    /// the wait, so none is read before the feed can act on it.
    pub fn poll_fd(&self) -> Option<BorrowedFd<'_>> {
        if self.pending.is_some() || self.redial.is_some() {
            return None;
        }
        self.watch.as_ref().map(|watch| watch.fd.as_fd())
    }

    /// The in-flight push's fd and what it waits for, for the daemon's
    /// poll set: `OUT` while connecting or writing, `IN` while reading
    /// the reply (plus hangup and error either way). `None` while no
    /// push is in flight.
    pub fn pending_poll(&self) -> Option<(BorrowedFd<'_>, PollFlags)> {
        let pending = self.pending.as_ref()?;
        let mut flags = match pending.phase {
            Phase::Connect | Phase::Write => PollFlags::OUT,
            Phase::Read => PollFlags::IN,
        };
        flags |= PollFlags::HUP | PollFlags::ERR;
        Some((pending.stream.as_fd(), flags))
    }

    /// How long the daemon's poll may sleep before the feed needs a
    /// turn: the in-flight push's deadline, else the scheduled
    /// re-dial. `None` at idle and while owed-with-no-bar, so neither
    /// costs a wakeup.
    pub fn poll_timeout(&self) -> Option<Duration> {
        if let Some(pending) = self.pending.as_ref() {
            return Some(pending.deadline.saturating_duration_since(Instant::now()));
        }
        match self.redial.as_ref() {
            Some(Redial::Race(at)) | Some(Redial::Retry(at)) => {
                Some(at.saturating_duration_since(Instant::now()))
            }
            None => None,
        }
    }

    /// Once per turn, after every store mutation: starts a push when
    /// the state changed since the last placement. Never blocks: the
    /// socket opens non-blocking and the line queues, and the daemon's
    /// poll set drives the rest. Returns a line for the log when the
    /// attempt failed fast with no bar (one line per failed change;
    /// later attempts of the same change stay silent).
    pub fn sync(&mut self, store: &Store) -> Option<String> {
        let current = self.current(store);
        if self.last == Some(current) {
            return None;
        }
        self.last = Some(current);
        self.retries = 0;
        self.start(current, true, false)
    }

    /// Retries when the watch fired and the bar's socket may have appeared:
    /// pushes the current state when a send is owed, and puts a wanted mark
    /// on the bar. The watch fires for every file created in the runtime
    /// directory; one that is not the bar's dials nothing. Silent: the
    /// change's line already went out (or the change never earned one), so
    /// a re-appearing absence must not chatter. A push in flight or a
    /// scheduled re-dial is left alone, and so is the watch (`poll_fd`
    /// leaves it out, so it cannot spin the poll): the bar's event must not
    /// be read before it can be answered.
    pub fn retry(&mut self, store: &Store) -> Option<String> {
        if self.pending.is_some() || self.redial.is_some() {
            return None;
        }
        if !self.socket_may_have_appeared() {
            return None;
        }
        let line = if self.owed {
            let current = self.current(store);
            self.last = Some(current);
            self.start(current, false, false)
        } else {
            None
        };
        self.send_highlight(false);
        line
    }

    /// Advances the feed one turn: drives the in-flight push, fires a
    /// due re-dial, and retries the owed send when the watch fired
    /// (the daemon passes whether it did). Returns a line for the log
    /// when an attempt finished loudly. Cheap at idle (no pending,
    /// nothing owed): a few branches, no I/O, no allocation.
    pub fn service(&mut self, store: &Store, watch_fired: bool) -> Option<String> {
        if watch_fired && let Some(line) = self.retry(store) {
            return Some(line);
        }
        if self.pending.is_none() {
            return self.fire_redial(store);
        }
        self.drive()
    }

    /// Fires a due re-dial while owed: the race grace, or the bounded
    /// retry while the bar stays reachable. Silent either way (the
    /// spell's line went out on its first failure); the retry parks
    /// past the cap, leaving the watch and the next change.
    fn fire_redial(&mut self, store: &Store) -> Option<String> {
        let race = match self.redial.as_ref() {
            None => return None,
            Some(Redial::Race(at)) => {
                if Instant::now() < *at {
                    return None;
                }
                true
            }
            Some(Redial::Retry(at)) => {
                if Instant::now() < *at {
                    return None;
                }
                false
            }
        };
        self.redial = None;
        let current = self.current(store);
        self.last = Some(current);
        if race {
            // Only the spell's first race speaks (it follows the loud
            // sync directly); later ones follow silent retries, so one
            // change still costs one line however many attempts it takes.
            return self.start(current, self.retries == 0, true);
        }
        if !(self.owed && self.reachable) {
            return None;
        }
        self.retries += 1;
        if self.retries > self.retry_cap {
            // Parked: the watch or the next change retries. Silent:
            // the spell's line went out on its first failure. This last
            // timer dials nothing, but it paces the watch: whatever
            // queued while it ran is read from here on.
            return None;
        }
        self.start(current, false, false)
    }

    /// Starts one push of `current` without blocking: the socket opens
    /// non-blocking, the line queues, and `drive` advances what it can
    /// at once (a healthy bar's connect and write complete here, still
    /// without waiting). `loud` logs this attempt's fast failure;
    /// `race` marks the bind-listen grace re-dial, whose refusal parks
    /// rather than scheduling another.
    fn start(&mut self, current: State, loud: bool, race: bool) -> Option<String> {
        self.pending = None;
        self.redial = None;
        self.reachable = false;
        self.owed = false;
        let socket = self.socket_path()?;
        let line = set_line(&payload(current, &self.icon_unread, &self.icon_dnd));
        let deadline = Instant::now() + self.push_deadline;
        let (dialed, opened) = Dialed::dial(socket, dial);
        match opened {
            Dial::Connected(stream) => {
                self.pending = Some(Pending {
                    stream,
                    dialed,
                    line,
                    written: 0,
                    phase: Phase::Write,
                    read: Vec::new(),
                    deadline,
                    loud,
                    race,
                    layout: false,
                });
            }
            Dial::Connecting(stream) => {
                self.pending = Some(Pending {
                    stream,
                    dialed,
                    line,
                    written: 0,
                    phase: Phase::Connect,
                    read: Vec::new(),
                    deadline,
                    loud,
                    race,
                    layout: false,
                });
            }
            Dial::Absent(detail) => {
                // No bar: whatever it said about its bell no longer holds,
                // and a bar that comes back starts unmarked.
                self.forget_bells();
                self.highlight_sent = None;
                self.owed = true;
                self.watch_for_absent_bar(&dialed.path);
                if loud {
                    return Some(format!(
                        "scootnotify: cannot reach the bar ({detail}); leaving it"
                    ));
                }
                return None;
            }
            Dial::Stale => {
                // A refused dial (a bar killed with its socket left
                // behind, or one mid-bind): its old answer no longer holds,
                // and a restarted bar starts unmarked.
                self.forget_bells();
                self.highlight_sent = None;
                self.owed = true;
                self.arm();
                // The bar may be mid-bind (the socket file lands before
                // it listens): one silent grace re-dial closes that
                // race, and its outcome is the reported one. But a race
                // re-dial reports here too — refused dials resolve
                // synchronously, never through a pending — so it must
                // fall through to the bounded retry like any reachable
                // failure, or the grace would reschedule itself forever.
                if race {
                    self.reachable = true;
                    self.redial = Some(Redial::Retry(Instant::now() + self.retry_after));
                    if loud {
                        return Some(String::from(
                            "scootnotify: cannot reach the bar (connection refused); retrying while owed",
                        ));
                    }
                    return None;
                }
                self.redial = Some(Redial::Race(Instant::now() + RACE_AFTER));
                return None;
            }
        }
        self.drive()
    }

    /// Drives the in-flight push without blocking: connect, write and
    /// read in a loop until one would block, then the deadline.
    /// Returns a line for the log when the attempt finished loudly.
    fn drive(&mut self) -> Option<String> {
        loop {
            match self.step() {
                Step::Wait => return self.check_deadline(),
                Step::More => {}
                Step::Done(outcome) => {
                    if let Some(line) = self.finish(outcome) {
                        return Some(line);
                    }
                    // A phase advanced synchronously
                    // (connect-then-write): keep driving. Every
                    // terminal outcome clears the push above, so its
                    // absence here ends the drive.
                    self.pending.as_ref()?;
                }
            }
        }
    }

    /// One non-blocking step of the in-flight push: `Wait` when it
    /// would block, `More` on forward progress, `Done` when the
    /// attempt finished.
    fn step(&mut self) -> Step {
        let Some(pending) = self.pending.as_mut() else {
            return Step::Wait;
        };
        match pending.phase {
            Phase::Connect => {
                if !out_ready(pending.stream.as_fd()) {
                    return Step::Wait;
                }
                match rustix::net::getpeername(pending.stream.as_fd()) {
                    Ok(_) => {
                        pending.phase = Phase::Write;
                        Step::More
                    }
                    Err(_) => Step::Done(Outcome::Stale),
                }
            }
            Phase::Write => {
                match rustix::io::write(pending.stream.as_fd(), &pending.line[pending.written..]) {
                    Ok(n) => {
                        pending.written += n;
                        if pending.written >= pending.line.len() {
                            pending.phase = Phase::Read;
                        }
                        Step::More
                    }
                    Err(error) if is_would_block(&error) => Step::Wait,
                    Err(error) => Step::Done(Outcome::Unanswered(short_errno(&error))),
                }
            }
            Phase::Read => {
                let mut chunk = [0u8; 1024];
                match rustix::io::read(pending.stream.as_fd(), &mut chunk) {
                    Ok(0) => Step::Done(Outcome::Unanswered(String::from(
                        "the bar closed the connection",
                    ))),
                    Ok(n) => {
                        pending.read.extend_from_slice(&chunk[..n]);
                        let max = if pending.layout {
                            MAX_LAYOUT
                        } else {
                            MAX_REPLY
                        };
                        if let Some(end) = pending.read.iter().position(|byte| *byte == b'\n') {
                            if pending.layout {
                                Step::Done(Outcome::Layout(parse_layout(&pending.read[..end])))
                            } else {
                                Step::Done(parse_reply(&pending.read[..end]))
                            }
                        } else if pending.read.len() as u64 > max {
                            Step::Done(Outcome::Refused(String::from(
                                "unreadable reply from the bar",
                            )))
                        } else {
                            Step::More
                        }
                    }
                    Err(error) if is_would_block(&error) => Step::Wait,
                    Err(error) => Step::Done(Outcome::Unanswered(short_errno(&error))),
                }
            }
        }
    }

    /// Reaps an in-flight push past its deadline: the bar stayed
    /// reachable but unanswering.
    fn check_deadline(&mut self) -> Option<String> {
        let past = self
            .pending
            .as_ref()
            .is_some_and(|pending| Instant::now() >= pending.deadline);
        if !past {
            return None;
        }
        self.finish(Outcome::Unanswered(format!(
            "no reply within {} s",
            self.push_deadline.as_secs()
        )))
    }

    /// Settles one finished push: the placement, the owed flag, the
    /// watch and the re-dial. Returns a line for the log on failure:
    /// first attempts speak (`loud`), scheduled re-dials stay silent,
    /// so one change costs one line however many attempts it takes
    /// (an error reply always speaks: it names the bar's own refusal).
    /// Success is silent. A settled change still counts as placed:
    /// the watch or the next change retries what is owed, never a
    /// turn.
    fn finish(&mut self, outcome: Outcome) -> Option<String> {
        let (loud, race, layout) = self
            .pending
            .as_ref()
            .map(|pending| (pending.loud, pending.race, pending.layout))
            .unwrap_or((false, false, false));
        let replaced = self
            .pending
            .as_ref()
            .is_some_and(|pending| pending.dialed.replaced());
        if layout {
            // A layout read (behind a placed push, or asked alone): silent
            // whatever ends it, and a push it follows stays placed. Only a
            // layout reply says where the bell is; anything else (the bar
            // went away or cannot say) forgets the old answer.
            self.pending = None;
            match outcome {
                _ if replaced => {
                    // The bar that had the count is gone.
                    self.forget_bells();
                    self.settle_answered(true);
                }
                Outcome::Layout(Some(bells)) => self.set_bells(bells),
                _ => self.forget_bells(),
            }
            return None;
        }
        if !matches!(outcome, Outcome::Sent) {
            // The bar is gone, quiet, or shows no bell module: whatever it
            // said before no longer holds.
            self.forget_bells();
        }
        match outcome {
            Outcome::Sent => {
                // Placed: ask the bar, on the same connection, where its
                // bell is (the expired card's way out).
                let placed = self.pending.take();
                if self.settle_answered(replaced) {
                    // The push to the new bar asks where its bell is.
                    self.forget_bells();
                    return None;
                }
                self.pending = placed.map(|placed| Pending {
                    stream: placed.stream,
                    dialed: placed.dialed,
                    line: LAYOUT_LINE.to_vec(),
                    written: 0,
                    phase: Phase::Write,
                    read: Vec::new(),
                    deadline: Instant::now() + self.push_deadline,
                    loud: false,
                    race: false,
                    layout: true,
                });
                // The bar is up: a mark that could not go earlier (or
                // went to a previous bar) goes now, even when the feed
                // already believes it placed.
                self.send_highlight(true);
                None
            }
            // Only a layout read finishes this way, handled above.
            Outcome::Layout(_) => None,
            Outcome::NotPlaced => {
                // Retrying the same payload cannot help, and the next
                // change retries (silently). The guidance goes out
                // once per run.
                self.pending = None;
                self.settle_answered(replaced);
                // The bar is up: the minimap may still be placed.
                self.send_highlight(true);
                if self.placed_logged {
                    None
                } else {
                    self.placed_logged = true;
                    Some(guidance())
                }
            }
            Outcome::Refused(detail) => {
                // The bar answered an error that is not a missing
                // module (unreachable with our fixed shape): the socket
                // exists, so no appearance will fire, and the next
                // change retries.
                self.pending = None;
                self.settle_answered(replaced);
                // The socket answered: a mark can still go.
                self.send_highlight(true);
                Some(format!(
                    "scootnotify: cannot reach the bar ({detail}); leaving it"
                ))
            }
            Outcome::Stale => {
                self.pending = None;
                self.owed = true;
                self.highlight_sent = None;
                self.arm();
                if race {
                    // The grace re-dial refused too: a stale socket, or
                    // a live bar whose accept backlog is full under load
                    // (the socket exists either way). Retry bounded
                    // while owed — a rebind fires the watch, a drained
                    // backlog takes the re-dial — then park.
                    self.reachable = true;
                    self.redial = Some(Redial::Retry(Instant::now() + self.retry_after));
                    loud.then(|| {
                        String::from(
                            "scootnotify: cannot reach the bar (connection refused); retrying while owed",
                        )
                    })
                } else {
                    self.redial = Some(Redial::Race(Instant::now() + RACE_AFTER));
                    None
                }
            }
            Outcome::Unanswered(detail) => {
                self.pending = None;
                self.owed = true;
                self.reachable = true;
                self.highlight_sent = None;
                self.arm();
                // A reachable-but-quiet bar may just be slow: the
                // bounded retry converges without a new change, while
                // the watch covers a rebind.
                self.redial = Some(Redial::Retry(Instant::now() + self.retry_after));
                loud.then(|| {
                    format!("scootnotify: cannot reach the bar ({detail}); retrying while owed")
                })
            }
        }
    }

    /// Settles the debt once the bar has answered. When the bar that
    /// answered has been replaced, the send stays owed and goes to what is
    /// published now, at once. Either way the spell is over, and what
    /// follows has its own re-dials. Returns `replaced`.
    fn settle_answered(&mut self, replaced: bool) -> bool {
        self.reachable = false;
        self.owed = replaced;
        self.retries = 0;
        if replaced {
            self.highlight_sent = None;
            self.redial = Some(Redial::Race(Instant::now()));
        } else {
            self.redial = None;
            self.disarm();
        }
        replaced
    }

    /// Asks the bar where its bell is now (the `layout` request alone),
    /// without blocking: the reply lands through the same poll as a push.
    /// A push in flight asks for it anyway once placed, so this waits for
    /// that instead. When a send is owed, this starts the full push
    /// instead: a placed push asks for the layout on the same connection,
    /// so a keyboard open can never park an owed count behind a
    /// layout-only read (the bar's bell would stay stale until the next
    /// change). The started push carries the debt: its watch stays armed,
    /// and its bounded re-dial still covers a bar that goes quiet again.
    /// With nothing owed, no bar to dial just forgets the bells. Best
    /// effort: a dial failure logs nothing. A bar replaced before it
    /// answers leaves the count owed to the new one, as after a push.
    pub fn ask_layout(&mut self, store: &Store) {
        if self.pending.is_some() {
            return;
        }
        if self.owed {
            // The owed count wins: its own placed push carries the layout
            // ask, and `service`'s watch retry is left nothing to delay.
            let current = self.current(store);
            self.last = Some(current);
            let _ = self.start(current, false, false);
            return;
        }
        let Some(socket) = self.socket_path() else {
            self.forget_bells();
            return;
        };
        let (dialed, opened) = Dialed::dial(socket, dial);
        let (stream, phase) = match opened {
            Dial::Connected(stream) => (stream, Phase::Write),
            Dial::Connecting(stream) => (stream, Phase::Connect),
            Dial::Absent(_) | Dial::Stale => {
                self.forget_bells();
                return;
            }
        };
        self.pending = Some(Pending {
            stream,
            dialed,
            line: LAYOUT_LINE.to_vec(),
            written: 0,
            phase,
            read: Vec::new(),
            deadline: Instant::now() + self.push_deadline,
            loud: false,
            race: false,
            layout: true,
        });
        // A healthy bar takes the line at once; the reply is polled for.
        let _ = self.drive();
    }

    /// Takes a `layout` reply's bells, bumping the generation on a change.
    fn set_bells(&mut self, bells: Vec<BellSpot>) {
        if bells != self.bells {
            self.bells = bells;
            self.bells_gen = self.bells_gen.wrapping_add(1);
        }
    }

    /// Forgets where the bell was (the bar is gone or cannot say): an open
    /// panel goes back to its corner rather than under a bell that may
    /// have moved or gone.
    fn forget_bells(&mut self) {
        if !self.bells.is_empty() {
            self.bells.clear();
            self.bells_gen = self.bells_gen.wrapping_add(1);
        }
    }

    /// The bar's socket path: `None` when the environment names none
    /// (no runtime dir, a too-long path), which reads as no bar.
    fn socket_path(&self) -> Option<PathBuf> {
        match &self.target {
            Target::Fixed(path) => Some(path.clone()),
            Target::Env => scootui::control::paths::from_env("scootbar")
                .map(|paths| paths.socket)
                .ok(),
        }
    }

    /// Arms the one-shot watch on the runtime dir for the socket's
    /// appearance, and returns whether it armed one now. Best effort: no
    /// watch means the next change still retries, only a bar started later
    /// waits longer.
    ///
    /// A watch on a directory since removed hears nothing more, and the
    /// kernel does not say so while this daemon's control socket, bound in
    /// that directory, keeps it alive. So every failed dial looks whether
    /// the watched directory is still the one at the path.
    fn arm(&mut self) -> bool {
        if let Some(watch) = self.watch.as_ref() {
            if directory(&watch.dir) == Some(watch.watched) {
                return false;
            }
            self.disarm();
        }
        let Some(socket) = self.socket_path() else {
            return false;
        };
        let Some(dir) = socket.parent() else {
            return false;
        };
        // Taken before the watch: a directory swapped in between reads as
        // another one next time.
        let Some(watched) = directory(dir) else {
            return false;
        };
        let Some(name) = socket
            .file_name()
            .map(|name| name.as_encoded_bytes().to_vec())
        else {
            return false;
        };
        use rustix::fs::inotify::{CreateFlags, WatchFlags, add_watch, init};
        let watch = init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK)
            .ok()
            .and_then(|fd| {
                add_watch(&fd, dir, WatchFlags::CREATE | WatchFlags::MOVED_TO)
                    .ok()
                    .map(|_| Watch {
                        fd,
                        name,
                        dir: dir.to_path_buf(),
                        watched,
                    })
            });
        self.watch = watch;
        self.watch.is_some()
    }

    /// Arms the watch after a dial that found no socket. A watch armed
    /// only now cannot report one published between that dial and here, so
    /// this looks once and dials again if there is one.
    fn watch_for_absent_bar(&mut self, socket: &Path) {
        if self.arm() && socket.symlink_metadata().is_ok() {
            self.redial = Some(Redial::Race(Instant::now()));
        }
    }

    /// Disarms the watch: nothing is owed, so nothing watches.
    fn disarm(&mut self) {
        self.watch = None;
    }

    /// Drains the watch: whether the bar's socket may have appeared
    /// since. An unframed buffer answers `true` (a needless dial costs
    /// less than a missed bar), like the D-Bus link's scan.
    fn socket_may_have_appeared(&mut self) -> bool {
        let Some(watch) = self.watch.as_ref() else {
            return false;
        };
        let mut buf = [0u8; 1024];
        let mut seen = false;
        loop {
            match rustix::io::read(&watch.fd, &mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if scan_names(&buf[..n], &watch.name) {
                        seen = true;
                    }
                    // Level-triggered: keep draining while it speaks.
                    continue;
                }
                Err(_) => break,
            }
        }
        seen
    }
}

/// Whether an inotify buffer holds an event for `want`: whole-field
/// matching on the file name. An unframed buffer answers `true`, and so
/// does an overflowed queue, which may have dropped that event: a
/// needless dial costs less than a missed bar (the D-Bus link's rule).
fn scan_names(buf: &[u8], want: &[u8]) -> bool {
    let mut rest = buf;
    if rest.is_empty() {
        return false;
    }
    loop {
        if rest.len() < 16 {
            return true;
        }
        let mask = u32::from_ne_bytes([rest[4], rest[5], rest[6], rest[7]]);
        if mask & rustix::fs::inotify::ReadFlags::QUEUE_OVERFLOW.bits() != 0 {
            return true;
        }
        let len = u32::from_ne_bytes([rest[12], rest[13], rest[14], rest[15]]) as usize;
        rest = &rest[16..];
        if rest.len() < len {
            return true;
        }
        let (name, tail) = rest.split_at(len);
        // The name is NUL-padded in the event: compare without it.
        let name = name.split(|byte| *byte == 0).next().unwrap_or(&[]);
        if name == want {
            return true;
        }
        rest = tail;
        if rest.is_empty() {
            return false;
        }
    }
}

/// What one finished push attempt did.
enum Outcome {
    /// The bar answered `ok`.
    Sent,
    /// The `layout` reply behind it: the bells it names, `None` when it
    /// was not a layout (an error, an unreadable line).
    Layout(Option<Vec<BellSpot>>),
    /// The bar answered an error naming the unplaced module.
    NotPlaced,
    /// The bar answered another error: settled like a placement (the
    /// next change retries), with no watch to arm.
    Refused(String),
    /// A dial refused: the bind-listen race, or a stale socket.
    Stale,
    /// Past the connect the bar went quiet: a write/read error, a
    /// closed connection, or the deadline.
    Unanswered(String),
}

/// What opening the bar's socket found, without blocking.
enum Dial {
    /// Connected at once (the common path for a healthy bar).
    Connected(UnixStream),
    /// Connecting: `OUT` plus `getpeername` tells.
    Connecting(UnixStream),
    /// No socket (or no path): only an appearance can help.
    Absent(String),
    /// Refused: the bind-listen race, or a stale socket.
    Stale,
}

/// Opens the bar's socket without blocking: the serving path never
/// waits on the bar.
fn dial(socket: &Path) -> Dial {
    use rustix::net::{AddressFamily, SocketAddrAny, SocketAddrUnix, SocketFlags, SocketType};
    let addr = match SocketAddrUnix::new(socket) {
        Ok(addr) => SocketAddrAny::from(addr),
        Err(error) => return Dial::Absent(short_errno(&error)),
    };
    let stream = match rustix::net::socket_with(
        AddressFamily::UNIX,
        SocketType::STREAM,
        SocketFlags::CLOEXEC | SocketFlags::NONBLOCK,
        None,
    ) {
        Ok(fd) => UnixStream::from(fd),
        Err(error) => return Dial::Absent(short_errno(&error)),
    };
    match rustix::net::connect(&stream, &addr) {
        Ok(()) => Dial::Connected(stream),
        Err(error) if error == rustix::io::Errno::INPROGRESS => Dial::Connecting(stream),
        Err(error) if error == rustix::io::Errno::NOENT => Dial::Absent(short_errno(&error)),
        Err(_) => Dial::Stale,
    }
}

/// Whether `fd` is writable now, without blocking: the connect
/// phase's poll.
fn out_ready(fd: BorrowedFd<'_>) -> bool {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    let mut fds = [PollFd::new(&fd, PollFlags::OUT)];
    let zero = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    match poll(&mut fds, Some(&zero)) {
        Ok(_) => !fds[0].revents().is_empty(),
        Err(_) => false,
    }
}

/// The bells a `layout` reply names: each output's `notifications` module
/// with its output and bar. `None` for anything but a layout reply. An
/// output without a bar or a bell is left out.
fn parse_layout(line: &[u8]) -> Option<Vec<BellSpot>> {
    use serde_json::Value;
    let reply: Value = serde_json::from_slice(line).ok()?;
    if reply.get("type")?.as_str()? != "layout" {
        return None;
    }
    let int =
        |value: &Value, key: &str| -> Option<i32> { i32::try_from(value.get(key)?.as_i64()?).ok() };
    let len =
        |value: &Value, key: &str| -> Option<u32> { u32::try_from(value.get(key)?.as_u64()?).ok() };
    let rect = |value: &Value| -> Option<(i32, i32, u32, u32)> {
        Some((
            int(value, "x")?,
            int(value, "y")?,
            len(value, "width")?,
            len(value, "height")?,
        ))
    };
    let mut bells = Vec::new();
    for output in reply.get("outputs")?.as_array()? {
        let Some(bar) = output.get("bar").and_then(rect) else {
            continue;
        };
        let Some(bell) = output
            .get("modules")
            .and_then(Value::as_array)
            .and_then(|modules| {
                modules
                    .iter()
                    .find(|module| module.get("id").and_then(Value::as_str) == Some(MODULE_ID))
            })
            .and_then(rect)
        else {
            continue;
        };
        let origin = output
            .get("origin")
            .and_then(|origin| Some((int(origin, "x")?, int(origin, "y")?)))
            .unwrap_or((0, 0));
        let size = output
            .get("size")
            .and_then(|size| Some((len(size, "width")?, len(size, "height")?)));
        bells.push(BellSpot {
            output: output
                .get("output")
                .and_then(Value::as_str)
                .map(str::to_owned),
            origin,
            size,
            bar,
            bell,
        });
    }
    Some(bells)
}

/// The not-placed guidance: once per run.
fn guidance() -> String {
    String::from(
        "scootnotify: the bar shows no notifications module (add \"notifications\" to a bar list in programs.scootbar.settings); leaving it",
    )
}

/// The `highlight-window` line: the bar's protocol version, the verb, and
/// the source window with the card's app hue; no window clears.
fn highlight_line(highlight: Highlight) -> String {
    let mut line = String::from(r#"{"protocol":1,"type":"highlight-window""#);
    if let Some(window) = highlight.window {
        let _ = write!(line, r#","window":{window}"#);
        if let Some(hue) = highlight.hue {
            let _ = write!(line, r#","hue":{hue}"#);
        }
    }
    line.push_str("}\n");
    line
}

/// The request line: the bar's protocol version, `set`, our module.
fn set_line(payload: &serde_json::Value) -> Vec<u8> {
    let mut line = Vec::new();
    line.extend_from_slice(br#"{"protocol":1,"type":"set","id":""#);
    line.extend_from_slice(MODULE_ID.as_bytes());
    line.extend_from_slice(br#"","value":"#);
    // Serializing strings and numbers into a `Vec` cannot fail; if it
    // ever did, the empty value gets a `Malformed` refusal, not a
    // panic, and the send is owed like any other failure.
    if serde_json::to_writer(&mut line, payload).is_err() {
        line.extend_from_slice(b"null");
    }
    line.push(b'}');
    line.push(b'\n');
    line
}

/// Reads the one-line reply: `ok` is sent, an error naming the
/// unplaced module is not-placed, any other error is refused.
fn parse_reply(reply: &[u8]) -> Outcome {
    #[derive(serde::Deserialize)]
    struct Reply {
        #[serde(rename = "type")]
        kind: String,
        message: Option<String>,
    }
    match serde_json::from_slice::<Reply>(reply) {
        Ok(reply) if reply.kind == "ok" => Outcome::Sent,
        Ok(reply) if reply.kind == "error" => {
            let message = reply.message.unwrap_or_default();
            if message.contains("is not placed") {
                Outcome::NotPlaced
            } else {
                Outcome::Refused(message)
            }
        }
        _ => Outcome::Refused(String::from("unreadable reply from the bar")),
    }
}

/// Whether an Errno means "try again on the next turn" rather than a
/// failure: the socket would block, or a signal interrupted the call.
/// Matched through `std`'s kinds, so both spellings of each errno
/// count however rustix names them.
fn is_would_block(error: &rustix::io::Errno) -> bool {
    matches!(
        std::io::Error::from(*error).kind(),
        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
    )
}

/// One line for the log from an Errno: the kind, never a dump.
fn short_errno(error: &rustix::io::Errno) -> String {
    format!("{}", std::io::Error::from(*error))
}

#[cfg(test)]
mod tests;
