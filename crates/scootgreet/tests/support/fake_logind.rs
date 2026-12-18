//! A stand-in logind for the login screen's tests: a private `dbus-daemon`
//! (scoot-dbus's test daemon) with scoot-dbus's stand-in service on it,
//! owning `org.freedesktop.login1`, answering each `Can*` as the test says
//! and recording every call. It never suspends, restarts or powers anything
//! off: it only writes down what it was asked. The screen's own unit tests
//! have the same stand-in in `src/screen/power/fake_logind.rs` (scootgreet's
//! unsafe gate allows no `#[path]` to share one file).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use scoot_dbus::proto::Reader;
use scoot_dbus::testdaemon::Daemon;
use scoot_dbus::testdaemon::service::{Answer, Service};

const NAME: &str = "org.freedesktop.login1";
const PATH: &str = "/org/freedesktop/login1";
const IFACE: &str = "org.freedesktop.login1.Manager";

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
}
