//! The way to a screen reader and the life of it: the session bus, the
//! accessibility bus's address, that bus, the registration, then serving
//! the table. Every step is on the app's own `poll`, the set-up of each
//! connection included ([`Link::start_dialing_on`]): a bus that takes the
//! connection and never answers holds up no frame and no key.
//!
//! Each way it can end without a screen reader is final, said once and
//! never retried: no session bus address that names a socket, a session
//! bus without the accessibility service (`org.a11y.Bus` unknown: no
//! at-spi2-core), an address that names nothing this client dials, a bus
//! without the registry. A session bus that is not up yet, or an
//! accessibility bus that goes away, is waited for as [`Link`] waits:
//! one descriptor on the socket's directory, no timer.
//!
//! The app builds its table only while someone reads it
//! ([`Bridge::wanted`]): while the registry says a screen reader listens
//! for events (`GetRegisteredEvents`, then `EventListenerRegistered` and
//! `EventListenerDeregistered`), and for the turn after a call comes in
//! with none listening, which is answered from the table built for it.
//! A machine with the accessibility bus and no screen reader running
//! pays the connections and one check per turn; one without the bus pays
//! one connection at most, once. Past [`MAX_LISTENERS`] registrations
//! the count fails safe: the table is kept until the registry's own list
//! says none listen.
//!
//! A registry that restarts (its name gets a new owner on the same
//! accessibility bus) is joined again: who listened through the old one
//! is forgotten, and the first to listen through the new one is told the
//! table whole.

use std::os::fd::BorrowedFd;
use std::time::{Duration, Instant};

use rustix::event::PollFlags;

use super::key::{self, Key};
use super::tree::{self, Change, NodeId, Tree, changes};
use super::wire::{self, Context, Data, Reply, Written};
use super::{role, state};
use crate::conn::{self, BusAddr, Conn, Event};
use crate::link::{Addr, Link, Session};
use crate::proto::{Reader, Writer};

const BUS_NAME: &str = "org.a11y.Bus";
const BUS_PATH: &str = "/org/a11y/bus";
const REGISTRY: &str = "org.a11y.atspi.Registry";
const REGISTRY_PATH: &str = "/org/a11y/atspi/registry";
const SOCKET: &str = "org.a11y.atspi.Socket";

const ASK_TOKEN: u64 = 1;
const MATCH_TOKEN: u64 = 4;
/// The calls to the registry go out with these, plus [`JOIN_STRIDE`]
/// times the join they belong to ([`Served::joins`]): an answer from a
/// registry that has since gone is told from one from the registry now.
const EMBED_TOKEN: u64 = 2;
const LISTENERS_TOKEN: u64 = 3;
const JOIN_STRIDE: u64 = 8;
/// A key handed to the registry goes with this plus its number
/// ([`Served::key_number`]): each answer is told to its own key, in
/// whatever order they come, and one for a key since forgotten to none.
const KEYS_FROM: u64 = 1 << 48;

/// The registry's keyboard: where an app without a compositor-side key
/// monitor hands a screen reader the keys it gets (as GTK 3 did).
const DEC: &str = "org.a11y.atspi.DeviceEventController";
const DEC_PATH: &str = "/org/a11y/atspi/registry/deviceeventcontroller";

/// The keys handed to the registry whose answers are waited for, at most:
/// past it, or once the oldest is [`KEY_WAIT`] late, a key still goes but
/// asks for no answer, so a hung registry holds no more of the
/// connection's calls than this.
pub const MAX_KEYS_OUT: u32 = 32;
// The keys take at most half the calls the connection waits on, so the
// registry's own (who listens, the embedding) always have room, also
// while a gone registry's keys wait for the bus to say it never answered.
const _: () = assert!(2 * MAX_KEYS_OUT as usize <= crate::conn::MAX_PENDING);
/// How long the changes after a key wait for the registry to say the
/// screen reader has the key ([`Bridge::key`]), at most.
pub const KEY_WAIT: Duration = Duration::from_millis(1000);
/// How long a key goes unanswered before it is taken as never to be:
/// twice [`KEY_WAIT`] ([`Served::expire`]).
pub const KEY_GONE: Duration = Duration::from_millis(2000);

/// The registrations counted at most. Past it some go uncounted, and the
/// bridge serves as if a screen reader listens until the registry's own
/// list says who does.
pub const MAX_LISTENERS: usize = 256;
/// The calls held for the next turn while no screen reader listens
/// (a screen reader asks one at a time); past it, a call is answered
/// from the table as it was last built.
pub const MAX_HELD: usize = 64;

/// The most an announcement says in one go: the rest of a turn's waits
/// for none, it is dropped (the screen shows it).
pub const MAX_ANNOUNCEMENT: usize = 1024;

/// How urgently an announcement is spoken (`AtspiLive`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Politeness {
    /// After what is being said.
    Polite = 1,
    /// Now.
    Assertive = 2,
}

