//! Stand-ins for the accessibility stack, for the tests of
//! [`crate::atspi`] and of the apps that serve it: one private bus that is
//! both the session bus and the accessibility bus, with `org.a11y.Bus`
//! answering `GetAddress` with that bus's own address and a registry
//! answering `Embed` and keeping who listens for events, saying each
//! registration aloud as at-spi2-registryd does; and a client that
//! registers, reads the tree as a screen reader does and keeps every
//! signal it hears.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};

use super::Daemon;
use super::service::{Answer, Call, Outbox, Outgoing, Service};
use crate::conn::{self, Conn, Event};
use crate::proto::{Reader, Writer};

/// What the registry stand-in says the desktop is.
pub const DESKTOP: (&str, &str) = ("org.a11y.atspi.Registry", "/org/a11y/atspi/accessible/root");

/// The registry's name, and where its own interface is.
pub const REGISTRY: &str = "org.a11y.atspi.Registry";
pub const REGISTRY_PATH: &str = "/org/a11y/atspi/registry";
/// The registry's keyboard, which apps hand their keys to.
pub const DEC: &str = "org.a11y.atspi.DeviceEventController";
/// How at-spi2-core's registry reads a key handed to it
/// (`spi_dbus_demarshal_deviceEvent`): the keycode and modifiers signed,
/// not as its introspection's `(uiuuisb)`.
const KEY_SIGNATURE: &str = "(uiiiisb)";

/// A key as an app handed it to the registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandedKey {
    pub released: bool,
    pub keysym: u32,
    pub keycode: u32,
    pub modifiers: u32,
    pub string: String,
}

/// `org.a11y.Bus` and the registry, on the daemon's bus.
pub struct Stack {
    // Before the daemon they talk on.
    bus: Service,
    registry: Service,
    /// Who listens for which events: `(listener, event)`.
    listeners: Arc<Mutex<Vec<(String, String)>>>,
    /// How long the registry takes to answer each key handed to it, in
    /// milliseconds, one after another: [`NEVER`] takes them and says
    /// nothing, as one whose screen reader hangs.
    answers_keys: Arc<KeyAnswers>,
    /// The daemon's socket, for a registry started again.
    path: std::path::PathBuf,
    /// A registry waiting in the bus's queue for the name.
    queued: Option<Service>,
}

impl Stack {
    /// Both stand-ins on `daemon`, the accessibility bus being `daemon`
    /// too.
    pub fn start(daemon: &Daemon) -> Self {
        Self::start_at(daemon, format!("unix:path={}", daemon.path().display()))
    }

    /// As [`Stack::start`], with a registry that takes every call and
    /// answers none (a registry hung, or dying), until
    /// [`Stack::restart_registry`] starts one that answers.
    pub fn start_silent(daemon: &Daemon) -> Self {
        let mut stack = Self::start(daemon);
        // The answering registry is dropped (its name with it) when this
        // stand-in, under a name of its own, takes its place; only then
        // can the silent one ask for the registry's name.
        stack.registry = placeholder(&stack.path);
        stack.registry = Service::start(&stack.path, REGISTRY, |_| Answer::Silent);
        stack
    }

    /// As [`Stack::start`], with no registry yet: on a bus that starts
    /// one when it is first called ([`Daemon::spawn_activating`]),
    /// [`Stack::restart_registry`] is the registry that start brings.
    pub fn start_without_registry(daemon: &Daemon) -> Self {
        let mut stack = Self::start(daemon);
        stack.registry = placeholder(&stack.path);
        stack
    }

    /// Both stand-ins on `daemon`, `org.a11y.Bus` naming `address` as
    /// the accessibility bus.
    pub fn start_at(daemon: &Daemon, address: String) -> Self {
        let bus = Service::start(&daemon.path(), "org.a11y.Bus", move |call| {
            match (call.interface.as_str(), call.member.as_str()) {
                ("org.a11y.Bus", "GetAddress") => Answer::string(&address),
                _ => Answer::Error("org.freedesktop.DBus.Error.UnknownMethod".to_owned()),
            }
        });
        let listeners: Arc<Mutex<Vec<(String, String)>>> = Arc::default();
        let answers_keys = Arc::new(KeyAnswers::default());
        let registry = start_registry(&daemon.path(), &listeners, &answers_keys);
        Self {
            bus,
            registry,
            listeners,
            answers_keys,
            path: daemon.path(),
            queued: None,
        }
    }

