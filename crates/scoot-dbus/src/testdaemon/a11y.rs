//! Stand-ins for the accessibility stack, for the tests of
//! [`crate::atspi`] and of the apps that serve it: one private bus that is
//! both the session bus and the accessibility bus, with `org.a11y.Bus`
//! answering `GetAddress` with that bus's own address and a registry
//! answering `Embed`; and a client that reads the tree as a screen reader
//! does and keeps every signal it hears.

use std::path::Path;
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};

use super::Daemon;
use super::service::{Answer, Call, Service};
use crate::conn::{self, Conn, Event};
use crate::proto::{Reader, Writer};

/// What the registry stand-in says the desktop is.
pub const DESKTOP: (&str, &str) = ("org.a11y.atspi.Registry", "/org/a11y/atspi/accessible/root");

/// `org.a11y.Bus` and the registry, on the daemon's bus.
pub struct Stack {
    // Before the daemon they talk on.
    bus: Service,
    registry: Service,
}

impl Stack {
    /// Both stand-ins on `daemon`.
    pub fn start(daemon: &Daemon) -> Self {
        let address = format!("unix:path={}", daemon.path().display());
        let bus = Service::start(&daemon.path(), "org.a11y.Bus", move |call| {
            match (call.interface.as_str(), call.member.as_str()) {
                ("org.a11y.Bus", "GetAddress") => Answer::string(&address),
                _ => Answer::Error("org.freedesktop.DBus.Error.UnknownMethod".to_owned()),
            }
        });
        let registry = Service::start(&daemon.path(), "org.a11y.atspi.Registry", |call| {
            match (call.interface.as_str(), call.member.as_str()) {
                ("org.a11y.atspi.Socket", "Embed") => {
                    let mut w = Writer::new();
                    w.open_struct();
                    w.str(DESKTOP.0);
                    w.str(DESKTOP.1);
                    w.close_struct();
                    Answer::Return("(so)".to_owned(), w.take_body().unwrap_or_default())
                }
                _ => Answer::Error("org.freedesktop.DBus.Error.UnknownMethod".to_owned()),
            }
        });
        Self { bus, registry }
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
    /// On the bus at `bus`, listening to every AT-SPI event.
    pub fn connect(bus: &Path) -> Self {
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
        let mut text = None;
        if signature == "siiva{sv}" {
            let mut reader = Reader::le(&body);
            detail = reader.str().unwrap_or("").to_owned();
            detail1 = reader.i32().unwrap_or(0);
            let _ = reader.i32();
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