/// The session bus, asked where the accessibility bus is.
struct Ask {
    conn: Conn,
}

impl Session for Ask {
    fn conn(&self) -> &Conn {
        &self.conn
    }

    fn conn_mut(&mut self) -> &mut Conn {
        &mut self.conn
    }
}

impl Ask {
    fn start(mut conn: Conn) -> Self {
        // Not `NO_AUTO_START`: the call is what starts at-spi-bus-launcher.
        let _ = conn.call(
            BUS_NAME,
            BUS_PATH,
            BUS_NAME,
            "GetAddress",
            "",
            &[],
            0,
            ASK_TOKEN,
        );
        Self { conn }
    }
}

/// The accessibility bus, registered on or about to be.
struct Served {
    conn: Conn,
    /// The registry has answered: the desktop, our parent.
    embedded: Option<(String, String)>,
    /// How many times the registry was joined on this connection before
    /// the join under way: once more each time an owner of its name
    /// leaves.
    joins: u64,
    /// The registry left, and no new one has been joined since.
    lost: bool,
    /// Keys handed to the registry under this join whose answers have
    /// not come, `None` in a free slot. A key given up on keeps its slot
    /// until its answer (or the bus's error for it) comes, so the calls
    /// waiting on the connection stay within [`MAX_KEYS_OUT`].
    keys: [Option<SentKey>; MAX_KEYS_OUT as usize],
    /// The next key's number.
    key_number: u64,
    /// A key went unanswered for [`KEY_GONE`] and none has been answered
    /// since: keys still ask while slots are free, so the next answer
    /// ends it, but nothing waits for them.
    suspect: bool,
}

/// A key handed to the registry, asking for an answer.
#[derive(Debug, Clone, Copy)]
struct SentKey {
    number: u64,
    sent: Instant,
    /// Unanswered for [`KEY_GONE`]: no longer waited for.
    gone: bool,
}

impl SentKey {
    /// Still waited for at `now`.
    fn out(&self, now: Instant) -> bool {
        !self.gone && now.saturating_duration_since(self.sent) < KEY_GONE
    }
}

impl Session for Served {
    fn conn(&self) -> &Conn {
        &self.conn
    }

    fn conn_mut(&mut self) -> &mut Conn {
        &mut self.conn
    }
}

impl Served {
    fn start(mut conn: Conn) -> Self {
        // Who listens: the registry's signals first, then the list, so a
        // registration between the two is in one or the other. And who
        // the registry is: a new owner of its name is a registry that
        // restarted, joined again.
        for rule in [
            format!(
                "type='signal',sender='{REGISTRY}',path='{REGISTRY_PATH}',interface='{REGISTRY}'"
            ),
            format!(
                "type='signal',sender='{}',interface='{}',member='NameOwnerChanged',arg0='{REGISTRY}'",
                conn::BUS_NAME,
                conn::BUS_INTERFACE
            ),
        ] {
            let mut w = Writer::new();
            w.str(&rule);
            let _ = conn.call(
                conn::BUS_NAME,
                conn::BUS_PATH,
                conn::BUS_INTERFACE,
                "AddMatch",
                "s",
                &w.take_body().unwrap_or_default(),
                0,
                MATCH_TOKEN,
            );
        }
        let mut served = Self {
            conn,
            embedded: None,
            joins: 0,
            lost: false,
            keys: [None; MAX_KEYS_OUT as usize],
            key_number: 0,
            suspect: false,
        };
        served.ask_listeners();
        served.embed();
        served
    }

    /// The token `base` for the join under way.
    fn token(&self, base: u64) -> u64 {
        base + JOIN_STRIDE * self.joins
    }

    /// Asks the registry who listens for events.
    fn ask_listeners(&mut self) {
        let token = self.token(LISTENERS_TOKEN);
        let _ = self.conn.call(
            REGISTRY,
            REGISTRY_PATH,
            REGISTRY,
            "GetRegisteredEvents",
            "",
            &[],
            0,
            token,
        );
    }

    /// The answer to the key whose token is `token` came (or never will):
    /// its slot is free, and the registry answers again.
    fn key_answered(&mut self, token: u64) {
        let Some(number) = token.checked_sub(KEYS_FROM) else {
            return;
        };
        for slot in &mut self.keys {
            if slot.is_some_and(|key| key.number == number) {
                *slot = None;
                self.suspect = false;
            }
        }
    }

    /// No key is waited for: the registry they went to is gone.
    fn forget_keys(&mut self) {
        self.keys = [None; MAX_KEYS_OUT as usize];
        self.suspect = false;
    }

    /// Gives up on the keys unanswered for [`KEY_GONE`] (they keep their
    /// slots): from then on the registry is [`Self::suspect`].
    fn expire(&mut self, now: Instant) {
        for key in self.keys.iter_mut().flatten() {
            if !key.gone && !key.out(now) {
                key.gone = true;
                self.suspect = true;
            }
        }
    }

