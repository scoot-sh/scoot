//! Motion against a real compositor: a look that opts in animates a card
//! in, restacks the cards beside one that closes, lands on exactly the
//! pixels the static look draws, and then asks for nothing: no frame
//! callback and no wakeup while the stack sits there.
//!
//! Needs `dbus-daemon` on `PATH` and a `scoot` binary beside the test
//! binary, like `popups.rs`; without either the tests skip, saying so,
//! unless `SCOOTNOTIFY_REQUIRE_SCOOT` (or `SCOOTNOTIFY_REQUIRE_DBUS_DAEMON`)
//! is set (CI sets them).
//!
//! The animation's own frames are not asserted from screenshots (a shot
//! lands at a time the test does not control); the settled pixels and the
//! frame requests on the Wayland wire are, and the frames themselves are
//! pinned by goldens in the repaint's unit tests.

#[path = "support/mod.rs"]
mod support;

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use scoot_dbus::conn::{self, Conn, Event};
use scoot_dbus::proto::{Reader, Writer};
use scoot_dbus::testdaemon::{Daemon, until};
use scootui::test_support::{self, Session, rgb};

const BUS_NAME: &str = "org.freedesktop.Notifications";
const OBJECT: &str = "/org/freedesktop/Notifications";
const INTERFACE: &str = "org.freedesktop.Notifications";
const NOTIFY_SIG: &str = "susssasa{sv}i";
const REQUIRE_SCOOT: &str = "SCOOTNOTIFY_REQUIRE_SCOOT";
const REQUIRE_BUS: &str = "SCOOTNOTIFY_REQUIRE_DBUS_DAEMON";

/// The headless compositor width: the stack anchors top-right of this.
const WIDTH: u32 = 1600;
const FOREGROUND: &str = "#cdd6f4";
const SURFACE: &str = "#1e1e2e";

/// The look every test here runs under: a spring over 300 ms, cards
/// sliding in from the right edge and fading out.
/// No app-color wash, so a settled card's fill is the surface itself (the
/// wash is pinned by the repaint's unit tests).
const MOTION_LOOK: &str = "motion = \"spring\"\nmotion-duration-ms = 300\nmotion-bounce = 0.5\n[card]\nenter = \"slide\"\nexit = \"fade\"\napp-accent = false\n";

/// The card ring: the state ladder's hairline (the foreground at 26/255)
/// over the default surface.
fn ring() -> [u8; 3] {
    let surface = scootui::color::Color::parse(SURFACE).unwrap();
    let foreground = scootui::color::Color::parse(FOREGROUND).unwrap();
    let c = surface.mix(foreground, scootui::theme::StateColors::HAIRLINE);
    [c.r, c.g, c.b]
}

fn stack_origin() -> (u32, u32) {
    (WIDTH - 400 - 12, 12)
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
    let bin = PathBuf::from(env!("CARGO_BIN_EXE_scootnotify"));
    let session = Session::scoot_requiring(&bin, tag, 1, "", REQUIRE_SCOOT);
    if session.is_none() {
        eprintln!("skipped: no scoot binary (set {REQUIRE_SCOOT}=1 to fail)");
    }
    session
}

/// Starts the daemon under `look` (a `notify.toml` look fragment) with
/// the Wayland wire log on, so the frame requests can be counted.
fn spawn_popup(session: &Session, bus: &Daemon, look: &str) -> (Child, PathBuf) {
    // The list of five every motion here was written against (the deck
    // and its fan-out are pinned in the repaint's tests).
    spawn_popup_with(session, bus, look, "stack = \"list\"\nmax_visible = 5\n")
}

/// [`spawn_popup`] under the config `config`.
fn spawn_popup_with(session: &Session, bus: &Daemon, look: &str, config: &str) -> (Child, PathBuf) {
    let look_dir = session.scratch.state_home().join("scoot").join("look");
    std::fs::create_dir_all(&look_dir).unwrap();
    std::fs::write(look_dir.join("notify.toml"), look).unwrap();
    let config_path = session
        .scratch
        .0
        .join("config")
        .join("scoot")
        .join("notify.toml");
    std::fs::create_dir_all(config_path.parent().unwrap()).unwrap();
    std::fs::write(&config_path, config).unwrap();
    let log = session.scratch.0.join("scootnotify.log");
    let log_file = std::fs::File::create(&log).expect("the daemon log creates");
    let child = Command::new(env!("CARGO_BIN_EXE_scootnotify"))
        .arg("daemon")
        .arg("--config")
        .arg(&config_path)
        .arg("--font")
        .arg(session.scratch.font())
        .env("WAYLAND_DEBUG", "1")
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
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(log_file)
        .spawn()
        .expect("the popup binary starts");
    (child, log)
}

