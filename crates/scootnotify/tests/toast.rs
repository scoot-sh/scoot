//! The toast against a real scoot, a real scootnotify and a real
//! screenshot: one line on a corner, gone at the deadline, and never in
//! the store.
//!
//! Needs a `scoot` binary beside the test binary and `dbus-daemon` on
//! `PATH`; skips saying so unless `SCOOTNOTIFY_REQUIRE_SCOOT` (or
//! `SCOOTNOTIFY_REQUIRE_DBUS_DAEMON`) is set, as the other live suites do.

#[path = "support/mod.rs"]
mod support;

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use scoot_dbus::testdaemon::Daemon;
use scootui::test_support::Session;

const REQUIRE_SCOOT: &str = "SCOOTNOTIFY_REQUIRE_SCOOT";
const REQUIRE_BUS: &str = "SCOOTNOTIFY_REQUIRE_DBUS_DAEMON";

fn notify_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_scootnotify"))
}

fn bus_or_skip() -> Option<Daemon> {
    let daemon = Daemon::spawn();
    if daemon.is_none() {
        assert!(
            std::env::var_os(REQUIRE_BUS).is_none(),
            "{REQUIRE_BUS} is set but there is no dbus-daemon on PATH"
        );
        eprintln!("skipped: no dbus-daemon on PATH");
    }
    daemon
}

fn scoot_or_skip(tag: &str) -> Option<Session> {
    let session = Session::scoot_requiring(&notify_bin(), tag, 1, "", REQUIRE_SCOOT);
    if session.is_none() {
        eprintln!("skipped: no scoot binary (set {REQUIRE_SCOOT}=1 to fail)");
    }
    session
}

fn sandbox(command: &mut Command, session: &Session, bus: &Daemon) {
    command
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            format!("unix:path={}", bus.path().display()),
        )
        .env("XDG_RUNTIME_DIR", &session.scratch.0)
        .env("WAYLAND_DISPLAY", &session.wayland_display)
        .env("SCOOT_SOCKET", session.scratch.0.join("scoot.sock"))
        .env("XDG_CONFIG_HOME", session.scratch.config_home())
        .env("XDG_STATE_HOME", session.scratch.state_home())
        .env("XDG_CACHE_HOME", session.scratch.cache_home())
        .env("HOME", &session.scratch.0);
}

fn spawn_daemon(session: &Session, bus: &Daemon) -> (Child, PathBuf) {
    let config = session.scratch.0.join("notify.toml");
    std::fs::write(&config, "").unwrap();
    let log = session.scratch.0.join("scootnotify.log");
    let mut command = Command::new(notify_bin());
    command
        .arg("daemon")
        .arg("--config")
        .arg(&config)
        .arg("--font")
        .arg(session.scratch.font())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(&log).unwrap());
    sandbox(&mut command, session, bus);
    (command.spawn().expect("the daemon starts"), log)
}

fn msg(session: &Session, bus: &Daemon, args: &[&str]) -> String {
    let mut command = Command::new(notify_bin());
    command.arg("msg").args(args);
    sandbox(&mut command, session, bus);
    let output = command.output().expect("msg runs");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn wait_serving(session: &Session, bus: &Daemon, daemon: &mut Child, log: &PathBuf) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(20) {
        let mut command = Command::new(notify_bin());
        command.args(["msg", "version"]);
        sandbox(&mut command, session, bus);
        if let Ok(output) = command.output()
            && output.status.success()
        {
            return;
        }
        assert!(
            daemon.try_wait().unwrap().is_none(),
            "the daemon died: {}",
            std::fs::read_to_string(log).unwrap_or_default()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!(
        "the daemon never answered: {}",
        std::fs::read_to_string(log).unwrap_or_default()
    );
}

#[test]
fn a_toast_shows_on_its_corner_and_leaves_the_store_alone() {
    let Some(bus) = bus_or_skip() else {
        return;
    };
    let Some(session) = scoot_or_skip("toast-corner") else {
        return;
    };
    let (mut daemon, log) = spawn_daemon(&session, &bus);
    wait_serving(&session, &bus, &mut daemon, &log);

    let desktop = session.scoot_screenshot(1);
    let (width, height) = (desktop.width, desktop.height);
    assert!(width > 400 && height > 200, "{width}x{height}");
    // The default corner is top-right, the stack's margin in. Sample well
    // inside the fill, not its rounded edge.
    let at = (width - 40, 30);
    let plain = desktop.at(at.0, at.1);

    // Wait until the daemon's subscription is up (its reply is a `toast`
    // only then), but send the toast exactly once: a second request would
    // retarget the surface and hide the first-frame bug this pins.
    let start = Instant::now();
    loop {
        let sent = session
            .scoot_ipc(r#"{"type":"toast","source":"clipboard","message":"Screenshot copied"}"#);
        if sent["type"] == "toast" {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "the toast subscription never came up: {sent}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    // A newly mapped layer surface is positioned by the commit after its
    // first buffer; the daemon owes one deferred draw, and without it this
    // single toast never paints.
    let start = Instant::now();
    let mut shown = None;
    while start.elapsed() < Duration::from_secs(3) {
        let shot = session.scoot_screenshot(1);
        if shot.at(at.0, at.1) != plain {
            shown = Some(shot);
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let Some(shot) = shown else {
        panic!(
            "no toast pixel at {at:?}; log: {}",
            std::fs::read_to_string(&log).unwrap_or_default()
        );
    };
    assert_ne!(
        shot.at(at.0, at.1),
        plain,
        "the toast is drawn at its corner"
    );
    // Nothing entered the store or the history: a toast is not a
    // notification.
    let list = msg(&session, &bus, &["list", "--json"]);
    let list: serde_json::Value = serde_json::from_str(&list).unwrap();
    assert_eq!(list["notifications"], serde_json::json!([]), "{list}");
    let history = msg(&session, &bus, &["history", "--json"]);
    let history: serde_json::Value = serde_json::from_str(&history).unwrap();
    assert_eq!(history["history"], serde_json::json!([]), "{history}");

    // It is a glance: after the default hold (2.2 s) the corner is the
    // desktop again.
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(6) {
        let shot = session.scoot_screenshot(1);
        if shot.at(at.0, at.1) == plain {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(
        session.scoot_screenshot(1).at(at.0, at.1),
        plain,
        "the toast expired"
    );

    let _ = daemon.kill();
    let _ = daemon.wait();
}