    /// Stops the registry and starts another under its name, as a
    /// restarted at-spi2-registryd: it knows no listener, and no app is
    /// embedded in it until one asks again.
    pub fn restart_registry(&mut self) {
        // Gone first, its name with it, before the new one asks for it.
        self.registry = placeholder(&self.path);
        if let Ok(mut listeners) = self.listeners.lock() {
            listeners.clear();
        }
        self.registry = start_registry(&self.path, &self.listeners, &self.answers_keys);
    }

    /// Starts a second registry, queued with the bus for the name
    /// ([`Service::start_queued`]): [`Stack::hand_over`] makes it the one.
    pub fn queue_registry(&mut self) {
        let outbox = Outbox::default();
        let listeners = Arc::clone(&self.listeners);
        let answers_keys = Arc::clone(&self.answers_keys);
        let sending = Arc::clone(&outbox);
        self.queued = Some(Service::start_queued(
            &self.path,
            REGISTRY,
            outbox,
            move |call| answer_registry(call, &listeners, &answers_keys, &sending),
        ));
    }

    /// The registry goes, and the bus hands its name straight to the
    /// queued one ([`Stack::queue_registry`]): one signal says the owner
    /// changed, with no moment the name had none.
    pub fn hand_over(&mut self) {
        let next = self.queued.take().expect("a registry queued");
        if let Ok(mut listeners) = self.listeners.lock() {
            listeners.clear();
        }
        // The old one is dropped here, its connection with it.
        self.registry = next;
    }

    /// Whether the registry answers the keys handed to it from now on.
    pub fn answer_keys(&self, answer: bool) {
        self.answers_keys.after.store(
            if answer { 0 } else { NEVER },
            std::sync::atomic::Ordering::Relaxed,
        );
    }

    /// The registry answers none of the next `keys` keys, and the rest
    /// as before: an answer lost.
    pub fn skip_key_answers(&self, keys: u32) {
        self.answers_keys
            .skip
            .store(keys, std::sync::atomic::Ordering::Relaxed);
    }

    /// The registry answers each key `after` it has it, one key after
    /// another (each waits for those before), as a slow screen reader's.
    pub fn answer_keys_after(&self, after: std::time::Duration) {
        let ms = u64::try_from(after.as_millis()).unwrap_or(NEVER - 1);
        self.answers_keys
            .after
            .store(ms.min(NEVER - 1), std::sync::atomic::Ordering::Relaxed);
    }

    /// The keys handed to the registry so far that it would take (the
    /// signature it reads), each as the `DeviceEvent` came: `(type,
    /// keysym, keycode, modifiers, string)`, and the whole body (what a
    /// leak check reads).
    pub fn keys(&self) -> Vec<(HandedKey, Vec<u8>)> {
        self.registry
            .calls()
            .into_iter()
            .filter(|call| {
                call.interface == DEC
                    && call.member == "NotifyListenersSync"
                    && call.signature == KEY_SIGNATURE
            })
            .map(|call| {
                let mut reader = Reader::le(&call.body);
                let _ = reader.enter_struct();
                let key = HandedKey {
                    released: reader.u32().unwrap_or(9) == 1,
                    keysym: reader.i32().unwrap_or(0) as u32,
                    keycode: reader.i32().unwrap_or(0) as u32,
                    modifiers: reader.i32().unwrap_or(0) as u32,
                    string: {
                        let _ = reader.i32();
                        reader.str().unwrap_or("?").to_owned()
                    },
                };
                (key, call.body)
            })
            .collect()
    }

    /// Says a deregistration that came from no client of the test.
    pub fn say_deregistered(&self, listener: &str, event: &str) {
        if let Ok(mut listeners) = self.listeners.lock() {
            listeners.retain(|(who, what)| who != listener || !what.starts_with(event));
        }
        self.registry.emit(deregistered(listener, event));
    }

    /// Who listens for events now, by the registry.
    pub fn listeners(&self) -> Vec<(String, String)> {
        self.listeners
            .lock()
            .map(|listeners| listeners.clone())
            .unwrap_or_default()
    }

