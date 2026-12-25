//! The popup stack against real compositors: pixels per card state,
//! a click invoking with the token first, a locked arrival held until
//! unlock, hotplug moving the stack, no surface or buffers when empty,
//! and no wakeups with no cards.
//!
//! Needs `dbus-daemon` on `PATH` (a private bus per test) and a `scoot`
//! binary beside the test binary: without either the tests skip, saying
//! so, unless `SCOOTNOTIFY_REQUIRE_SCOOT` (or
//! `SCOOTNOTIFY_REQUIRE_DBUS_DAEMON`) is set (CI sets them). The hotplug
//! row needs sway (`SCOOTNOTIFY_REQUIRE_SWAY` in CI).

#[path = "lockclient/mod.rs"]
mod lockclient;

#[path = "support/mod.rs"]
mod support;

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use scoot_dbus::conn::{self, Conn, Event};
use scoot_dbus::proto::{self, Reader, Writer};
use scoot_dbus::testdaemon::{Daemon, until};
use scootui::test_support::{self, Session, rgb};

const BUS_NAME: &str = "org.freedesktop.Notifications";
const OBJECT: &str = "/org/freedesktop/Notifications";
const INTERFACE: &str = "org.freedesktop.Notifications";
const NOTIFY_SIG: &str = "susssasa{sv}i";

/// The require variable turning these tests' skips into failures.
const REQUIRE_SCOOT: &str = "SCOOTNOTIFY_REQUIRE_SCOOT";
const REQUIRE_SWAY: &str = "SCOOTNOTIFY_REQUIRE_SWAY";
const REQUIRE_BUS: &str = "SCOOTNOTIFY_REQUIRE_DBUS_DAEMON";

/// The headless compositor width in the harness (the session's own
/// default): the stack anchors top-right of this.
const WIDTH: u32 = 1600;

/// The default look's card fill and rings, for the pixel rows.
const SURFACE: &str = "#1e1e2e";
/// The default `accent`: the progress fill.
const ACCENT: &str = "#f9e2af";
const URGENT: &str = "#f38ba8";
const FOREGROUND: &str = "#cdd6f4";

/// The card ring: the state ladder's hairline (the foreground at 26/255)
/// over the default surface.
fn ring() -> [u8; 3] {
    let surface = scootui::color::Color::parse(SURFACE).unwrap();
    let foreground = scootui::color::Color::parse(FOREGROUND).unwrap();
    let c = surface.mix(foreground, scootui::theme::StateColors::HAIRLINE);
    [c.r, c.g, c.b]
}

fn notify_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_scootnotify"))
}

/// A private bus, or skip the test without `dbus-daemon`.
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

/// A headless scoot session, or skip without a `scoot` binary.
fn scoot_or_skip(tag: &str, outputs: u32) -> Option<Session> {
    let session = Session::scoot_requiring(&notify_bin(), tag, outputs, "", REQUIRE_SCOOT);
    if session.is_none() {
        eprintln!("skipped: no scoot binary (set {REQUIRE_SCOOT}=1 to fail)");
    }
    session
}

/// A sway session, or skip without sway.
fn sway_or_skip(tag: &str, outputs: u32) -> Option<Session> {
    let session = Session::sway(&notify_bin(), tag, outputs);
    if session.is_none() {
        assert!(
            std::env::var_os(REQUIRE_SWAY).is_none(),
            "{REQUIRE_SWAY} is set but there is no sway on PATH"
        );
        eprintln!("skipped: no sway on PATH");
    }
    session
}

/// Spawns the daemon binary on `session`'s compositor and `bus`'s bus,
/// with `config` as its `notify.toml` and the test font: returns the
/// child. The compositor choice is the session's (null output); the
/// look layer is absent (scratch state home), so every pixel row reads
/// the built-in defaults.
fn spawn_popup(session: &Session, bus: &Daemon, config: &str) -> (Child, PathBuf) {
    spawn_popup_env(session, bus, config, &[])
}

/// [`spawn_popup`] with extra environment (`TZ` for the zone tests).
fn spawn_popup_env(
    session: &Session,
    bus: &Daemon,
    config: &str,
    env: &[(&str, &std::ffi::OsStr)],
) -> (Child, PathBuf) {
    let binary = notify_bin();
    let config_path = session
        .scratch
        .0
        .join("config")
        .join("scoot")
        .join("notify.toml");
    std::fs::create_dir_all(config_path.parent().unwrap()).unwrap();
    std::fs::write(&config_path, config).unwrap();
    let font = session.scratch.font();
    // The daemon's stderr goes to a file, not (only) a pipe: a wedged
    // daemon's log is readable while it lives (a pipe blocks until it
    // dies), and a dead one's names its fate. Returned for the failure
    // paths below.
    let log = session.scratch.0.join("scootnotify.log");
    let log_file = std::fs::File::create(&log).expect("the daemon log creates");
    let mut command = Command::new(binary);
    // `SCOOTNOTIFY_WAYLAND_DEBUG=1` turns on the Wayland wire log (the
    // client's own `WAYLAND_DEBUG`): what the stack asked for and what
    // the compositor answered, for a showing failure.
    if std::env::var_os("SCOOTNOTIFY_WAYLAND_DEBUG").is_some() {
        command.env("WAYLAND_DEBUG", "1");
    }
    command
        .arg("daemon")
        .arg("--config")
        .arg(&config_path)
        .arg("--font")
        .arg(&font)
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            format!("unix:path={}", bus.path().display()),
        )
        .env("XDG_RUNTIME_DIR", &session.scratch.0)
        .env("WAYLAND_DISPLAY", &session.wayland_display)
        .env("XDG_CONFIG_HOME", session.scratch.config_home())
        .env("XDG_STATE_HOME", session.scratch.state_home())
        .env("XDG_CACHE_HOME", session.scratch.cache_home())
        .env("HOME", &session.scratch.0)
        .envs(env.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(log_file);
    let child = command.spawn().expect("the popup binary starts");
    (child, log)
}

/// Pumps `client` until its `GetServerInformation` probe is answered:
/// the daemon serving. Shared shape (see `support`): the probe makes
/// no card, so it never disturbs a test's exact live-card or history
/// counts, green runs and rescued runs alike.
fn wait_serving(client: &mut Conn, server: &mut Child, log: &Path) {
    support::wait_serving(client, server, support::LogSource::File(log));
}

/// One `Notify` body: `actions` as key/label pairs, `bytes` as
/// (`name`, byte value) hints (`urgency`, `value`).
fn notify_body(
    app: &str,
    replaces: u32,
    summary: &str,
    body_text: &str,
    actions: &[&str],
    bytes: &[(&str, u8)],
    expire: i32,
) -> Vec<u8> {
    let mut out = Writer::new();
    out.str(app);
    out.u32(replaces);
    out.str("");
    out.str(summary);
    out.str(body_text);
    let cookie = out.open_array(4).unwrap();
    for action in actions {
        out.str(action);
    }
    out.close_array(cookie);
    let hints_cookie = out.open_array(8).unwrap();
    for (name, value) in bytes {
        assert!(out.open_struct());
        out.str(name);
        out.variant("y");
        out.u8(*value);
        out.close_struct();
    }
    out.close_array(hints_cookie);
    out.i32(expire);
    out.take_body().unwrap()
}

