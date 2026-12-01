//! The notification center against a real bar on a headless scoot with
//! two outputs: with no bar it opens in its configured corner; with the
//! bar's bell in the bar's center section it opens centered under that
//! output's bell (from the bar's own `layout` reply), one gap under the
//! bar; a reload that moves the margin moves the open panel; and once it
//! has settled the daemon sleeps (its timer disarmed, no frame loop).
//!
//! Needs a private `dbus-daemon`, a `scoot` binary and a `scootbar`
//! binary beside the test binary (CI builds `-p scoot -p scootnotify
//! -p scootbar`): without any of them the tests skip, saying so, unless
//! `SCOOTNOTIFY_REQUIRE_SCOOT` / `SCOOTNOTIFY_REQUIRE_DBUS_DAEMON` is set.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use scoot_dbus::conn::{self, Conn, Event};
use scoot_dbus::proto::Writer;
use scoot_dbus::testdaemon::{Daemon, until};
use scootui::test_support::Session;
use serde_json::Value;

const REQUIRE_SCOOT: &str = "SCOOTNOTIFY_REQUIRE_SCOOT";
const REQUIRE_BUS: &str = "SCOOTNOTIFY_REQUIRE_DBUS_DAEMON";
/// scoot's default layout gap, which the daemon's margin follows when
/// `margin_px` is unset (scootui `surface::GAP`).
const GAP: i64 = 12;
/// The center's default width (`[center] width_px`).
const WIDTH: i64 = 400;

fn notify_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_scootnotify"))
}

fn scootbar_bin() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("SCOOTNOTIFY_TEST_SCOOTBAR").filter(|v| !v.is_empty()) {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    let sibling = notify_bin().with_file_name("scootbar");
    sibling.is_file().then_some(sibling)
}

/// Everything the test needs, or a skip saying what is missing.
fn setup(tag: &str) -> Option<(Daemon, Session, PathBuf)> {
    let Some(bus) = Daemon::spawn() else {
        assert!(
            std::env::var_os(REQUIRE_BUS).is_none(),
            "{REQUIRE_BUS} is set but there is no dbus-daemon on PATH"
        );
        eprintln!("skipped: no dbus-daemon on PATH");
        return None;
    };
    let Some(session) = Session::scoot_requiring(&notify_bin(), tag, 2, "", REQUIRE_SCOOT) else {
        eprintln!("skipped: no scoot binary (set {REQUIRE_SCOOT}=1 to fail)");
        return None;
    };
    let Some(bar) = scootbar_bin() else {
        assert!(
            std::env::var_os(REQUIRE_SCOOT).is_none(),
            "{REQUIRE_SCOOT} is set but there is no scootbar binary beside the test binary"
        );
        eprintln!("skipped: no scootbar binary (build -p scootbar)");
        return None;
    };
    Some((bus, session, bar))
}

fn env(command: &mut Command, session: &Session, bus: &Daemon) {
    command
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            format!("unix:path={}", bus.path().display()),
        )
        .env("XDG_RUNTIME_DIR", &session.scratch.0)
        .env("WAYLAND_DISPLAY", &session.wayland_display)
        .env("SCOOT_SOCKET", session.scratch.0.join("scoot.sock"))
        .stdin(Stdio::null());
    session.scratch.sandbox(command);
}

/// The daemon's config: absolute times (no relabel owed, so a settled
/// panel owes no wake at all), plus `extra`.
fn write_notify_config(session: &Session, extra: &str) {
    let dir = session.scratch.config_home().join("scoot");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("notify.toml"),
        format!("time_style = \"absolute\"\n{extra}"),
    )
    .unwrap();
}

fn spawn_notify(session: &Session, bus: &Daemon) -> Child {
    write_notify_config(session, "");
    let log = std::fs::File::create(session.scratch.0.join("scootnotify.log")).unwrap();
    let mut command = Command::new(notify_bin());
    command
        .arg("daemon")
        .arg("--font")
        .arg(session.scratch.font())
        .stdout(Stdio::null())
        .stderr(log);
    env(&mut command, session, bus);
    command.spawn().expect("the daemon starts")
}

/// The real bar with its bell alone in the center section, so the panel
/// has room to center under it.
fn spawn_bar(session: &Session, bus: &Daemon, bar: &Path) -> Child {
    let dir = session.scratch.config_home().join("scoot");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("bar.toml"),
        "center = [\"notifications\"]\n[bell.notifications]\n",
    )
    .unwrap();
    let log = std::fs::File::create(session.scratch.0.join("scootbar.log")).unwrap();
    let mut command = Command::new(bar);
    command
        .arg("daemon")
        .arg("--font")
        .arg(session.font())
        .stdout(Stdio::null())
        .stderr(log);
    env(&mut command, session, bus);
    command.spawn().expect("the bar starts")
}