    /// Says a registration that came from no client of the test, as the
    /// real registry says one from any screen reader.
    pub fn say_registered(&self, listener: &str, event: &str) {
        if let Ok(mut listeners) = self.listeners.lock() {
            listeners.push((listener.to_owned(), event.to_owned()));
        }
        self.registry.emit(registered(listener, event));
    }

    /// The `GetAddress` calls made so far.
    pub fn asks(&self) -> Vec<Call> {
        self.bus.calls()
    }

    /// The registrations so far, each the unique name it registered.
    pub fn embedded(&self) -> Vec<String> {
        self.registry
            .calls()
            .into_iter()
            .filter(|call| call.member == "Embed" && call.signature == "(so)")
            .filter_map(|call| {
                let mut reader = Reader::le(&call.body);
                reader.enter_struct().ok()?;
                reader.str().ok().map(str::to_owned)
            })
            .collect()
    }

    /// Waits for the first registration: the app's unique name.
    #[track_caller]
    pub fn wait_embedded(&self) -> String {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(name) = self.embedded().into_iter().next() {
                return name;
            }
            assert!(
                Instant::now() < deadline,
                "nothing ever registered with the registry"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// A service under a name no one calls, put where the registry was so
/// the registry's own stand-in is dropped and its name let go.
fn placeholder(path: &Path) -> Service {
    // A name each time: the one it replaces may be a placeholder too.
    static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    Service::start(path, &format!("sh.scoot.test.RegistryGoing{n}"), |_| {
        Answer::Error("org.freedesktop.DBus.Error.UnknownMethod".to_owned())
    })
}

/// The registry stand-in on the bus at `path`, keeping `listeners`,
/// answering the keys handed to it as `answers_keys` says.
fn start_registry(
    path: &Path,
    listeners: &Arc<Mutex<Vec<(String, String)>>>,
    answers_keys: &Arc<KeyAnswers>,
) -> Service {
    let outbox = Outbox::default();
    let listeners = Arc::clone(listeners);
    let answers_keys = Arc::clone(answers_keys);
    let sending = Arc::clone(&outbox);
    Service::start_with(path, REGISTRY, outbox, move |call| {
        answer_registry(call, &listeners, &answers_keys, &sending)
    })
}

/// The registry stand-in's answers, the keys handed to it included.
fn answer_registry(
    call: &Call,
    listeners: &Mutex<Vec<(String, String)>>,
    answers_keys: &KeyAnswers,
    outbox: &Outbox,
) -> Answer {
    if call.interface == DEC && call.member == "NotifyListenersSync" {
        // at-spi2-core's registry reads a key as `(uiiiisb)`, whatever its
        // introspection says, and refuses any other.
        if call.signature != KEY_SIGNATURE {
            return Answer::Error("org.freedesktop.DBus.Error.InvalidArgs".to_owned());
        }
        // Not consumed: the app keeps the key.
        // One thread answers, one call at a time: no other takes a skip.
        if answers_keys.skip.load(std::sync::atomic::Ordering::Relaxed) > 0 {
            answers_keys
                .skip
                .fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
            return Answer::Silent;
        }
        let after = answers_keys
            .after
            .load(std::sync::atomic::Ordering::Relaxed);
        return if after != NEVER {
            std::thread::sleep(std::time::Duration::from_millis(after));
            let mut w = Writer::new();
            w.boolean(false);
            Answer::Return("b".to_owned(), w.take_body().unwrap_or_default())
        } else {
            Answer::Silent
        };
    }
    registry(call, listeners, outbox)
}

/// How the registry stand-in answers keys.
#[derive(Default)]
struct KeyAnswers {
    /// After how long, in milliseconds, one key after another; [`NEVER`]
    /// for never.
    after: std::sync::atomic::AtomicU64,
    /// How many of the next keys get no answer at all.
    skip: std::sync::atomic::AtomicU32,
}

/// A registry's key answer delay meaning it never answers.
const NEVER: u64 = u64::MAX;

/// The registry stand-in's answers.
fn registry(call: &Call, listeners: &Mutex<Vec<(String, String)>>, outbox: &Outbox) -> Answer {
    let unknown = || Answer::Error("org.freedesktop.DBus.Error.UnknownMethod".to_owned());
    let mut args = Reader::le(&call.body);
    match (call.interface.as_str(), call.member.as_str()) {
        ("org.a11y.atspi.Socket", "Embed") => {
            let mut w = Writer::new();
            w.open_struct();
            w.str(DESKTOP.0);
            w.str(DESKTOP.1);
            w.close_struct();
            Answer::Return("(so)".to_owned(), w.take_body().unwrap_or_default())
        }
        (REGISTRY, "RegisterEvent") => {
            let Ok(event) = args.str() else {
                return unknown();
            };
            if let Ok(mut listeners) = listeners.lock() {
                listeners.push((call.sender.clone(), event.to_owned()));
            }
            if let Ok(mut outbox) = outbox.lock() {
                outbox.push(registered(&call.sender, event));
            }
            Answer::empty()
        }
        (REGISTRY, "DeregisterEvent") => {
            let Ok(event) = args.str() else {
                return unknown();
            };
            if let Ok(mut listeners) = listeners.lock() {
                listeners.retain(|(who, what)| who != &call.sender || !what.starts_with(event));
            }
            if let Ok(mut outbox) = outbox.lock() {
                outbox.push(deregistered(&call.sender, event));
            }
            Answer::empty()
        }
        (REGISTRY, "GetRegisteredEvents") => {
            let mut w = Writer::new();
            if let Some(array) = w.open_array(8) {
                for (who, what) in listeners.lock().map(|l| l.clone()).unwrap_or_default() {
                    w.open_struct();
                    w.str(&who);
                    w.str(&what);
                    w.close_struct();
                }
                w.close_array(array);
            }
            Answer::Return("a(ss)".to_owned(), w.take_body().unwrap_or_default())
        }
        _ => unknown(),
    }
}

/// `EventListenerRegistered` for `listener` and `event`.
fn registered(listener: &str, event: &str) -> Outgoing {
    let mut w = Writer::new();
    w.str(listener);
    w.str(event);
    if let Some(array) = w.open_array(4) {
        w.close_array(array);
    }
    Outgoing {
        path: REGISTRY_PATH.to_owned(),
        interface: REGISTRY.to_owned(),
        member: "EventListenerRegistered".to_owned(),
        signature: "ssas".to_owned(),
        body: w.take_body().unwrap_or_default(),
    }
}

/// `EventListenerDeregistered` for `listener` and `event`.
fn deregistered(listener: &str, event: &str) -> Outgoing {
    let mut w = Writer::new();
    w.str(listener);
    w.str(event);
    Outgoing {
        path: REGISTRY_PATH.to_owned(),
        interface: REGISTRY.to_owned(),
        member: "EventListenerDeregistered".to_owned(),
        signature: "ss".to_owned(),
        body: w.take_body().unwrap_or_default(),
    }
}

/// A signal the client heard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heard {
    pub sender: String,
    pub path: String,
    pub interface: String,
    pub member: String,
    /// The event's detail (`focused`, `accessible-name`, `add`).
    pub detail: String,
    pub detail1: i32,
    pub detail2: i32,
    /// The data, when it is a string.
    pub text: Option<String>,
    /// The whole body as it came.
    pub body: Vec<u8>,
}

/// One node as the client read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub path: String,
    pub role: u32,
    pub name: String,
    pub description: String,
    pub states: u64,
    /// Its parent's path.
    pub parent: String,
}

/// A screen reader's view of one app, over the bus.
pub struct Client {
    conn: Conn,
    heard: Vec<Heard>,
    /// Every byte of every reply, as it came: what a leak check reads.
    replies: Vec<u8>,
    token: u64,
}

impl Client {
    /// On the bus at `bus`, listening to every AT-SPI event and
    /// registered for them with the registry, as a screen reader is.
    pub fn connect(bus: &Path) -> Self {
        let mut client = Self::connect_unregistered(bus);
        client.register();
        client
    }

