//! The rig the center-and-bell tests share: a private bus, a headless
//! scoot with two outputs, the daemon and the real bar, and reads of
//! where the bar's bell and the open panel are.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use scoot_dbus::conn::{Conn, Event};
use scoot_dbus::proto::Writer;
use scoot_dbus::testdaemon::{Daemon, until};
use scootui::test_support::Session;
use serde_json::Value;

pub const REQUIRE_SCOOT: &str = "SCOOTNOTIFY_REQUIRE_SCOOT";
pub const REQUIRE_BUS: &str = "SCOOTNOTIFY_REQUIRE_DBUS_DAEMON";
/// scoot's default layout gap, which the daemon's margin follows when
/// `margin_px` is unset (scootui `surface::GAP`).
pub const GAP: i64 = 12;
/// The center's default width (`[center] width_px`).
pub const WIDTH: i64 = 400;

pub fn notify_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_scootnotify"))
}

pub fn scootbar_bin() -> Option<PathBuf> {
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
pub fn setup(tag: &str) -> Option<(Daemon, Session, PathBuf)> {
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

pub fn env(command: &mut Command, session: &Session, bus: &Daemon) {
    command
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            format!("unix:path={}", bus.path().display()),
        )
        .env("XDG_RUNTIME_DIR", &session.scratch.0)
        .env("WAYLAND_DISPLAY", &session.wayland_display)
        .env("SCOOT_SOCKET", session.scratch.0.join("scoot.sock"))
        // The bar's bell runs `scootnotify` by name: this build's.
        .env("PATH", search_path())
        .stdin(Stdio::null());
    session.scratch.sandbox(command);
}

/// `PATH` with this build's `scootnotify` first.
fn search_path() -> std::ffi::OsString {
    let dir = notify_bin().parent().expect("a bin dir").to_path_buf();
    let rest = std::env::var_os("PATH").unwrap_or_default();
    std::env::join_paths(std::iter::once(dir).chain(std::env::split_paths(&rest)))
        .expect("a joinable PATH")
}

/// The daemon's config: absolute times (no relabel owed, so a settled
/// panel owes no wake at all), plus `extra`.
pub fn write_notify_config(session: &Session, extra: &str) {
    let dir = session.scratch.config_home().join("scoot");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("notify.toml"),
        format!("time_style = \"absolute\"\n{extra}"),
    )
    .unwrap();
}

/// A look layer with motion on, so an expiry has a flight to land from.
pub fn write_look_motion(session: &Session, duration_ms: u32) {
    let dir = session.scratch.state_home().join("scoot/look");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("notify.toml"),
        format!("motion = \"ease-out\"\nmotion-duration-ms = {duration_ms}\n"),
    )
    .unwrap();
}

pub fn scoot_bin() -> PathBuf {
    notify_bin().with_file_name("scoot")
}

pub fn spawn_notify(session: &Session, bus: &Daemon) -> Child {
    spawn_notify_with(session, bus, "")
}

