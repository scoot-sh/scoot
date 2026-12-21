//! A stand-in logind for the login screen's tests: a private `dbus-daemon`
//! (scoot-dbus's test daemon) with scoot-dbus's stand-in service on it,
//! owning `org.freedesktop.login1`, answering each `Can*` as the test says
//! and recording every call. It never suspends, restarts or powers anything
//! off: it only writes down what it was asked. The screen's own unit tests
//! have the same stand-in in `src/screen/power/fake_logind.rs` (scootgreet's
//! unsafe gate allows no `#[path]` to share one file).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use scoot_dbus::conn::{self, Conn, Event};
use scoot_dbus::proto::{self, Reader, Writer};
use scoot_dbus::testdaemon::service::{Answer, Service};
use scoot_dbus::testdaemon::{Daemon, until};

const NAME: &str = "org.freedesktop.login1";
const PATH: &str = "/org/freedesktop/login1";
const IFACE: &str = "org.freedesktop.login1.Manager";
/// What [`FakeLogind::heard_all_of`] calls on the stand-in after a screen
/// has gone: no screen calls it, and [`FakeLogind::calls`] leaves it out.
const BARRIER: &str = "TestBarrier";

/// How the stand-in answers one call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    /// A `Can*` answer: `yes`, `no`, `challenge`, `na`, or any word.
    Word(&'static str),
    /// For an action: the method return, with no body.
    Done,
    /// An error of this name.
    Error(&'static str),
    /// No answer at all.
    Silent,
}

/// What the stand-in says to each call, by member.
#[derive(Debug, Clone, Copy)]
pub struct Script {
    pub can_suspend: Reply,
    pub can_reboot: Reply,
    pub can_power_off: Reply,
    /// `Suspend`, `Reboot` and `PowerOff`.
    pub act: Reply,
}

impl Script {
    /// Every `Can*` answering `word`, every action taken.
    pub fn all(word: &'static str) -> Self {
        Self {
            can_suspend: Reply::Word(word),
            can_reboot: Reply::Word(word),
            can_power_off: Reply::Word(word),
            act: Reply::Done,
        }
    }

    fn answer(&self, call: &scoot_dbus::testdaemon::service::Call) -> Answer {
        let reply = match (
            call.path.as_str(),
            call.interface.as_str(),
            call.member.as_str(),
        ) {
            (PATH, IFACE, "CanSuspend") => self.can_suspend,
            (PATH, IFACE, "CanReboot") => self.can_reboot,
            (PATH, IFACE, "CanPowerOff") => self.can_power_off,
            (PATH, IFACE, "Suspend" | "Reboot" | "PowerOff") => self.act,
            _ => return Answer::Error("org.freedesktop.DBus.Error.UnknownMethod".to_owned()),
        };
        match reply {
            Reply::Word(word) => Answer::string(word),
            Reply::Done => Answer::empty(),
            Reply::Error(name) => Answer::Error(name.to_owned()),
            Reply::Silent => Answer::Silent,
        }
    }
}

/// One call the stand-in was made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub member: String,
    pub signature: String,
    /// The `interactive` argument, when the body was one boolean.
    pub interactive: Option<bool>,
}

/// The private bus and, unless started without one, the stand-in on it.
pub struct FakeLogind {
    // First: the service goes before the bus it talks on.
    service: Option<Service>,
    daemon: Daemon,
}

impl FakeLogind {
    /// The stand-in, answering as `script` says; `None` (the test skips,
    /// said on stderr) without `dbus-daemon`.
    pub fn start(script: Script) -> Option<Self> {
        let daemon = Daemon::spawn()?;
        let service = Service::start(&daemon.path(), NAME, move |call| script.answer(call));
        Some(Self {
            service: Some(service),
            daemon,
        })
    }

    /// A bus with no logind on it at all; `None` without `dbus-daemon`.
    pub fn absent() -> Option<Self> {
        Some(Self {
            service: None,
            daemon: Daemon::spawn()?,
        })
    }

    /// The bus socket.
    pub fn path(&self) -> PathBuf {
        self.daemon.path()
    }

    /// The bus's address, as `DBUS_SYSTEM_BUS_ADDRESS` gives it.
    pub fn address(&self) -> String {
        format!("unix:path={}", self.path().display())
    }