    /// Registers for every object and window event with the registry,
    /// as a screen reader does when it starts.
    pub fn register(&mut self) {
        for event in ["object:", "window:"] {
            let mut body = Writer::new();
            body.str(event);
            let body = body.take_body().unwrap_or_default();
            let _ = self.call(
                REGISTRY,
                REGISTRY_PATH,
                REGISTRY,
                "RegisterEvent",
                "s",
                &body,
            );
        }
    }

    /// Drops every registration, as a screen reader does when it stops.
    pub fn deregister(&mut self) {
        let mut body = Writer::new();
        body.str("");
        let body = body.take_body().unwrap_or_default();
        let _ = self.call(
            REGISTRY,
            REGISTRY_PATH,
            REGISTRY,
            "DeregisterEvent",
            "s",
            &body,
        );
    }

    /// On the bus at `bus`, hearing every AT-SPI event but never telling
    /// the registry: a reader that only asks.
    pub fn connect_unregistered(bus: &Path) -> Self {
        let mut client = Self {
            conn: conn::connect(bus).expect("the client reaches its bus"),
            heard: Vec::new(),
            replies: Vec::new(),
            token: 100,
        };
        for interface in ["org.a11y.atspi.Event.Object", "org.a11y.atspi.Event.Window"] {
            let mut body = Writer::new();
            body.str(&format!("type='signal',interface='{interface}'"));
            let body = body.take_body().unwrap_or_default();
            client
                .call(
                    conn::BUS_NAME,
                    conn::BUS_PATH,
                    conn::BUS_INTERFACE,
                    "AddMatch",
                    "s",
                    &body,
                )
                .expect("AddMatch");
        }
        client
    }

