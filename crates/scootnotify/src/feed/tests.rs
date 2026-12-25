//! The feed's contract: the exact payload shape, change-only pushes,
//! the owed watch, and the once-per-run guidance.

use std::io::{BufRead, BufReader, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixListener;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::bus::hints::{Hints, Urgency};
use crate::bus::notify::Incoming;
use crate::config::Config;
use crate::model::dnd::Dnd;
use crate::model::store::{IdFile, Store};

use super::{
    BellSpot, Dialed, Feed, MODULE_ID, Outcome, Receipt, Redial, State, TEST_DEADLINE, parse_reply,
    payload, scan_names, set_line,
};

fn now() -> Instant {
    Instant::now()
}

fn incoming(sender: &str, app: &str) -> Incoming {
    Incoming {
        app_name: app.to_owned(),
        replaces_id: 0,
        app_icon: String::new(),
        summary: "s".to_owned(),
        body: "b".to_owned(),
        actions: Vec::new(),
        hints: Hints::default(),
        expire_timeout: -1,
        sender: sender.to_owned(),
    }
}

fn urgent(sender: &str, app: &str) -> Incoming {
    let mut in_ = incoming(sender, app);
    in_.hints.urgency = Urgency::Critical;
    in_
}

fn store() -> Store {
    Store::new(Config::default(), IdFile::open(None))
}

fn shown(store: &mut Store, sender: &str, app: &str) -> u32 {
    let start = now();
    let (arrival, _) = store.notify(incoming(sender, app), start, 0);
    let crate::model::store::Arrival::Shown { id, .. } = arrival else {
        panic!("a fresh card shows");
    };
    store.presented(id, start, 0);
    id
}

fn state(dnd: Dnd, unread: usize, critical: bool) -> State {
    State {
        dnd,
        unread,
        critical,
        latest_hue: None,
        receipt: None,
    }
}

fn get<'v>(value: &'v serde_json::Value, key: &str) -> &'v serde_json::Value {
    value
        .get(key)
        .unwrap_or_else(|| panic!("payload has `{key}`: {value}"))
}

#[test]
fn idle_payload_is_just_text() {
    let value = payload(state(Dnd::Off, 0, false), "", "");
    assert_eq!(
        value,
        serde_json::json!({"text": "", "count": 0, "dnd": false})
    );
}

#[test]
fn unread_payload_names_normal_and_counts() {
    let value = payload(state(Dnd::Off, 3, false), "", "");
    assert_eq!(get(&value, "text"), &serde_json::json!("3"));
    assert_eq!(get(&value, "class"), &serde_json::json!("normal"));
    assert_eq!(
        get(&value, "tooltip"),
        &serde_json::json!("3 notifications -- click to hold them with do-not-disturb")
    );
    assert!(
        value.get("icon").is_none(),
        "no icon key when empty: {value}"
    );
}

#[test]
fn critical_unread_is_urgent() {
    let value = payload(state(Dnd::Off, 1, true), "", "");
    assert_eq!(get(&value, "class"), &serde_json::json!("urgent"));
    assert_eq!(get(&value, "text"), &serde_json::json!("1"));
}

#[test]
fn dnd_payload_mutes_with_count() {
    let value = payload(state(Dnd::On, 2, false), "", "");
    assert_eq!(get(&value, "text"), &serde_json::json!("DND 2"));
    assert_eq!(get(&value, "class"), &serde_json::json!("muted"));
    assert_eq!(
        get(&value, "tooltip"),
        &serde_json::json!("2 notifications held by do-not-disturb -- click to let them through")
    );
    assert!(
        value.get("icon").is_none(),
        "no icon key when empty: {value}"
    );
}

#[test]
fn dnd_without_unread_is_bare() {
    let value = payload(state(Dnd::On, 0, false), "", "");
    assert_eq!(get(&value, "text"), &serde_json::json!("DND"));
    assert_eq!(get(&value, "class"), &serde_json::json!("muted"));
    assert_eq!(
        get(&value, "tooltip"),
        &serde_json::json!("do-not-disturb is on -- click to let notifications through")
    );
}

#[test]
fn icons_ride_per_update_only_when_set() {
    let unread = payload(state(Dnd::Off, 1, false), "●", "☾");
    assert_eq!(get(&unread, "icon"), &serde_json::json!("●"));
    let dnd = payload(state(Dnd::On, 1, false), "●", "☾");
    assert_eq!(get(&dnd, "icon"), &serde_json::json!("☾"));
    // The idle payload names no icon even when icons are configured:
    // the module's static icon shows, as the script's empty state does.
    let idle = payload(state(Dnd::Off, 0, false), "●", "☾");
    assert!(idle.get("icon").is_none(), "idle names no icon: {idle}");
    assert_ne!(get(&dnd, "icon"), get(&unread, "icon"));
}

#[test]
fn set_line_carries_the_bar_wire_shape() {
    let value = payload(state(Dnd::Off, 2, true), "", "");
    let line = set_line(&value);
    assert!(line.ends_with(b"\n"), "one line, newline included");
    let body = &line[..line.len() - 1];
    let request: serde_json::Value =
        serde_json::from_slice(body).expect("the line is one JSON object");
    assert_eq!(request.get("protocol"), Some(&serde_json::json!(1)));
    assert_eq!(request.get("type"), Some(&serde_json::json!("set")));
    assert_eq!(
        request.get("id"),
        Some(&serde_json::json!(MODULE_ID)),
        "the bar's notifications push module"
    );
    assert_eq!(request.get("value"), Some(&value), "the payload rides raw");
}