/// [`spawn_notify`] with extra `notify.toml` keys (a timeout, an output).
pub fn spawn_notify_with(session: &Session, bus: &Daemon, extra: &str) -> Child {
    write_notify_config(session, extra);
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
pub fn spawn_bar(session: &Session, bus: &Daemon, bar: &Path) -> Child {
    write_bar_config(session, "center");
    spawn_bar_as_configured(session, bus, bar)
}

/// The real bar, with whatever [`write_bar_config`] last wrote.
pub fn spawn_bar_as_configured(session: &Session, bus: &Daemon, bar: &Path) -> Child {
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

/// The bar's config: its bell alone in `section` (left, center or
/// right).
pub fn write_bar_config(session: &Session, section: &str) {
    let dir = session.scratch.config_home().join("scoot");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("bar.toml"),
        format!("{section} = [\"notifications\"]\n[bell.notifications]\n"),
    )
    .unwrap();
}

/// One command's stdout, or `None` when it failed.
pub fn run(mut command: Command) -> Option<String> {
    let out = command.stderr(Stdio::null()).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

pub fn notify_msg(session: &Session, bus: &Daemon, args: &[&str]) -> Option<String> {
    let mut command = Command::new(notify_bin());
    command.arg("msg").args(args);
    env(&mut command, session, bus);
    run(command)
}

/// The bar's `layout` reply, once it shows a bell on every output.
pub fn bar_layout(session: &Session, bus: &Daemon, bar: &Path) -> Option<Value> {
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
pub fn panel_box(status: &Value) -> Option<[i64; 4]> {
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
pub fn until_panel(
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

pub fn logs(session: &Session) -> String {
    ["scootnotify.log", "scootbar.log", "compositor.log"]
        .iter()
        .map(|name| {
            let text = std::fs::read_to_string(session.scratch.0.join(name)).unwrap_or_default();
            format!("--- {name}\n{text}")
        })
        .collect()
}

pub fn notify(client: &mut Conn, token: u64) {
    notify_as(client, token, "Build", 0);
}

/// One `Notify` for `app`, expiring after `timeout_ms` (0 never).
pub fn notify_as(client: &mut Conn, token: u64, app: &str, timeout_ms: i32) {
    let mut out = Writer::new();
    out.str(app);
    out.u32(0);
    out.str("");
    out.str("Done");
    out.str("All crates built");
    let cookie = out.open_array(4).unwrap();
    out.close_array(cookie);
    let hints = out.open_array(8).unwrap();
    out.close_array(hints);
    out.i32(timeout_ms);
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

/// A screenshot of the compositor's `output` (scoot's 1-based index; `None`
/// is the primary output): width, height and RGBA pixels.
pub fn scoot_shot(
    session: &Session,
    bus: &Daemon,
    tag: &str,
    output: Option<u32>,
) -> (u32, u32, Vec<u8>) {
    let path = session.scratch.0.join(format!("shot-{tag}.png"));
    let mut command = Command::new(scoot_bin());
    command.args(["msg", "screenshot", "--no-cursor"]);
    if let Some(output) = output {
        command.arg("--output").arg(output.to_string());
    }
    command.arg("--out").arg(&path);
    env(&mut command, session, bus);
    let out = command.output().expect("scoot runs");
    assert!(
        out.status.success(),
        "screenshot: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let decoder = png::Decoder::new(std::io::BufReader::new(
        std::fs::File::open(&path).expect("the screenshot"),
    ));
    let mut reader = decoder.read_info().expect("a png");
    let mut buf = vec![0; reader.output_buffer_size().expect("a sized screenshot")];
    let info = reader.next_frame(&mut buf).expect("a frame");
    assert_eq!(info.color_type, png::ColorType::Rgba, "RGBA");
    buf.truncate(info.buffer_size());
    (info.width, info.height, buf)
}

/// A `[x, y, width, height]` rectangle of an RGBA screenshot, row by row.
pub fn crop_rgba((width, _, pixels): &(u32, u32, Vec<u8>), [x, y, w, h]: [i64; 4]) -> Vec<u8> {
    let (x, y, w, h) = (
        x.max(0) as usize,
        y.max(0) as usize,
        w.max(0) as usize,
        h.max(0) as usize,
    );
    let stride = *width as usize * 4;
    let mut out = Vec::with_capacity(w * h * 4);
    for row in 0..h {
        let start = (y + row) * stride + x * 4;
        let end = start + w * 4;
        out.extend_from_slice(&pixels[start..end.min(pixels.len())]);
    }
    out
}

/// Context switches of `pid`, voluntary plus involuntary.
pub fn switches(pid: u32) -> u64 {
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

/// Whether every timerfd of `pid` is disarmed. The daemon closes its
/// expiry timer when nothing is owed, so holding none counts.
pub fn timers_disarmed(pid: u32) -> bool {
    let Ok(fds) = std::fs::read_dir(format!("/proc/{pid}/fd")) else {
        return false;
    };
    for entry in fds.filter_map(Result::ok) {
        let is_timer = std::fs::read_link(entry.path())
            .is_ok_and(|to| to.to_string_lossy() == "anon_inode:[timerfd]");
        if !is_timer {
            continue;
        }
        let info = std::fs::read_to_string(format!(
            "/proc/{pid}/fdinfo/{}",
            entry.file_name().to_string_lossy()
        ))
        .unwrap_or_default();
        if !info.lines().any(|line| line.trim() == "it_value: (0, 0)") {
            return false;
        }
    }
    true
}

pub fn kill(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// Waits for the daemon to serve its socket.
pub fn wait_served(session: &Session, bus: &Daemon) {
    let start = Instant::now();
    while notify_msg(session, bus, &["version"]).is_none() {
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "the daemon never served: {}",
            logs(session)
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The second output's name, left edge and width.
pub fn second_output(session: &Session) -> (String, i64, i64) {
    let outputs = session.scoot_ipc(r#"{"type":"outputs"}"#);
    let second = &outputs["outputs"][1];
    (
        second["name"].as_str().expect("an output name").to_owned(),
        second["rect"]["x"].as_i64().expect("an origin"),
        second["rect"]["width"].as_i64().expect("a width"),
    )
}

/// Where the bar on `output` shows its bell: the bell's rectangle
/// `[x, y, width, height]` and the bar's bottom, output-global.
pub fn bell_on(layout: &Value, output: &str) -> Option<([i64; 4], i64)> {
    let spot = layout["outputs"]
        .as_array()?
        .iter()
        .find(|entry| entry["output"] == output)?;
    let bell = spot["modules"]
        .as_array()?
        .iter()
        .find(|module| module["id"] == "notifications")?;
    let at = |key: &str| bell[key].as_i64();
    let bottom = spot["bar"]["y"].as_i64()? + spot["bar"]["height"].as_i64()?;
    Some(([at("x")?, at("y")?, at("width")?, at("height")?], bottom))
}

/// Spins until the bar's bell on `output` satisfies `check`.
pub fn until_bell(
    session: &Session,
    bus: &Daemon,
    bar: &Path,
    output: &str,
    what: &str,
    check: impl Fn([i64; 4]) -> bool,
) -> ([i64; 4], i64) {
    let start = Instant::now();
    loop {
        if let Some(found) = bar_layout(session, bus, bar)
            .as_ref()
            .and_then(|layout| bell_on(layout, output))
            && check(found.0)
        {
            return found;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "the bar never showed its bell {what}: {}",
            logs(session)
        );
        std::thread::sleep(Duration::from_millis(200));
    }
}