    /// Whether the registry is [`Self::suspect`], counting the keys that
    /// are due to be given up on but are not yet.
    fn is_suspect(&self, now: Instant) -> bool {
        self.suspect
            || self
                .keys
                .iter()
                .flatten()
                .any(|key| !key.gone && !key.out(now))
    }

    /// When the unanswered keys still waited for went.
    fn keys_out(&self, now: Instant) -> impl Iterator<Item = Instant> + '_ {
        self.keys
            .iter()
            .flatten()
            .filter(move |key| key.out(now))
            .map(|key| key.sent)
    }

    /// When the newest unanswered key went, unless the registry is
    /// suspect (then nothing waits).
    fn newest_key(&self, now: Instant) -> Option<Instant> {
        if self.is_suspect(now) {
            return None;
        }
        self.keys_out(now).max()
    }

    /// Whether a key going `now` asks for an answer: while a slot is free
    /// (fewer than [`MAX_KEYS_OUT`] calls wait on the connection), and the
    /// oldest unanswered key is not yet [`KEY_WAIT`] old. So a registry
    /// that answers, however slowly, has each key waited for, and one
    /// that has stopped holds the changes up for at most twice
    /// [`KEY_WAIT`]. A suspect registry is asked all the same while slots
    /// are free, but its answers are not waited for
    /// ([`Self::newest_key`]): the first that comes ends the suspicion,
    /// so one lost answer does not stop the waits for good.
    fn asks_for_answer(&self, now: Instant) -> bool {
        let free = self.keys.iter().any(Option::is_none);
        free && (self.is_suspect(now)
            || self
                .keys_out(now)
                .min()
                .is_none_or(|sent| now.saturating_duration_since(sent) < KEY_WAIT))
    }

    /// Whether the changes of this turn wait for the registry to answer
    /// a key: until it has answered them all, or [`KEY_WAIT`] has passed
    /// since the newest went.
    fn waits_for_key(&self, now: Instant) -> bool {
        self.newest_key(now)
            .is_some_and(|sent| now.saturating_duration_since(sent) < KEY_WAIT)
    }

    /// Asks the registry to take the app in.
    fn embed(&mut self) {
        let mut w = Writer::new();
        wire::write_ref(&mut w, self.conn.unique(), wire::ROOT_PATH);
        let plug = w.take_body().unwrap_or_default();
        let token = self.token(EMBED_TOKEN);
        let _ = self.conn.call(
            REGISTRY,
            wire::ROOT_PATH,
            SOCKET,
            "Embed",
            "(so)",
            &plug,
            0,
            token,
        );
    }
}

enum Phase {
    /// Before [`Bridge::begin`]: where the session bus is, if anywhere.
    Before(Option<Addr>),
    Asking(Link<Ask>),
    Serving(Link<Served>),
    /// No screen reader can be served: said, and never tried again.
    Off,
}

/// The app's way to a screen reader.
pub struct Bridge {
    /// For the lines said on stderr: `screen reader`.
    who: &'static str,
    phase: Phase,
    /// What the screen reader was last told.
    said: Tree,
    /// What the app shows now ([`Self::tree_mut`]).
    next: Tree,
    ctx: Context,
    /// Registered since the last commit: the table is told whole.
    fresh: bool,
    /// The announcement waiting for the commit, and from which node.
    announcement: String,
    announcer: NodeId,
    politeness: Politeness,
    /// A path, built in place.
    path: String,
    /// Who listens for events, by the registry: `(listener, event)`.
    listeners: Vec<(String, String)>,
    /// Some may listen that are not in [`Self::listeners`] (past
    /// [`MAX_LISTENERS`], or a registry that would not say): served as
    /// listening until the registry's list says who does.
    untracked: bool,
    /// Calls that came while none listened, answered at the next commit
    /// from the table built for them.
    held: Vec<Held>,
    /// `said` is what the app last built while someone read it, so what
    /// changed since can be said; false while none reads.
    told: bool,
    /// The keys held down, and how each one's press was handed on.
    down: key::Down,
    /// Bodies and answers, built in place.
    w: Writer,
    scratch: String,
}

/// A call held for the next commit.
struct Held {
    sender: String,
    path: String,
    interface: String,
    member: String,
    serial: u32,
    signature: String,
    body: Vec<u8>,
}

impl Bridge {
    /// A bridge for a table of `len` nodes, to be reached through the
    /// session bus at `session` (`None`: there is none) once
    /// [`Self::begin`] is called. `toolkit` and `version` are what the
    /// application says it is.
    pub fn new(
        who: &'static str,
        len: usize,
        session: Option<Addr>,
        toolkit: &'static str,
        version: &'static str,
        locale: &str,
    ) -> Self {
        Self {
            who,
            phase: Phase::Before(session),
            said: Tree::new(len),
            next: Tree::new(len),
            ctx: Context {
                toolkit,
                version,
                locale: locale.to_owned(),
                ..Context::default()
            },
            fresh: false,
            announcement: String::new(),
            announcer: 0,
            politeness: Politeness::Polite,
            path: String::new(),
            listeners: Vec::new(),
            untracked: false,
            held: Vec::new(),
            told: false,
            w: Writer::new(),
            down: key::Down::default(),
            scratch: String::new(),
        }
    }