#[test]
fn replies_sort_into_sent_not_placed_or_refused() {
    assert!(matches!(parse_reply(br#"{"type":"ok"}"#), Outcome::Sent));
    assert!(matches!(
        parse_reply(br#"{"type":"error","message":"`notifications` is not placed in this bar (it shows:)"}"#),
        Outcome::NotPlaced
    ));
    assert!(matches!(
        parse_reply(br#"{"type":"error","message":"boom"}"#),
        Outcome::Refused(_)
    ));
    assert!(matches!(parse_reply(b"not json"), Outcome::Refused(_)));
    assert!(matches!(parse_reply(b""), Outcome::Refused(_)));
}

#[test]
fn scan_names_matches_whole_names_only() {
    let mut buf = Vec::new();
    push_event(&mut buf, "scootbar-wayland-0.sock");
    assert!(scan_names(&buf, b"scootbar-wayland-0.sock"));
    let mut buf = Vec::new();
    push_event(&mut buf, "scootbar-wayland-0.sock2");
    assert!(!scan_names(&buf, b"scootbar-wayland-0.sock"));
    let mut buf = Vec::new();
    push_event(&mut buf, "scootbar-wayland-0.soc");
    assert!(!scan_names(&buf, b"scootbar-wayland-0.sock"));
    let mut buf = Vec::new();
    push_event(&mut buf, "other.sock");
    push_event(&mut buf, "scootbar-wayland-0.sock");
    assert!(scan_names(&buf, b"scootbar-wayland-0.sock"));
    assert!(!scan_names(&[], b"scootbar-wayland-0.sock"));
    // An unframed buffer answers true: a needless dial costs less
    // than a missed bar.
    assert!(scan_names(&[0u8; 4], b"scootbar-wayland-0.sock"));
    // A queue that overflowed, as the kernel reports it: no name, and
    // possibly ours among what it dropped.
    let mut overflow = Vec::new();
    overflow.extend_from_slice(&(-1i32).to_ne_bytes());
    overflow.extend_from_slice(&0x4000u32.to_ne_bytes());
    overflow.extend_from_slice(&[0u8; 8]);
    assert!(scan_names(&overflow, b"scootbar-wayland-0.sock"));
}

/// One inotify event for `name` (cookie 0, no mask semantics needed).
/// Events pack with no padding, as the kernel emits them.
fn push_event(buf: &mut Vec<u8>, name: &str) {
    let bytes = name.as_bytes();
    let len = bytes.len() + 1;
    buf.extend_from_slice(&0i32.to_ne_bytes()); // wd
    buf.extend_from_slice(&0u32.to_ne_bytes()); // mask
    buf.extend_from_slice(&0u32.to_ne_bytes()); // cookie
    buf.extend_from_slice(&(len as u32).to_ne_bytes());
    buf.extend_from_slice(bytes);
    buf.push(0);
}

/// A fake bar: binds `socket`, answers every `set` with `reply`, and
/// records the values it was sent. Runs until `expect` connections are
/// served or the deadline passes.
struct FakeBar {
    /// Every request line's `value`, for the `set` pushes.
    received: Arc<Mutex<Vec<serde_json::Value>>>,
    /// Every request line as parsed, so a verb with no `value` (the
    /// minimap's highlight) is visible too.
    requests: Arc<Mutex<Vec<serde_json::Value>>>,
    thread: Option<std::thread::JoinHandle<usize>>,
}

/// How a fake bar answers: at once, after a delay, or never.
#[derive(Debug, Clone, Copy)]
enum Answer {
    /// Every connection gets its reply at once.
    Immediate,
    /// Every connection waits this long first (a slow-but-healthy bar).
    Delayed(Duration),
    /// Only the first connection gets no reply (a transient stall).
    FirstSilent,
    /// No connection ever gets a reply (a stuck bar): each is held
    /// open to the deadline. The thread is never joined (it exits by
    /// itself at the cap, and every nextest test is its own process).
    Silent,
}

impl FakeBar {
    /// Binds `socket` before returning, then answers every `set` with
    /// `reply`: the first dial cannot lose a bind race.
    fn serve(socket: std::path::PathBuf, reply: &'static str, expect: usize) -> Self {
        let listener = UnixListener::bind(&socket).expect("the fake bar binds");
        Self::serve_on(listener, reply, expect, Answer::Immediate)
    }

    /// Like `serve`, but every reply waits `delay` first.
    fn serve_delayed(
        socket: std::path::PathBuf,
        reply: &'static str,
        expect: usize,
        delay: Duration,
    ) -> Self {
        let listener = UnixListener::bind(&socket).expect("the fake bar binds");
        Self::serve_on(listener, reply, expect, Answer::Delayed(delay))
    }

    /// Like `serve`, but the first connection is held and never answered:
    /// a transient stall, then a healthy bar.
    fn serve_flaky(socket: std::path::PathBuf, reply: &'static str, expect: usize) -> Self {
        let listener = UnixListener::bind(&socket).expect("the fake bar binds");
        Self::serve_on(listener, reply, expect, Answer::FirstSilent)
    }

    /// Binds `socket` and holds every connection open without ever
    /// replying: a stuck bar. Never joined (see `Answer::Silent`).
    fn serve_silent(socket: std::path::PathBuf, expect: usize) -> Self {
        let listener = UnixListener::bind(&socket).expect("the fake bar binds");
        Self::serve_on(listener, "", expect, Answer::Silent)
    }

    fn serve_on(
        listener: UnixListener,
        reply: &'static str,
        expect: usize,
        answer: Answer,
    ) -> Self {
        let received = Arc::new(Mutex::new(Vec::new()));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let recorded = Arc::clone(&received);
        let logged = Arc::clone(&requests);
        let thread = std::thread::spawn(move || {
            serve_loop(listener, &recorded, &logged, reply, expect, answer)
        });
        Self {
            received,
            requests,
            thread: Some(thread),
        }
    }
}

/// Serves `expect` connections on the bound `listener`, recording
/// each `set` value and answering per `answer`.
fn serve_loop(
    listener: UnixListener,
    recorded: &Arc<Mutex<Vec<serde_json::Value>>>,
    logged: &Arc<Mutex<Vec<serde_json::Value>>>,
    reply: &'static str,
    expect: usize,
    answer: Answer,
) -> usize {
    listener.set_nonblocking(true).expect("nonblocking");
    let start = Instant::now();
    let mut served = 0;
    let mut unanswered = Vec::new();
    while served < expect && start.elapsed() < Duration::from_secs(10) {
        match listener.accept() {
            Ok((stream, _)) => {
                served += 1;
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
                let mut reader = BufReader::new(&stream);
                let mut line = String::new();
                if reader.read_line(&mut line).is_ok()
                    && let Ok(request) = serde_json::from_str::<serde_json::Value>(&line)
                {
                    if let Some(value) = request.get("value").cloned() {
                        recorded.lock().expect("received locks").push(value);
                    }
                    logged.lock().expect("requests lock").push(request);
                }
                match answer {
                    Answer::Immediate => {}
                    Answer::Delayed(delay) => std::thread::sleep(delay),
                    Answer::FirstSilent if served == 1 => {
                        unanswered.push(stream);
                        continue;
                    }
                    Answer::FirstSilent => {}
                    Answer::Silent => {
                        // Hold the connection open without answering, in
                        // short sleeps so the thread still exits at the
                        // cap once the test moved on.
                        while start.elapsed() < Duration::from_secs(10) {
                            std::thread::sleep(Duration::from_millis(50));
                        }
                    }
                }
                if !matches!(answer, Answer::Silent) {
                    let _ = (&stream).write_all(reply.as_bytes());
                    let _ = (&stream).flush();
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(_) => break,
        }
    }
    served
}

impl FakeBar {
    fn received(&self) -> Vec<serde_json::Value> {
        self.received.lock().expect("received locks").clone()
    }

    fn requests(&self) -> Vec<serde_json::Value> {
        self.requests.lock().expect("requests lock").clone()
    }

    /// Waits for `count` request lines, then returns them: the bar's
    /// accept thread runs beside the test, so a just-written line can
    /// still be in flight.
    fn requests_until(&self, count: usize) -> Vec<serde_json::Value> {
        for _ in 0..2000 {
            let requests = self.requests();
            if requests.len() >= count {
                return requests;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!(
            "the fake bar saw {} of {count} requests",
            self.requests().len()
        );
    }

    fn served(mut self) -> usize {
        self.thread
            .take()
            .expect("the thread runs")
            .join()
            .expect("the thread joins")
    }
}

fn scratch_socket(tag: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir =
        tempfile::TempDir::with_prefix(format!("scootnotify-feed-{tag}")).expect("a scratch dir");
    let socket = dir.path().join("scootbar-test.sock");
    (dir, socket)
}

/// Makes every later dial of `listener`'s socket refuse, as a killed bar's
/// does. Dropping it is not enough under `cargo test`: a child another test
/// is spawning holds a copy of every fd between its fork and its exec, and
/// the socket would go on accepting through that copy. `shutdown` acts on
/// the socket itself, so it covers every copy.
fn shut_down(listener: &UnixListener) {
    rustix::net::shutdown(listener, rustix::net::Shutdown::Both).expect("the listener shuts down");
}

/// Leaves a socket file at `socket` that refuses every dial.
fn stale_socket(socket: &std::path::Path) {
    shut_down(&UnixListener::bind(socket).expect("the stale file binds"));
}

#[test]
fn baseline_sends_nothing_and_change_pushes_once() {
    let (_dir, socket) = scratch_socket("baseline");
    let bar = FakeBar::serve(socket.clone(), "{\"type\":\"ok\"}\n", 1);
    let mut store = store();
    let mut feed = Feed::for_test(socket, "", "");
    feed.baseline(&store);
    assert!(feed.sync(&store).is_none());
    assert!(bar.received().is_empty());
    shown(&mut store, ":1.1", "a");
    // `sync` never blocks; the drive below completes the push the way the loop does.
    assert!(feed.sync(&store).is_none());
    assert!(drive(&mut feed, &store, Duration::from_secs(5)).is_empty());
    assert!(!feed.owed());
    assert!(feed.poll_fd().is_none(), "no watch when nothing is owed");
    assert!(
        feed.poll_timeout().is_none(),
        "no timeout when nothing is owed"
    );
    assert!(feed.sync(&store).is_none());
    let received = bar.received();
    assert_eq!(received.len(), 1, "exactly one push for one change");
    assert_eq!(received[0], payload(State::of(&store), "", ""));
    assert_eq!(bar.served(), 1);
}

#[test]
fn a_highlight_is_one_best_effort_line_and_clears() {
    let (_dir, socket) = scratch_socket("highlight");
    let bar = FakeBar::serve(socket.clone(), "{\"type\":\"ok\"}\n", 2);
    let store = store();
    let mut feed = Feed::for_test(socket, "", "");
    feed.baseline(&store);
    feed.highlight(Some(12), Some(280));
    feed.highlight(None, None);
    let requests = bar.requests_until(2);
    assert_eq!(
        requests[0],
        serde_json::json!({"protocol": 1, "type": "highlight-window", "window": 12, "hue": 280})
    );
    assert_eq!(
        requests[1],
        serde_json::json!({"protocol": 1, "type": "highlight-window"}),
        "no window clears, with no hue"
    );
    assert!(!feed.owed(), "the count push is untouched");
    assert!(feed.poll_fd().is_none(), "a mark costs no watch");
    assert_eq!(bar.served(), 2);
}

#[test]
fn a_placed_push_re_marks_a_bar_that_restarted_mid_hover() {
    let (_dir, socket) = scratch_socket("highlight-restart");
    let bar = FakeBar::serve(socket.clone(), "{\"type\":\"ok\"}\n", 5);
    let mut store = store();
    let mut feed = Feed::for_test(socket, "", "");
    feed.baseline(&store);
    feed.highlight(Some(12), Some(280));
    shown(&mut store, ":1.1", "a");
    assert!(feed.sync(&store).is_none());
    assert!(drive(&mut feed, &store, Duration::from_secs(5)).is_empty());
    shown(&mut store, ":1.1", "b");
    assert!(feed.sync(&store).is_none());
    assert!(drive(&mut feed, &store, Duration::from_secs(5)).is_empty());
    let requests = bar.requests_until(5);
    let marks = requests
        .iter()
        .filter(|request| request.get("type") == Some(&serde_json::json!("highlight-window")))
        .count();
    assert_eq!(
        marks, 3,
        "the first mark plus one per placed count push: {requests:?}"
    );
    assert_eq!(bar.served(), 5);
}

#[test]
fn a_restart_clears_a_mark_left_by_the_previous_daemon() {
    let (_dir, socket) = scratch_socket("highlight-startup");
    let bar = FakeBar::serve(socket.clone(), "{\"type\":\"ok\"}\n", 1);
    let store = store();
    let mut feed = Feed::for_test(socket, "", "");
    feed.baseline(&store);
    feed.clear_mark();
    let requests = bar.requests_until(1);
    assert_eq!(
        requests[0],
        serde_json::json!({"protocol": 1, "type": "highlight-window"}),
        "the bar starts with no mark"
    );
    assert_eq!(bar.served(), 1);
}

#[test]
fn a_highlight_without_a_bar_is_dropped_not_owed() {
    let (_dir, socket) = scratch_socket("highlight-nobar");
    let store = store();
    let mut feed = Feed::for_test(socket, "", "");
    feed.baseline(&store);
    feed.highlight(Some(12), Some(280));
    assert!(!feed.owed(), "a best-effort mark never owes a count push");
    assert!(feed.poll_fd().is_none(), "a missing bar costs no watch");
    assert!(feed.poll_timeout().is_none());
}

#[test]
fn a_cleared_highlight_does_not_resend_an_old_one() {
    let (_dir, socket) = scratch_socket("highlight-same");
    let bar = FakeBar::serve(socket.clone(), "{\"type\":\"ok\"}\n", 1);
    let store = store();
    let mut feed = Feed::for_test(socket, "", "");
    feed.baseline(&store);
    feed.highlight(Some(12), None);
    feed.highlight(Some(12), None);
    assert_eq!(bar.requests_until(1).len(), 1);
    assert_eq!(bar.served(), 1);
}

#[test]
fn dismissals_and_dnd_toggles_push_exactly() {
    let (_dir, socket) = scratch_socket("toggles");
    let bar = FakeBar::serve(socket.clone(), "{\"type\":\"ok\"}\n", 3);
    let mut store = store();
    let mut feed = Feed::for_test(socket, "", "");
    feed.baseline(&store);
    let id = shown(&mut store, ":1.1", "a");
    assert!(feed.sync(&store).is_none());
    assert!(drive(&mut feed, &store, Duration::from_secs(5)).is_empty());
    store.dismiss(id);
    assert!(feed.sync(&store).is_none());
    assert!(drive(&mut feed, &store, Duration::from_secs(5)).is_empty());
    store.set_dnd(Dnd::On);
    assert!(feed.sync(&store).is_none());
    assert!(drive(&mut feed, &store, Duration::from_secs(5)).is_empty());
    let received = bar.received();
    assert_eq!(received.len(), 3, "arrival, dismissal, DND toggle");
    assert_eq!(
        received[0],
        serde_json::json!({"text": "1", "class": "normal", "tooltip": "1 notifications -- click to hold them with do-not-disturb", "count": 1, "dnd": false, "latest-hue": scoot_look::app_color::app_hue("a")})
    );
    assert_eq!(
        received[1],
        serde_json::json!({"text": "", "count": 0, "dnd": false})
    );
    assert_eq!(
        received[2],
        serde_json::json!({"text": "DND", "class": "muted", "tooltip": "do-not-disturb is on -- click to let notifications through", "count": 0, "dnd": true})
    );
    assert_eq!(bar.served(), 3);
}

#[test]
fn no_bar_is_owed_with_a_watch_and_stays_quiet() {
    let (_dir, socket) = scratch_socket("nobar");
    let mut store = store();
    let mut feed = Feed::for_test(socket, "", "");
    feed.baseline(&store);
    shown(&mut store, ":1.1", "a");
    let line = feed.sync(&store).expect("a failed push says why");
    assert!(line.contains("cannot reach the bar"), "{line}");
    assert!(feed.owed());
    assert!(feed.poll_fd().is_some(), "the watch exists only while owed");
    assert!(
        feed.poll_timeout().is_none(),
        "owed-with-no-bar waits on the watch alone: zero wakeups"
    );
    // The owed change waits for the watch or the next change, never for a turn.
    assert!(feed.sync(&store).is_none());
    assert!(feed.owed(), "still owed, still watching");
}

#[test]
fn not_placed_logs_once_and_counts_as_placed() {
    let (_dir, socket) = scratch_socket("notplaced");
    let bar = FakeBar::serve(
        socket.clone(),
        "{\"type\":\"error\",\"message\":\"`notifications` is not placed in this bar (it shows: clock)\"}\n",
        2,
    );
    let mut store = store();
    let mut feed = Feed::for_test(socket, "", "");
    feed.baseline(&store);
    shown(&mut store, ":1.1", "a");
    // The line comes from `sync` when the reply is already there, else from a
    // later turn.
    let mut lines: Vec<String> = feed.sync(&store).into_iter().collect();
    lines.extend(drive(&mut feed, &store, Duration::from_secs(5)));
    assert_eq!(lines.len(), 1, "the guidance goes out once: {lines:?}");
    assert!(lines[0].contains("no notifications module"), "{}", lines[0]);
    assert!(!feed.owed(), "not-placed is placed: no watch, no owed send");
    assert!(feed.poll_fd().is_none());
    assert!(feed.poll_timeout().is_none());
    // The next change retries, but the guidance stays said.
    shown(&mut store, ":1.1", "b");
    assert!(feed.sync(&store).is_none());
    assert!(drive(&mut feed, &store, Duration::from_secs(5)).is_empty());
    assert_eq!(bar.served(), 2);
}

#[test]
fn other_refusals_settle_until_the_next_change() {
    let (_dir, socket) = scratch_socket("refused");
    let bar = FakeBar::serve(
        socket.clone(),
        "{\"type\":\"error\",\"message\":\"boom\"}\n",
        1,
    );
    let mut store = store();
    let mut feed = Feed::for_test(socket, "", "");
    feed.baseline(&store);
    shown(&mut store, ":1.1", "a");
    let mut lines: Vec<String> = feed.sync(&store).into_iter().collect();
    lines.extend(drive(&mut feed, &store, Duration::from_secs(5)));
    assert_eq!(lines.len(), 1, "a refused push says why: {lines:?}");
    assert!(lines[0].contains("boom"), "{}", lines[0]);
    assert!(
        !feed.owed(),
        "settled: the socket exists, so no appearance will fire"
    );
    assert!(feed.poll_fd().is_none());
    assert!(feed.poll_timeout().is_none());
    assert!(feed.sync(&store).is_none());
    assert_eq!(bar.served(), 1);
}

#[test]
fn a_bar_started_later_catches_up_on_the_watch() {
    let (_dir, socket) = scratch_socket("latebar");
    let mut store = store();
    let mut feed = Feed::for_test(socket.clone(), "", "");
    feed.baseline(&store);
    shown(&mut store, ":1.1", "a");
    assert!(feed.sync(&store).is_some(), "nothing listens yet");
    assert!(feed.owed());
    assert!(feed.poll_fd().is_some());
    // The bar starts later: binding creates the socket file the
    // watch waits for. Bound in this thread: `bind` returns listening,
    // so the owed retry cannot lose a bind-before-listen race here
    // (production covers that race with its bounded connect retry).
    let bar = FakeBar::serve(socket, "{\"type\":\"ok\"}\n", 1);
    wait_readable(&mut feed);
    let retried = feed.retry(&store);
    assert!(
        retried.is_none(),
        "the owed send goes out on the watch: {retried:?}"
    );
    assert!(drive(&mut feed, &store, Duration::from_secs(5)).is_empty());
    assert!(!feed.owed(), "the owed send went out on the watch");
    assert!(feed.poll_fd().is_none(), "the watch retires with the debt");
    assert!(feed.poll_timeout().is_none());
    assert_eq!(bar.received().len(), 1);
    assert_eq!(bar.served(), 1);
}

#[test]
fn slow_but_healthy_bar_converges_without_a_new_change() {
    // Each reply waits 300 ms, inside the deadline, so the first attempt
    // converges with no new change and no re-dial.
    let (_dir, socket) = scratch_socket("slowbar");
    let bar = FakeBar::serve_delayed(
        socket.clone(),
        "{\"type\":\"ok\"}\n",
        1,
        Duration::from_millis(300),
    );
    let mut store = store();
    let mut feed = Feed::for_test(socket, "", "");
    feed.baseline(&store);
    shown(&mut store, ":1.1", "a");
    assert!(feed.sync(&store).is_none(), "the start never blocks");
    assert!(drive(&mut feed, &store, Duration::from_secs(5)).is_empty());
    assert!(!feed.owed(), "the slow reply still placed");
    assert!(feed.poll_fd().is_none());
    assert!(feed.poll_timeout().is_none());
    assert_eq!(bar.received().len(), 1);
    assert_eq!(bar.served(), 1);
}

#[test]
fn transient_timeout_retries_while_reachable() {
    // The first attempt is never answered and runs out its deadline: it
    // fails owed, and the bounded re-dial converges without a new change.
    // One line for the change; the re-dial is silent.
    let (_dir, socket) = scratch_socket("flakybar");
    let bar = FakeBar::serve_flaky(socket.clone(), "{\"type\":\"ok\"}\n", 2);
    let mut store = store();
    let mut feed = Feed::for_test(socket, "", "");
    feed.baseline(&store);
    shown(&mut store, ":1.1", "a");
    assert!(feed.sync(&store).is_none(), "the start never blocks");
    expire(&mut feed);
    let lines = drive(&mut feed, &store, Duration::from_secs(10));
    assert_eq!(lines.len(), 1, "one line per failed change: {lines:?}");
    assert!(lines[0].contains("cannot reach the bar"), "{}", lines[0]);
    assert!(!feed.owed(), "the re-dial placed the owed send");
    assert!(feed.poll_fd().is_none());
    assert!(feed.poll_timeout().is_none());
    let received = bar.received();
    assert_eq!(received.len(), 2, "both attempts carried the same state");
    assert_eq!(received[0], received[1]);
    assert_eq!(received[1], payload(State::of(&store), "", ""));
    assert_eq!(bar.served(), 2);
}

#[test]
fn silent_bar_parks_owed_then_recovers_on_rebind() {
    // The bar accepts and never answers: every attempt times out, the
    // bounded re-dials stay silent, and the spell parks owed on the
    // watch alone (no timeout: nothing wakes). A rebind's CREATE event
    // then retries the owed send, which places.
    let (_dir, socket) = scratch_socket("silentbar");
    let _silent = FakeBar::serve_silent(socket.clone(), 1);
    let mut store = store();
    let mut feed = Feed::for_test(socket.clone(), "", "");
    // Nothing answers, so a short deadline only makes each attempt expire sooner.
    feed.push_deadline = Duration::from_millis(100);
    feed.baseline(&store);
    shown(&mut store, ":1.1", "a");
    assert!(feed.sync(&store).is_none(), "the start never blocks");
    let lines = drive(&mut feed, &store, Duration::from_secs(10));
    assert_eq!(lines.len(), 1, "one line per failed change: {lines:?}");
    assert!(lines[0].contains("cannot reach the bar"), "{}", lines[0]);
    assert!(feed.owed(), "the silent bar parks owed");
    assert!(
        feed.poll_fd().is_some(),
        "the watch stays armed for the rebind"
    );
    assert!(
        feed.poll_timeout().is_none(),
        "parked: the retry capped out, nothing wakes"
    );
    // Recovery: the stale socket file goes (as a claim would unlink
    // it) and an answering bar binds. The watch fires, the owed send
    // retries, and the bar shows the change with no new one.
    std::fs::remove_file(&socket).expect("the stale socket unlinks");
    let bar = FakeBar::serve(socket, "{\"type\":\"ok\"}\n", 1);
    feed.push_deadline = TEST_DEADLINE;
    wait_readable(&mut feed);
    assert!(feed.retry(&store).is_none());
    assert!(drive(&mut feed, &store, Duration::from_secs(5)).is_empty());
    assert!(!feed.owed(), "the rebind placed the owed send");
    assert!(feed.poll_fd().is_none(), "the watch retires with the debt");
    assert_eq!(bar.received().len(), 1);
    assert_eq!(bar.received()[0], payload(State::of(&store), "", ""));
    assert_eq!(bar.served(), 1);
}

#[test]
fn refused_socket_retries_bounded_then_parks() {
    // A socket file with nobody listening (a stale bar): every dial refuses,
    // the bounded retries pass, then the spell parks owed on the watch.
    let (_dir, socket) = scratch_socket("stalebar");
    stale_socket(&socket);
    let mut store = store();
    let mut feed = Feed::for_test(socket, "", "");
    feed.baseline(&store);
    shown(&mut store, ":1.1", "a");
    assert!(feed.sync(&store).is_none(), "the start never blocks");
    let lines = drive(&mut feed, &store, Duration::from_secs(10));
    assert_eq!(lines.len(), 1, "one line per failed change: {lines:?}");
    assert!(
        lines[0].contains("connection refused"),
        "a refused socket retries: {}",
        lines[0]
    );
    assert!(feed.owed(), "the stale socket parks owed");
    assert!(
        feed.poll_fd().is_some(),
        "the watch stays armed for the rebind"
    );
    assert!(
        feed.poll_timeout().is_none(),
        "parked: the retry capped out, nothing wakes"
    );
}

#[test]
fn sync_never_blocks_on_a_stuck_bar() {
    // `sync` must return at once even with a stuck bar. The bound is generous
    // (the live probe pins tens of milliseconds); it only catches a blocking
    // `sync`, which would sit out the whole deadline per attempt.
    let (_dir, socket) = scratch_socket("stuckbar");
    let _silent = FakeBar::serve_silent(socket.clone(), 10);
    let mut store = store();
    let mut feed = Feed::for_test(socket, "", "");
    feed.baseline(&store);
    shown(&mut store, ":1.1", "a");
    let start = Instant::now();
    assert!(feed.sync(&store).is_none());
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "sync stays off the serving path"
    );
    assert!(
        feed.pending_poll().is_some(),
        "the push waits on the poll, not on the caller"
    );
    assert!(feed.poll_timeout().is_some());
}

/// Spins until the feed's watch reads (the bind's CREATE event), up to
/// 2 s: the event is queued at bind, so this returns at once unless
/// the watch never armed.
fn wait_readable(feed: &mut Feed) {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(2) {
        let Some(watch) = feed.poll_fd() else {
            panic!("the watch is armed while a send is owed");
        };
        let mut fds = [PollFd::new(&watch, PollFlags::IN)];
        let timeout = Timespec {
            tv_sec: 0,
            tv_nsec: 50_000_000,
        };
        let _ = poll(&mut fds, Some(&timeout));
        if !fds[0].revents().is_empty() {
            return;
        }
    }
    panic!("the watch never fired for the late bar");
}

/// Drives the feed the way the daemon's loop does — `service`, then a
/// poll of the pending push and the watch bounded by the feed's own
/// timeout — until no push is in flight and no re-dial is scheduled
/// (parked or placed), or `timeout` passes. Returns the log lines the
/// drive produced, in order.
fn drive(feed: &mut Feed, store: &Store, timeout: Duration) -> Vec<String> {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    let start = Instant::now();
    let mut lines = Vec::new();
    loop {
        if let Some(line) = feed.service(store, false) {
            lines.push(line);
        }
        if feed.pending_poll().is_none() && feed.poll_timeout().is_none() {
            return lines;
        }
        if start.elapsed() >= timeout {
            panic!(
                "the feed never settled (pending: {}, timeout: {:?})",
                feed.pending_poll().is_some(),
                feed.poll_timeout()
            );
        }
        let timeout = feed.poll_timeout().unwrap_or(Duration::from_secs(1));
        let spec = Timespec {
            tv_sec: timeout.as_secs() as _,
            tv_nsec: timeout.subsec_nanos() as _,
        };
        // The pending push and the watch in one poll, like the
        // daemon's: every borrow lives inside its arm.
        match (feed.pending_poll(), feed.poll_fd()) {
            (Some((push, interest)), Some(watch)) => {
                let mut fds = [
                    PollFd::new(&push, interest),
                    PollFd::new(&watch, PollFlags::IN),
                ];
                let _ = poll(&mut fds, Some(&spec));
            }
            (Some((push, interest)), None) => {
                let mut fds = [PollFd::new(&push, interest)];
                let _ = poll(&mut fds, Some(&spec));
            }
            (None, Some(watch)) => {
                let mut fds = [PollFd::new(&watch, PollFlags::IN)];
                let _ = poll(&mut fds, Some(&spec));
            }
            // A scheduled re-dial with no fd to wait on (the watch
            // never armed): sleep it out.
            (None, None) => std::thread::sleep(timeout),
        }
    }
}

#[test]
fn state_counts_live_plus_unseen() {
    // The counts alone; the hue has its own test.
    let counts = |store: &crate::model::store::Store| State {
        latest_hue: None,
        ..State::of(store)
    };
    let mut store = store();
    assert_eq!(counts(&store), state(Dnd::Off, 0, false));
    let id = shown(&mut store, ":1.1", "a");
    assert_eq!(counts(&store), state(Dnd::Off, 1, false));
    store.dismiss(id);
    assert_eq!(counts(&store), state(Dnd::Off, 0, false));
    // DND holds the next arrival unseen: the count holds it.
    store.set_dnd(Dnd::On);
    let _ = {
        let (arrival, _) = store.notify(incoming(":1.1", "b"), now(), 0);
        arrival
    };
    assert_eq!(counts(&store), state(Dnd::On, 1, false));
}

#[test]
fn state_carries_the_newest_live_cards_app_hue() {
    let mut store = store();
    assert_eq!(State::of(&store).latest_hue, None, "no card, no hue");
    let first = shown(&mut store, ":1.1", "a");
    assert_eq!(
        State::of(&store).latest_hue,
        Some(scoot_look::app_color::app_hue("a"))
    );
    let _ = first;
    shown(&mut store, ":1.2", "b");
    assert_eq!(
        State::of(&store).latest_hue,
        Some(scoot_look::app_color::app_hue("b")),
        "the newest card's"
    );
    // The card that raised the count, not the newest live one: dismiss
    // "b", then an arrival held by do-not-disturb goes to history unseen
    // (the count rises) and its hue is the one carried.
    store.set_dnd(Dnd::On);
    let _ = store.notify(incoming(":1.3", "c"), now(), 0);
    assert_eq!(
        State::of(&store).latest_hue,
        Some(scoot_look::app_color::app_hue("c")),
        "the held arrival's, though \"b\" is the newest live card"
    );
}

#[test]
fn state_is_critical_for_live_or_unseen() {
    let mut store = store();
    let id = shown(&mut store, ":1.1", "a");
    assert!(!State::of(&store).critical);
    let _ = id;
    let cid = {
        let start = now();
        let (arrival, _) = store.notify(urgent(":1.1", "b"), start, 0);
        let crate::model::store::Arrival::Shown { id, .. } = arrival else {
            panic!("a critical card shows");
        };
        store.presented(id, start, 0);
        id
    };
    assert!(State::of(&store).critical, "a live critical counts");
    store.dismiss(cid);
    assert!(
        !State::of(&store).critical,
        "a seen dismissal stops counting"
    );
    store.set_dnd(Dnd::On);
    let _ = {
        let (arrival, _) = store.notify(urgent(":1.1", "c"), now(), 0);
        arrival
    };
    assert!(State::of(&store).critical, "a held critical counts");
}

#[test]
fn snapshot_and_idle_sync_allocate_nothing() {
    let mut store = store();
    shown(&mut store, ":1.1", "a");
    let mut feed = Feed::for_test("/nonexistent-feed/socket".into(), "", "");
    feed.baseline(&store);
    // Warm up, as the repaint pins do: the measured turn is steady-state.
    let _ = State::of(&store);
    let _ = feed.sync(&store);
    let (_, allocs) = scootbg_mem::count_allocations(|| {
        let _ = State::of(&store);
        let _ = feed.sync(&store);
    });
    assert_eq!(allocs, 0, "an unchanged turn allocates nothing");
}

#[test]
fn the_payload_carries_the_newest_cards_app_hue_only_when_there_is_one() {
    let quiet = payload(state(Dnd::Off, 0, false), "", "");
    assert!(quiet.get("latest-hue").is_none(), "{quiet}");
    let mut one = state(Dnd::Off, 1, false);
    one.latest_hue = Some(scoot_look::app_color::app_hue("firefox"));
    let loud = payload(one, "", "");
    assert_eq!(
        get(&loud, "latest-hue").as_u64(),
        Some(u64::from(scoot_look::app_color::app_hue("firefox")))
    );
}

#[test]
fn a_receipt_rides_the_payload_while_something_is_counted() {
    let mut landed = state(Dnd::Off, 1, false);
    landed.receipt = Some(Receipt { seq: 4, hue: 200 });
    let value = payload(landed, "", "");
    assert_eq!(get(&value, "received").as_u64(), Some(4));
    assert_eq!(get(&value, "received-hue").as_u64(), Some(200));
    let mut quiet = state(Dnd::Off, 1, false);
    quiet.receipt = Some(Receipt { seq: 4, hue: 200 });
    quiet.unread = 0;
    let idle = payload(quiet, "", "");
    assert!(
        idle.get("received").is_none() && idle.get("received-hue").is_none(),
        "nothing counted, nothing to receive: {idle}"
    );
    let fresh = payload(state(Dnd::Off, 1, false), "", "");
    assert!(fresh.get("received").is_none(), "no landing yet: {fresh}");
}

#[test]
fn a_landing_pushes_even_though_the_count_did_not_move() {
    let (_dir, socket) = scratch_socket("receipt");
    let bar = FakeBar::serve(socket.clone(), "{\"type\":\"ok\"}\n", 2);
    let mut store = store();
    shown(&mut store, ":1.1", "a");
    let mut feed = Feed::for_test(socket, "", "");
    feed.baseline(&store);
    // The card expires: the count holds it while it flies (one live card
    // becomes one unseen entry), so nothing changes on the wire.
    store.expired(now() + Duration::from_millis(10_000));
    assert!(feed.sync(&store).is_none(), "the count did not move");
    feed.received(scoot_look::app_color::app_hue("a"));
    assert!(feed.sync(&store).is_none(), "a receipt alone owes a push");
    assert!(drive(&mut feed, &store, Duration::from_secs(5)).is_empty());
    let received = bar.received();
    assert_eq!(received.len(), 1);
    assert!(get(&received[0], "received").as_u64().is_some());
    assert_eq!(
        get(&received[0], "received-hue").as_u64(),
        Some(u64::from(scoot_look::app_color::app_hue("a")))
    );
}

/// A receipt has nothing to mean once the count is zero: it is dropped, so
/// the next arrival cannot wear the old landing's hue or sequence.
#[test]
fn a_receipt_does_not_outlive_the_count() {
    let (_dir, socket) = scratch_socket("receipt-clear");
    let bar = FakeBar::serve(socket.clone(), "{\"type\":\"ok\"}\n", 3);
    let mut store = store();
    let id = shown(&mut store, ":1.1", "foot");
    let mut feed = Feed::for_test(socket, "", "");
    feed.baseline(&store);
    assert_eq!(
        store.expired(now() + Duration::from_millis(10_000)).len(),
        1
    );
    assert!(feed.sync(&store).is_none(), "the count holds, no change");
    feed.received(scoot_look::app_color::app_hue("foot"));
    assert!(feed.sync(&store).is_none());
    assert!(drive(&mut feed, &store, Duration::from_secs(5)).is_empty());
    // The center shows it: the count empties and the receipt goes with it.
    assert!(store.mark_all_seen());
    assert!(feed.sync(&store).is_none());
    assert!(drive(&mut feed, &store, Duration::from_secs(5)).is_empty());
    shown(&mut store, ":1.2", "firefox");
    assert!(feed.sync(&store).is_none());
    assert!(drive(&mut feed, &store, Duration::from_secs(5)).is_empty());

    let received = bar.received();
    assert_eq!(received.len(), 3);
    assert!(get(&received[0], "received").as_u64().is_some());
    assert!(received[1].get("received").is_none(), "count zero");
    assert!(
        received[2].get("received").is_none(),
        "no stale receipt on the next arrival: {}",
        received[2]
    );
    assert_eq!(
        get(&received[2], "latest-hue").as_u64(),
        Some(u64::from(scoot_look::app_color::app_hue("firefox")))
    );
    let _ = id;
}

/// A restart starts the sequence from the wall clock, so a landing on the
/// same app and hue cannot look like the last one the bar flashed.
#[test]
fn a_restarted_feed_does_not_reuse_a_sequence() {
    let mut first = Feed::for_test(std::path::PathBuf::from("/nonexistent"), "", "");
    first.received(200);
    let mut second = Feed::for_test(std::path::PathBuf::from("/nonexistent"), "", "");
    second.received(200);
    let (first_seq, second_seq) = (
        first.receipt.expect("a receipt").seq,
        second.receipt.expect("a receipt").seq,
    );
    assert_ne!(first_seq, second_seq, "a restart repeats no sequence");
    assert!(second_seq > first_seq);
    second.received(200);
    assert_eq!(
        second.receipt.expect("a receipt").seq,
        second_seq.wrapping_add(1),
        "and it advances within one feed"
    );
}

const LAYOUT_REPLY: &str = r#"{"type":"layout","outputs":[{"output":"DP-1","origin":{"x":1920,"y":0},"size":{"width":1600,"height":900},"scale":1.0,"bar":{"x":1928,"y":6,"width":1584,"height":28},"modules":[{"id":"clock","section":"right","x":3440,"y":6,"width":64,"height":28},{"id":"notifications","section":"right","x":3400,"y":6,"width":36,"height":28}]},{"output":"HDMI-A-1","origin":{"x":0,"y":0},"scale":1.0,"bar":null,"modules":[]}]}"#;

#[test]
fn a_layout_reply_names_each_outputs_bell() {
    let bells = super::parse_layout(LAYOUT_REPLY.as_bytes()).expect("a layout");
    assert_eq!(
        bells,
        [super::BellSpot {
            output: Some("DP-1".to_owned()),
            origin: (1920, 0),
            size: Some((1600, 900)),
            bar: (1928, 6, 1584, 28),
            bell: (3400, 6, 36, 28),
        }],
        "the barless output is left out"
    );
    // An older bar without `size`, and refusals that are not layouts.
    let old = LAYOUT_REPLY.replace(r#""size":{"width":1600,"height":900},"#, "");
    assert_eq!(super::parse_layout(old.as_bytes()).unwrap()[0].size, None);
    assert_eq!(
        super::parse_layout(br#"{"type":"error","message":"x"}"#),
        None
    );
    assert_eq!(super::parse_layout(b"not json"), None);
    // A hostile rectangle (out of range) drops that output, not the read.
    let wide = LAYOUT_REPLY.replace(r#""width":36"#, r#""width":-36"#);
    assert!(super::parse_layout(wide.as_bytes()).unwrap().is_empty());
}

#[test]
fn a_placed_push_asks_where_the_bell_is_on_the_same_connection() {
    let (_dir, socket) = scratch_socket("layout");
    let listener = UnixListener::bind(&socket).expect("the fake bar binds");
    let thread = std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("the feed dials");
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let mut reader = BufReader::new(&stream);
        let mut set = String::new();
        reader.read_line(&mut set).expect("the set");
        (&stream).write_all(b"{\"type\":\"ok\"}\n").unwrap();
        let mut layout = String::new();
        reader.read_line(&mut layout).expect("the layout request");
        (&stream).write_all(LAYOUT_REPLY.as_bytes()).unwrap();
        (&stream).write_all(b"\n").unwrap();
        (set, layout)
    });
    let mut store = store();
    let mut feed = Feed::for_test(socket, "", "");
    feed.baseline(&store);
    assert_eq!(feed.bells().1, 0);
    shown(&mut store, ":1.1", "a");
    assert!(feed.sync(&store).is_none());
    assert!(drive(&mut feed, &store, Duration::from_secs(5)).is_empty());
    let (set, layout) = thread.join().unwrap();
    assert!(set.contains(r#""type":"set""#), "{set}");
    assert_eq!(layout.trim_end(), r#"{"protocol":1,"type":"layout"}"#);
    let (bells, generation) = feed.bells();
    assert_eq!(generation, 1);
    assert_eq!(bells.len(), 1);
    assert_eq!(bells[0].bell, (3400, 6, 36, 28));
    assert!(!feed.owed(), "placed, nothing owed");
}

/// A fake bar that answers each of `replies` on its own connection, in
/// order, reading one line first; returns the lines it read.
fn answer_each(
    listener: UnixListener,
    replies: &'static [&'static str],
) -> std::thread::JoinHandle<Vec<String>> {
    std::thread::spawn(move || {
        let mut lines = Vec::new();
        for reply in replies {
            let (stream, _) = listener.accept().expect("the feed dials");
            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
            let mut reader = BufReader::new(&stream);
            let mut line = String::new();
            reader.read_line(&mut line).expect("a request");
            lines.push(line);
            (&stream).write_all(reply.as_bytes()).unwrap();
            (&stream).write_all(b"\n").unwrap();
        }
        lines
    })
}

#[test]
fn asking_alone_reads_the_layout_and_a_gone_bar_forgets_the_bells() {
    let (_dir, socket) = scratch_socket("ask");
    let listener = UnixListener::bind(&socket).expect("the fake bar binds");
    const NO_BELL: &str = r#"{"type":"layout","outputs":[{"output":"DP-1","origin":{"x":0,"y":0},"bar":{"x":8,"y":6,"width":1584,"height":28},"modules":[]}]}"#;
    let thread = answer_each(listener, &[LAYOUT_REPLY, LAYOUT_REPLY, NO_BELL]);
    let store = store();
    let mut feed = Feed::for_test(socket.clone(), "", "");
    feed.baseline(&store);
    feed.ask_layout(&store);
    assert!(drive(&mut feed, &store, Duration::from_secs(5)).is_empty());
    let (bells, generation) = feed.bells();
    assert_eq!(
        (bells.len(), generation),
        (1, 1),
        "the bell, from the answer"
    );
    feed.ask_layout(&store);
    assert!(drive(&mut feed, &store, Duration::from_secs(5)).is_empty());
    assert_eq!(
        feed.bells().1,
        1,
        "an unchanged answer keeps the generation"
    );
    feed.ask_layout(&store);
    assert!(drive(&mut feed, &store, Duration::from_secs(5)).is_empty());
    assert_eq!((feed.bells().0.len(), feed.bells().1), (0, 2));
    let lines = thread.join().unwrap();
    assert!(
        lines
            .iter()
            .all(|line| line.trim_end() == r#"{"protocol":1,"type":"layout"}"#),
        "only layout requests, never a push: {lines:?}"
    );
    assert!(!feed.owed(), "asking owes nothing");
    assert!(feed.poll_fd().is_none(), "and arms no watch");
}

#[test]
fn no_bar_to_ask_forgets_where_the_bell_was() {
    let (_dir, socket) = scratch_socket("forget");
    let listener = UnixListener::bind(&socket).expect("the fake bar binds");
    let thread = answer_each(listener, &[LAYOUT_REPLY]);
    let store = store();
    let mut feed = Feed::for_test(socket.clone(), "", "");
    feed.baseline(&store);
    feed.ask_layout(&store);
    drive(&mut feed, &store, Duration::from_secs(5));
    thread.join().unwrap();
    assert_eq!((feed.bells().0.len(), feed.bells().1), (1, 1));
    std::fs::remove_file(&socket).unwrap();
    feed.ask_layout(&store);
    assert!(feed.pending_poll().is_none(), "nothing to wait for");
    assert_eq!((feed.bells().0.len(), feed.bells().1), (0, 2));
    assert!(!feed.owed(), "asking owes nothing");
}

#[test]
fn a_push_the_bar_refuses_as_unplaced_forgets_where_the_bell_was() {
    // Bells first, then a push the bar refuses as unplaced (its bell
    // module removed by a reload): forgotten.
    let (_dir, socket) = scratch_socket("forget-unplaced");
    let listener = UnixListener::bind(&socket).expect("the fake bar binds");
    let thread = answer_each(
        listener,
        &[
            LAYOUT_REPLY,
            r#"{"type":"error","message":"`notifications` is not placed in this bar (it shows: clock)"}"#,
        ],
    );
    let mut store = store();
    let mut feed = Feed::for_test(socket, "", "");
    feed.baseline(&store);
    feed.ask_layout(&store);
    drive(&mut feed, &store, Duration::from_secs(5));
    assert_eq!((feed.bells().0.len(), feed.bells().1), (1, 1));
    shown(&mut store, ":1.1", "a");
    feed.sync(&store);
    drive(&mut feed, &store, Duration::from_secs(5));
    thread.join().unwrap();
    assert_eq!((feed.bells().0.len(), feed.bells().1), (0, 2));
}

#[test]
fn a_push_the_bar_cannot_take_forgets_where_the_bell_was() {
    // A push to a bar killed with its socket left behind (a refused
    // dial), and one to no socket at all: each forgets the bells. Each
    // case gets its own feed: a refused dial parks owed, and this test is
    // about the dial's forget, not the ask's owed path.
    for gone in ["killed", "absent"] {
        let (_dir, socket) = scratch_socket(gone);
        let listener = UnixListener::bind(&socket).expect("the fake bar binds");
        let shared = listener.try_clone().expect("the listener clones");
        let thread = answer_each(shared, &[LAYOUT_REPLY]);
        let mut store = store();
        let mut feed = Feed::for_test(socket.clone(), "", "");
        feed.baseline(&store);
        feed.ask_layout(&store);
        drive(&mut feed, &store, Duration::from_secs(5));
        thread.join().unwrap();
        assert_eq!(feed.bells().0.len(), 1, "{gone}: bells first");
        let before = feed.bells().1;
        shut_down(&listener);
        if gone == "absent" {
            std::fs::remove_file(&socket).unwrap();
        }
        shown(&mut store, ":1.1", gone);
        feed.sync(&store);
        assert_eq!(feed.bells().0.len(), 0, "{gone}: forgotten at the dial");
        assert_eq!(feed.bells().1, before.wrapping_add(1), "{gone}");
        drive(&mut feed, &store, Duration::from_secs(5));
    }
}

#[test]
fn asking_while_a_push_is_in_flight_waits_for_the_push_s_own_read() {
    let (_dir, socket) = scratch_socket("inflight");
    let _bar = FakeBar::serve_silent(socket.clone(), 1);
    let mut store = store();
    let mut feed = Feed::for_test(socket, "", "");
    feed.baseline(&store);
    shown(&mut store, ":1.1", "a");
    feed.sync(&store);
    let before = feed.pending_poll().map(|(fd, _)| fd.as_raw_fd());
    assert!(before.is_some(), "the push is in flight");
    feed.ask_layout(&store);
    assert_eq!(
        feed.pending_poll().map(|(fd, _)| fd.as_raw_fd()),
        before,
        "the push is left alone"
    );
}

/// The request lines each fake-bar connection carried, in arrival order.
type Conversations = Arc<Mutex<Vec<Vec<String>>>>;

/// A fake bar that serves `expect` connections, reads every request line
/// on each until the client goes quiet, and answers a `set` with `ok` and
/// a `layout` with `LAYOUT_REPLY`. Each connection's lines are recorded in
/// arrival order: exactly what the daemon put on the wire.
fn conversation_bar(
    socket: &std::path::Path,
    expect: usize,
) -> (Conversations, std::thread::JoinHandle<usize>) {
    let listener = UnixListener::bind(socket).expect("the fake bar binds");
    let recorded = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&recorded);
    let thread = std::thread::spawn(move || {
        listener.set_nonblocking(true).expect("nonblocking");
        let start = Instant::now();
        let mut served = 0;
        while served < expect && start.elapsed() < Duration::from_secs(10) {
            match listener.accept() {
                Ok((stream, _)) => {
                    served += 1;
                    // The feed closes once it has its answers; this only
                    // bounds one that does not.
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                    let mut reader = BufReader::new(&stream);
                    let mut lines = Vec::new();
                    loop {
                        let mut line = String::new();
                        match reader.read_line(&mut line) {
                            Ok(0) | Err(_) => break,
                            Ok(_) => {
                                let kind = serde_json::from_str::<serde_json::Value>(&line)
                                    .ok()
                                    .and_then(|request| request.get("type").cloned());
                                let reply = if kind == Some(serde_json::json!("layout")) {
                                    LAYOUT_REPLY
                                } else {
                                    "{\"type\":\"ok\"}"
                                };
                                lines.push(line);
                                let _ = (&stream).write_all(reply.as_bytes());
                                let _ = (&stream).write_all(b"\n");
                                let _ = (&stream).flush();
                            }
                        }
                    }
                    sink.lock().expect("recorded locks").push(lines);
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(_) => break,
            }
        }
        served
    });
    (recorded, thread)
}

/// Asserts the bar got one connection whose first request is the count
/// push for `count`, with the `layout` request behind it.
fn assert_one_push_then_layout(connections: &[Vec<String>], count: u64) {
    assert_eq!(connections.len(), 1, "one connection: {connections:?}");
    let lines = &connections[0];
    let set: serde_json::Value =
        serde_json::from_str(lines.first().expect("a push went out")).expect("the request is JSON");
    assert_eq!(
        set.get("type"),
        Some(&serde_json::json!("set")),
        "the count push goes first, not a layout-only ask: {lines:?}"
    );
    assert_eq!(
        set.pointer("/value/count"),
        Some(&serde_json::json!(count)),
        "the owed count rides the first request: {lines:?}"
    );
    assert_eq!(
        lines.get(1).map(|line| line.trim_end()),
        Some(r#"{"protocol":1,"type":"layout"}"#),
        "the placed push asks where the bell is: {lines:?}"
    );
}

#[test]
fn an_owed_push_wins_over_a_keyboard_open() {
    // The ticket's order: the bar was killed, so the count is owed and the
    // watch is armed; the bar restarts; the open's layout ask reaches the
    // new socket before the watch turn is serviced. The owed count must
    // ride the first request, not be delayed behind a layout-only ask.
    let (_dir, socket) = scratch_socket("owed-open");
    let mut store = store();
    let mut feed = Feed::for_test(socket.clone(), "", "");
    feed.baseline(&store);
    shown(&mut store, ":1.1", "a");
    assert!(feed.sync(&store).is_some(), "nothing listens yet");
    assert!(feed.owed());
    let (recorded, thread) = conversation_bar(&socket, 1);
    wait_readable(&mut feed);
    feed.ask_layout(&store);
    // A second LocateBell (the panel following a move) must not dial twice.
    feed.ask_layout(&store);
    assert!(feed.service(&store, true).is_none());
    assert!(drive(&mut feed, &store, Duration::from_secs(5)).is_empty());
    assert!(!feed.owed(), "the owed count was placed");
    assert!(feed.poll_fd().is_none(), "the watch retires with the debt");
    thread.join().expect("the bar thread joins");
    let connections = recorded.lock().expect("recorded locks").clone();
    assert_one_push_then_layout(&connections, 1);
    assert_eq!(feed.bells().0.len(), 1, "the bell answer landed");
}

#[test]
fn a_watch_retry_before_the_open_leaves_one_push() {
    // The benign order: the watch turn places the owed count before the
    // open asks. The ask joins that push's own layout read: still one
    // connection, one push, one count.
    let (_dir, socket) = scratch_socket("retry-open");
    let mut store = store();
    let mut feed = Feed::for_test(socket.clone(), "", "");
    feed.baseline(&store);
    shown(&mut store, ":1.1", "a");
    assert!(feed.sync(&store).is_some(), "nothing listens yet");
    assert!(feed.owed());
    let (recorded, thread) = conversation_bar(&socket, 1);
    wait_readable(&mut feed);
    assert!(
        feed.service(&store, true).is_none(),
        "the watch places the owed count"
    );
    feed.ask_layout(&store);
    assert!(drive(&mut feed, &store, Duration::from_secs(5)).is_empty());
    assert!(!feed.owed());
    thread.join().expect("the bar thread joins");
    let connections = recorded.lock().expect("recorded locks").clone();
    assert_one_push_then_layout(&connections, 1);
    assert_eq!(feed.bells().0.len(), 1);
}

#[test]
fn a_keyboard_open_while_still_absent_keeps_the_owed_push() {
    // The bar never restarted: the open has nothing to ask, so it forgets
    // the old bell and leaves the debt and its watch untouched. The count
    // still lands on the later bind.
    let (_dir, socket) = scratch_socket("owed-open-absent");
    let mut store = store();
    let mut feed = Feed::for_test(socket.clone(), "", "");
    feed.baseline(&store);
    shown(&mut store, ":1.1", "a");
    assert!(feed.sync(&store).is_some(), "nothing listens yet");
    assert!(feed.owed());
    feed.ask_layout(&store);
    assert!(
        feed.pending_poll().is_none(),
        "no layout-only request to a gone bar"
    );
    assert!(feed.owed(), "the debt survives the open");
    assert!(feed.poll_fd().is_some(), "the watch stays armed");
    let (recorded, thread) = conversation_bar(&socket, 1);
    wait_readable(&mut feed);
    assert!(feed.retry(&store).is_none());
    assert!(drive(&mut feed, &store, Duration::from_secs(5)).is_empty());
    assert!(!feed.owed(), "the rebind placed the owed count");
    thread.join().expect("the bar thread joins");
    let connections = recorded.lock().expect("recorded locks").clone();
    assert_one_push_then_layout(&connections, 1);
}

#[test]
fn a_keyboard_open_after_a_refused_dial_keeps_the_owed_push() {
    // A bar killed with its socket left behind: the first dial refuses and
    // the grace re-dial is scheduled. The open must keep the debt and the
    // grace; the bind over the stale file then places the count.
    let (_dir, socket) = scratch_socket("owed-open-stale");
    stale_socket(&socket);
    let mut store = store();
    let mut feed = Feed::for_test(socket.clone(), "", "");
    feed.baseline(&store);
    shown(&mut store, ":1.1", "a");
    assert!(
        feed.sync(&store).is_none(),
        "a refused dial starts the grace"
    );
    assert!(feed.owed());
    feed.ask_layout(&store);
    assert!(feed.owed(), "refused: still owed");
    assert!(feed.watch.is_some(), "the watch stays armed");
    assert!(
        feed.poll_fd().is_none(),
        "and unread until the grace is over"
    );
    std::fs::remove_file(&socket).expect("the stale socket unlinks");
    let (recorded, thread) = conversation_bar(&socket, 1);
    assert!(drive(&mut feed, &store, Duration::from_secs(5)).is_empty());
    assert!(!feed.owed(), "the re-dial placed the owed count");
    thread.join().expect("the bar thread joins");
    let connections = recorded.lock().expect("recorded locks").clone();
    assert_one_push_then_layout(&connections, 1);
}

/// Runs the feed the way the daemon's loop does: polls what the feed names,
/// bounded by its own timeout, and tells `service` the watch fired only when
/// the watch was in that poll and spoke. Returns once `done` holds, or panics
/// when nothing is left that could wake the daemon.
fn daemon_turns(feed: &mut Feed, store: &Store, done: impl Fn(&Feed) -> bool) {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    let start = Instant::now();
    while !done(feed) {
        assert!(start.elapsed() < Duration::from_secs(10), "never done");
        let due = feed.poll_timeout();
        // With no timeout the daemon sleeps on the fds alone: wait long
        // enough for a bar's reply, then call it asleep for good.
        let wait = due.unwrap_or(Duration::from_secs(2));
        let spec = Timespec {
            tv_sec: wait.as_secs() as _,
            tv_nsec: wait.subsec_nanos() as _,
        };
        let (spoke, watch_fired) = {
            let mut fds = Vec::new();
            if let Some((push, interest)) = feed.pending_poll() {
                fds.push(PollFd::from_borrowed_fd(push, interest));
            }
            let watch_at = feed.poll_fd().map(|watch| {
                fds.push(PollFd::from_borrowed_fd(watch, PollFlags::IN));
                fds.len() - 1
            });
            let ready = poll(&mut fds, Some(&spec)).expect("the poll");
            (
                ready > 0,
                watch_at.is_some_and(|at| !fds[at].revents().is_empty()),
            )
        };
        assert!(
            spoke || due.is_some(),
            "the daemon sleeps for good: owed={} in flight={}",
            feed.owed(),
            feed.pending_poll().is_some()
        );
        feed.service(store, watch_fired);
    }
}

/// Whether the push landed and nothing is left to do.
fn placed(feed: &Feed) -> bool {
    !feed.owed() && feed.pending_poll().is_none() && feed.poll_timeout().is_none()
}

/// Whether the last re-dial's timer is what the feed waits on: every counted
/// attempt has gone out.
fn last_wait(feed: &Feed) -> bool {
    feed.retries == feed.retry_cap && matches!(feed.redial, Some(Redial::Retry(_)))
}

#[test]
fn a_bar_restarted_during_the_last_re_dial_wait_is_dialed() {
    let (_dir, socket) = scratch_socket("lastwait");
    stale_socket(&socket);
    let mut store = store();
    let mut feed = Feed::for_test(socket.clone(), "", "");
    feed.baseline(&store);
    shown(&mut store, ":1.1", "a");
    assert!(
        feed.sync(&store).is_none(),
        "a refused dial starts the grace"
    );
    daemon_turns(&mut feed, &store, last_wait);
    std::fs::remove_file(&socket).expect("the stale socket unlinks");
    let bar = FakeBar::serve(socket, "{\"type\":\"ok\"}\n", 1);
    daemon_turns(&mut feed, &store, placed);
    assert_eq!(bar.requests_until(1)[0]["value"]["count"], 1);
}

/// Runs the in-flight attempt out of time now.
fn expire(feed: &mut Feed) {
    feed.pending.as_mut().expect("a push is in flight").deadline = Instant::now();
}

#[test]
fn a_bar_restarted_while_the_last_re_dial_is_in_flight_is_dialed() {
    // The old bar is wedged, and the new one binds while the last attempt at
    // the old one is still unanswered. That attempt then ends either way: the
    // old bar is killed, or the deadline runs out.
    for ending in ["killed", "timed out"] {
        let (_dir, socket) = scratch_socket("lastpush");
        let wedged = UnixListener::bind(&socket).expect("the wedged bar binds");
        let mut store = store();
        let mut feed = Feed::for_test(socket.clone(), "", "");
        feed.baseline(&store);
        shown(&mut store, ":1.1", "a");
        assert!(feed.sync(&store).is_none(), "the start never blocks");
        for attempt in 1..=feed.retry_cap {
            expire(&mut feed);
            daemon_turns(&mut feed, &store, |feed| {
                feed.retries == attempt && feed.pending.is_some()
            });
        }
        std::fs::remove_file(&socket).expect("the old socket unlinks");
        let bar = FakeBar::serve(socket, "{\"type\":\"ok\"}\n", 1);
        if ending == "killed" {
            // The newest connection waiting on it is the last attempt's.
            for _ in 0..feed.retry_cap {
                wedged.accept().expect("an earlier attempt connected");
            }
            let (last, _) = wedged.accept().expect("the last attempt connected");
            last.shutdown(std::net::Shutdown::Both)
                .expect("the connection closes");
        } else {
            expire(&mut feed);
        }
        daemon_turns(&mut feed, &store, placed);
        assert_eq!(bar.requests_until(1)[0]["value"]["count"], 1, "{ending}");
    }
}

#[test]
fn a_refused_socket_is_re_dialed_on_the_timer() {
    // A socket bound but not yet listening refuses, and `listen` raises no
    // watch event: only a timed re-dial can reach this bar.
    use rustix::net::{AddressFamily, SocketAddrUnix, SocketFlags, SocketType};
    let (_dir, socket) = scratch_socket("latelisten");
    let fd = rustix::net::socket_with(
        AddressFamily::UNIX,
        SocketType::STREAM,
        SocketFlags::CLOEXEC,
        None,
    )
    .expect("a socket");
    let address = SocketAddrUnix::new(&socket).expect("the path fits");
    rustix::net::bind(&fd, &address).expect("the slow bar binds");
    let mut store = store();
    let mut feed = Feed::for_test(socket, "", "");
    feed.baseline(&store);
    shown(&mut store, ":1.1", "a");
    assert!(
        feed.sync(&store).is_none(),
        "a refused dial starts the grace"
    );
    daemon_turns(&mut feed, &store, |feed| {
        matches!(feed.redial, Some(Redial::Retry(_)))
    });
    rustix::net::listen(&fd, 8).expect("the slow bar listens");
    let bar = FakeBar::serve_on(
        UnixListener::from(fd),
        "{\"type\":\"ok\"}\n",
        1,
        Answer::Immediate,
    );
    daemon_turns(&mut feed, &store, placed);
    assert_eq!(bar.requests_until(1)[0]["value"]["count"], 1);
}

/// An owed push in flight to a bar that has not answered yet, the watch
/// armed behind it. Returns that bar's listener, for the test to answer.
fn owed_push_in_flight(
    socket: &std::path::Path,
    store: &mut Store,
    feed: &mut Feed,
) -> UnixListener {
    feed.baseline(store);
    shown(store, ":1.1", "a");
    assert!(feed.sync(store).is_some(), "nothing listens yet");
    let old = UnixListener::bind(socket).expect("the first bar binds");
    wait_readable(feed);
    assert!(feed.service(store, true).is_none());
    assert!(feed.pending_poll().is_some(), "the owed push is in flight");
    old
}

/// Takes the one push waiting on `listener`, answers it `ok` and returns
/// the connection.
fn answer_ok(listener: &UnixListener) -> std::os::unix::net::UnixStream {
    let (stream, _) = listener.accept().expect("the push connected");
    let mut line = String::new();
    BufReader::new(&stream)
        .read_line(&mut line)
        .expect("the push reads");
    (&stream)
        .write_all(b"{\"type\":\"ok\"}\n")
        .expect("the answer goes out");
    stream
}

#[test]
fn a_bar_replaced_while_the_old_one_answers_gets_the_count() {
    // Replaced twice while the push waits: the count goes to the newest.
    let (_dir, socket) = scratch_socket("replaced");
    let mut store = store();
    let mut feed = Feed::for_test(socket.clone(), "", "");
    let old = owed_push_in_flight(&socket, &mut store, &mut feed);
    std::fs::remove_file(&socket).expect("the first socket unlinks");
    stale_socket(&socket);
    std::fs::remove_file(&socket).expect("the second socket unlinks");
    let bar = FakeBar::serve(socket, "{\"type\":\"ok\"}\n", 1);
    answer_ok(&old);
    daemon_turns(&mut feed, &store, placed);
    assert_eq!(bar.requests_until(1)[0]["value"]["count"], 1);
    assert!(feed.watch.is_none(), "the watch retires with the debt");
}

#[test]
fn a_bar_published_into_an_overflowed_watch_is_dialed() {
    let (dir, socket) = scratch_socket("overflow");
    let mut store = store();
    let mut feed = Feed::for_test(socket.clone(), "", "");
    feed.baseline(&store);
    shown(&mut store, ":1.1", "a");
    assert!(feed.sync(&store).is_some(), "nothing listens yet");
    // Fill the watch's queue past its limit, so the kernel drops the bar's
    // event and says only that it dropped something. Two names by turns: an
    // event equal to the one before it is merged into it.
    let limit: usize = std::fs::read_to_string("/proc/sys/fs/inotify/max_queued_events")
        .expect("the queue limit reads")
        .trim()
        .parse()
        .expect("the queue limit is a number");
    let names = [dir.path().join("a"), dir.path().join("b")];
    for turn in 0..=limit {
        let name = &names[turn % 2];
        let _ = std::fs::remove_file(name);
        std::fs::File::create(name).expect("an unrelated file");
    }
    let bar = FakeBar::serve(socket, "{\"type\":\"ok\"}\n", 1);
    daemon_turns(&mut feed, &store, placed);
    assert_eq!(bar.requests_until(1)[0]["value"]["count"], 1);
}

#[test]
fn an_unrelated_file_during_a_push_costs_no_second_one() {
    let (dir, socket) = scratch_socket("unrelated");
    let mut store = store();
    let mut feed = Feed::for_test(socket.clone(), "", "");
    let old = owed_push_in_flight(&socket, &mut store, &mut feed);
    std::fs::File::create(dir.path().join("other")).expect("an unrelated file");
    assert!(feed.poll_fd().is_none(), "the watch waits for the push");
    answer_ok(&old);
    daemon_turns(&mut feed, &store, placed);
    assert!(feed.watch.is_none(), "the watch retires with the debt");
}

#[test]
fn a_bar_published_before_the_watch_is_armed_is_dialed() {
    // The dial found no socket, and the bar bound before the watch could
    // see it: no event will ever say so.
    let (_dir, socket) = scratch_socket("unarmed");
    let mut store = store();
    let mut feed = Feed::for_test(socket.clone(), "", "");
    feed.baseline(&store);
    shown(&mut store, ":1.1", "a");
    let bar = FakeBar::serve(socket.clone(), "{\"type\":\"ok\"}\n", 1);
    feed.owed = true;
    feed.watch_for_absent_bar(&socket);
    daemon_turns(&mut feed, &store, placed);
    assert_eq!(bar.requests_until(1)[0]["value"]["count"], 1);
}

#[test]
fn a_bar_swapped_in_while_a_settled_push_waits_gets_the_count() {
    // Nothing is owed, so no watch is armed: only the socket itself can say
    // that the bar which answered is no longer the one published.
    for moment in [
        "before the answer",
        "gone at the answer",
        "in the layout read",
    ] {
        let (_dir, socket) = scratch_socket("swapped");
        let old = UnixListener::bind(&socket).expect("the first bar binds");
        let mut store = store();
        let mut feed = Feed::for_test(socket.clone(), "", "");
        feed.baseline(&store);
        shown(&mut store, ":1.1", "a");
        assert!(feed.sync(&store).is_none(), "the start never blocks");
        assert!(feed.watch.is_none(), "{moment}: settled, so unwatched");
        let publish = || {
            let _ = std::fs::remove_file(&socket);
            FakeBar::serve(socket.clone(), "{\"type\":\"ok\"}\n", 1)
        };
        let bar = match moment {
            "before the answer" => {
                let bar = publish();
                answer_ok(&old);
                bar
            }
            "gone at the answer" => {
                std::fs::remove_file(&socket).expect("the first socket unlinks");
                answer_ok(&old);
                daemon_turns(&mut feed, &store, |feed| {
                    feed.owed() && feed.watch.is_some() && feed.pending.is_none()
                });
                publish()
            }
            _ => {
                let answered = answer_ok(&old);
                daemon_turns(&mut feed, &store, |feed| {
                    feed.pending.as_ref().is_some_and(|push| push.layout)
                });
                let bar = publish();
                answered
                    .shutdown(std::net::Shutdown::Both)
                    .expect("the first bar closes");
                bar
            }
        };
        daemon_turns(&mut feed, &store, placed);
        assert_eq!(bar.requests_until(1)[0]["value"]["count"], 1, "{moment}");
    }
}

#[test]
fn a_bar_found_replaced_has_its_own_re_dials() {
    // An earlier spell spent every re-dial before its bar came. A bar found
    // to have replaced that one, by a later ask, is not owed less for it.
    let (_dir, socket) = scratch_socket("ownredials");
    stale_socket(&socket);
    let mut store = store();
    let mut feed = Feed::for_test(socket.clone(), "", "");
    feed.baseline(&store);
    shown(&mut store, ":1.1", "a");
    assert!(
        feed.sync(&store).is_none(),
        "a refused dial starts the grace"
    );
    daemon_turns(&mut feed, &store, |feed| {
        feed.pending.is_none() && feed.redial.is_none()
    });
    std::fs::remove_file(&socket).expect("the stale socket unlinks");
    let second = UnixListener::bind(&socket).expect("the second bar binds");
    daemon_turns(&mut feed, &store, |feed| feed.pending.is_some());
    answer_ok(&second)
        .shutdown(std::net::Shutdown::Both)
        .expect("the connection closes");
    daemon_turns(&mut feed, &store, placed);
    // A keyboard open asks the second bar, which is replaced before it says.
    feed.ask_layout(&store);
    let (asked, _) = second.accept().expect("the ask connected");
    std::fs::remove_file(&socket).expect("the second socket unlinks");
    let third = UnixListener::bind(&socket).expect("the third bar binds");
    asked
        .shutdown(std::net::Shutdown::Both)
        .expect("the connection closes");
    daemon_turns(&mut feed, &store, |feed| feed.redial.is_some());
    daemon_turns(&mut feed, &store, |feed| feed.pending.is_some());
    // The third bar drops the first attempt at it.
    let (dropped, _) = third.accept().expect("the push connected");
    dropped
        .shutdown(std::net::Shutdown::Both)
        .expect("the connection closes");
    daemon_turns(&mut feed, &store, |feed| feed.redial.is_some());
    daemon_turns(&mut feed, &store, |feed| feed.pending.is_some());
    answer_ok(&third);
    daemon_turns(&mut feed, &store, placed);
}

#[test]
fn an_unrelated_file_dials_nothing_while_a_count_is_owed() {
    // A bar that never answers, parked owed with a minimap mark it has not
    // taken either: every dial at it shows up in its backlog.
    let (dir, socket) = scratch_socket("flood");
    let silent = UnixListener::bind(&socket).expect("the silent bar binds");
    let mut store = store();
    let mut feed = Feed::for_test(socket, "", "");
    feed.push_deadline = Duration::from_millis(100);
    feed.highlight(Some(12), Some(200));
    feed.baseline(&store);
    shown(&mut store, ":1.1", "a");
    assert!(feed.sync(&store).is_none(), "the start never blocks");
    drive(&mut feed, &store, Duration::from_secs(10));
    assert!(feed.owed(), "parked owed");
    silent.set_nonblocking(true).expect("nonblocking");
    while silent.accept().is_ok() {}
    std::fs::File::create(dir.path().join("other")).expect("an unrelated file");
    wait_readable(&mut feed);
    assert!(feed.service(&store, true).is_none());
    assert_eq!(
        silent.accept().map(drop).map_err(|error| error.kind()),
        Err(std::io::ErrorKind::WouldBlock),
        "no push and no mark for a file that is not the bar's socket"
    );
    assert!(feed.pending_poll().is_none());
    assert!(feed.poll_timeout().is_none());
}

#[test]
fn a_dangling_link_at_the_socket_path_is_looked_at_once() {
    // Something is at the path and the dial finds nothing: the look behind a
    // newly armed watch dials once more, and never again, or the loop spins.
    let (dir, socket) = scratch_socket("dangling");
    std::os::unix::fs::symlink(dir.path().join("nothing"), &socket).expect("the link");
    let mut store = store();
    let mut feed = Feed::for_test(socket, "", "");
    feed.baseline(&store);
    shown(&mut store, ":1.1", "a");
    assert!(feed.sync(&store).is_some(), "nothing there to dial");
    assert!(feed.poll_timeout().is_some(), "one look");
    feed.service(&store, false);
    assert!(feed.poll_timeout().is_none(), "then the watch alone");
}

#[test]
fn a_recreated_runtime_dir_is_watched_again() {
    let (dir, _) = scratch_socket("runtime");
    let runtime = dir.path().join("runtime");
    std::fs::create_dir(&runtime).expect("the runtime dir");
    // The daemon's own control socket is bound in the runtime dir: the
    // kernel keeps a removed directory alive for it, and the watch on that
    // directory is never told anything again.
    let _control = UnixListener::bind(runtime.join("scootnotify-test.sock")).expect("control");
    let socket = runtime.join("scootbar-test.sock");
    let mut store = store();
    let mut feed = Feed::for_test(socket.clone(), "", "");
    feed.baseline(&store);
    shown(&mut store, ":1.1", "a");
    assert!(feed.sync(&store).is_some(), "nothing listens yet");
    std::fs::remove_dir_all(&runtime).expect("the runtime dir goes");
    std::fs::create_dir(&runtime).expect("the runtime dir is back");
    // Nothing wakes the daemon for this: the next change does.
    shown(&mut store, ":1.2", "b");
    assert!(feed.sync(&store).is_some(), "still nothing listens");
    let bar = FakeBar::serve(socket, "{\"type\":\"ok\"}\n", 1);
    daemon_turns(&mut feed, &store, placed);
    assert_eq!(bar.requests_until(1)[0]["value"]["count"], 2);
}

#[test]
fn a_dialed_socket_is_replaced_only_once_its_file_changes() {
    use std::os::unix::fs::PermissionsExt;
    let (_dir, socket) = scratch_socket("dialed");
    let bar = UnixListener::bind(&socket).expect("the bar binds");
    let (dialed, _client) = Dialed::dial(socket.clone(), |path| {
        std::os::unix::net::UnixStream::connect(path).expect("a dial")
    });
    // Being dialed and accepted leaves the file alone: were it not so, every
    // push would read as replaced and go out again.
    bar.accept().expect("accepted");
    assert!(!dialed.replaced());
    // A new socket can reuse the old one's inode, so the change time counts.
    // The kernel stamps it from a coarse clock: let that tick.
    std::thread::sleep(Duration::from_millis(50));
    std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o700))
        .expect("the mode changes");
    assert!(dialed.replaced());
}

#[test]
fn a_bar_published_while_dialing_reads_as_replaced() {
    let (_dir, socket) = scratch_socket("whiledialing");
    let _old = UnixListener::bind(&socket).expect("the first bar binds");
    let (dialed, _) = Dialed::dial(socket.clone(), |path| {
        let client = std::os::unix::net::UnixStream::connect(path).expect("a dial");
        std::fs::remove_file(path).expect("the first socket unlinks");
        (
            client,
            UnixListener::bind(path).expect("the second bar binds"),
        )
    });
    assert!(dialed.replaced(), "the client is on the first bar");
}

/// Takes the one request waiting on `listener`, answers it `reply` and
/// returns the connection.
fn answer(listener: &UnixListener, reply: &str) -> std::os::unix::net::UnixStream {
    let (stream, _) = listener.accept().expect("the request connected");
    let mut line = String::new();
    BufReader::new(&stream)
        .read_line(&mut line)
        .expect("the request reads");
    (&stream)
        .write_all(reply.as_bytes())
        .expect("the answer goes out");
    stream
}

fn a_bell() -> Vec<BellSpot> {
    vec![BellSpot {
        output: None,
        origin: (0, 0),
        size: None,
        bar: (0, 0, 100, 30),
        bell: (80, 0, 20, 30),
    }]
}

#[test]
fn a_bar_swapped_in_gets_the_count_whatever_the_old_one_answers() {
    // Each of these settles a push. None of them settles it for the bar that
    // has taken the answering one's place.
    let replies = [
        "{\"type\":\"ok\"}\n",
        "{\"type\":\"error\",\"message\":\"module `notifications` is not placed\"}\n",
        "{\"type\":\"error\",\"message\":\"boom\"}\n",
    ];
    for reply in replies {
        let (_dir, socket) = scratch_socket("anyreply");
        let old = UnixListener::bind(&socket).expect("the first bar binds");
        let mut store = store();
        let mut feed = Feed::for_test(socket.clone(), "", "");
        feed.baseline(&store);
        shown(&mut store, ":1.1", "a");
        assert!(feed.sync(&store).is_none(), "the start never blocks");
        feed.set_bells(a_bell());
        std::fs::remove_file(&socket).expect("the first socket unlinks");
        let bar = FakeBar::serve(socket, "{\"type\":\"ok\"}\n", 1);
        // Held open: the first bar says nothing more, so nothing but its one
        // answer can show that it was replaced.
        let _answered = answer(&old, reply);
        daemon_turns(&mut feed, &store, |feed| {
            feed.pending.as_ref().is_none_or(|push| push.layout)
        });
        assert!(feed.redial.is_some(), "still owed, at once: {reply}");
        assert!(feed.bells().0.is_empty(), "the old bell is gone: {reply}");
        daemon_turns(&mut feed, &store, placed);
        assert_eq!(bar.requests_until(1)[0]["value"]["count"], 1, "{reply}");
    }
}

#[test]
fn a_replaced_bar_is_not_believed_about_its_bell() {
    let (_dir, socket) = scratch_socket("oldbell");
    let old = UnixListener::bind(&socket).expect("the first bar binds");
    let store = store();
    let mut feed = Feed::for_test(socket.clone(), "", "");
    feed.baseline(&store);
    feed.ask_layout(&store);
    feed.set_bells(a_bell());
    std::fs::remove_file(&socket).expect("the first socket unlinks");
    let _new = UnixListener::bind(&socket).expect("the second bar binds");
    let _answered = answer(&old, &format!("{LAYOUT_REPLY}\n"));
    daemon_turns(&mut feed, &store, |feed| feed.pending.is_none());
    assert!(
        feed.bells().0.is_empty(),
        "neither the old bell nor its answer"
    );
    assert!(feed.owed(), "the new bar is owed the count");
}

#[test]
fn a_bar_swapped_in_behind_a_link_gets_the_count() {
    // The path is a link: what counts is the socket it leads to.
    let (dir, socket) = scratch_socket("linked");
    let real = dir.path().join("real.sock");
    std::os::unix::fs::symlink(&real, &socket).expect("the link");
    let old = UnixListener::bind(&real).expect("the first bar binds");
    let mut store = store();
    let mut feed = Feed::for_test(socket, "", "");
    feed.baseline(&store);
    shown(&mut store, ":1.1", "a");
    assert!(feed.sync(&store).is_none(), "the start never blocks");
    std::fs::remove_file(&real).expect("the first socket unlinks");
    let bar = FakeBar::serve(real, "{\"type\":\"ok\"}\n", 1);
    answer_ok(&old);
    daemon_turns(&mut feed, &store, placed);
    assert_eq!(bar.requests_until(1)[0]["value"]["count"], 1);
}

#[test]
fn a_wanted_mark_goes_when_the_bar_appears_without_waiting_for_the_push() {
    // The bar is back and slow to answer the count: the mark does not wait
    // for that answer.
    let (_dir, socket) = scratch_socket("earlymark");
    let mut store = store();
    let mut feed = Feed::for_test(socket.clone(), "", "");
    feed.highlight(Some(12), Some(200));
    feed.baseline(&store);
    shown(&mut store, ":1.1", "a");
    assert!(feed.sync(&store).is_some(), "nothing listens yet");
    let bar = UnixListener::bind(&socket).expect("the bar binds");
    wait_readable(&mut feed);
    assert!(feed.service(&store, true).is_none());
    bar.set_nonblocking(true).expect("nonblocking");
    let mut requests = Vec::new();
    while let Ok((stream, _)) = bar.accept() {
        stream.set_nonblocking(false).expect("blocking");
        let mut line = String::new();
        BufReader::new(&stream)
            .read_line(&mut line)
            .expect("a line");
        let request: serde_json::Value = serde_json::from_str(&line).expect("JSON");
        requests.push(request["type"].clone());
    }
    assert_eq!(requests, ["set", "highlight-window"]);
}

#[test]
fn a_bar_that_takes_no_count_is_still_sent_the_mark_again() {
    // It answered, so it is up: a mark that went to an earlier bar goes again.
    let replies = [
        "{\"type\":\"error\",\"message\":\"module `notifications` is not placed\"}\n",
        "{\"type\":\"error\",\"message\":\"boom\"}\n",
    ];
    for reply in replies {
        let (_dir, socket) = scratch_socket("remark");
        let bar = UnixListener::bind(&socket).expect("the bar binds");
        let mut store = store();
        let mut feed = Feed::for_test(socket, "", "");
        feed.highlight(Some(12), Some(200));
        let _first_mark = bar.accept().expect("the mark connected");
        feed.baseline(&store);
        shown(&mut store, ":1.1", "a");
        assert!(feed.sync(&store).is_none(), "the start never blocks");
        let _answered = answer(&bar, reply);
        daemon_turns(&mut feed, &store, placed);
        bar.set_nonblocking(true).expect("nonblocking");
        let (mark, _) = bar.accept().expect("the mark goes again");
        mark.set_nonblocking(false).expect("blocking");
        let mut line = String::new();
        BufReader::new(&mark).read_line(&mut line).expect("a line");
        assert!(line.contains("highlight-window"), "{reply}: {line}");
    }
}