/// One command's stdout, or `None` when it failed.
fn run(mut command: Command) -> Option<String> {
    let out = command.stderr(Stdio::null()).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn notify_msg(session: &Session, bus: &Daemon, args: &[&str]) -> Option<String> {
    let mut command = Command::new(notify_bin());
    command.arg("msg").args(args);
    env(&mut command, session, bus);
    run(command)
}

/// The bar's `layout` reply, once it shows a bell on every output.
fn bar_layout(session: &Session, bus: &Daemon, bar: &Path) -> Option<Value> {
    let mut command = Command::new(bar);
    command.args(["msg", "layout"]);
    env(&mut command, session, bus);
    let reply: Value = serde_json::from_str(&run(command)?).ok()?;
    let outputs = reply.get("outputs")?.as_array()?;
    let ready = outputs.len() == 2
        && outputs.iter().all(|output| {
            output["modules"]
                .as_array()
                .is_some_and(|m| m.iter().any(|m| m["id"] == "notifications"))
        });
    ready.then_some(reply)
}

/// The open panel's own box `[x, y, width, height]`, output-global: the
/// title row spans it (shadow room excluded).
fn panel_box(status: &Value) -> Option<[i64; 4]> {
    let title = status["rows"]
        .as_array()?
        .iter()
        .find(|row| row["kind"] == "title")?;
    let global = title["global"].as_array()?;
    let at = |i: usize| global.get(i).and_then(Value::as_i64);
    Some([at(0)?, at(1)?, at(2)?, at(3)?])
}

/// Spins until the open panel's box satisfies `check`, or fails naming
/// the last status and the logs.
fn until_panel(
    session: &Session,
    bus: &Daemon,
    daemon: &mut Child,
    what: &str,
    check: impl Fn([i64; 4]) -> bool,
) -> [i64; 4] {
    let start = Instant::now();
    let mut last = Value::Null;
    loop {
        if let Some(status) = notify_msg(session, bus, &["center"])
            .and_then(|out| serde_json::from_str::<Value>(&out).ok())
        {
            if status["shown"] == true
                && let Some(frame) = panel_box(&status)
                && check(frame)
            {
                return frame;
            }
            last = status;
        }
        if let Some(code) = daemon.try_wait().unwrap() {
            panic!("{what}: the daemon died ({code}): {}", logs(session));
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "never {what}: {last}\n{}",
            logs(session)
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn logs(session: &Session) -> String {
    ["scootnotify.log", "scootbar.log", "compositor.log"]
        .iter()
        .map(|name| {
            let text = std::fs::read_to_string(session.scratch.0.join(name)).unwrap_or_default();
            format!("--- {name}\n{text}")
        })
        .collect()
}

fn notify(client: &mut Conn, token: u64) {
    let mut out = Writer::new();
    out.str("Build");
    out.u32(0);
    out.str("");
    out.str("Done");
    out.str("All crates built");
    let cookie = out.open_array(4).unwrap();
    out.close_array(cookie);
    let hints = out.open_array(8).unwrap();
    out.close_array(hints);
    out.i32(0);
    let body = out.take_body().unwrap();
    client
        .call(
            "org.freedesktop.Notifications",
            "/org/freedesktop/Notifications",
            "org.freedesktop.Notifications",
            "Notify",
            "susssasa{sv}i",
            &body,
            0,
            token,
        )
        .expect("the call queues");
    let _ = until(
        client,
        |event| matches!(event, Event::Reply { token: got, .. } if *got == token),
    );
}

/// Context switches of `pid`, voluntary plus involuntary.
fn switches(pid: u32) -> u64 {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
    status
        .lines()
        .filter_map(|line| {
            line.strip_prefix("voluntary_ctxt_switches:")
                .or_else(|| line.strip_prefix("nonvoluntary_ctxt_switches:"))
        })
        .filter_map(|value| value.trim().parse::<u64>().ok())
        .sum()
}

/// Whether every timerfd of `pid` is disarmed.
fn timers_disarmed(pid: u32) -> bool {
    let Ok(fds) = std::fs::read_dir(format!("/proc/{pid}/fd")) else {
        return false;
    };
    let mut found = false;
    for entry in fds.filter_map(Result::ok) {
        let is_timer = std::fs::read_link(entry.path())
            .is_ok_and(|to| to.to_string_lossy() == "anon_inode:[timerfd]");
        if !is_timer {
            continue;
        }
        found = true;
        let info = std::fs::read_to_string(format!(
            "/proc/{pid}/fdinfo/{}",
            entry.file_name().to_string_lossy()
        ))
        .unwrap_or_default();
        if !info.lines().any(|line| line.trim() == "it_value: (0, 0)") {
            return false;
        }
    }
    found
}

fn kill(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn the_center_opens_under_its_outputs_bell_and_sleeps_once_settled() {
    let Some((bus, session, bar)) = setup("center-bell") else {
        return;
    };
    let mut daemon = spawn_notify(&session, &bus);
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    let start = Instant::now();
    while notify_msg(&session, &bus, &["version"]).is_none() {
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "the daemon never served: {}",
            logs(&session)
        );
        std::thread::sleep(Duration::from_millis(100));
    }

    // No bar, no bell: the configured corner (top right), a gap in.
    let outputs = session.scoot_ipc(r#"{"type":"outputs"}"#);
    let second = &outputs["outputs"][1];
    let name = second["name"].as_str().expect("an output name").to_owned();
    let ox = second["rect"]["x"].as_i64().expect("an origin");
    let ow = second["rect"]["width"].as_i64().expect("a width");
    assert!(notify_msg(&session, &bus, &["center", "open", "--output", &name]).is_some());
    until_panel(
        &session,
        &bus,
        &mut daemon,
        "in its corner",
        |[x, y, w, _]| w == WIDTH && x + w == ox + ow - GAP && y == GAP,
    );
    assert!(notify_msg(&session, &bus, &["center", "close"]).is_some());

    // The bar, and one change so the feed pushes and reads its layout.
    let mut bar_child = spawn_bar(&session, &bus, &bar);
    let start = Instant::now();
    let layout = loop {
        if let Some(layout) = bar_layout(&session, &bus, &bar) {
            break layout;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "the bar never showed a bell on both outputs: {}",
            logs(&session)
        );
        std::thread::sleep(Duration::from_millis(200));
    };
    notify(&mut client, 701);
    let spot = layout["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|output| output["output"] == name.as_str())
        .expect("the bar on the second output")
        .clone();
    let bell = spot["modules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"] == "notifications")
        .unwrap()
        .clone();
    let bell_mid = bell["x"].as_i64().unwrap() + bell["width"].as_i64().unwrap() / 2;
    let bar_bottom = spot["bar"]["y"].as_i64().unwrap() + spot["bar"]["height"].as_i64().unwrap();
    assert!(
        bell_mid > ox + WIDTH && bell_mid < ox + ow - WIDTH,
        "the bell has room to center under: {spot}"
    );

    // Opened on the second output: centered under its bell (in global
    // pixels, past the first output), one gap under the bar.
    assert!(notify_msg(&session, &bus, &["center", "open", "--output", &name]).is_some());
    let frame = until_panel(
        &session,
        &bus,
        &mut daemon,
        "under the bell",
        |[x, y, w, _]| (x + w / 2 - bell_mid).abs() <= 1 && y == bar_bottom + GAP,
    );
    assert!(frame[0] >= ox, "on its own output: {frame:?}");

    // Settled: the timer disarmed, no frame loop, no relabel owed.
    std::thread::sleep(Duration::from_secs(2));
    let pid = daemon.id();
    assert!(timers_disarmed(pid), "no timer armed once settled");
    let before = switches(pid);
    std::thread::sleep(Duration::from_secs(3));
    let woken = switches(pid).saturating_sub(before);
    // Bounded, not exact zero: a loaded runner delivers unrelated turns
    // (see barfeed_tests' idle test). A frame loop would be hundreds.
    assert!(woken <= 10, "asleep with the panel open: {woken} switches");

    // A reload that sets the margin moves the open panel off the bar,
    // still under the bell.
    write_notify_config(&session, "margin_px = 40\n");
    assert!(notify_msg(&session, &bus, &["reload"]).is_some());
    until_panel(
        &session,
        &bus,
        &mut daemon,
        "40 under the bar after the reload",
        |[x, y, w, _]| (x + w / 2 - bell_mid).abs() <= 1 && y == bar_bottom + 40,
    );

    assert!(notify_msg(&session, &bus, &["center", "close"]).is_some());
    kill(&mut daemon);
    kill(&mut bar_child);
}