    /// Where the session bus is, by `DBUS_SESSION_BUS_ADDRESS`'s value
    /// (`None` when it names nothing this client dials).
    pub fn session_addr(address: Option<&std::ffi::OsStr>) -> Option<Addr> {
        match conn::bus_addr_for(address) {
            Ok(BusAddr::Path(path)) => Some(Addr::Path(path)),
            Ok(BusAddr::Abstract(name)) => Some(Addr::Abstract(name)),
            Err(()) => None,
        }
    }

    /// Sets out for the screen reader: dials the session bus, once.
    pub fn begin(&mut self) {
        let Phase::Before(addr) = &mut self.phase else {
            return;
        };
        match addr.take() {
            Some(addr) => {
                self.phase = Phase::Asking(Link::start_dialing_on(
                    self.who,
                    "session bus",
                    addr,
                    Ask::start,
                ));
            }
            None => self.off("no session bus address it can use"),
        }
    }

    /// Whether someone reads the table now: the app writes what it shows
    /// into [`Self::tree_mut`] and commits it. True while registered and a
    /// screen reader listens, or a call waits for its answer; false until
    /// the registry has answered, and for good once there is no way to one.
    pub fn wanted(&self) -> bool {
        self.embedded() && (self.listening() || !self.held.is_empty())
    }

    /// Whether the registry says a screen reader listens for events (or
    /// one may, uncounted).
    pub fn listening(&self) -> bool {
        !self.listeners.is_empty() || self.untracked
    }

    fn embedded(&self) -> bool {
        match &self.phase {
            Phase::Serving(link) => link.live().is_some_and(|s| s.embedded.is_some()),
            _ => false,
        }
    }

    /// Whether it has given up: there will be no screen reader.
    pub fn is_off(&self) -> bool {
        matches!(self.phase, Phase::Off)
    }

    /// The table the app writes what it shows into.
    pub fn tree_mut(&mut self) -> &mut Tree {
        &mut self.next
    }

    /// What the screen reader was last told (for tests and checks).
    pub fn said(&self) -> &Tree {
        &self.said
    }

    /// Has `text` spoken, from node `from`, at the next commit, without
    /// moving focus. A turn's announcements go out as one, at the
    /// politeness of its most urgent (a screen reader drops a second one
    /// that comes too soon after the first). Nothing waits while no screen
    /// reader can be served.
    pub fn announce(&mut self, from: NodeId, text: &str, politeness: Politeness) {
        if !self.embedded() || !self.listening() || text.is_empty() {
            return;
        }
        if self.announcement.is_empty() {
            self.announcer = from;
            self.politeness = politeness;
        } else {
            self.politeness = self.politeness.max(politeness);
            if self.announcement.len() + 2 + text.len() > MAX_ANNOUNCEMENT {
                return;
            }
            self.announcement.push_str(". ");
        }
        if self.announcement.len() + text.len() <= MAX_ANNOUNCEMENT {
            self.announcement.push_str(text);
        }
    }

    /// Hands the screen reader `key`, as the app got it, through the
    /// registry: what lets it tie the text a key typed to the key, and so
    /// say it. `secret` says the screen types into a password field now
    /// (wherever focus is): its keys go masked ([`key::handed_on`]), as do
    /// any while a password field has focus; a release goes as its press
    /// did ([`key::Down`]), wherever focus is by then. The changes the key makes wait
    /// at [`Self::commit`] for the registry to say the screen reader has
    /// it, at most [`KEY_WAIT`]. Nothing at all while no screen reader
    /// listens.
    pub fn key(&mut self, key: Key, secret: bool) {
        // Nothing told, nothing to look up: `said` is not what is shown.
        let focused_secret = self.told
            && self
                .said
                .focused()
                .and_then(|id| self.said.get(id))
                .is_some_and(|node| node.role == role::PASSWORD_TEXT);
        // Kept whether or not anyone listens, so a key let go once one
        // does goes as its press would have.
        let secret = self.down.secret(key, secret || focused_secret);
        if !self.listening() || !self.told {
            return;
        }
        let Some(key) = key::handed_on(key, secret) else {
            return;
        };
        let Phase::Serving(link) = &mut self.phase else {
            return;
        };
        let Some(served) = link.live_mut() else {
            return;
        };
        if served.embedded.is_none() {
            return;
        }
        let now = Instant::now();
        send_key(served, &mut self.w, key, now);
        // A masked key's release goes with its press, so how long each
        // key of a password was held is not on the bus either; its own
        // release was not handed on (`key::handed_on`).
        if key.keysym == key::MASK_KEYSYM && key.pressed {
            let released = Key {
                pressed: false,
                ..key
            };
            send_key(served, &mut self.w, released, now);
        }
    }

