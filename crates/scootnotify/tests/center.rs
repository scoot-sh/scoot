//! The notification center against a real compositor (headless scoot):
//! opened over the control socket, its rows reported with output-global
//! rectangles that land on what is drawn, an action clicked in it reaching
//! the app that sent a held notification (`ActionInvoked` for the id the
//! app still holds, then its close), Escape and a click outside closing it,
//! the unread count emptied by showing it, and nothing held once closed (the
//! daemon's fds back to where they were).
//!
//! Needs `dbus-daemon` on `PATH` and a `scoot` binary beside the test
//! binary, as the popups suite: without either the tests skip, saying so,
//! unless `SCOOTNOTIFY_REQUIRE_SCOOT` / `SCOOTNOTIFY_REQUIRE_DBUS_DAEMON` is
//! set (CI sets them).

#[path = "support/mod.rs"]
mod support;

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use scoot_dbus::conn::{self, Conn, Event};
use scoot_dbus::proto::{self, Reader, Writer};
use scoot_dbus::testdaemon::{Daemon, until};
use scootui::test_support::Session;
use serde_json::Value;

const BUS_NAME: &str = "org.freedesktop.Notifications";
const OBJECT: &str = "/org/freedesktop/Notifications";
const INTERFACE: &str = "org.freedesktop.Notifications";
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

/// The environment every scootnotify process of a test shares.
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

/// One `scootnotify msg …` run: its output.
fn msg(session: &Session, bus: &Daemon, args: &[&str]) -> Output {
    let mut command = Command::new(notify_bin());
    command.arg("msg").args(args);
    sandbox(&mut command, session, bus);
    command.output().expect("msg runs")
}