    /// Every call so far, in order.
    pub fn calls(&self) -> Vec<Call> {
        let Some(service) = &self.service else {
            return Vec::new();
        };
        service
            .calls()
            .into_iter()
            .filter(|call| call.member != BARRIER)
            .map(|call| {
                let interactive = (call.signature == "b")
                    .then(|| {
                        let mut reader = Reader::le(&call.body);
                        let value = reader.boolean().ok()?;
                        reader.exhausted().then_some(value)
                    })
                    .flatten();
                Call {
                    member: call.member,
                    signature: call.signature,
                    interactive,
                }
            })
            .collect()
    }

    /// The calls of the methods that act (`Suspend`, `Reboot`,
    /// `PowerOff`), in order.
    pub fn actions(&self) -> Vec<Call> {
        self.calls()
            .into_iter()
            .filter(|call| !call.member.starts_with("Can"))
            .collect()
    }

    /// Waits until `done` holds of the calls, or fails the test.
    #[track_caller]
    pub fn wait_for(&self, what: &str, done: impl Fn(&[Call]) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while !done(&self.calls()) {
            assert!(
                Instant::now() < deadline,
                "the stand-in logind never saw {what}; it saw {:?}",
                self.calls()
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// The bus names of process `pid`'s connections, once it has one.
    pub fn peers_of(&self, pid: u32) -> Vec<String> {
        let mut conn = conn::connect(&self.path()).expect("the test reaches the bus");
        let names = match bus(&mut conn, "ListNames", "", &[], 1) {
            Event::Reply {
                signature, body, ..
            } => proto::read_names(&signature, &body).expect("ListNames' names"),
            other => panic!("ListNames: {other:?}"),
        };
        let mut peers = Vec::new();
        for (token, name) in (2..).zip(names.iter().filter(|name| name.starts_with(':'))) {
            let asked = bus(
                &mut conn,
                "GetConnectionUnixProcessID",
                "s",
                &string_body(name),
                token,
            );
            if let Event::Reply { body, .. } = asked
                && Reader::le(&body).u32() == Ok(pid)
            {
                peers.push(name.clone());
            }
        }
        assert!(!peers.is_empty(), "process {pid} is not on the bus");
        peers
    }

    /// Waits until `peers` have all left the bus, then until the stand-in
    /// has answered a call made after that. The bus passes on all that a
    /// connection sent before it handles its end, and the stand-in takes
    /// its calls in turn, so by then [`Self::calls`] holds every call
    /// `peers` made: an in-order barrier, with no window.
    pub fn heard_all_of(&self, peers: &[String]) {
        let mut conn = conn::connect(&self.path()).expect("the test reaches the bus");
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut token = 1;
        for peer in peers {
            loop {
                token += 1;
                match bus(&mut conn, "NameHasOwner", "s", &string_body(peer), token) {
                    Event::Reply { body, .. } if Reader::le(&body).boolean() == Ok(false) => break,
                    Event::Reply { .. } => {}
                    other => panic!("NameHasOwner: {other:?}"),
                }
                assert!(Instant::now() < deadline, "{peer} never left the bus");
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        token += 1;
        conn.call(NAME, PATH, IFACE, BARRIER, "", &[], 0, token)
            .expect("the barrier goes out");
        until(&mut conn, |event| answers(event, token));
    }
}

/// A call to the bus itself, and its answer.
fn bus(conn: &mut Conn, member: &str, signature: &str, body: &[u8], token: u64) -> Event {
    conn.call(
        conn::BUS_NAME,
        conn::BUS_PATH,
        conn::BUS_INTERFACE,
        member,
        signature,
        body,
        0,
        token,
    )
    .expect("the call goes out");
    until(conn, |event| answers(event, token))
}

/// Whether `event` answers the call that carried `token`.
fn answers(event: &Event, token: u64) -> bool {
    matches!(
        event,
        Event::Reply { token: t, .. } | Event::CallError { token: t, .. } if *t == token
    )
}

fn string_body(text: &str) -> Vec<u8> {
    let mut body = Writer::new();
    body.str(text);
    body.take_body().expect("a small body")
}