    /// When the changes waiting for a key's answer go anyway: the app
    /// turns by then ([`Self::commit`]). `None` while none wait.
    pub fn due(&self) -> Option<Instant> {
        match &self.phase {
            Phase::Serving(link) => link
                .live()
                .and_then(|served| served.newest_key(Instant::now()))
                .map(|sent| sent + KEY_WAIT)
                .filter(|&due| due > Instant::now()),
            _ => None,
        }
    }

    /// Says what changed since the last commit: nothing when nothing did,
    /// and the table whole (the window active, the focus where it is) the
    /// first time a screen reader listens. Then answers the calls held
    /// for this table. While a key handed on waits for its answer
    /// ([`Self::key`]), nothing is said yet: the screen reader hears what
    /// the key did after the key.
    pub fn commit(&mut self) {
        let listening = self.listening();
        let Self {
            phase,
            said,
            next,
            ctx,
            fresh,
            told,
            announcement,
            announcer,
            politeness,
            path,
            held,
            w,
            scratch,
            ..
        } = self;
        let Phase::Serving(link) = phase else {
            return;
        };
        let Some(served) = link.live_mut() else {
            return;
        };
        if served.embedded.is_none() {
            return;
        }
        if listening && *told && served.waits_for_key(Instant::now()) {
            return;
        }
        let conn = &mut served.conn;
        if listening && *fresh {
            *fresh = false;
            said.copy_from(next);
            for id in 0..said.len() {
                let Ok(id) = NodeId::try_from(id) else { break };
                if said.get(id).is_some_and(|n| n.role == role::FRAME) && said.is_shown(id) {
                    let name = said.get(id).map_or("", |n| n.name.as_str());
                    wire::path_of(id, path);
                    wire::event_into(w, "", 0, 0, Data::Str(name));
                    signal(conn, path, wire::EVENT_WINDOW, "Activate", w);
                }
            }
            if let Some(id) = said.focused() {
                emit(
                    conn,
                    ctx,
                    said,
                    said,
                    path,
                    w,
                    scratch,
                    Change::State {
                        id,
                        state: state::FOCUSED,
                        name: "focused",
                        on: true,
                    },
                );
            }
        } else if !listening || !*told {
            // No one heard the table before: there is nothing to say
            // changed, only the table to answer from.
            said.copy_from(next);
        } else if said != next {
            // A turn that changed nothing (most of them: a fade's frames,
            // the clock) costs the one comparison.
            changes(said, next, &mut |change| {
                emit(conn, ctx, said, next, path, w, scratch, change)
            });
            said.copy_from(next);
        }
        *told = listening;
        if listening && !announcement.is_empty() {
            wire::path_of(*announcer, path);
            wire::event_into(w, "", *politeness as i32, 0, Data::Str(announcement));
            signal(conn, path, wire::EVENT_OBJECT, "Announcement", w);
        }
        announcement.clear();
        for call in held.drain(..) {
            reply(conn, said, ctx, w, scratch, &call);
        }
    }

    /// Hands `add` the descriptors to poll, each with its flags and the
    /// source number [`Self::on_ready`] takes: at most two.
    pub fn watch<'fd>(&'fd self, add: &mut dyn FnMut(BorrowedFd<'fd>, PollFlags, usize)) {
        let mut source = 0;
        let mut each = |fd, flags| {
            add(fd, flags, source);
            source += 1;
        };
        match &self.phase {
            Phase::Asking(link) => link.watch(&mut each),
            Phase::Serving(link) => link.watch(&mut each),
            Phase::Before(_) | Phase::Off => {}
        }
    }

    /// Source `source` (from [`Self::watch`]) is ready. Whether the app
    /// should build its table now: the registry has just answered.
    pub fn on_ready(&mut self, source: usize, flags: PollFlags) -> bool {
        match &mut self.phase {
            Phase::Asking(link) => {
                let mut found: Option<Result<String, String>> = None;
                link.on_ready(source, flags, &mut |_, event| {
                    match event {
                        Event::Reply {
                            token,
                            signature,
                            body,
                        } if token == ASK_TOKEN => {
                            found =
                                Some(read_string(&signature, &body).ok_or_else(|| {
                                    "the session bus answered out of shape".to_owned()
                                }));
                        }
                        Event::CallError { token, name } if token == ASK_TOKEN => {
                            found = Some(Err(name));
                        }
                        Event::Dropped { .. } => {
                            found = Some(Err("an answer too large".to_owned()));
                        }
                        Event::MethodCall { sender, serial, .. } => {
                            // Nothing is served on the session bus.
                            let _ = (sender, serial);
                        }
                        _ => {}
                    }
                    false
                });
                match found {
                    Some(Ok(address)) => self.serve(&address),
                    Some(Err(why)) => self.off(&why),
                    None => {}
                }
                false
            }
            Phase::Serving(link) => {
                let Self {
                    said,
                    ctx,
                    fresh,
                    told,
                    listeners,
                    untracked,
                    held,
                    w,
                    scratch,
                    ..
                } = self;
                let mut refused: Option<String> = None;
                let waited = link
                    .live()
                    .is_some_and(|served| served.keys.iter().any(Option::is_some));
                link.on_ready(source, flags, &mut |served, event| {
                    let mut serve = Serve {
                        said,
                        ctx,
                        fresh,
                        told,
                        listeners,
                        untracked,
                        held,
                        w,
                        scratch,
                        refused: &mut refused,
                    };
                    serve.work(served, event);
                    false
                });
                if let Some(why) = refused {
                    self.off(&why);
                    return false;
                }
                let answered = waited && self.due().is_none();
                self.wanted() && (self.fresh || !self.held.is_empty() || answered)
            }
            Phase::Before(_) | Phase::Off => false,
        }
    }