    /// A blocking call; the error's name on an error. Signals heard
    /// meanwhile are kept.
    #[track_caller]
    pub fn call(
        &mut self,
        dest: &str,
        path: &str,
        interface: &str,
        member: &str,
        sig: &str,
        body: &[u8],
    ) -> Result<(String, Vec<u8>), String> {
        self.token += 1;
        let token = self.token;
        self.conn
            .call(dest, path, interface, member, sig, body, 0, token)
            .expect("the call goes out");
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            assert!(!self.conn.dead(), "the bus died during {member}");
            assert!(
                Instant::now() < deadline,
                "{member} on {path} was never answered"
            );
            let (events, _) = self.conn.pump();
            let mut answer = None;
            for event in events {
                match event {
                    Event::Reply {
                        token: t,
                        signature,
                        body,
                    } if t == token => {
                        self.replies.extend_from_slice(&body);
                        answer = Some(Ok((signature, body)));
                    }
                    Event::CallError { token: t, name } if t == token => answer = Some(Err(name)),
                    other => self.keep(other),
                }
            }
            if let Some(answer) = answer {
                return answer;
            }
            self.wait(Duration::from_millis(50));
        }
    }

    fn keep(&mut self, event: Event) {
        let Event::Signal {
            sender,
            path,
            interface,
            member,
            body,
            signature,
        } = event
        else {
            return;
        };
        let mut detail = String::new();
        let mut detail1 = 0;
        let mut detail2 = 0;
        let mut text = None;
        if signature == "siiva{sv}" {
            let mut reader = Reader::le(&body);
            detail = reader.str().unwrap_or("").to_owned();
            detail1 = reader.i32().unwrap_or(0);
            detail2 = reader.i32().unwrap_or(0);
            if let Ok(variant) = reader.variant_raw()
                && variant.signature() == "s"
            {
                text = variant.read().str().ok().map(str::to_owned);
            }
        }
        self.heard.push(Heard {
            sender,
            path,
            interface,
            member,
            detail,
            detail1,
            detail2,
            text,
            body,
        });
    }

    fn wait(&self, at_most: Duration) {
        let fd = self.conn.as_fd();
        let mut flags = PollFlags::IN;
        if self.conn.want_write() {
            flags |= PollFlags::OUT;
        }
        let mut fds = [PollFd::new(&fd, flags)];
        let timeout = Timespec {
            tv_sec: 0,
            tv_nsec: i64::try_from(at_most.as_nanos()).unwrap_or(50_000_000),
        };
        let _ = poll(&mut fds, Some(&timeout));
    }

    /// Pumps for `for_at_least`, keeping what is heard.
    pub fn listen(&mut self, for_at_least: Duration) {
        let until = Instant::now() + for_at_least;
        while Instant::now() < until {
            let (events, _) = self.conn.pump();
            for event in events {
                self.keep(event);
            }
            self.wait(Duration::from_millis(20));
        }
    }

