//! The way to a screen reader and the life of it: the session bus, the
//! accessibility bus's address, that bus, the registration, then serving
//! the table. Every step is on the app's own `poll`: nothing here blocks
//! but the set-up of a connection, bounded as every one of this crate's
//! is (two seconds, a local socket).
//!
//! Each way it can end without a screen reader is final, said once and
//! never retried: no session bus address that names a socket, a session
//! bus without the accessibility service (`org.a11y.Bus` unknown: no
//! at-spi2-core), an address that names nothing this client dials, a bus
//! without the registry. A session bus that is not up yet, or an
//! accessibility bus that goes away, is waited for as [`Link`] waits:
//! one descriptor on the socket's directory, no timer.
//!
//! Until a registration is answered the app builds no table
//! ([`Bridge::wanted`]): a machine without a screen reader pays one
//! connection at most, once.

use std::os::fd::BorrowedFd;

use rustix::event::PollFlags;

use super::tree::{Change, NodeId, Tree, changes};
use super::wire::{self, Answer, Context, Data};
use super::{role, state};
use crate::conn::{self, BusAddr, Conn, Event};
use crate::link::{Addr, Link, Session};
use crate::proto::Reader;

const BUS_NAME: &str = "org.a11y.Bus";
const BUS_PATH: &str = "/org/a11y/bus";
const REGISTRY: &str = "org.a11y.atspi.Registry";
const SOCKET: &str = "org.a11y.atspi.Socket";

const ASK_TOKEN: u64 = 1;
const EMBED_TOKEN: u64 = 2;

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
        let mut w = crate::proto::Writer::new();
        wire::write_ref(&mut w, conn.unique(), wire::ROOT_PATH);
        let plug = w.take_body().unwrap_or_default();
        let _ = conn.call(
            REGISTRY,
            wire::ROOT_PATH,
            SOCKET,
            "Embed",
            "(so)",
            &plug,
            0,
            EMBED_TOKEN,
        );
        Self {
            conn,
            embedded: None,
        }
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
                self.phase = Phase::Asking(Link::start(self.who, addr, Ask::start));
            }
            None => self.off("no session bus address it can use"),
        }
    }

    /// Whether a screen reader can be served now: the app keeps
    /// [`Self::tree_mut`] up to date and commits it. False until the registry
    /// has answered, and for good once there is no way to one.
    pub fn wanted(&self) -> bool {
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
        if !self.wanted() || text.is_empty() {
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

    /// Says what changed since the last commit: nothing when nothing did,
    /// and the table whole (the window active, the focus where it is) the
    /// first time after a registration.
    pub fn commit(&mut self) {
        let Self {
            phase,
            said,
            next,
            ctx,
            fresh,
            announcement,
            announcer,
            politeness,
            path,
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
        // A turn that changed nothing (most of them: a fade's frames, the
        // clock) costs one comparison.
        if !*fresh && announcement.is_empty() && said == next {
            return;
        }
        let conn = &mut served.conn;
        if *fresh {
            *fresh = false;
            said.copy_from(next);
            for id in 0..said.len() {
                let Ok(id) = NodeId::try_from(id) else { break };
                if said.get(id).is_some_and(|n| n.role == role::FRAME) && said.is_shown(id) {
                    let name = said.get(id).map_or("", |n| n.name.as_str());
                    wire::path_of(id, path);
                    let body = wire::event("", 0, 0, Data::Str(name));
                    conn.signal(
                        path,
                        wire::EVENT_WINDOW,
                        "Activate",
                        wire::EVENT_SIGNATURE,
                        &body,
                    );
                }
            }
            if let Some(id) = said.focused() {
                emit(
                    conn,
                    ctx,
                    said,
                    path,
                    Change::State {
                        id,
                        state: state::FOCUSED,
                        name: "focused",
                        on: true,
                    },
                );
            }
        } else {
            changes(said, next, &mut |change| {
                emit(conn, ctx, next, path, change)
            });
            said.copy_from(next);
        }
        if !announcement.is_empty() {
            wire::path_of(*announcer, path);
            let body = wire::event("", *politeness as i32, 0, Data::Str(announcement));
            conn.signal(
                path,
                wire::EVENT_OBJECT,
                "Announcement",
                wire::EVENT_SIGNATURE,
                &body,
            );
            announcement.clear();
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
                    said, ctx, fresh, ..
                } = self;
                let mut refused: Option<String> = None;
                link.on_ready(source, flags, &mut |served, event| {
                    work(served, said, ctx, fresh, &mut refused, event);
                    false
                });
                if let Some(why) = refused {
                    self.off(&why);
                    return false;
                }
                self.fresh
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
        self.phase = Phase::Serving(Link::start_on(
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
    }
}

/// One event on the accessibility bus.
fn work(
    served: &mut Served,
    said: &Tree,
    ctx: &mut Context,
    fresh: &mut bool,
    refused: &mut Option<String>,
    event: Event,
) {
    match event {
        Event::Reply {
            token,
            signature,
            body,
        } if token == EMBED_TOKEN => {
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
                *refused = Some("the registry answered out of shape".to_owned());
                return;
            };
            ctx.unique = served.conn.unique().to_owned();
            ctx.desktop.clone_from(&desktop);
            served.embedded = Some(desktop);
            *fresh = true;
        }
        Event::CallError { token, name } if token == EMBED_TOKEN => {
            *refused = Some(format!("the registry refused ({name})"));
        }
        Event::MethodCall {
            sender,
            path,
            interface,
            member,
            serial,
            signature,
            body,
        } => match wire::answer(said, ctx, &path, &interface, &member, &signature, &body) {
            Answer::Return(sig, out) => served.conn.reply_return(&sender, serial, sig, &out),
            Answer::Error(name) => served.conn.reply_error(&sender, serial, name),
            Answer::SetId(id) => {
                ctx.id = id;
                served.conn.reply_return(&sender, serial, "", &[]);
            }
        },
        _ => {}
    }
}

/// Says `change` (of `tree`, the table it is about) on the bus.
fn emit(conn: &mut Conn, ctx: &Context, tree: &Tree, path: &mut String, change: Change) {
    let node = |id: NodeId| tree.get(id);
    let (id, member, body) = match change {
        Change::Name(id) => (
            id,
            "PropertyChange",
            wire::event(
                "accessible-name",
                0,
                0,
                Data::Str(node(id).map_or("", |n| n.name.as_str())),
            ),
        ),
        Change::Description(id) => (
            id,
            "PropertyChange",
            wire::event(
                "accessible-description",
                0,
                0,
                Data::Str(node(id).map_or("", |n| n.description.as_str())),
            ),
        ),
        Change::State { id, name, on, .. } => (
            id,
            "StateChanged",
            wire::event(name, i32::from(on), 0, Data::Int(0)),
        ),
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
            let body = wire::event(
                if added { "add" } else { "remove" },
                index,
                0,
                Data::Ref(&ctx.unique, path),
            );
            (parent, "ChildrenChanged", body)
        }
    };
    wire::path_of(id, path);
    conn.signal(
        path,
        wire::EVENT_OBJECT,
        member,
        wire::EVENT_SIGNATURE,
        &body,
    );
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