/// One `Notify` answered: returns the id. On timeout the panic names
/// the server's fate (its exit code and stderr when it died, which is
/// the startup crash; still-running when it is slow), because a bare
/// deadline cost a debugging round already.
#[allow(clippy::too_many_arguments)] // One call site per arg; a struct would hide them.
fn notify(
    client: &mut Conn,
    server: &mut Child,
    log: &Path,
    app: &str,
    replaces: u32,
    summary: &str,
    body: &str,
    actions: &[&str],
    bytes: &[(&str, u8)],
    expire: i32,
    token: u64,
) -> u32 {
    let body = notify_body(app, replaces, summary, body, actions, bytes, expire);
    client
        .call(
            BUS_NAME, OBJECT, INTERFACE, "Notify", NOTIFY_SIG, &body, 0, token,
        )
        .expect("the call queues");
    let start = Instant::now();
    loop {
        if start.elapsed() >= Duration::from_secs(10) {
            match server.try_wait().expect("the server reaps") {
                Some(status) => {
                    let err = std::fs::read_to_string(log).unwrap_or_default();
                    panic!("Notify {token} unanswered: the server died ({status}): {err}");
                }
                None => {
                    panic!("Notify {token} unanswered: the server still runs");
                }
            }
        }
        if client.dead() {
            panic!("the bus died waiting for Notify {token}");
        }
        let (events, _) = client.pump();
        for event in events {
            if let Event::Reply {
                token: got,
                signature,
                body,
            } = event
                && got == token
            {
                assert_eq!(signature, "u");
                return Reader::le(&body).u32().unwrap();
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Subscribes `client` to the server's signals, barriered so the rule
/// is installed before the test triggers anything.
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
    // The barrier: the bus installs one connection's calls in order, so
    // the reply below proves the rule is live.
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

/// The stack's top-right corner: the surface's left edge and the first
/// card's top edge (400 px wide, 12 px margin).
fn stack_origin() -> (u32, u32) {
    (WIDTH - 400 - 12, 12)
}

/// Waits until `check` sees the stack (or the timeout names what never
/// showed, with the daemon's stderr).
fn wait_shown(server: &mut Child, log: &Path, what: &str, mut check: impl FnMut() -> bool) {
    let start = Instant::now();
    loop {
        if check() {
            return;
        }
        if let Some(status) = server.try_wait().unwrap() {
            let err = std::fs::read_to_string(log).unwrap_or_default();
            panic!("{what}: the daemon died ({status}): {err}");
        }
        if start.elapsed() >= Duration::from_secs(15) {
            let err = std::fs::read_to_string(log).unwrap_or_default();
            panic!("never {what}; the daemon said: {err}");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn kill(mut child: Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// A look that opts into depth (`shadow = "soft"`, `fill = "gradient"`)
/// against a real compositor: the card stays exactly where the margin puts
/// it (the shadow's room comes out of the margin), the desktop beside it
/// darkens inside the shadow's reach and not beyond, and the fill lightens
/// toward the top.
#[test]
fn a_depth_look_shadows_the_card_without_moving_it() {
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = scoot_or_skip("depth", 1) else {
        return;
    };
    let look_dir = session.scratch.state_home().join("scoot").join("look");
    std::fs::create_dir_all(&look_dir).unwrap();
    std::fs::write(
        look_dir.join("notify.toml"),
        "shadow = \"soft\"\nfill = \"gradient\"\n",
    )
    .unwrap();
    let (mut server, log) = spawn_popup(&session, &bus, "");
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    wait_serving(&mut client, &mut server, &log);
    let (x0, y0) = stack_origin();
    let before = session.scoot_screenshot(1);
    let _ = notify(
        &mut client,
        &mut server,
        &log,
        "a",
        0,
        "Hello",
        "World",
        &[],
        &[],
        0,
        201,
    );
    wait_shown(&mut server, &log, "the shadowed card", || {
        session.scoot_screenshot(1).at(x0 + 180, y0) == ring()
    });
    let shown = session.scoot_screenshot(1);
    let sum = |pixel: [u8; 3]| pixel.iter().map(|&c| u32::from(c)).sum::<u32>();
    // The card is where the plain look puts it: the ring on its top edge.
    assert_eq!(shown.at(x0 + 180, y0), ring());
    // Beside it, inside the 12 px reach, the desktop is darker than before.
    assert!(
        sum(shown.at(x0 - 3, y0 + 40)) < sum(before.at(x0 - 3, y0 + 40)),
        "the shadow darkens beside the card"
    );
    // Past the reach, and far above the stack, nothing changed.
    assert_eq!(shown.at(x0 - 20, y0 + 40), before.at(x0 - 20, y0 + 40));
    assert_eq!(shown.at(x0 + 180, 2), before.at(x0 + 180, 2));
    assert!(
        sum(shown.at(x0 + 5, y0 + 6)) > sum(shown.at(x0 + 5, y0 + 60)),
        "the light is at the top"
    );
    kill(server);
}

/// A card-style look on a real surface: the stripe is where the look puts
/// it (inside the 2 px ring, three columns wide, in the app's own accent)
/// and the card is where the plain look puts it; the pill cuts the corner
/// the plain card keeps.
#[test]
fn a_card_style_look_marks_the_card_without_moving_it() {
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = scoot_or_skip("card-style", 1) else {
        return;
    };
    let look_dir = session.scratch.state_home().join("scoot").join("look");
    std::fs::create_dir_all(&look_dir).unwrap();
    std::fs::write(
        look_dir.join("notify.toml"),
        "[card]\nmark = \"stripe\"\napp-accent = true\nshape = \"pill\"\n\
         [title]\nweight = 400\n",
    )
    .unwrap();
    let (mut server, log) = spawn_popup(&session, &bus, "");
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    wait_serving(&mut client, &mut server, &log);
    let (x0, y0) = stack_origin();
    let _ = notify(
        &mut client,
        &mut server,
        &log,
        "a",
        0,
        "Hello",
        "World",
        &[],
        &[],
        0,
        201,
    );
    wait_shown(&mut server, &log, "the styled card", || {
        session.scoot_screenshot(1).at(x0 + 180, y0) == ring()
    });
    let shown = session.scoot_screenshot(1);
    // The pill: the plain card's corner pixel is the ring; a pill's is
    // the desktop behind it.
    assert_ne!(shown.at(x0, y0), ring(), "the corner is cut");
    assert_ne!(shown.at(x0, y0), rgb(SURFACE));
    // The stripe: the app's accent, in the columns just inside the ring,
    // somewhere down the card where the pill's end is straight enough to
    // hold all three.
    let ink = scootui::color::Color::parse(FOREGROUND).unwrap();
    let surface = scootui::color::Color::parse(SURFACE).unwrap();
    let accent = scootui::app_color::app_accent("a", surface, ink)
        .expect("an accent")
        .fill;
    let want = [accent.r, accent.g, accent.b];
    let rows: Vec<u32> = (y0..y0 + 60)
        .filter(|&y| {
            (1..4).all(|dx| {
                // The pill's arc leaves its edge pixel a hair short of full.
                let got = shown.at(x0 + dx, y);
                got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 3)
            })
        })
        .collect();
    assert!(
        !rows.is_empty(),
        "no row carries the stripe's three columns"
    );
    for &y in &rows {
        // Beside the stripe is the card's own fill, never the ring or accent.
        assert_ne!(shown.at(x0 + 6, y), want, "row {y}");
    }
    kill(server);
}

/// Whether `foot`, the one client these tests map a window with, is
/// missing from `PATH`: a skip, unless `SCOOTNOTIFY_REQUIRE_SCOOT` asks
/// for everything.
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

/// The windows scoot lists, newest last in no particular order.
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

/// A click in the corner a card's shape cuts reaches the window behind
/// it (scoot honors the surface's input region), while the same click on
/// a card whose corner is square is the card's: it dismisses it and
/// focus stays. The pill is the shape under test; `radius = 0` in the
/// file is the control (a pill wins over the file, so the control has no
/// look).
#[test]
fn a_click_in_a_cut_corner_reaches_the_window_behind() {
    if foot_missing() {
        return;
    }
    for (pill, reaches) in [(true, true), (false, false)] {
        let Some(bus) = bus_or_skip() else { return };
        let Some(session) = scoot_or_skip(&format!("corner-{pill}"), 1) else {
            return;
        };
        if pill {
            let look_dir = session.scratch.state_home().join("scoot").join("look");
            std::fs::create_dir_all(&look_dir).unwrap();
            std::fs::write(look_dir.join("notify.toml"), "[card]\nshape = \"pill\"\n").unwrap();
        }
        // Top-left, so the card lies over the left of two windows.
        let config = if pill {
            "anchor = \"top-left\"\n"
        } else {
            "anchor = \"top-left\"\nradius = 0\n"
        };
        for _ in 0..2 {
            let want = windows(&session).len() + 1;
            let reply =
                session.scoot_ipc(r#"{"type":"action","action":"spawn","command":["foot"]}"#);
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
        let left = all
            .iter()
            .min_by_key(|w| w["rect"]["x"].as_i64())
            .unwrap()
            .clone();
        let right = focused_window(&session).expect("a focused window");
        assert_ne!(left["id"].as_u64(), Some(right), "{all:?}");
        let (wx, wy) = (
            left["rect"]["x"].as_i64().unwrap(),
            left["rect"]["y"].as_i64().unwrap(),
        );
        let (mut server, log) = spawn_popup(&session, &bus, config);
        let mut client = conn::connect(&bus.path()).expect("the bus accepts");
        wait_serving(&mut client, &mut server, &log);
        let _ = notify(
            &mut client,
            &mut server,
            &log,
            "a",
            0,
            "Hello",
            "World",
            &[],
            &[],
            0,
            301,
        );
        // The stack's top-left corner: 12 px margin.
        let (x0, y0) = (12u32, 12u32);
        let card_up = |session: &Session| session.scoot_screenshot(1).at(x0 + 180, y0) == ring();
        wait_shown(&mut server, &log, "the card", || card_up(&session));
        assert!(
            wx <= i64::from(x0) && wy <= i64::from(y0),
            "the left window ({wx},{wy}) does not lie under the card's corner"
        );
        let reply = session.scoot_ipc(&format!(
            r#"{{"type":"click","x":{x0},"y":{y0},"button":"left"}}"#
        ));
        assert_eq!(reply["type"], "ok", "{reply}");
        if reaches {
            let start = Instant::now();
            while focused_window(&session) != left["id"].as_u64() {
                assert!(
                    start.elapsed() < Duration::from_secs(10),
                    "the click in the cut corner never reached the window behind"
                );
                std::thread::sleep(Duration::from_millis(20));
            }
            assert!(card_up(&session), "the card is not the click's");
        } else {
            // The square corner is the card's: it dismisses.
            wait_shown(&mut server, &log, "the card dismissed", || {
                !card_up(&session)
            });
            assert_eq!(
                focused_window(&session),
                Some(right),
                "the window got the click"
            );
        }
        kill(server);
    }
}

/// The card's top edge reads the urgency ring: low the `border` role,
/// normal `focus`, critical `urgent`.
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

/// A `Notify` that names its icon by `app_icon` and by hints.
fn notify_icon(
    client: &mut Conn,
    replaces: u32,
    app_icon: &str,
    hint: (&str, &str),
    token: u64,
) -> u32 {
    let mut out = Writer::new();
    out.str("icons");
    out.u32(replaces);
    out.str(app_icon);
    out.str("Icon");
    out.str("");
    let actions = out.open_array(4).unwrap();
    out.close_array(actions);
    let hints = out.open_array(8).unwrap();
    let (name, value) = hint;
    if !value.is_empty() {
        assert!(out.open_struct());
        out.str(name);
        out.variant("s");
        out.str(value);
        out.close_struct();
    }
    out.close_array(hints);
    out.i32(0);
    let body = out.take_body().unwrap();
    client
        .call(
            BUS_NAME, OBJECT, INTERFACE, "Notify", NOTIFY_SIG, &body, 0, token,
        )
        .expect("the call queues");
    let reply = until(
        client,
        |event| matches!(event, Event::Reply { token: got, .. } if *got == token),
    );
    match reply {
        Event::Reply { body, .. } => Reader::le(&body).u32().unwrap(),
        other => panic!("not a reply: {other:?}"),
    }
}

const NO_HINT: (&str, &str) = ("", "");

/// Theme names and a desktop entry's `Icon=` reach the tile, through the
/// daemon's own environment; a name nothing has stays the letter tile.
#[test]
fn theme_and_desktop_entry_icons_draw_on_the_tile() {
    const NAMED: [u8; 3] = [255, 0, 255];
    const ENTRY: [u8; 3] = [0, 255, 0];
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = scoot_or_skip("theme-icons", 1) else {
        return;
    };
    // Under the daemon's `HOME`, with no `index.theme` of its own beside
    // the system's.
    let data = session.scratch.0.join(".local/share");
    let apps = data.join("icons/hicolor/48x48/apps");
    fixture_icon(&apps.join("yac-named.png"), NAMED);
    fixture_icon(&apps.join("yac-art.png"), ENTRY);
    std::fs::write(
        data.join("icons/hicolor/index.theme"),
        "[Icon Theme]\nDirectories=48x48/apps\n[48x48/apps]\nSize=48\n",
    )
    .unwrap();
    std::fs::create_dir_all(data.join("applications")).unwrap();
    std::fs::write(
        data.join("applications/org.example.Mail.desktop"),
        "[Desktop Entry]\nType=Application\nName=Mail\nIcon=yac-art\n",
    )
    .unwrap();
    let (mut server, log) = spawn_popup(&session, &bus, "");
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    wait_serving(&mut client, &mut server, &log);
    let (x0, y0) = stack_origin();
    // Pixels of `color` in a band of the card, `from` its left edge.
    let band = |color: [u8; 3], from: u32, width: u32| {
        let shot = session.scoot_screenshot(1);
        (y0..y0 + 90)
            .flat_map(|y| (x0 + from..x0 + from + width).map(move |x| (x, y)))
            .filter(|&(x, y)| shot.at(x, y) == color)
            .count()
    };
    // Where the tile is, and where an image would be.
    let count = |color| band(color, 0, 70);
    let beside = |color| band(color, 70, 330);

    let id = notify_icon(&mut client, 0, "yac-named", NO_HINT, 201);
    wait_shown(&mut server, &log, "the theme icon", || count(NAMED) > 400);
    // A replace that changes nothing but the icon redraws.
    notify_icon(&mut client, id, "yac-art", NO_HINT, 204);
    wait_shown(&mut server, &log, "the replaced icon", || {
        count(ENTRY) > 400
    });
    assert_eq!(count(NAMED), 0);
    notify_icon(&mut client, id, "yac-named", NO_HINT, 205);
    wait_shown(&mut server, &log, "the first icon again", || {
        count(NAMED) > 400
    });
    // A replace with no `app_icon` takes the entry's `Icon=`.
    notify_icon(
        &mut client,
        id,
        "",
        ("desktop-entry", "org.example.Mail"),
        202,
    );
    wait_shown(&mut server, &log, "the entry's icon", || count(ENTRY) > 400);
    assert_eq!(count(NAMED), 0);
    // `notify-send -i NAME` (libnotify, GLib): no `app_icon`, the name in
    // `image-path`. On the tile, and nowhere else.
    notify_icon(&mut client, id, "", ("image-path", "yac-named"), 206);
    wait_shown(&mut server, &log, "libnotify's icon", || count(NAMED) > 400);
    assert_eq!(beside(NAMED), 0);
    // A name nothing has: back to the letter tile.
    notify_icon(&mut client, id, "yac-nothing", NO_HINT, 203);
    wait_shown(&mut server, &log, "the letter tile", || count(ENTRY) == 0);
    assert_eq!(count(NAMED), 0);
    kill(server);
}

#[test]
fn pixels_per_card_state() {
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = scoot_or_skip("pixels", 1) else {
        return;
    };
    // Every card in full (the deck is pinned in its own tests).
    let (mut server, log) = spawn_popup(&session, &bus, "stack = \"list\"\n");
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    wait_serving(&mut client, &mut server, &log);
    let (x0, y0) = stack_origin();
    let shot = || session.scoot_screenshot(1);

    // Normal: the hairline ring, the surface fill, foreground ink.
    let _ = notify(
        &mut client,
        &mut server,
        &log,
        "a",
        0,
        "Hello",
        "World",
        &[],
        &[],
        0,
        101,
    );
    wait_shown(&mut server, &log, "the normal card", || {
        shot().at(x0 + 180, y0) == ring()
    });
    let shown = shot();
    assert_eq!(shown.at(x0 + 180, y0), ring());
    // Under the lit edge, the fill's top: the surface with app "a"'s color
    // washed in (the gradient's first rows, so within a step or two).
    let surface = scootui::color::Color::parse(SURFACE).unwrap();
    let foreground = scootui::color::Color::parse(FOREGROUND).unwrap();
    let accent = scootui::app_color::app_accent("a", surface, foreground)
        .expect("an accent")
        .fill;
    // Past the wash's reach (58% across), the top of the fill is the
    // surface itself; near the left edge it leans to the app's color.
    let fill = scootnotify::look::Look::default().fill_stops().0;
    let got = shown.at(x0 + 300, y0 + 3);
    assert!(
        got.iter()
            .zip([fill.r, fill.g, fill.b])
            .all(|(a, b)| a.abs_diff(b) <= 3),
        "{got:?} is not the fill {fill:?}"
    );
    let left = shown.at(x0 + 4, y0 + 60);
    let toward = |c: [u8; 3]| {
        let d = |a: u8, b: u8| i32::from(a) - i32::from(b);
        d(c[0], fill.r) * (i32::from(accent.r) - i32::from(fill.r))
            + d(c[1], fill.g) * (i32::from(accent.g) - i32::from(fill.g))
            + d(c[2], fill.b) * (i32::from(accent.b) - i32::from(fill.b))
    };
    assert!(
        toward(left) > 0,
        "{left:?} does not lean to the app color {accent:?}"
    );
    let ink =
        (y0 + 10..y0 + 60).any(|y| (0..400u32).any(|dx| shown.at(x0 + dx, y) == rgb(FOREGROUND)));
    assert!(ink, "the summary draws foreground ink");

    // Critical: the `urgent` ring over the same fill.
    let _ = notify(
        &mut client,
        &mut server,
        &log,
        "b",
        0,
        "Fire",
        "Alarm",
        &[],
        &[("urgency", 2)],
        0,
        102,
    );
    wait_shown(&mut server, &log, "the critical card", || {
        shot().at(x0 + 180, y0) == rgb(URGENT)
    });

    // Actions: the first button is filled with the app's accent at the
    // ladder's selected step, a run of that color along some row.
    let _ = notify(
        &mut client,
        &mut server,
        &log,
        "c",
        0,
        "Pick",
        "Choose",
        &["open", "Open", "shut", "Shut"],
        &[],
        0,
        103,
    );
    wait_shown(&mut server, &log, "the action buttons", || {
        let pixels = session.scoot_screenshot(1);
        let surface = scootui::color::Color::parse(SURFACE).unwrap();
        let foreground = scootui::color::Color::parse(FOREGROUND).unwrap();
        let accent = scootui::app_color::app_accent("c", surface, foreground)
            .expect("an accent")
            .fill;
        let fill = surface.mix(accent, scootui::theme::StateColors::SELECTED);
        (y0 + 10..y0 + 400)
            .any(|y| (x0 + 70..x0 + 90).all(|x| pixels.at(x, y) == [fill.r, fill.g, fill.b]))
    });

    // Progress: the `value` capsule is one row with the accent ring at the
    // right, before the reserved close box (not a bar under a body).
    let _ = notify(
        &mut client,
        &mut server,
        &log,
        "d",
        0,
        "Copy",
        "Halfway",
        &[],
        &[("value", 50)],
        0,
        104,
    );
    wait_shown(&mut server, &log, "the capsule ring", || {
        let pixels = session.scoot_screenshot(1);
        (y0 + 10..y0 + 70).any(|y| (x0 + 300..x0 + 400).any(|x| pixels.at(x, y) == rgb(ACCENT)))
    });

    // Low: the same hairline ring (only critical cards change it).
    let _ = notify(
        &mut client,
        &mut server,
        &log,
        "e",
        0,
        "Quiet",
        "Low",
        &[],
        &[("urgency", 0)],
        0,
        100,
    );
    wait_shown(&mut server, &log, "the low card", || {
        shot().at(x0 + 180, y0) == ring()
    });
    kill(server);
}

/// The header's close glyph dismisses its card without invoking anything
/// (reason 2), and the "Clear all" pill under the rest dismisses them all.
#[test]
fn close_and_clear_all_dismiss_without_invoking() {
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = scoot_or_skip("close-clear", 1) else {
        return;
    };
    // Every card in full: the deck's own collapse is pinned in its tests.
    let (mut server, log) = spawn_popup(&session, &bus, "stack = \"list\"\n");
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    wait_serving(&mut client, &mut server, &log);
    watch_signals(&mut client);
    let (x0, y0) = stack_origin();
    let mut ids = Vec::new();
    for (serial, summary) in [(121, "One"), (122, "Two"), (123, "Three")] {
        ids.push(notify(
            &mut client,
            &mut server,
            &log,
            "a",
            0,
            summary,
            "Body",
            &["default", "Default"],
            &[],
            0,
            serial,
        ));
    }
    // The pill's bottom ring: the last ring-colored row down a column
    // through its straight middle (the pill hugs the right edge).
    let pill_bottom = || {
        let shot = session.scoot_screenshot(1);
        (y0..900).rev().find(|&y| shot.at(x0 + 350, y) == ring())
    };
    wait_shown(&mut server, &log, "three cards and the pill", || {
        pill_bottom().is_some_and(|y| y > y0 + 200)
    });
    // Close: 22 px box, reaching 4 px into the 14 px pad past the 1 px
    // ring, centered on the 20 px header row.
    let close_x = x0 + 400 - 1 - 16 + 4 - 11;
    let close_y = y0 + 1 + 14 + 10;
    let reply = session.scoot_ipc(&format!(
        r#"{{"type":"click","x":{close_x},"y":{close_y},"button":"left"}}"#
    ));
    assert_eq!(reply["type"], "ok", "{reply}");
    let newest = ids[2];
    let mut closed: Vec<(u32, u32)> = Vec::new();
    let mut invoked = Vec::new();
    let mut pump = |closed: &mut Vec<(u32, u32)>, invoked: &mut Vec<u32>| {
        let (events, _) = client.pump();
        for event in events {
            if let Event::Signal { member, body, .. } = event {
                let mut reader = Reader::le(&body);
                match member.as_str() {
                    "NotificationClosed" => {
                        let id = reader.u32().unwrap();
                        closed.push((id, reader.u32().unwrap()));
                    }
                    "ActionInvoked" => invoked.push(reader.u32().unwrap()),
                    _ => {}
                }
            }
        }
    };
    let start = Instant::now();
    while !closed.iter().any(|(id, _)| *id == newest) {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "no close for {newest}"
        );
        pump(&mut closed, &mut invoked);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(closed, [(newest, 2)]);
    assert!(invoked.is_empty(), "close invokes nothing: {invoked:?}");
    // Two left: the pill still shows; click its middle.
    let mut bottom = 0;
    wait_shown(&mut server, &log, "the restacked pair", || {
        std::thread::sleep(Duration::from_millis(200));
        pill_bottom().is_some_and(|y| {
            bottom = y;
            y > y0 + 100
        })
    });
    let reply = session.scoot_ipc(&format!(
        r#"{{"type":"click","x":{},"y":{},"button":"left"}}"#,
        x0 + 350,
        bottom - 13
    ));
    assert_eq!(reply["type"], "ok", "{reply}");
    let start = Instant::now();
    while closed.len() < 3 {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "clear all: {closed:?}"
        );
        pump(&mut closed, &mut invoked);
        std::thread::sleep(Duration::from_millis(5));
    }
    let mut rest: Vec<_> = closed[1..].to_vec();
    rest.sort();
    assert_eq!(rest, [(ids[0], 2), (ids[1], 2)]);
    assert!(invoked.is_empty(), "clear all invokes nothing: {invoked:?}");
    kill(server);
}

/// A body click invokes `default` with the activation token first: the
/// token signal precedes `ActionInvoked` for the same id, and the close
/// (reason 2) follows.
#[test]
fn a_click_invokes_with_the_token_first() {
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = scoot_or_skip("click", 1) else {
        return;
    };
    let (mut server, log) = spawn_popup(&session, &bus, "");
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    wait_serving(&mut client, &mut server, &log);
    watch_signals(&mut client);
    let (x0, y0) = stack_origin();
    let id = notify(
        &mut client,
        &mut server,
        &log,
        "a",
        0,
        "Hello",
        "World",
        &["default", "Default"],
        &[],
        0,
        111,
    );
    wait_shown(&mut server, &log, "the card", || {
        session.scoot_screenshot(1).at(x0 + 180, y0) == ring()
    });
    // Into the body (below the summary, above the buttons there are
    // none): the click lands on the card, not a gap.
    let reply = session.scoot_ipc(&format!(
        r#"{{"type":"click","x":{},"y":{},"button":"left"}}"#,
        x0 + 180,
        y0 + 50
    ));
    assert_eq!(reply["type"], "ok", "{reply}");
    // The signals in order: token, invoke, close. The token must come
    // first — a token after the invoke is the bug this pins.
    let start = Instant::now();
    let mut order: Vec<String> = Vec::new();
    let mut token = String::new();
    let mut invoked = String::new();
    let mut reason = 0;
    while order.len() < 3 {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "no invoke for {id}: {order:?}"
        );
        let (events, _) = client.pump();
        for event in events {
            if let Event::Signal { member, body, .. } = event {
                let mut reader = Reader::le(&body);
                match member.as_str() {
                    "ActivationToken" if reader.u32().unwrap() == id => {
                        token = reader.str().unwrap().to_owned();
                        order.push("token".to_owned());
                    }
                    "ActionInvoked" if reader.u32().unwrap() == id => {
                        invoked = reader.str().unwrap().to_owned();
                        order.push("invoke".to_owned());
                    }
                    "NotificationClosed" if reader.u32().unwrap() == id => {
                        reason = reader.u32().unwrap();
                        order.push("closed".to_owned());
                    }
                    _ => {}
                }
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(order, ["token", "invoke", "closed"], "{order:?}");
    assert!(!token.is_empty(), "the token is minted");
    assert_eq!(invoked, "default");
    assert_eq!(reason, 2);
    kill(server);
}

/// The ids of the cards closed since the last call, with their reasons, and
/// of the actions invoked.
fn closed_and_invoked(client: &mut Conn, closed: &mut Vec<(u32, u32)>, invoked: &mut Vec<u32>) {
    let (events, _) = client.pump();
    for event in events {
        if let Event::Signal { member, body, .. } = event {
            let mut reader = Reader::le(&body);
            match member.as_str() {
                "NotificationClosed" => {
                    let id = reader.u32().unwrap();
                    closed.push((id, reader.u32().unwrap()));
                }
                "ActionInvoked" => invoked.push(reader.u32().unwrap()),
                _ => {}
            }
        }
    }
}

fn pointer(session: &Session, request: &str) {
    let reply = session.scoot_ipc(request);
    assert_eq!(reply["type"], "ok", "{request}: {reply}");
}

/// A card that appears under a resting pointer was not pointed at: it
/// expires. So does one already there when the stack grows and moves under
/// the pointer, as a bottom-anchored stack does when the next card arrives.
#[test]
fn cards_appearing_under_a_resting_pointer_still_expire() {
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = scoot_or_skip("resting", 1) else {
        return;
    };
    let (x0, _) = stack_origin();
    // Where the lowest card of a bottom-right stack is drawn (the harness's
    // output is 1000 high), before there is any card.
    pointer(
        &session,
        &format!(r#"{{"type":"pointer_move","x":{},"y":950}}"#, x0 + 180),
    );
    let (mut server, log) = spawn_popup(
        &session,
        &bus,
        "anchor = \"bottom-right\"\nstack = \"list\"\n",
    );
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    wait_serving(&mut client, &mut server, &log);
    watch_signals(&mut client);
    let mut send = |client: &mut Conn, summary: &str, expire: i32, token: u64| {
        notify(
            client,
            &mut server,
            &log,
            "a",
            0,
            summary,
            "Body",
            &[],
            &[],
            expire,
            token,
        )
    };
    let first = send(&mut client, "First", 4000, 131);
    std::thread::sleep(Duration::from_millis(600));
    let second = send(&mut client, "Second", 1500, 132);

    let (mut closed, mut invoked) = (Vec::new(), Vec::new());
    let start = Instant::now();
    while closed.len() < 2 {
        assert!(
            start.elapsed() < Duration::from_secs(12),
            "a card under a resting pointer never expired: closed {closed:?} of {:?}",
            [first, second]
        );
        closed_and_invoked(&mut client, &mut closed, &mut invoked);
        std::thread::sleep(Duration::from_millis(5));
    }
    closed.sort();
    assert_eq!(closed, [(first, 1), (second, 1)], "expired, both");
    kill(server);
}

/// Moving onto a card holds it, however few events the move made.
#[test]
fn moving_the_pointer_onto_a_card_holds_it() {
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = scoot_or_skip("moved-onto", 1) else {
        return;
    };
    let (mut server, log) = spawn_popup(&session, &bus, "");
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    wait_serving(&mut client, &mut server, &log);
    watch_signals(&mut client);
    let (x0, y0) = stack_origin();
    let id = notify(
        &mut client,
        &mut server,
        &log,
        "a",
        0,
        "Held",
        "Body",
        &[],
        &[],
        2000,
        141,
    );
    wait_shown(&mut server, &log, "the card", || {
        session.scoot_screenshot(1).at(x0 + 180, y0) == ring()
    });
    // One jump from the desktop onto the card, as `scoot msg pointer move`
    // makes it.
    pointer(
        &session,
        &format!(
            r#"{{"type":"pointer_move","x":{},"y":{}}}"#,
            x0 + 180,
            y0 + 50
        ),
    );
    let (mut closed, mut invoked) = (Vec::new(), Vec::new());
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(4) {
        closed_and_invoked(&mut client, &mut closed, &mut invoked);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(
        closed,
        [],
        "card {id} expired under a pointer moved onto it"
    );
    kill(server);
}

/// A press with no motion before it, on a card that appeared under the
/// pointer, is a click on that card.
#[test]
fn a_press_on_a_card_that_appeared_under_the_pointer_invokes_it() {
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = scoot_or_skip("press-unmoved", 1) else {
        return;
    };
    let (x0, y0) = stack_origin();
    pointer(
        &session,
        &format!(
            r#"{{"type":"pointer_move","x":{},"y":{}}}"#,
            x0 + 180,
            y0 + 50
        ),
    );
    let (mut server, log) = spawn_popup(&session, &bus, "");
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    wait_serving(&mut client, &mut server, &log);
    watch_signals(&mut client);
    let id = notify(
        &mut client,
        &mut server,
        &log,
        "a",
        0,
        "Hello",
        "World",
        &["default", "Default"],
        &[],
        0,
        151,
    );
    wait_shown(&mut server, &log, "the card", || {
        session.scoot_screenshot(1).at(x0 + 180, y0) == ring()
    });
    // The entrance over, so the press is on a card at rest.
    std::thread::sleep(Duration::from_millis(500));
    for pressed in [true, false] {
        pointer(
            &session,
            &format!(r#"{{"type":"pointer_button","button":"left","pressed":{pressed}}}"#),
        );
    }
    let (mut closed, mut invoked) = (Vec::new(), Vec::new());
    let start = Instant::now();
    while invoked.is_empty() || closed.is_empty() {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "the press did not reach the card: {closed:?} {invoked:?}"
        );
        closed_and_invoked(&mut client, &mut closed, &mut invoked);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!((invoked, closed), (vec![id], vec![(id, 2)]));
    kill(server);
}

/// A card arriving while locked is not drawn, and its clock does not
/// start until after unlock: no pixels over the lock, no expiry through
/// it, then a normal show-and-expire once unlocked. A card already on
/// screen keeps expiring through the lock (reason 1 while covered).
#[test]
fn a_locked_arrival_waits_for_unlock() {
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = scoot_or_skip("lock", 1) else {
        return;
    };
    let (mut server, log) = spawn_popup(&session, &bus, "");
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    wait_serving(&mut client, &mut server, &log);
    watch_signals(&mut client);
    let (x0, y0) = stack_origin();
    // A 6 s card shows first: it is still alive when the lock lands
    // (locking takes a second or two), so its expiry proves cards on
    // screen keep expiring through a manual lock.
    let first = notify(
        &mut client,
        &mut server,
        &log,
        "a",
        0,
        "First",
        "Shown",
        &[],
        &[],
        6000,
        120,
    );
    wait_shown(&mut server, &log, "the first card", || {
        session.scoot_screenshot(1).at(x0 + 180, y0) == ring()
    });
    let locker = lockclient::Locker::start(&session.wayland_socket());
    let start = Instant::now();
    while !locker.is_locked() {
        assert!(start.elapsed() < Duration::from_secs(10), "never locked");
        std::thread::sleep(Duration::from_millis(20));
    }
    // The lock covers the corner the stack would take.
    let covered = |session: &Session| {
        let shot = session.scoot_screenshot(1);
        [(x0 + 180, y0 + 1), (x0 + 5, y0 + 30), (x0 + 300, y0 + 60)]
            .iter()
            .all(|&(x, y)| shot.at(x, y) == rgb(lockclient::COLOR))
    };
    let start = Instant::now();
    while !covered(&session) {
        assert!(start.elapsed() < Duration::from_secs(10), "never covered");
        std::thread::sleep(Duration::from_millis(50));
    }
    // The on-screen card keeps expiring through the manual lock: its
    // reason-1 close arrives while covered.
    let start = Instant::now();
    loop {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "no through-lock expiry for {first}"
        );
        let (events, _) = client.pump();
        let mut reason = None;
        for event in events {
            if let Event::Signal { member, body, .. } = event
                && member == "NotificationClosed"
            {
                let mut reader = Reader::le(&body);
                if reader.u32().unwrap() == first {
                    reason = Some(reader.u32().unwrap());
                }
            }
        }
        if let Some(reason) = reason {
            assert_eq!(reason, 1);
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    // A 2 s card arrives under the lock: nothing drawn, and no expiry
    // through a full timeout and more (its clock never started).
    let id = notify(
        &mut client,
        &mut server,
        &log,
        "a",
        0,
        "Hello",
        "World",
        &[],
        &[],
        2000,
        121,
    );
    std::thread::sleep(Duration::from_millis(500));
    assert!(covered(&session), "a card drawn over the lock");
    std::thread::sleep(Duration::from_millis(2500));
    assert!(
        covered(&session),
        "a card drawn over the lock after its timeout"
    );
    let (events, _) = client.pump();
    for event in events {
        if let Event::Signal { member, body, .. } = event {
            assert!(
                !(member == "NotificationClosed" && Reader::le(&body).u32().unwrap() == id),
                "a locked card expired unseen"
            );
        }
    }
    // Unlocked: the card shows, then expires normally (reason 1).
    drop(locker);
    wait_shown(&mut server, &log, "the card after unlock", || {
        session.scoot_screenshot(1).at(x0 + 180, y0) == ring()
    });
    let start = Instant::now();
    loop {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "no expiry after unlock"
        );
        let (events, _) = client.pump();
        let mut reason = None;
        for event in events {
            if let Event::Signal { member, body, .. } = event
                && member == "NotificationClosed"
            {
                let mut reader = Reader::le(&body);
                if reader.u32().unwrap() == id {
                    reason = Some(reader.u32().unwrap());
                }
            }
        }
        if let Some(reason) = reason {
            assert_eq!(reason, 1);
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    kill(server);
}

/// Unplugging an output moves the stack: the card survives on the
/// output that is left, and the daemon with it.
#[test]
fn unplugging_an_output_moves_the_stack() {
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = sway_or_skip("hotplug", 1) else {
        return;
    };
    let (mut server, log) = spawn_popup(&session, &bus, "");
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    wait_serving(&mut client, &mut server, &log);
    let shown_on = |session: &Session, name: &str| {
        let shot = session.screencopy(name);
        // Any card-colored pixel in the top-right: the ring or the fill.
        let (w, h) = (shot.width, shot.height);
        let mut found = false;
        let mut y = 12;
        while y < h.min(400) {
            let mut x = w.saturating_sub(392);
            while x < w {
                let at = shot.at(x, y);
                if at == ring() || at == rgb(SURFACE) {
                    found = true;
                    break;
                }
                x += 4;
            }
            if found {
                break;
            }
            y += 4;
        }
        found.then_some(())
    };
    let _ = notify(
        &mut client,
        &mut server,
        &log,
        "a",
        0,
        "Hello",
        "World",
        &[],
        &[],
        0,
        131,
    );
    let names: Vec<String> = session.swaymsg(&["-t", "get_outputs", "-r"]).pipe_outputs();
    assert!(!names.is_empty());
    wait_shown(&mut server, &log, "the card on sway", || {
        names.iter().any(|name| shown_on(&session, name).is_some())
    });
    // A second output, then unplug the first: the stack moves, nothing
    // is lost, and the daemon lives.
    session.swaymsg(&["create_output"]);
    let start = Instant::now();
    let pair = loop {
        let names: Vec<String> = session.swaymsg(&["-t", "get_outputs", "-r"]).pipe_outputs();
        if names.len() >= 2 {
            break names;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "no second output"
        );
        std::thread::sleep(Duration::from_millis(50));
    };
    session.swaymsg(&["output", &pair[0], "unplug"]);
    let left = pair[1].clone();
    wait_shown(
        &mut server,
        &log,
        "the card on the output that is left",
        || shown_on(&session, &left).is_some(),
    );
    assert!(
        server.try_wait().unwrap().is_none(),
        "the daemon died on hotplug"
    );
    kill(server);
}

/// The surface and buffers are gone when empty: the memfd mappings and
/// the fds the card cost return to the idle count.
#[test]
fn empty_holds_no_surface_or_buffers() {
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = scoot_or_skip("empty", 1) else {
        return;
    };
    let (mut server, log) = spawn_popup(&session, &bus, "");
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    wait_serving(&mut client, &mut server, &log);
    let pid = server.id();
    std::thread::sleep(Duration::from_secs(2));
    let idle_fds = test_support::open_fds(pid);
    assert_eq!(
        test_support::shm_mappings_named(pid, "scootnotify"),
        0,
        "an idle daemon maps no buffers"
    );
    let (x0, y0) = stack_origin();
    let id = notify(
        &mut client,
        &mut server,
        &log,
        "a",
        0,
        "Hello",
        "World",
        &[],
        &[],
        0,
        141,
    );
    wait_shown(&mut server, &log, "the card", || {
        session.scoot_screenshot(1).at(x0 + 180, y0) == ring()
    });
    assert!(
        test_support::shm_mappings_named(pid, "scootnotify") >= 1,
        "a shown card maps its buffers"
    );
    // Dismiss it through the bus (a right click's path): the stack
    // empties, and everything unmaps. The reply proves the close
    // landed (an unsent call would wait out the whole timeout below).
    let mut body = Writer::new();
    body.u32(id);
    client
        .call(
            BUS_NAME,
            OBJECT,
            INTERFACE,
            "CloseNotification",
            "u",
            &body.take_body().unwrap(),
            0,
            142,
        )
        .unwrap();
    let Event::Reply { .. } = until(&mut client, |event| {
        matches!(event, Event::Reply { token: 142, .. })
    }) else {
        unreachable!()
    };
    wait_shown(&mut server, &log, "the stack gone", || {
        session.scoot_screenshot(1).at(x0 + 180, y0 + 30) != rgb(SURFACE)
    });
    let start = Instant::now();
    while test_support::shm_mappings_named(pid, "scootnotify") != 0 {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "buffers never unmapped"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    // The bar feed arms its one-shot inotify watch when this test's first
    // Notify finds no bar (these tests run without one), after the idle
    // baseline above. +1 is that owed watch, not a leak: any further fd
    // (a leaked buffer or socket) still fails this assert.
    assert_eq!(
        test_support::open_fds(pid),
        idle_fds + 1,
        "the card's fds return to the idle count plus the one owed bar-feed watch"
    );
    kill(server);
}

/// What each of `pid`'s fds is, by its `/proc/PID/fd` link: `stdio` for
/// 0 to 2, else the link's kind (`socket`, `timerfd`, `inotify`, ...) or,
/// for a file, its name. Sorted, so a test compares whole sets.
fn fd_kinds(pid: u32) -> Vec<String> {
    let mut kinds: Vec<String> = std::fs::read_dir(format!("/proc/{pid}/fd"))
        .unwrap()
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let fd: i32 = entry.file_name().to_str()?.parse().ok()?;
            let link = std::fs::read_link(entry.path()).ok()?;
            Some(fd_kind(fd, &link.to_string_lossy()))
        })
        .collect();
    kinds.sort();
    kinds
}

/// One fd's kind, as [`fd_kinds`] names it, from its number and link.
fn fd_kind(fd: i32, link: &str) -> String {
    if fd <= 2 {
        String::from("stdio")
    } else if link.starts_with("socket:") {
        String::from("socket")
    } else if let Some(kind) = link.strip_prefix("anon_inode:") {
        kind.trim_matches(['[', ']']).to_owned()
    } else {
        Path::new(link).file_name().map_or_else(
            || link.to_owned(),
            |name| name.to_string_lossy().into_owned(),
        )
    }
}

/// The threads `pid` runs.
fn threads(pid: u32) -> usize {
    std::fs::read_dir(format!("/proc/{pid}/task"))
        .unwrap()
        .count()
}

/// The fds any child of this test process starts with, by kind: stdio set
/// up as `spawn_popup` sets it, plus whatever this process holds without
/// close-on-exec (a CI runner hands its test processes a lock file and a
/// pipe pair, say). Read from this process itself, not from a sampled
/// child: a child still starting up holds fds of its own (glibc's gconv
/// files mid-`setlocale`) that no child inherits.
fn inherited_fd_kinds() -> Vec<String> {
    // `spawn_popup` sets all three stdio fds, whatever this process holds
    // at 0 to 2.
    let mut kinds = vec![String::from("stdio"); 3];
    kinds.extend(
        test_support::inheritable_fds("self")
            .into_iter()
            .filter(|fd| *fd > 2)
            .filter_map(|fd| {
                let link = std::fs::read_link(format!("/proc/self/fd/{fd}")).ok()?;
                Some(fd_kind(fd, &link.to_string_lossy()))
            }),
    );
    kinds.sort();
    kinds
}

/// A fresh daemon under scoot holds nine fds and one thread: stdio, the
/// session bus, the control socket's lock, listener and spare, the
/// Wayland connection and the one scoot subscription (toasts and reduced
/// transparency). No timer, no worker pipes, no second scoot connection.
/// Whatever the test process hands every child on top is counted on both
/// sides.
#[test]
fn a_fresh_daemon_holds_nine_fds_and_one_thread() {
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = scoot_or_skip("fds", 1) else {
        return;
    };
    let (mut server, log) = spawn_popup(&session, &bus, "");
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    wait_serving(&mut client, &mut server, &log);
    std::thread::sleep(Duration::from_secs(1));
    let pid = server.id();
    let lock = format!("scootnotify-{}.lock", session.wayland_display);
    let mut want = inherited_fd_kinds();
    want.push(lock);
    want.extend(std::iter::repeat_n(String::from("socket"), 5));
    want.sort();
    assert_eq!(fd_kinds(pid), want, "the idle daemon's fds");
    assert_eq!(threads(pid), 1, "the idle daemon's threads");
    kill(server);
}

/// A card that owes an expiry adds the one timerfd while it shows; once
/// it closes and nothing is owed, the timer is closed again. The expiry
/// is long so a slow screenshot poll cannot outlive it; the close is a
/// `CloseNotification`.
#[test]
fn the_expiry_timer_lives_only_while_a_card_owes_it() {
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = scoot_or_skip("timerfd", 1) else {
        return;
    };
    let (mut server, log) = spawn_popup(&session, &bus, "");
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    wait_serving(&mut client, &mut server, &log);
    let pid = server.id();
    let count = |kind: &str| fd_kinds(pid).iter().filter(|k| *k == kind).count();
    assert_eq!(count("timerfd"), 0, "an idle daemon holds no timer");
    let (x0, y0) = stack_origin();
    let id = notify(
        &mut client,
        &mut server,
        &log,
        "a",
        0,
        "Hello",
        "World",
        &[],
        &[],
        10_000,
        151,
    );
    wait_shown(&mut server, &log, "the card", || {
        session.scoot_screenshot(1).at(x0 + 180, y0) == ring()
    });
    assert_eq!(
        count("timerfd"),
        1,
        "a card that will expire arms one timer"
    );
    assert_eq!(threads(pid), 1, "a card starts no thread");
    let mut body = Writer::new();
    body.u32(id);
    client
        .call(
            BUS_NAME,
            OBJECT,
            INTERFACE,
            "CloseNotification",
            "u",
            &body.take_body().unwrap(),
            0,
            152,
        )
        .unwrap();
    let Event::Reply { .. } = until(&mut client, |event| {
        matches!(event, Event::Reply { token: 152, .. })
    }) else {
        unreachable!()
    };
    let start = Instant::now();
    while count("timerfd") != 0 {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "the timer outlived the card"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    kill(server);
}

/// scoot's reduced transparency reaches the cards through the daemon's
/// one scoot subscription: with a half-opaque look, a card's fill is the
/// look's surface exactly while scoot asks for it, and blends with the
/// desktop again once a reload turns it off.
#[test]
fn scoots_reduced_transparency_turns_a_translucent_card_opaque_and_back() {
    let Some(bus) = bus_or_skip() else { return };
    let reduced = "[accessibility]\nreduce-transparency = true\n";
    let Some(session) =
        Session::scoot_requiring(&notify_bin(), "reduce", 1, reduced, REQUIRE_SCOOT)
    else {
        eprintln!("skipped: no scoot binary (set {REQUIRE_SCOOT}=1 to fail)");
        return;
    };
    let look_dir = session.scratch.state_home().join("scoot").join("look");
    std::fs::create_dir_all(&look_dir).unwrap();
    std::fs::write(look_dir.join("notify.toml"), "opacity = 0.5\n").unwrap();
    let (mut server, log) = spawn_popup(&session, &bus, "");
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    wait_serving(&mut client, &mut server, &log);
    let (x0, y0) = stack_origin();
    // Inside the card's right-hand padding, clear of text and ring.
    let (x, y) = (x0 + 352, y0 + 30);
    let desktop = session.scoot_screenshot(1).at(x, y);
    assert_ne!(
        desktop,
        rgb(SURFACE),
        "the desktop must differ from the card for a blend to show"
    );
    let _ = notify(
        &mut client,
        &mut server,
        &log,
        "a",
        0,
        "Hello",
        "World",
        &[],
        &[],
        0,
        171,
    );
    wait_shown(&mut server, &log, "the card, opaque", || {
        session.scoot_screenshot(1).at(x, y) == rgb(SURFACE)
    });
    std::fs::write(session.scratch.0.join("config.toml"), "").unwrap();
    let reply = session.scoot_ipc(r#"{"type":"reload"}"#);
    assert_eq!(reply["type"], "reloaded", "{reply}");
    wait_shown(&mut server, &log, "the card, translucent again", || {
        let now = session.scoot_screenshot(1).at(x, y);
        now != rgb(SURFACE) && now != desktop
    });
    kill(server);
}

/// No cards, no wakeups: the timerfd disarms and the loop sleeps on
/// its fds alone.
#[test]
fn no_cards_means_no_wakeups() {
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = scoot_or_skip("idle", 1) else {
        return;
    };
    let (mut server, log) = spawn_popup(&session, &bus, "");
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    wait_serving(&mut client, &mut server, &log);
    // Settled past startup before sampling wakeups.
    std::thread::sleep(Duration::from_secs(2));
    let pid = server.id();
    let before = test_support::wakeups(pid);
    std::thread::sleep(Duration::from_secs(10));
    assert_eq!(
        test_support::wakeups(pid),
        before,
        "an idle daemon wakes for nothing"
    );
    kill(server);
}

/// Sway's output names from `get_outputs -r`.
trait PipeOutputs {
    fn pipe_outputs(&self) -> Vec<String>;
}

impl PipeOutputs for String {
    fn pipe_outputs(&self) -> Vec<String> {
        let outputs: serde_json::Value = serde_json::from_str(self).expect("outputs JSON");
        outputs
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .filter_map(|output| output["name"].as_str().map(str::to_owned))
            .collect()
    }
}

/// Every timerfd `pid` holds, as its time left (zero: disarmed).
fn timers_left(pid: u32) -> Vec<Duration> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(format!("/proc/{pid}/fd"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let Ok(target) = std::fs::read_link(entry.path()) else {
            continue;
        };
        if target.to_string_lossy() != "anon_inode:[timerfd]" {
            continue;
        }
        let info = std::fs::read_to_string(format!(
            "/proc/{pid}/fdinfo/{}",
            entry.file_name().to_string_lossy()
        ))
        .unwrap_or_default();
        // "it_value: (secs, nanos)"
        let Some(value) = info
            .lines()
            .find_map(|line| line.trim().strip_prefix("it_value:"))
        else {
            continue;
        };
        let numbers: Vec<u64> = value
            .trim()
            .trim_matches(|c| c == '(' || c == ')')
            .split(',')
            .filter_map(|n| n.trim().parse().ok())
            .collect();
        if let [secs, nanos] = numbers[..] {
            out.push(Duration::new(secs, nanos as u32));
        }
    }
    out
}

/// A card left on screen with a relative label ("now") owes exactly one
/// wake: the turn to "1m", about a minute out, and no expiry (it never
/// expires). Once it closes, the timer disarms: no card, no wake.
#[test]
fn a_shown_card_arms_only_its_relabel_and_closing_it_disarms() {
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = scoot_or_skip("relabel", 1) else {
        return;
    };
    let (mut server, log) = spawn_popup(&session, &bus, "");
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    wait_serving(&mut client, &mut server, &log);
    let pid = server.id();
    assert!(
        timers_left(pid).iter().all(Duration::is_zero),
        "no card, no timer: {:?}",
        timers_left(pid)
    );
    let (x0, y0) = stack_origin();
    let id = notify(
        &mut client,
        &mut server,
        &log,
        "a",
        0,
        "Hello",
        "World",
        &[],
        &[],
        0,
        161,
    );
    wait_shown(&mut server, &log, "the card", || {
        session.scoot_screenshot(1).at(x0 + 180, y0) == ring()
    });
    let armed: Vec<Duration> = timers_left(pid)
        .into_iter()
        .filter(|left| !left.is_zero())
        .collect();
    assert_eq!(armed.len(), 1, "one timer armed: {armed:?}");
    assert!(
        armed[0] > Duration::from_secs(50) && armed[0] <= Duration::from_millis(60_200),
        "the relabel at the minute, not an expiry: {:?}",
        armed[0]
    );
    let mut body = Writer::new();
    body.u32(id);
    client
        .call(
            BUS_NAME,
            OBJECT,
            INTERFACE,
            "CloseNotification",
            "u",
            &body.take_body().unwrap(),
            0,
            162,
        )
        .unwrap();
    let Event::Reply { .. } = until(&mut client, |event| {
        matches!(event, Event::Reply { token: 162, .. })
    }) else {
        unreachable!()
    };
    let start = Instant::now();
    while !timers_left(pid).iter().all(Duration::is_zero) {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "the timer stays armed with no card: {:?}",
            timers_left(pid)
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    kill(server);
}

/// A version-1 TZif file for a fixed `offset` (seconds east of UTC): no
/// transitions, one type named "ZZZ".
fn fixed_zone(offset: i32) -> Vec<u8> {
    let mut file = b"TZif\0".to_vec();
    file.resize(20, 0);
    for count in [0u32, 0, 0, 0, 1, 4] {
        file.extend_from_slice(&count.to_be_bytes());
    }
    file.extend_from_slice(&offset.to_be_bytes());
    file.extend_from_slice(&[0, 0]);
    file.extend_from_slice(b"ZZZ\0");
    file
}

/// How many pixels of the first card's area differ between two shots.
fn card_pixels_differing(a: &test_support::Shot, b: &test_support::Shot) -> usize {
    let (x0, y0) = stack_origin();
    let mut differing = 0;
    for y in y0..y0 + 90 {
        for x in x0..x0 + 400 {
            if a.at(x, y) != b.at(x, y) {
                differing += 1;
            }
        }
    }
    differing
}

/// Lays out only for a reason: bus calls that change no card leave the
/// stack as it was (a flood the rate limit refuses costs no layout), and
/// a wake from anything else lays it out again. The zone file is the
/// witness: an absolute time label reads it at each layout, so a zone
/// moved under a card shows only once a layout runs.
#[test]
fn bus_calls_that_change_nothing_skip_the_layout_and_another_wake_lays_out() {
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = scoot_or_skip("gate", 1) else {
        return;
    };
    // Not in the runtime dir: the bar feed watches that for the bar's
    // socket, and a file landing there is a wake of its own.
    let zones = session.scratch.0.join("zones");
    std::fs::create_dir_all(&zones).unwrap();
    let zone = zones.join("zone");
    std::fs::write(&zone, fixed_zone(0)).unwrap();
    let mut tz = std::ffi::OsString::from(":");
    tz.push(&zone);
    let (mut server, log) = spawn_popup_env(
        &session,
        &bus,
        "time_style = \"absolute\"\n",
        &[("TZ", tz.as_os_str())],
    );
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    wait_serving(&mut client, &mut server, &log);
    let (x0, y0) = stack_origin();
    notify(
        &mut client,
        &mut server,
        &log,
        "a",
        0,
        "Zone",
        "watch the time",
        &[],
        &[],
        0,
        171,
    );
    wait_shown(&mut server, &log, "the card", || {
        session.scoot_screenshot(1).at(x0 + 180, y0) == ring()
    });
    // Settled: the entrance is over and the frame is stable.
    let start = Instant::now();
    let mut before = session.scoot_screenshot(1);
    loop {
        std::thread::sleep(Duration::from_millis(200));
        let now = session.scoot_screenshot(1);
        if card_pixels_differing(&before, &now) == 0 {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "the card never settled"
        );
        before = now;
    }
    // The zone moves five and a half hours east: a new file, a new inode.
    let next = zones.join("zone.next");
    std::fs::write(&next, fixed_zone(5 * 3600 + 1800)).unwrap();
    std::fs::rename(&next, &zone).unwrap();
    // Bus calls that change no card: answered, and the stack not laid out.
    for token in 0..20u64 {
        client
            .call(
                BUS_NAME,
                OBJECT,
                INTERFACE,
                "GetServerInformation",
                "",
                &[],
                0,
                9000 + token,
            )
            .unwrap();
        let _ = until(
            &mut client,
            |event| matches!(event, Event::Reply { token: t, .. } if *t == 9000 + token),
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        card_pixels_differing(&before, &session.scoot_screenshot(1)),
        0,
        "a bus call that changed no card laid the stack out"
    );
    // A wake on the control socket (a `list`, which changes nothing
    // either) is not the bus's: that turn lays out, and the label moves.
    let output = Command::new(notify_bin())
        .args(["msg", "list"])
        .env("XDG_RUNTIME_DIR", &session.scratch.0)
        .env("WAYLAND_DISPLAY", &session.wayland_display)
        .env("HOME", &session.scratch.0)
        .stdin(Stdio::null())
        .output()
        .expect("the msg binary runs");
    assert!(output.status.success(), "list answers: {output:?}");
    let start = Instant::now();
    while card_pixels_differing(&before, &session.scoot_screenshot(1)) == 0 {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "a control wake never laid the stack out (the label kept the old zone)"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    kill(server);
}
