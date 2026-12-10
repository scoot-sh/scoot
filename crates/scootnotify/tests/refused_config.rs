//! A config refused at daemon start shows one card saying so, through the
//! binary: on a private bus, read back with `msg`.
//!
//! Needs `dbus-daemon` on `PATH`: without it the tests skip, saying so,
//! unless `SCOOTNOTIFY_REQUIRE_DBUS_DAEMON` is set (CI sets it). The
//! compositor row also needs a `scoot` binary beside the test binary
//! (`SCOOTNOTIFY_REQUIRE_SCOOT`).

#[path = "lockclient/mod.rs"]
mod lockclient;
#[path = "support/mod.rs"]
mod support;

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use scoot_dbus::conn;
use scoot_dbus::testdaemon::Daemon;
use scootui::test_support::Session;
use serde_json::Value;

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_scootnotify")
}

fn bus_or_skip() -> Option<Daemon> {
    let daemon = Daemon::spawn();
    if daemon.is_none() {
        assert!(
            std::env::var_os("SCOOTNOTIFY_REQUIRE_DBUS_DAEMON").is_none(),
            "SCOOTNOTIFY_REQUIRE_DBUS_DAEMON is set but there is no dbus-daemon on PATH"
        );
        eprintln!("skipped: no dbus-daemon on PATH");
    }
    daemon
}

