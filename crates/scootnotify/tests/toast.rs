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
    scoot_with_config(tag, "")
}

fn scoot_with_config(tag: &str, config: &str) -> Option<Session> {
    let session = Session::scoot_requiring(&notify_bin(), tag, 1, config, REQUIRE_SCOOT);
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
    spawn_daemon_with(session, bus, "")
}

fn spawn_daemon_with(session: &Session, bus: &Daemon, config_text: &str) -> (Child, PathBuf) {
    let config = session.scratch.0.join("notify.toml");
    std::fs::write(&config, config_text).unwrap();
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
    wait_serving_on(session, bus, daemon, log, &session.wayland_display)
}

fn wait_serving_on(
    session: &Session,
    bus: &Daemon,
    daemon: &mut Child,
    log: &PathBuf,
    display: &str,
) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(20) {
        let mut command = Command::new(notify_bin());
        command.args(["msg", "version"]);
        sandbox(&mut command, session, bus);
        command.env("WAYLAND_DISPLAY", display);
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
    // One request, one surface: the draw flushes before the turn ends, so
    // a single toast paints without a second request retargeting it.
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

/// A scootnotify with no compositor must not subscribe: it has no surface
/// to draw on, so scoot's reply has to be a `warning` (the script then
/// shows the wob OSD) rather than a `toast` that vanishes.
#[test]
fn a_headless_daemon_does_not_consume_toasts() {
    let Some(bus) = bus_or_skip() else {
        return;
    };
    let Some(session) = scoot_or_skip("toast-headless") else {
        return;
    };
    let config = session.scratch.0.join("notify.toml");
    std::fs::write(&config, "").unwrap();
    let log = session.scratch.0.join("scootnotify-headless.log");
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
    sandbox(&mut command, &session, &bus);
    // A display that cannot be connected: the daemon stays headless.
    command.env("WAYLAND_DISPLAY", "n");
    let mut daemon = command.spawn().expect("the headless daemon starts");
    wait_serving_on(&session, &bus, &mut daemon, &log, "n");
    let reply = session.scoot_ipc(r#"{"type":"toast","source":"clipboard","message":"Copied"}"#);
    assert_eq!(reply["type"], "warning", "{reply}");
    assert!(
        reply["message"]
            .as_str()
            .is_some_and(|message| message.contains("no toast subscriber")),
        "{reply}"
    );
    let _ = daemon.kill();
    let _ = daemon.wait();
}

fn foot_missing() -> bool {
    let found = std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join("foot").is_file()));
    if !found {
        assert!(
            std::env::var_os(REQUIRE_SCOOT).is_none(),
            "{REQUIRE_SCOOT} is set but there is no foot on PATH"
        );
        eprintln!("skipped: no foot on PATH");
    }
    !found
}

fn windows(session: &Session) -> Vec<serde_json::Value> {
    let reply = session.scoot_ipc(r#"{"type":"windows"}"#);
    reply["windows"].as_array().cloned().unwrap_or_default()
}

fn focused_window(session: &Session) -> Option<u64> {
    windows(session)
        .iter()
        .find(|w| w["focused"] == true)
        .and_then(|w| w["id"].as_u64())
}

/// The empty input region is real: a click where the toast sits reaches
/// the floating window under it and focuses that window, rather than the
/// toast taking the click. The toast is up at the time, checked by pixels.
#[test]
fn a_click_through_the_toast_reaches_the_window_under_it() {
    if foot_missing() {
        return;
    }
    let Some(bus) = bus_or_skip() else {
        return;
    };
    // A long hold in scoot's own config, so the window setup cannot
    // outlive the toast (scootnotify's config does not read `[toast]`).
    let Some(session) = scoot_with_config("toast-click", "[toast]\nduration = 10000\n") else {
        return;
    };
    let (mut daemon, log) = spawn_daemon(&session, &bus);
    wait_serving(&session, &bus, &mut daemon, &log);
    // Two windows: id 2 floats under the toast, id 1 stays focused.
    for _ in 0..2 {
        let want = windows(&session).len() + 1;
        let reply = session.scoot_ipc(r#"{"type":"action","action":"spawn","command":["foot"]}"#);
        assert_eq!(reply["type"], "ok", "{reply}");
        let start = Instant::now();
        while windows(&session).len() < want {
            assert!(
                start.elapsed() < Duration::from_secs(15),
                "no window mapped"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    let all = windows(&session);
    let right = all.iter().max_by_key(|w| w["id"].as_u64()).unwrap()["id"]
        .as_u64()
        .unwrap();
    let left = all
        .iter()
        .find(|w| w["id"].as_u64() != Some(right))
        .unwrap()["id"]
        .as_u64()
        .unwrap();
    // Float the right window at the toast's corner.
    session.scoot_ipc(r#"{"type":"action","action":"toggle-floating"}"#);
    let moved = session.scoot_ipc(&format!(
        r#"{{"type":"action","action":"move_floating","id":{right},"x":1400,"y":0}}"#
    ));
    assert_eq!(moved["type"], "ok", "{moved}");
    let resized = session.scoot_ipc(&format!(
        r#"{{"type":"action","action":"resize_floating","id":{right},"width":200,"height":100}}"#
    ));
    assert_eq!(resized["type"], "ok", "{resized}");
    // Focus the other window; the right one must take the click back.
    let focused = session.scoot_ipc(&format!(
        r#"{{"type":"action","action":"focus_window_id","id":{left}}}"#
    ));
    assert_eq!(focused["type"], "ok", "{focused}");
    let start = Instant::now();
    while focused_window(&session) != Some(left) {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "focus did not move"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    // One toast, then a click inside both it and the window under it.
    let plain = session.scoot_screenshot(1).at(1500, 30);
    let start = Instant::now();
    loop {
        let sent =
            session.scoot_ipc(r#"{"type":"toast","source":"clipboard","message":"Click through"}"#);
        if sent["type"] == "toast" {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(5), "{sent}");
        std::thread::sleep(Duration::from_millis(20));
    }
    let shown = Instant::now();
    while session.scoot_screenshot(1).at(1500, 30) == plain {
        assert!(
            shown.elapsed() < Duration::from_secs(3),
            "the toast never showed"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let clicked = session.scoot_ipc(r#"{"type":"click","x":1500,"y":30,"button":"left"}"#);
    assert_eq!(clicked["type"], "ok", "{clicked}");
    let start = Instant::now();
    while focused_window(&session) != Some(right) {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "the click did not reach the window under the toast"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = daemon.kill();
    let _ = daemon.wait();
}