    /// On to the accessibility bus at `address`.
    fn serve(&mut self, address: &str) {
        let addr = match conn::bus_addr_for(Some(std::ffi::OsStr::new(address))) {
            Ok(BusAddr::Path(path)) => Addr::Path(path),
            Ok(BusAddr::Abstract(name)) => Addr::Abstract(name),
            Err(()) => {
                self.off(&format!(
                    "an accessibility bus address it cannot dial ({address})"
                ));
                return;
            }
        };
        self.phase = Phase::Serving(Link::start_dialing_on(
            self.who,
            "accessibility bus",
            addr,
            Served::start,
        ));
    }

    fn off(&mut self, why: &str) {
        scoot_rt::print::warn(format_args!(
            "{}: {}: off, {why}: a screen reader cannot read this screen",
            crate::prog(),
            self.who
        ));
        self.phase = Phase::Off;
        self.listeners.clear();
        self.untracked = false;
        self.held.clear();
    }
}

/// What one event on the accessibility bus may change.
struct Serve<'a> {
    said: &'a Tree,
    ctx: &'a mut Context,
    fresh: &'a mut bool,
    told: &'a mut bool,
    listeners: &'a mut Vec<(String, String)>,
    untracked: &'a mut bool,
    held: &'a mut Vec<Held>,
    w: &'a mut Writer,
    scratch: &'a mut String,
    refused: &'a mut Option<String>,
}