    /// Pumps until `want` holds of what was heard, or fails the test.
    #[track_caller]
    pub fn wait_for(&mut self, what: &str, want: impl Fn(&[Heard]) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !want(&self.heard) {
            assert!(
                Instant::now() < deadline,
                "never heard {what}; heard {:#?}",
                self.heard
                    .iter()
                    .map(|h| format!(
                        "{} {} {} {:?} on {}",
                        h.member, h.detail, h.detail1, h.text, h.path
                    ))
                    .collect::<Vec<_>>()
            );
            self.listen(Duration::from_millis(20));
        }
    }

    /// Everything heard so far, oldest first.
    pub fn heard(&self) -> &[Heard] {
        &self.heard
    }

    /// Forgets what was heard.
    pub fn clear(&mut self) {
        self.heard.clear();
    }

    /// Every reply's bytes so far.
    pub fn replies(&self) -> &[u8] {
        &self.replies
    }

    fn get(&mut self, dest: &str, path: &str, name: &str) -> Result<(String, Vec<u8>), String> {
        let mut body = Writer::new();
        body.str("org.a11y.atspi.Accessible");
        body.str(name);
        let body = body.take_body().unwrap_or_default();
        self.call(
            dest,
            path,
            "org.freedesktop.DBus.Properties",
            "Get",
            "ss",
            &body,
        )
    }

    /// A string property of the `Accessible` interface.
    #[track_caller]
    pub fn string(&mut self, dest: &str, path: &str, name: &str) -> String {
        let (sig, body) = self.get(dest, path, name).expect("the property");
        assert_eq!(sig, "v");
        let mut reader = Reader::le(&body);
        let variant = reader.variant_raw().expect("a variant");
        assert_eq!(variant.signature(), "s", "{name} of {path}");
        variant.read().str().expect("a string").to_owned()
    }

    #[track_caller]
    pub fn role(&mut self, dest: &str, path: &str) -> u32 {
        let (sig, body) = self
            .call(dest, path, "org.a11y.atspi.Accessible", "GetRole", "", &[])
            .expect("GetRole");
        assert_eq!(sig, "u");
        Reader::le(&body).u32().expect("a role")
    }

    #[track_caller]
    pub fn states(&mut self, dest: &str, path: &str) -> u64 {
        let (sig, body) = self
            .call(dest, path, "org.a11y.atspi.Accessible", "GetState", "", &[])
            .expect("GetState");
        assert_eq!(sig, "au");
        let mut reader = Reader::le(&body);
        let mut words = reader.elements(4).expect("an array");
        let low = u64::from(words.u32().expect("a word"));
        let high = u64::from(words.u32().expect("a word"));
        low | high << 32
    }

    /// A node's children's paths.
    #[track_caller]
    pub fn children(&mut self, dest: &str, path: &str) -> Vec<String> {
        let (sig, body) = self
            .call(
                dest,
                path,
                "org.a11y.atspi.Accessible",
                "GetChildren",
                "",
                &[],
            )
            .expect("GetChildren");
        assert_eq!(sig, "a(so)");
        let mut reader = Reader::le(&body);
        let mut refs = reader.elements(8).expect("an array");
        let mut out = Vec::new();
        while !refs.exhausted() {
            refs.enter_struct().expect("a reference");
            let bus = refs.str().expect("its bus");
            assert_eq!(bus, dest, "a child on another bus");
            out.push(refs.str().expect("its path").to_owned());
            refs.leave_struct();
        }
        out
    }

    /// The whole tree of `dest` from its root, depth first, in order.
    #[track_caller]
    pub fn walk(&mut self, dest: &str) -> Vec<Seen> {
        let mut out = Vec::new();
        let mut stack = vec![("/org/a11y/atspi/accessible/root".to_owned(), String::new())];
        while let Some((path, parent)) = stack.pop() {
            let seen = Seen {
                role: self.role(dest, &path),
                name: self.string(dest, &path, "Name"),
                description: self.string(dest, &path, "Description"),
                states: self.states(dest, &path),
                parent,
                path: path.clone(),
            };
            out.push(seen);
            assert!(out.len() < 1000, "a tree with no end");
            let children = self.children(dest, &path);
            for child in children.into_iter().rev() {
                stack.push((child, path.clone()));
            }
        }
        out
    }
}