/// `msg center` (status), parsed.
fn status(session: &Session, bus: &Daemon) -> Value {
    let out = msg(session, bus, &["center"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).expect("JSON")
}

/// Waits for `check` over the center's status.
fn wait_status(
    session: &Session,
    bus: &Daemon,
    daemon: &mut Child,
    log: &Path,
    what: &str,
    check: impl Fn(&Value) -> bool,
) -> Value {
    let start = Instant::now();
    loop {
        let now = status(session, bus);
        if check(&now) {
            return now;
        }
        if let Some(code) = daemon.try_wait().unwrap() {
            panic!(
                "{what}: the daemon died ({code}): {}",
                std::fs::read_to_string(log).unwrap_or_default()
            );
        }
        assert!(
            start.elapsed() < Duration::from_secs(15),
            "never {what}: {now}; the daemon said: {}",
            std::fs::read_to_string(log).unwrap_or_default()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn notify(client: &mut Conn, app: &str, summary: &str, actions: &[&str], token: u64) -> u32 {
    let mut out = Writer::new();
    out.str(app);
    out.u32(0);
    out.str("");
    out.str(summary);
    out.str("Body text");
    let cookie = out.open_array(4).unwrap();
    for action in actions {
        out.str(action);
    }
    out.close_array(cookie);
    let hints = out.open_array(8).unwrap();
    out.close_array(hints);
    out.i32(0);
    let body = out.take_body().unwrap();
    client
        .call(
            BUS_NAME,
            OBJECT,
            INTERFACE,
            "Notify",
            "susssasa{sv}i",
            &body,
            0,
            token,
        )
        .unwrap();
    let reply = until(
        client,
        |event| matches!(event, Event::Reply { token: got, .. } if *got == token),
    );
    match reply {
        Event::Reply { body, .. } => Reader::le(&body).u32().unwrap(),
        other => panic!("Notify {token}: {other:?}"),
    }
}

fn watch_signals(client: &mut Conn) {
    let mut rule = Writer::new();
    rule.str("type='signal',interface='org.freedesktop.Notifications'");
    client
        .call(
            conn::BUS_NAME,
            conn::BUS_PATH,
            conn::BUS_INTERFACE,
            "AddMatch",
            "s",
            &rule.take_body().unwrap(),
            proto::flag::NO_REPLY_EXPECTED,
            0,
        )
        .unwrap();
    client
        .call(
            BUS_NAME,
            OBJECT,
            INTERFACE,
            "GetServerInformation",
            "",
            &[],
            0,
            8901,
        )
        .unwrap();
    let _ = until(client, |event| {
        matches!(event, Event::Reply { token: 8901, .. })
    });
}

/// Whether an fd comes and goes on its own schedule, so a before/after
/// compare leaves it out: the bar feed's inotify watch (armed while a push
/// is owed and no bar listens) and the expiry timer, the daemon's one
/// `CLOCK_MONOTONIC` timerfd (open while a card owes a deadline). Quiet
/// hours' timer is `CLOCK_REALTIME` and counts, so a leaked one shows.
/// `link` is the fd's `/proc` link, `fdinfo` its `/proc/<pid>/fdinfo`.
fn comes_and_goes(link: &str, fdinfo: &str) -> bool {
    const CLOCK_MONOTONIC: &str = "1";
    link == "anon_inode:inotify"
        || (link == "anon_inode:[timerfd]"
            && fdinfo.lines().any(|line| {
                line.split_once(':')
                    .is_some_and(|(key, value)| key == "clockid" && value.trim() == CLOCK_MONOTONIC)
            }))
}

/// The daemon's open fds, less those that come and go on their own
/// schedule (see [`comes_and_goes`]), so a before/after compare counts the
/// center's alone. The minimap resolver's socketpair, two fds once a
/// focused row or hovered card has started its worker thread, is left out
/// too.
fn fds(daemon: &Child) -> usize {
    let pid = daemon.id();
    let count = std::fs::read_dir(format!("/proc/{pid}/fd"))
        .map(|dir| {
            dir.filter_map(Result::ok)
                .filter(|entry| {
                    std::fs::read_link(entry.path()).map_or(true, |to| {
                        let info = format!("/proc/{pid}/fdinfo/{}", entry.file_name().display());
                        let info = std::fs::read_to_string(info).unwrap_or_default();
                        !comes_and_goes(&to.to_string_lossy(), &info)
                    })
                })
                .count()
        })
        .unwrap_or(0);
    let resolver = std::fs::read_dir(format!("/proc/{pid}/task"))
        .map(|tasks| {
            tasks.filter_map(Result::ok).any(|task| {
                std::fs::read_to_string(task.path().join("comm"))
                    .is_ok_and(|comm| comm.trim() == "scootnotify-sou")
            })
        })
        .unwrap_or(false);
    if resolver { count - 2 } else { count }
}

/// The fd count leaves out the expiry timer and the inotify watch, and
/// nothing else: a quiet-hours timer (the daemon's `CLOCK_REALTIME` one)
/// counts, so a leaked one fails the compare. Needs no compositor.
#[test]
fn the_fd_count_leaves_out_only_the_expiry_timer_and_the_feed_watch() {
    use rustix::fd::AsRawFd as _;
    use rustix::time::{TimerfdClockId, TimerfdFlags, timerfd_create};
    let seen = |fd: &rustix::fd::OwnedFd| {
        let raw = fd.as_raw_fd();
        let link = std::fs::read_link(format!("/proc/self/fd/{raw}")).unwrap();
        let info = std::fs::read_to_string(format!("/proc/self/fdinfo/{raw}")).unwrap();
        comes_and_goes(&link.to_string_lossy(), &info)
    };
    let expiry = timerfd_create(TimerfdClockId::Monotonic, TimerfdFlags::CLOEXEC).unwrap();
    let quiet = timerfd_create(TimerfdClockId::Realtime, TimerfdFlags::CLOEXEC).unwrap();
    let watch = rustix::fs::inotify::init(rustix::fs::inotify::CreateFlags::CLOEXEC).unwrap();
    let file = std::fs::File::open("/proc/self/stat").unwrap();
    assert!(seen(&expiry), "the expiry timer comes and goes");
    assert!(seen(&watch), "the feed's watch comes and goes");
    assert!(!seen(&quiet), "quiet hours' timer counts");
    assert!(!seen(&file.into()), "a plain file counts");
}

fn kill(mut child: Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// The center of a `[x, y, w, h]` rectangle.
fn middle(rect: &Value) -> (f64, f64) {
    let at = |i: usize| rect[i].as_f64().unwrap();
    (at(0) + at(2) / 2.0, at(1) + at(3) / 2.0)
}

#[test]
fn the_center_shows_held_notifications_and_an_action_reaches_the_app() {
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = scoot_or_skip("center-action") else {
        return;
    };
    let (mut daemon, log) = spawn_daemon(&session, &bus);
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    support::wait_serving(&mut client, &mut daemon, support::LogSource::File(&log));
    watch_signals(&mut client);
    assert!(msg(&session, &bus, &["dnd", "on"]).status.success());
    let held = notify(
        &mut client,
        "Chat",
        "Maya",
        &["reply", "Reply", "default", "Open"],
        501,
    );
    notify(&mut client, "Build", "Done", &[], 502);
    notify(&mut client, "Build", "Started", &[], 503);
    // What changes from here is the center's alone (`fds` leaves out the
    // fds that come and go on their own).
    let baseline = fds(&daemon);
    let out = msg(&session, &bus, &["center", "open"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let shown = wait_status(
        &session,
        &bus,
        &mut daemon,
        &log,
        "the panel on screen",
        |s| {
            s["shown"] == true
                && s["keyboard"] == true
                && s["rows"].as_array().is_some_and(|r| r.len() > 3)
        },
    );
    // Rows: the title, two groups, three entries; Build is newest-first.
    let rows = shown["rows"].as_array().unwrap();
    let kinds: Vec<&str> = rows.iter().map(|r| r["kind"].as_str().unwrap()).collect();
    assert_eq!(
        kinds,
        ["title", "group", "entry", "entry", "group", "entry"],
        "{shown}"
    );
    assert_eq!(rows[1]["app"], "Build");
    assert!(
        shown["origin"].is_array(),
        "global rectangles under scoot: {shown}"
    );
    // Showing the panel marks the history seen: the bell's count empties.
    let history = msg(&session, &bus, &["history", "--json"]);
    let history: Value = serde_json::from_slice(&history.stdout).unwrap();
    assert!(
        history["history"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["seen"] == true),
        "{history}"
    );
    // The panel's pixels are where its rectangles say: the panel's title
    // row is not the desktop.
    let shot = session.scoot_screenshot(1);
    let (tx, ty) = middle(&rows[0]["global"]);
    let desktop = shot.at(5, 500);
    assert_ne!(
        shot.at(tx as u32, ty as u32),
        desktop,
        "the title row is drawn at its global rect"
    );
    // Click the held card's Reply button: the app hears its own id.
    let chat = rows
        .iter()
        .find(|r| r["kind"] == "entry" && r["app"] == "Chat")
        .expect("the chat entry");
    let reply_button = chat["targets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["action"] == "reply")
        .expect("a reply button");
    let (bx, by) = middle(&reply_button["global"]);
    let clicked = session.scoot_ipc(&format!(
        r#"{{"type":"click","x":{bx},"y":{by},"button":"left"}}"#
    ));
    assert_eq!(clicked["type"], "ok", "{clicked}");
    let mut invoked = Vec::new();
    let mut closed = Vec::new();
    let start = Instant::now();
    while closed.is_empty() {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "no close: {invoked:?}"
        );
        let (events, _) = client.pump();
        for event in events {
            if let Event::Signal { member, body, .. } = event {
                let mut reader = Reader::le(&body);
                let id = reader.u32().unwrap();
                match member.as_str() {
                    "ActionInvoked" => invoked.push((id, reader.str().unwrap().to_owned())),
                    "NotificationClosed" => closed.push((id, reader.u32().unwrap())),
                    _ => {}
                }
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(invoked, [(held, String::from("reply"))]);
    assert_eq!(closed, [(held, 2)], "invoked and closed, once");
    // The invoke closed the panel: the app is what the user turns to, and
    // the panel must not keep the keyboard (a Backspace meant for the app
    // would clear history).
    wait_status(
        &session,
        &bus,
        &mut daemon,
        &log,
        "closed by the invoke",
        |s| s["open"] == false,
    );
    let entries = |session: &Session, bus: &Daemon| -> usize {
        let history = msg(session, bus, &["history", "--json"]);
        let history: Value = serde_json::from_slice(&history.stdout).unwrap();
        history["history"].as_array().unwrap().len()
    };
    let before = entries(&session, &bus);
    let reply = session.scoot_ipc(r#"{"type":"key","keys":"BackSpace"}"#);
    assert_eq!(reply["type"], "ok", "{reply}");
    let reply = session.scoot_ipc(r#"{"type":"key","keys":"Delete"}"#);
    assert_eq!(reply["type"], "ok", "{reply}");
    // A negative check: the closed panel's connection is gone, so nothing
    // of the daemon's can read these keys. The pause only gives a broken
    // build the chance to show it; it cannot fail a correct one.
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        entries(&session, &bus),
        before,
        "keys after the invoke reach no closed panel"
    );
    // Enter on an entry restores it as a card, and closes the panel too.
    assert!(msg(&session, &bus, &["center", "open"]).status.success());
    wait_status(&session, &bus, &mut daemon, &log, "open again", |s| {
        s["shown"] == true && s["keyboard"] == true
    });
    for keys in ["Down", "Down"] {
        let reply = session.scoot_ipc(&format!(r#"{{"type":"key","keys":"{keys}"}}"#));
        assert_eq!(reply["type"], "ok", "{reply}");
    }
    wait_status(&session, &bus, &mut daemon, &log, "an entry focused", |s| {
        s["focus"]["target"] == "entry"
    });
    let reply = session.scoot_ipc(r#"{"type":"key","keys":"Return"}"#);
    assert_eq!(reply["type"], "ok", "{reply}");
    wait_status(
        &session,
        &bus,
        &mut daemon,
        &log,
        "closed by the restore",
        |s| s["open"] == false,
    );
    let start = Instant::now();
    loop {
        let list = msg(&session, &bus, &["list", "--json"]);
        let list: Value = serde_json::from_slice(&list.stdout).unwrap_or_default();
        if list["notifications"]
            .as_array()
            .is_some_and(|n| !n.is_empty())
        {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "no card restored: {list}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    // A click outside the panel closes it (scoot sends it `closed`).
    assert!(msg(&session, &bus, &["center", "open"]).status.success());
    wait_status(
        &session,
        &bus,
        &mut daemon,
        &log,
        "open for the click",
        |s| s["shown"] == true,
    );
    let clicked = session.scoot_ipc(r#"{"type":"click","x":20,"y":900,"button":"left"}"#);
    assert_eq!(clicked["type"], "ok");
    wait_status(
        &session,
        &bus,
        &mut daemon,
        &log,
        "closed by the click outside",
        |s| s["open"] == false,
    );
    // Closed, it holds nothing: the connection, the surface and the
    // buffers are gone with it.
    let start = Instant::now();
    while fds(&daemon) != baseline {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "fds {} after close, {baseline} before",
            fds(&daemon)
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    kill(daemon);
}

#[test]
fn keys_move_through_the_panel_and_escape_closes_it() {
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = scoot_or_skip("center-keys") else {
        return;
    };
    let (mut daemon, log) = spawn_daemon(&session, &bus);
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    support::wait_serving(&mut client, &mut daemon, support::LogSource::File(&log));
    assert!(msg(&session, &bus, &["dnd", "on"]).status.success());
    notify(&mut client, "One", "first", &[], 601);
    notify(&mut client, "Two", "second", &[], 602);
    assert!(
        msg(&session, &bus, &["center", "toggle", "--edge", "top"])
            .status
            .success()
    );
    wait_status(
        &session,
        &bus,
        &mut daemon,
        &log,
        "the panel holding the keyboard",
        |s| s["keyboard"] == true,
    );
    let key = |keys: &str| {
        let reply = session.scoot_ipc(&format!(r#"{{"type":"key","keys":"{keys}"}}"#));
        assert_eq!(reply["type"], "ok", "{reply}");
    };
    key("Down");
    let focused = wait_status(&session, &bus, &mut daemon, &log, "a focused row", |s| {
        !s["focus"].is_null()
    });
    assert_eq!(
        focused["focus"]["target"], "group",
        "Down starts at the first group: {focused}"
    );
    key("Down");
    let moved = wait_status(
        &session,
        &bus,
        &mut daemon,
        &log,
        "the focus on an entry",
        |s| s["focus"]["target"] == "entry",
    );
    let entry = moved["focus"]["entry"].as_u64().unwrap();
    key("Delete");
    wait_status(
        &session,
        &bus,
        &mut daemon,
        &log,
        "the entry cleared",
        |s| {
            s["rows"]
                .as_array()
                .is_some_and(|rows| rows.iter().all(|r| r["entry"].as_u64() != Some(entry)))
        },
    );
    key("Escape");
    wait_status(&session, &bus, &mut daemon, &log, "closed by Escape", |s| {
        s["open"] == false
    });
    assert!(msg(&session, &bus, &["center", "toggle"]).status.success());
    wait_status(&session, &bus, &mut daemon, &log, "open again", |s| {
        s["open"] == true
    });
    assert!(msg(&session, &bus, &["center", "toggle"]).status.success());
    wait_status(&session, &bus, &mut daemon, &log, "toggled closed", |s| {
        s["open"] == false
    });
    kill(daemon);
}

#[test]
fn the_center_event_says_when_it_shows_and_when_it_closes() {
    use std::io::BufRead;
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = scoot_or_skip("center-events") else {
        return;
    };
    let (mut daemon, log) = spawn_daemon(&session, &bus);
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    support::wait_serving(&mut client, &mut daemon, support::LogSource::File(&log));
    let mut command = Command::new(notify_bin());
    command
        .args(["msg", "subscribe", "center", "dnd"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    sandbox(&mut command, &session, &bus);
    let mut subscriber = command.spawn().expect("subscribe runs");
    let stdout = subscriber.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in std::io::BufReader::new(stdout)
            .lines()
            .map_while(Result::ok)
        {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    // The subscription is live once an event reaches it: flip
    // do-not-disturb until a `dnd` event arrives (no sleep to guess how
    // long the subscriber takes to connect under load).
    let start = Instant::now();
    'live: loop {
        assert!(
            start.elapsed() < Duration::from_secs(15),
            "the subscription never went live"
        );
        assert!(msg(&session, &bus, &["dnd", "toggle"]).status.success());
        while let Ok(line) = rx.recv_timeout(Duration::from_millis(200)) {
            if line.contains(r#""type":"dnd""#) {
                break 'live;
            }
        }
    }
    // The next center event (dnd events from the probe are skipped).
    let next = || loop {
        let line = rx
            .recv_timeout(Duration::from_secs(10))
            .unwrap_or_else(|_| {
                panic!(
                    "no center event; the daemon said: {}",
                    std::fs::read_to_string(&log).unwrap_or_default()
                )
            });
        let event = serde_json::from_str::<Value>(&line).expect("an event");
        if event["type"] == "center" {
            return event;
        }
    };
    for round in 0..2 {
        assert!(msg(&session, &bus, &["center", "open"]).status.success());
        assert_eq!(
            next(),
            serde_json::json!({"type": "center", "open": true}),
            "round {round}"
        );
        assert!(msg(&session, &bus, &["center", "close"]).status.success());
        // The close is told at once, not held until the next open.
        assert_eq!(
            next(),
            serde_json::json!({"type": "center", "open": false}),
            "round {round}"
        );
    }
    let _ = subscriber.kill();
    let _ = subscriber.wait();
    kill(daemon);
}

/// A history taller than the output: the panel is capped at the free
/// height (exactly the probe's size, which earns no new configure, so the
/// panel must draw on the size it already has), shows, and scrolls.
#[test]
fn a_history_taller_than_the_output_is_capped_shown_and_scrolled() {
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = scoot_or_skip("center-tall") else {
        return;
    };
    let (mut daemon, log) = spawn_daemon(&session, &bus);
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    support::wait_serving(&mut client, &mut daemon, support::LogSource::File(&log));
    assert!(msg(&session, &bus, &["dnd", "on"]).status.success());
    for i in 0..40u64 {
        notify(
            &mut client,
            &format!("App{}", i % 4),
            &format!("Summary {i}"),
            &[],
            700 + i,
        );
    }
    assert!(msg(&session, &bus, &["center", "open"]).status.success());
    let shown = wait_status(
        &session,
        &bus,
        &mut daemon,
        &log,
        "the tall panel on screen",
        |s| s["shown"] == true,
    );
    let height = shown["size"][1].as_i64().unwrap();
    let output_height = session.scoot_outputs()[0]["rect"]["height"]
        .as_i64()
        .unwrap();
    assert!(
        height <= output_height,
        "capped: {height} <= {output_height}"
    );
    // It was presented: showing it marked the history seen.
    let start = Instant::now();
    loop {
        let history: Value =
            serde_json::from_slice(&msg(&session, &bus, &["history", "--json"]).stdout).unwrap();
        if history["history"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["seen"] == true)
        {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "never presented: {history}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    let last = shown["rows"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(last["visible"], false, "the oldest entry is below the fold");
    let (x, y) = middle(&shown["rows"][1]["global"]);
    let reply = session.scoot_ipc(&format!(r#"{{"type":"pointer_move","x":{x},"y":{y}}}"#));
    assert_eq!(reply["type"], "ok", "{reply}");
    let reply = session.scoot_ipc(r#"{"type":"scroll","dx":0,"dy":10}"#);
    assert_eq!(reply["type"], "ok", "{reply}");
    wait_status(&session, &bus, &mut daemon, &log, "scrolled", |s| {
        s["scroll"].as_u64().is_some_and(|v| v > 0)
    });
    kill(daemon);
}

/// A solid 48 px PNG: a fixture icon told apart by its color.
fn fixture_icon(path: &Path, [r, g, b]: [u8; 3]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let file = std::fs::File::create(path).unwrap();
    let mut encoder = png::Encoder::new(file, 48, 48);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer
        .write_image_data(&[r, g, b, 255].repeat(48 * 48))
        .unwrap();
}

/// A `Notify` from `app` naming `app_icon` (a theme name), no actions.
fn notify_with_icon(client: &mut Conn, app: &str, app_icon: &str, token: u64) -> u32 {
    let mut out = Writer::new();
    out.str(app);
    out.u32(0);
    out.str(app_icon);
    out.str("Summary");
    out.str("Body text");
    let actions = out.open_array(4).unwrap();
    out.close_array(actions);
    let hints = out.open_array(8).unwrap();
    out.close_array(hints);
    out.i32(0);
    let body = out.take_body().unwrap();
    client
        .call(
            BUS_NAME,
            OBJECT,
            INTERFACE,
            "Notify",
            "susssasa{sv}i",
            &body,
            0,
            token,
        )
        .unwrap();
    match until(
        client,
        |event| matches!(event, Event::Reply { token: got, .. } if *got == token),
    ) {
        Event::Reply { body, .. } => Reader::le(&body).u32().unwrap(),
        other => panic!("Notify {token}: {other:?}"),
    }
}

/// An app's theme icon is on its group's tile in the open panel, and an
/// app with no icon keeps its initial: the tile's pixels, not the rows.
#[test]
fn a_group_tile_draws_the_apps_theme_icon() {
    const ICON: [u8; 3] = [255, 0, 255];
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = scoot_or_skip("center-icons") else {
        return;
    };
    // Under the daemon's `HOME`, with an index of its own.
    let data = session.scratch.0.join(".local/share");
    fixture_icon(&data.join("icons/hicolor/48x48/apps/yac-chat.png"), ICON);
    std::fs::write(
        data.join("icons/hicolor/index.theme"),
        "[Icon Theme]\nDirectories=48x48/apps\n[48x48/apps]\nSize=48\n",
    )
    .unwrap();
    let (mut daemon, log) = spawn_daemon(&session, &bus);
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    support::wait_serving(&mut client, &mut daemon, support::LogSource::File(&log));
    assert!(msg(&session, &bus, &["dnd", "on"]).status.success());
    notify_with_icon(&mut client, "Plain", "", 601);
    notify_with_icon(&mut client, "Chat", "yac-chat", 602);
    assert!(msg(&session, &bus, &["center", "open"]).status.success());
    let shown = wait_status(
        &session,
        &bus,
        &mut daemon,
        &log,
        "the panel on screen",
        |s| s["shown"] == true && s["rows"].as_array().is_some_and(|r| r.len() > 4),
    );
    // Pixels of the icon's color left of a group head: its tile.
    let tile = |app: &str| {
        let rows = shown["rows"].as_array().unwrap();
        let head = rows
            .iter()
            .find(|r| r["kind"] == "group" && r["app"] == app)
            .unwrap_or_else(|| panic!("a {app} group in {shown}"));
        let (x, y, h) = (
            head["global"][0].as_f64().unwrap() as u32,
            head["global"][1].as_f64().unwrap() as u32,
            head["global"][3].as_f64().unwrap() as u32,
        );
        let shot = session.scoot_screenshot(1);
        (y.saturating_sub(8)..y + h + 36)
            .flat_map(|py| (x.saturating_sub(64)..x).map(move |px| (px, py)))
            .filter(|&(px, py)| shot.at(px, py) == ICON)
            .count()
    };
    // The entrance settles over a few frames: wait for the icon.
    let start = Instant::now();
    while tile("Chat") < 400 {
        assert!(
            start.elapsed() < Duration::from_secs(15),
            "the Chat tile never drew its icon; the daemon said: {}",
            std::fs::read_to_string(&log).unwrap_or_default()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(tile("Plain"), 0, "an app with no icon keeps its initial");
    kill(daemon);
}