impl Serve<'_> {
    /// Whether anyone listens, counted or not.
    fn heard(&self) -> bool {
        !self.listeners.is_empty() || *self.untracked
    }

    /// One event on the accessibility bus.
    fn work(&mut self, served: &mut Served, event: Event) {
        match event {
            Event::Reply {
                token,
                signature,
                body,
            } if token == served.token(EMBED_TOKEN) => {
                let desktop = (signature == "(so)")
                    .then(|| {
                        let mut reader = Reader::le(&body);
                        reader.enter_struct().ok()?;
                        let bus = reader.str().ok()?.to_owned();
                        let path = reader.str().ok()?.to_owned();
                        Some((bus, path))
                    })
                    .flatten();
                let Some(desktop) = desktop else {
                    *self.refused = Some("the registry answered out of shape".to_owned());
                    return;
                };
                self.ctx.unique = served.conn.unique().to_owned();
                self.ctx.desktop.clone_from(&desktop);
                served.embedded = Some(desktop);
                *self.fresh = true;
            }
            Event::CallError { token, name } if token == served.token(EMBED_TOKEN) => {
                *self.refused = Some(format!("the registry refused ({name})"));
            }
            Event::Reply {
                token,
                signature,
                body,
            } if token == served.token(LISTENERS_TOKEN) => {
                let before = self.heard();
                self.listeners.clear();
                *self.untracked = false;
                if signature == "a(ss)" {
                    let mut reader = Reader::le(&body);
                    if let Ok(mut entries) = reader.elements(8) {
                        while !entries.exhausted() {
                            if self.listeners.len() == MAX_LISTENERS {
                                *self.untracked = true;
                                break;
                            }
                            if entries.enter_struct().is_err() {
                                break;
                            }
                            let (Ok(bus), Ok(event)) = (entries.str(), entries.str()) else {
                                break;
                            };
                            self.listeners.push((bus.to_owned(), event.to_owned()));
                            entries.leave_struct();
                        }
                    }
                } else {
                    // Out of shape: someone may listen, so serve as if one does.
                    *self.untracked = true;
                }
                self.listened(before);
            }
            Event::Reply { token, .. }
            | Event::CallError { token, .. }
            | Event::Dropped { token }
                if token >= KEYS_FROM =>
            {
                // The screen reader has the key, or never will: what it
                // did is said now.
                served.key_answered(token);
            }
            Event::CallError { token, .. } | Event::Dropped { token }
                if token == served.token(LISTENERS_TOKEN) =>
            {
                // A registry that cannot say who listens: serve as if one does.
                let before = self.heard();
                *self.untracked = true;
                self.listened(before);
            }
            Event::Signal {
                sender,
                path,
                interface,
                member,
                body,
                ..
            } if sender == conn::BUS_NAME
                && path == conn::BUS_PATH
                && interface == conn::BUS_INTERFACE
                && member == "NameOwnerChanged" =>
            {
                let mut reader = Reader::le(&body);
                let (Ok(name), Ok(old), Ok(owner)) = (reader.str(), reader.str(), reader.str())
                else {
                    return;
                };
                if name != REGISTRY {
                    return;
                }
                if !old.is_empty() {
                    // The registry that had the name is gone.
                    self.rejoin(served, !owner.is_empty());
                } else if !owner.is_empty() && served.lost {
                    // A registry after the last one left: joined.
                    self.rejoin(served, true);
                }
                // Else a registry that had no owner before and none left:
                // the one the bus started for our first calls, which it
                // hands them to. Joining again would register the app twice.
            }
            Event::Signal {
                path,
                interface,
                member,
                body,
                ..
            } if path == REGISTRY_PATH && interface == REGISTRY => {
                let mut reader = Reader::le(&body);
                let (Ok(bus), Ok(event)) = (reader.str(), reader.str()) else {
                    return;
                };
                let before = self.heard();
                match member.as_str() {
                    "EventListenerRegistered" => {
                        if self.listeners.len() < MAX_LISTENERS {
                            self.listeners.push((bus.to_owned(), event.to_owned()));
                        } else {
                            *self.untracked = true;
                        }
                    }
                    // A screen reader that left the bus is deregistered
                    // whole, with an empty event.
                    "EventListenerDeregistered" => {
                        self.listeners
                            .retain(|(who, what)| who != bus || !is_subtype(what, event));
                        // The last counted one gone with some uncounted:
                        // the registry's list says whether any are left.
                        if self.listeners.is_empty() && *self.untracked {
                            served.ask_listeners();
                        }
                    }
                    _ => return,
                }
                self.listened(before);
            }
            Event::MethodCall {
                sender,
                path,
                interface,
                member,
                serial,
                signature,
                body,
            } => {
                let call = Held {
                    sender,
                    path,
                    interface,
                    member,
                    serial,
                    signature,
                    body,
                };
                // With a screen reader listening the table is kept: answer
                // now. Else answer from the table the next turn builds.
                if !self.heard() && served.embedded.is_some() && self.held.len() < MAX_HELD {
                    self.held.push(call);
                } else {
                    reply(
                        &mut served.conn,
                        self.said,
                        self.ctx,
                        self.w,
                        self.scratch,
                        &call,
                    );
                }
            }
            _ => {}
        }
    }

    /// The registry that had the name left, or one came after it did:
    /// the one that took us in is gone, and with it whoever listened
    /// through it and every answer still owed under its join. Calls held
    /// for it are answered now from the table as it was; when a new
    /// registry owns the name (`back`), it is joined as the first was,
    /// and the table is told whole to the first to listen through it.
    fn rejoin(&mut self, served: &mut Served, back: bool) {
        let before = self.heard();
        self.listeners.clear();
        *self.untracked = false;
        served.embedded = None;
        // The keys the old registry had are answered by no one now.
        served.forget_keys();
        for call in self.held.drain(..) {
            reply(
                &mut served.conn,
                self.said,
                self.ctx,
                self.w,
                self.scratch,
                &call,
            );
        }
        self.listened(before);
        // A new join each time an owner leaves: the bus answers the
        // calls the old registry never did (`NoReply`) once it is gone,
        // under the old join's tokens, and those must not turn the bridge
        // off. A leaving and the next arrival may come as one signal or
        // two; the join goes up once.
        if !served.lost {
            served.joins += 1;
        }
        served.lost = !back;
        if back {
            served.ask_listeners();
            served.embed();
        }
    }

    /// The listeners changed, from `before` (whether any listened): the
    /// first to come is told the table whole; when the last goes the
    /// table stops being kept.
    fn listened(&mut self, before: bool) {
        let now = self.heard();
        if now && !before {
            *self.fresh = true;
        }
        if !now {
            *self.told = false;
        }
    }
}

/// Whether `event` is `of` or under it, part by part
/// (`object:state-changed:focused` is under `object:state-changed`, and
/// everything under `""`), as the registry matches a deregistration.
fn is_subtype(event: &str, of: &str) -> bool {
    let mut parts = event.split(':');
    for part in of.split(':') {
        if part.is_empty() {
            return true;
        }
        if parts.next() != Some(part) {
            return false;
        }
    }
    true
}