/// Waits for `ready`, ten seconds at most.
fn wait_for(what: &str, mut ready: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(start.elapsed() < Duration::from_secs(10), "never: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// One daemon over a scratch tree, killed on drop.
struct Running {
    child: Child,
    dir: PathBuf,
    display: String,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Running {
    /// Starts the daemon with `config` at the default path (`None`: no
    /// file), and waits until it serves.
    fn start(bus: &Daemon, dir: &Path, display: &str, config: Option<&str>) -> Self {
        let path = dir.join("config/scoot/notify.toml");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        if let Some(config) = config {
            std::fs::write(&path, config).unwrap();
        }
        let log = dir.join("scootnotify.log");
        let child = Command::new(binary())
            .arg("daemon")
            .env(
                "DBUS_SESSION_BUS_ADDRESS",
                format!("unix:path={}", bus.path().display()),
            )
            .env("XDG_RUNTIME_DIR", dir)
            .env("WAYLAND_DISPLAY", display)
            .env("XDG_CONFIG_HOME", dir.join("config"))
            .env("XDG_STATE_HOME", dir.join("state"))
            .env("HOME", dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(std::fs::File::create(&log).unwrap())
            .spawn()
            .expect("the daemon starts");
        let mut running = Self {
            child,
            dir: dir.to_owned(),
            display: display.to_owned(),
        };
        let mut client = conn::connect(&bus.path()).expect("the bus accepts a client");
        support::wait_serving(
            &mut client,
            &mut running.child,
            support::LogSource::File(&log),
        );
        running
    }

    fn msg(&self, args: &[&str]) -> Option<String> {
        let out = Command::new(binary())
            .arg("msg")
            .args(args)
            .env("XDG_RUNTIME_DIR", &self.dir)
            .env("WAYLAND_DISPLAY", &self.display)
            .output()
            .expect("msg runs");
        out.status
            .success()
            .then(|| String::from_utf8(out.stdout).expect("msg prints UTF-8"))
    }

    /// The reply to `msg <what>`, once the control socket answers.
    fn reply(&self, what: &str) -> Value {
        let mut reply = None;
        wait_for("msg answers", || {
            reply = self.msg(&[what, "--json"]);
            reply.is_some()
        });
        serde_json::from_str(&reply.unwrap()).expect("msg prints JSON")
    }

    fn cards(&self, what: &str, key: &str) -> Vec<Value> {
        self.reply(what)[key]
            .as_array()
            .unwrap_or_else(|| panic!("msg {what} has no {key}"))
            .clone()
    }
}

#[test]
fn a_refused_config_shows_one_card_that_lands_in_history() {
    let Some(bus) = bus_or_skip() else { return };
    let dir = tempfile::TempDir::with_prefix("snr-bad").unwrap();
    let daemon = Running::start(&bus, dir.path(), "rf-bad", Some("max_lvie = 3\n"));
    let live = daemon.cards("list", "notifications");
    assert_eq!(live.len(), 1, "{live:?}");
    let card = &live[0];
    assert_eq!(card["app_name"], "scootnotify");
    assert_eq!(card["urgency"], "normal");
    assert_eq!(card["summary"], "notify.toml refused");
    assert_eq!(
        card["body"],
        "Check: scootnotify daemon --check; using built-in defaults. Line 1: unknown field `max_lvie`"
    );
    // The default normal timeout: 10 s from presentation.
    let shown = card["shown"].as_u64().expect("headless, shown on arrival");
    let expires = card["expires"].as_u64().expect("it expires");
    assert!((9_000..=11_000).contains(&(expires - shown)), "{card}");

    let id = card["id"].as_u64().expect("an id").to_string();
    assert!(daemon.msg(&["dismiss", &id]).is_some());
    assert!(daemon.cards("list", "notifications").is_empty());
    let history = daemon.cards("history", "history");
    assert_eq!(history.len(), 1, "{history:?}");
    assert_eq!(history[0]["summary"], "notify.toml refused");
}

#[test]
fn a_good_or_missing_config_shows_no_card() {
    let Some(bus) = bus_or_skip() else { return };
    for (display, config) in [("rf-good", Some("max_live = 3\n")), ("rf-none", None)] {
        // One daemon per bus name: each is dropped before the next.
        let dir = tempfile::TempDir::with_prefix("snr-ok").unwrap();
        let daemon = Running::start(&bus, dir.path(), display, config);
        assert!(
            daemon.cards("list", "notifications").is_empty(),
            "{display}"
        );
        assert!(daemon.cards("history", "history").is_empty(), "{display}");
    }
}

#[test]
fn the_card_is_presented_on_a_compositor() {
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = Session::scoot_requiring(
        Path::new(binary()),
        "refused",
        1,
        "",
        "SCOOTNOTIFY_REQUIRE_SCOOT",
    ) else {
        eprintln!("skipped: no scoot binary (set SCOOTNOTIFY_REQUIRE_SCOOT=1 to fail)");
        return;
    };
    let daemon = Running::start(
        &bus,
        &session.scratch.0,
        &session.wayland_display,
        Some("max_lvie = 3\n"),
    );
    wait_for("the card is shown", || {
        daemon
            .cards("list", "notifications")
            .first()
            .is_some_and(|card| card["shown"].is_u64())
    });
}

/// A session already locked when the daemon starts: the card is posted
/// (it is in the list at once) but not presented, so its ten-second clock
/// has not started and it cannot expire unseen under the lock; unlocked,
/// it is shown and the clock starts.
#[test]
fn the_card_is_not_presented_under_a_lock_until_unlock() {
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = Session::scoot_requiring(
        Path::new(binary()),
        "refused-lock",
        1,
        "",
        "SCOOTNOTIFY_REQUIRE_SCOOT",
    ) else {
        eprintln!("skipped: no scoot binary (set SCOOTNOTIFY_REQUIRE_SCOOT=1 to fail)");
        return;
    };
    let locker = lockclient::Locker::start(&session.wayland_socket());
    wait_for("the session is locked", || locker.is_locked());
    let daemon = Running::start(
        &bus,
        &session.scratch.0,
        &session.wayland_display,
        Some("max_lvie = 3\n"),
    );
    let live = daemon.cards("list", "notifications");
    assert_eq!(live.len(), 1, "{live:?}");
    // Past the card's whole timeout and more: still unshown, still there.
    std::thread::sleep(Duration::from_millis(11_000));
    let live = daemon.cards("list", "notifications");
    assert_eq!(live.len(), 1, "expired unseen under the lock: {live:?}");
    assert!(live[0]["shown"].is_null(), "{live:?}");
    assert!(live[0]["expires"].is_null(), "{live:?}");
    drop(locker);
    wait_for("the card is shown after unlock", || {
        daemon
            .cards("list", "notifications")
            .first()
            .is_some_and(|card| card["shown"].is_u64() && card["expires"].is_u64())
    });
}