/// How many `wl_surface.frame` requests the daemon has made so far.
fn frame_requests(log: &Path) -> usize {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .filter(|line| line.contains("-> wl_surface@") && line.contains(".frame("))
        .count()
}

fn notify(client: &mut Conn, server: &mut Child, log: &Path, summary: &str, token: u64) -> u32 {
    // Never expires: the card stays until the test closes it.
    notify_for(client, server, log, summary, token, 0)
}

/// [`notify`], expiring after `expire` ms (`0`: never), with a `default`
/// action.
fn notify_for(
    client: &mut Conn,
    server: &mut Child,
    log: &Path,
    summary: &str,
    token: u64,
    expire: i32,
) -> u32 {
    let mut out = Writer::new();
    out.str("a");
    out.u32(0);
    out.str("");
    out.str(summary);
    out.str("World");
    let cookie = out.open_array(4).unwrap();
    if expire != 0 {
        out.str("default");
        out.str("Default");
    }
    out.close_array(cookie);
    let hints = out.open_array(8).unwrap();
    out.close_array(hints);
    out.i32(expire);
    let body = out.take_body().unwrap();
    client
        .call(
            BUS_NAME, OBJECT, INTERFACE, "Notify", NOTIFY_SIG, &body, 0, token,
        )
        .expect("the call queues");
    let start = Instant::now();
    loop {
        if start.elapsed() >= Duration::from_secs(10) {
            let err = std::fs::read_to_string(log).unwrap_or_default();
            let fate = server.try_wait().expect("the server reaps");
            panic!("Notify {token} unanswered ({fate:?}): {err}");
        }
        let (events, _) = client.pump();
        for event in events {
            if let Event::Reply {
                token: got, body, ..
            } = event
                && got == token
            {
                return Reader::le(&body).u32().unwrap();
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn close(client: &mut Conn, id: u32, token: u64) {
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
            token,
        )
        .unwrap();
    let Event::Reply { .. } = until(
        client,
        |event| matches!(event, Event::Reply { token: got, .. } if *got == token),
    ) else {
        unreachable!()
    };
}

fn wait_until(server: &mut Child, log: &Path, what: &str, mut check: impl FnMut() -> bool) {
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
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The first row of every run of the ring color down column `x`.
fn ring_runs(session: &Session, x: u32) -> Vec<u32> {
    let shot = session.scoot_screenshot(1);
    let mut runs = Vec::new();
    let mut inside = false;
    for y in 0..shot.height {
        let ring = shot.at(x, y) == ring();
        if ring && !inside {
            runs.push(y);
        }
        inside = ring;
    }
    runs
}

fn kill(mut child: Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// A card slides in, lands on the static pixels, and then the daemon
/// asks for no more frames and wakes for nothing: motion costs what it
/// moves and not a frame more.
#[test]
fn a_card_slides_in_lands_and_then_the_stack_is_idle() {
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = scoot_or_skip("motion-idle") else {
        return;
    };
    let (mut server, log) = spawn_popup(&session, &bus, MOTION_LOOK);
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    support::wait_serving(&mut client, &mut server, support::LogSource::File(&log));
    let (x0, y0) = stack_origin();
    let frames_before = frame_requests(&log);
    let _ = notify(&mut client, &mut server, &log, "Hello", 301);
    // Landed: exactly where the static look puts it.
    wait_until(&mut server, &log, "the card landed", || {
        let shot = session.scoot_screenshot(1);
        shot.at(x0 + 180, y0) == ring() && shot.at(x0 + 5, y0 + 30) == rgb(SURFACE)
    });
    // Let the last animated frame (and any late callback) drain.
    std::thread::sleep(Duration::from_millis(1_000));
    let animated = frame_requests(&log) - frames_before;
    eprintln!("frame requests while a 300 ms slide ran: {animated}");
    assert!(animated >= 2, "a 300 ms slide asks for frames: {animated}");
    assert!(
        animated <= 60,
        "one callback outstanding at a time: {animated}"
    );
    // At rest: no more frames, no more wakeups, however long it sits.
    let pid = server.id();
    let (frames, wakeups) = (frame_requests(&log), test_support::wakeups(pid));
    std::thread::sleep(Duration::from_secs(5));
    assert_eq!(
        frame_requests(&log),
        frames,
        "a settled stack asks for no frames"
    );
    assert_eq!(
        test_support::wakeups(pid),
        wakeups,
        "a settled stack wakes for nothing"
    );
    kill(server);
}

/// Closing the newest of two cards: the older settles up into its place
/// and the stack ends up exactly the static one-card stack.
#[test]
fn closing_a_card_restacks_the_one_beside_it() {
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = scoot_or_skip("motion-restack") else {
        return;
    };
    let (mut server, log) = spawn_popup(&session, &bus, MOTION_LOOK);
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    support::wait_serving(&mut client, &mut server, support::LogSource::File(&log));
    let (x0, y0) = stack_origin();
    let column = x0 + 180;
    let _ = notify(&mut client, &mut server, &log, "First", 311);
    wait_until(&mut server, &log, "the first card", || {
        session.scoot_screenshot(1).at(column, y0) == ring()
    });
    let newest = notify(&mut client, &mut server, &log, "Second", 312);
    // Two cards at rest: four runs down the column (a top and a bottom
    // edge each).
    wait_until(&mut server, &log, "two cards at rest", || {
        std::thread::sleep(Duration::from_millis(400));
        ring_runs(&session, column).len() == 4
    });
    close(&mut client, newest, 313);
    // The first card is now alone at the top: two runs, the first at
    // the stack's top edge.
    wait_until(&mut server, &log, "the survivor settled at the top", || {
        let rings = ring_runs(&session, column);
        rings.len() == 2 && rings[0] == y0
    });
    std::thread::sleep(Duration::from_millis(800));
    let frames = frame_requests(&log);
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(frame_requests(&log), frames, "idle again after the restack");
    kill(server);
}

/// Twenty arrivals in a burst: the daemon keeps up, shows the newest
/// five, lands on the static stack and goes idle.
#[test]
fn a_burst_of_arrivals_lands_and_goes_idle() {
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = scoot_or_skip("motion-burst") else {
        return;
    };
    let (mut server, log) = spawn_popup(&session, &bus, MOTION_LOOK);
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    support::wait_serving(&mut client, &mut server, support::LogSource::File(&log));
    let (x0, _) = stack_origin();
    for n in 0..20u64 {
        let _ = notify(&mut client, &mut server, &log, &format!("n{n}"), 400 + n);
    }
    // Five cards (the default `max_visible`) at rest: ten rings.
    wait_until(&mut server, &log, "five cards at rest", || {
        std::thread::sleep(Duration::from_millis(500));
        ring_runs(&session, x0 + 180).len() == 10
    });
    std::thread::sleep(Duration::from_millis(1_000));
    let frames = frame_requests(&log);
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(frame_requests(&log), frames, "idle after the burst");
    assert!(server.try_wait().unwrap().is_none(), "the daemon survived");
    kill(server);
}

/// The last card closing: it fades out, the surface goes away with its
/// buffers, and nothing keeps asking for frames.
#[test]
fn the_last_card_fades_out_and_the_surface_goes_away() {
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = scoot_or_skip("motion-last") else {
        return;
    };
    let (mut server, log) = spawn_popup(&session, &bus, MOTION_LOOK);
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    support::wait_serving(&mut client, &mut server, support::LogSource::File(&log));
    let (x0, y0) = stack_origin();
    let pid = server.id();
    let id = notify(&mut client, &mut server, &log, "Only", 321);
    wait_until(&mut server, &log, "the card landed", || {
        session.scoot_screenshot(1).at(x0 + 180, y0) == ring()
    });
    std::thread::sleep(Duration::from_millis(600));
    assert!(test_support::shm_mappings_named(pid, "scootnotify") >= 1);
    close(&mut client, id, 322);
    wait_until(&mut server, &log, "the stack gone", || {
        session.scoot_screenshot(1).at(x0 + 180, y0) != ring()
    });
    wait_until(&mut server, &log, "the buffers unmapped", || {
        test_support::shm_mappings_named(pid, "scootnotify") == 0
    });
    let frames = frame_requests(&log);
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(frame_requests(&log), frames, "no frames with no cards");
    kill(server);
}

/// The cards' spans (top, bottom) down column `x`: the runs of ring rows
/// far enough apart to be a card (not the pill below or above them).
fn card_spans(session: &Session, x: u32) -> Vec<(u32, u32)> {
    let runs = ring_runs(session, x);
    let mut spans = Vec::new();
    let mut rows = runs.iter().copied();
    let mut top = rows.next();
    for row in rows {
        match top {
            Some(from) if row - from > 60 => {
                spans.push((from, row));
                top = None;
            }
            // Too near for a card's two edges: this one starts the next.
            _ => top = Some(row),
        }
    }
    spans
}

fn pointer(session: &Session, request: &str) {
    let reply = session.scoot_ipc(request);
    assert_eq!(reply["type"], "ok", "{request}: {reply}");
}

fn move_to(session: &Session, x: u32, y: u32) {
    pointer(
        session,
        &format!(r#"{{"type":"pointer_move","x":{x},"y":{y}}}"#),
    );
}

/// A press and release where the pointer is, with no motion.
fn press(session: &Session, button: &str) {
    for pressed in [true, false] {
        pointer(
            session,
            &format!(r#"{{"type":"pointer_button","button":"{button}","pressed":{pressed}}}"#),
        );
    }
}

/// Collects `NotificationClosed` (id, reason) and `ActionInvoked` (id) for
/// `during`.
fn signals(
    client: &mut Conn,
    during: Duration,
    closed: &mut Vec<(u32, u32)>,
    invoked: &mut Vec<u32>,
) {
    let start = Instant::now();
    loop {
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
        if start.elapsed() >= during {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// How often the compositor has taken the pointer off the daemon's surface.
fn pointer_leaves(log: &Path) -> usize {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .filter(|line| line.contains("<- wl_pointer@") && line.contains(".leave,"))
        .count()
}

/// The cards' time in the hover tests: long enough for a loaded machine to
/// show them and put the pointer on one before the first runs out.
const HELD_MS: u64 = 8_000;

/// [`signals`] until `done` says so, or for ten seconds.
fn signals_until(
    client: &mut Conn,
    closed: &mut Vec<(u32, u32)>,
    invoked: &mut Vec<u32>,
    done: impl Fn(&[(u32, u32)], &[u32]) -> bool,
) {
    let start = Instant::now();
    while !done(closed, invoked) && start.elapsed() < Duration::from_secs(10) {
        signals(client, Duration::from_millis(50), closed, invoked);
    }
}

/// The cards' spans once two looks a moment apart agree: the slides are done.
fn resting_spans(session: &Session, x: u32) -> Vec<(u32, u32)> {
    let start = Instant::now();
    let mut before = card_spans(session, x);
    loop {
        std::thread::sleep(Duration::from_millis(300));
        let spans = card_spans(session, x);
        if (spans == before && !spans.is_empty()) || start.elapsed() > Duration::from_secs(10) {
            return spans;
        }
        before = spans;
    }
}

/// Which card of a hovered stack is dismissed under the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Card {
    /// The one at the anchored end: the others slide into its place.
    Near,
    /// The one at the far end: the stack shrinks out from under the pointer.
    Far,
}

/// Hovers a stack of three expiring cards, dismisses one with the pointer
/// still on it, and waits past their time: the others stay. Then the pointer
/// leaves and they expire.
fn a_dismissal_keeps_the_stack_hovered(
    tag: &str,
    anchor: &str,
    stack: &str,
    look: &str,
    card: Card,
) {
    let Some(bus) = bus_or_skip() else { return };
    let Some(session) = scoot_or_skip(tag) else {
        return;
    };
    let config = format!("anchor = \"{anchor}\"\nstack = \"{stack}\"\nmax_visible = 5\n");
    let (mut server, log) = spawn_popup_with(&session, &bus, look, &config);
    let mut client = conn::connect(&bus.path()).expect("the bus accepts");
    support::wait_serving(&mut client, &mut server, support::LogSource::File(&log));
    watch_signals(&mut client);
    let (x0, _) = stack_origin();
    let column = x0 + 180;
    let bottom = anchor.starts_with("bottom");
    let mut ids = Vec::new();
    for (n, summary) in ["One", "Two", "Three"].into_iter().enumerate() {
        let token = 500 + n as u64;
        ids.push(notify_for(
            &mut client,
            &mut server,
            &log,
            summary,
            token,
            HELD_MS as i32,
        ));
    }
    // When every card has had its whole time, hovered or not.
    let spent = Instant::now() + Duration::from_millis(HELD_MS + 1_500);
    // The middle of the card at the anchored end, wherever the pill sits.
    let spans = resting_spans(&session, column);
    let (top, end) = if bottom {
        *spans.last().unwrap_or_else(|| panic!("{tag}: no card"))
    } else {
        spans[0]
    };
    let near = (top + end) / 2;
    // A real motion onto the card at the anchored end.
    move_to(&session, column, near);
    std::thread::sleep(Duration::from_millis(700));
    let left = pointer_leaves(&log);
    if card == Card::Far {
        let spans = resting_spans(&session, column);
        assert_eq!(spans.len(), 3, "three cards in full: {spans:?}");
        let (top, end) = if bottom { spans[0] } else { spans[2] };
        move_to(&session, column, (top + end) / 2);
        std::thread::sleep(Duration::from_millis(200));
    }

    press(&session, "right");

    let (mut closed, mut invoked) = (Vec::new(), Vec::new());
    signals_until(&mut client, &mut closed, &mut invoked, |closed, _| {
        !closed.is_empty()
    });
    signals(
        &mut client,
        spent.saturating_duration_since(Instant::now()),
        &mut closed,
        &mut invoked,
    );
    assert_eq!(
        closed.iter().map(|&(_, reason)| reason).collect::<Vec<_>>(),
        [2],
        "{tag}: the dismissed card closed and no other expired: {closed:?} of {ids:?}"
    );

    // Still the user's stack: a motion onto a card that is left, and a
    // press, take that card, wherever a held surface draws it.
    let spans = resting_spans(&session, column);
    assert!(!spans.is_empty(), "{tag}: cards are left");
    let (top, end) = if bottom {
        *spans.last().expect("a card")
    } else {
        spans[0]
    };
    move_to(&session, column, (top + end) / 2);
    std::thread::sleep(Duration::from_millis(300));
    press(&session, "left");
    signals_until(&mut client, &mut closed, &mut invoked, |_, invoked| {
        !invoked.is_empty()
    });
    assert_eq!(
        invoked.len(),
        1,
        "{tag}: the press reached a card: {closed:?}"
    );

    assert_eq!(
        pointer_leaves(&log),
        left,
        "{tag}: the stack lost the pointer"
    );

    // And the pointer gone, the last one expires.
    move_to(&session, 200, 500);
    signals_until(&mut client, &mut closed, &mut invoked, |closed, _| {
        closed.len() == 3
    });
    assert_eq!(closed.len(), 3, "{tag}: nothing stays paused: {closed:?}");
    assert!(
        pointer_leaves(&log) > left,
        "{tag}: the leave is in the log"
    );
    kill(server);
}

/// One test per anchor, stack and card: each waits out the cards' time.
macro_rules! hovered {
    ($($(#[$note:meta])* $name:ident: $tag:literal, $anchor:literal, $stack:literal, $look:expr, $card:ident;)*) => {$(
        $(#[$note])*
        #[test]
        fn $name() {
            a_dismissal_keeps_the_stack_hovered($tag, $anchor, $stack, $look, Card::$card);
        }
    )*};
}

hovered! {
    a_hovered_top_list_stays_hovered_through_a_dismissal:
        "tl-near", "top-right", "list", MOTION_LOOK, Near;
    a_hovered_top_list_stays_hovered_when_it_shrinks_from_under_the_pointer:
        "tl-far", "top-right", "list", MOTION_LOOK, Far;
    a_hovered_bottom_list_stays_hovered_through_a_dismissal:
        "bl-near", "bottom-right", "list", MOTION_LOOK, Near;
    a_hovered_bottom_list_stays_hovered_when_it_shrinks_from_under_the_pointer:
        "bl-far", "bottom-right", "list", MOTION_LOOK, Far;
    /// Without motion the held surface is painted by the same path.
    a_hovered_bottom_list_without_motion_stays_hovered_when_it_shrinks:
        "bl-still", "bottom-right", "list", "", Far;
    a_hovered_top_deck_stays_hovered_through_a_dismissal:
        "td-near", "top-right", "deck", MOTION_LOOK, Near;
    a_hovered_bottom_deck_stays_hovered_through_a_dismissal:
        "bd-near", "bottom-right", "deck", MOTION_LOOK, Near;
}

/// Subscribes `client` to the server's signals, waiting until the rule is
/// installed.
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
            scoot_dbus::proto::flag::NO_REPLY_EXPECTED,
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