/// Answers `call` from `tree`.
fn reply(
    conn: &mut Conn,
    tree: &Tree,
    ctx: &mut Context,
    w: &mut Writer,
    scratch: &mut String,
    call: &Held,
) {
    match wire::answer_into(
        tree,
        ctx,
        &call.path,
        &call.interface,
        &call.member,
        &call.signature,
        &call.body,
        w,
        scratch,
    ) {
        Reply::Return(sig, Written) => match w.body() {
            Some(body) => conn.reply_return(&call.sender, call.serial, sig, body),
            None => conn.reply_error(&call.sender, call.serial, conn::LIMITS_EXCEEDED),
        },
        Reply::Error(name) => conn.reply_error(&call.sender, call.serial, name),
        Reply::SetId(id) => {
            ctx.id = id;
            conn.reply_return(&call.sender, call.serial, "", &[]);
        }
    }
}

/// Sends the event body in `w` as `member` of `interface` from `path`.
fn signal(conn: &mut Conn, path: &str, interface: &str, member: &str, w: &Writer) {
    if let Some(body) = w.body() {
        conn.signal(path, interface, member, wire::EVENT_SIGNATURE, body);
    }
}

/// Says `change` (from `old` to `tree`, the table it is about) on the
/// bus.
#[allow(clippy::too_many_arguments)]
fn emit(
    conn: &mut Conn,
    ctx: &Context,
    old: &Tree,
    tree: &Tree,
    path: &mut String,
    w: &mut Writer,
    scratch: &mut String,
    change: Change,
) {
    let node = |id: NodeId| tree.get(id);
    if let Change::Text(id) = change {
        let (Some(was), Some(is)) = (old.get(id), tree.get(id)) else {
            return;
        };
        let edit = tree::edit(&was.text, &is.text);
        wire::path_of(id, path);
        // As GTK says an edit: what went, then what came.
        if let Some((start, len)) = edit.deleted {
            let gone = was.text.slice(start, len, scratch);
            wire::event_into(w, "delete", start as i32, len as i32, Data::Str(gone));
            signal(conn, path, wire::EVENT_OBJECT, "TextChanged", w);
        }
        if let Some((start, len)) = edit.inserted {
            let came = is.text.slice(start, len, scratch);
            wire::event_into(w, "insert", start as i32, len as i32, Data::Str(came));
            signal(conn, path, wire::EVENT_OBJECT, "TextChanged", w);
        }
        return;
    }
    let (id, member) = match change {
        Change::Name(id) => {
            let name = node(id).map_or("", |n| n.name.as_str());
            wire::event_into(w, "accessible-name", 0, 0, Data::Str(name));
            (id, "PropertyChange")
        }
        Change::Description(id) => {
            let description = node(id).map_or("", |n| n.description.as_str());
            wire::event_into(w, "accessible-description", 0, 0, Data::Str(description));
            (id, "PropertyChange")
        }
        Change::State { id, name, on, .. } => {
            wire::event_into(w, name, i32::from(on), 0, Data::Int(0));
            (id, "StateChanged")
        }
        Change::Caret(id) => {
            let caret = node(id).map_or(0, |n| n.text.caret);
            wire::event_into(w, "", caret as i32, 0, Data::Int(0));
            (id, "TextCaretMoved")
        }
        Change::Text(_) => return,
        Change::ChildAdded {
            parent,
            index,
            child,
        }
        | Change::ChildRemoved {
            parent,
            index,
            child,
        } => {
            let added = matches!(change, Change::ChildAdded { .. });
            wire::path_of(child, path);
            wire::event_into(
                w,
                if added { "add" } else { "remove" },
                index,
                0,
                Data::Ref(&ctx.unique, path),
            );
            (parent, "ChildrenChanged")
        }
    };
    wire::path_of(id, path);
    signal(conn, path, wire::EVENT_OBJECT, member, w);
}

/// Hands `key` to the registry, asking for an answer the turn's changes
/// wait for when [`Served::asks_for_answer`]; else it still goes, asking
/// for none.
fn send_key(served: &mut Served, w: &mut Writer, key: Key, now: Instant) {
    key::event_into(w, key);
    let Some(body) = w.body() else {
        return;
    };
    served.expire(now);
    let waits = served.asks_for_answer(now);
    let flags = if waits {
        0
    } else {
        crate::proto::flag::NO_REPLY_EXPECTED
    };
    let number = served.key_number;
    served.key_number += 1;
    let token = KEYS_FROM + number;
    if served
        .conn
        .call_static(
            REGISTRY,
            DEC_PATH,
            DEC,
            "NotifyListenersSync",
            key::EVENT_SIGNATURE,
            body,
            flags,
            token,
        )
        .is_ok()
        && waits
        && let Some(slot) = served.keys.iter_mut().find(|slot| slot.is_none())
    {
        *slot = Some(SentKey {
            number,
            sent: now,
            gone: false,
        });
    }
}

/// A reply of one string.
fn read_string(signature: &str, body: &[u8]) -> Option<String> {
    if signature != "s" {
        return None;
    }
    let mut reader = Reader::le(body);
    let value = reader.str().ok()?;
    reader.exhausted().then(|| value.to_owned())
}
