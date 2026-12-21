//! A screen reader at the lock screen: the lock screen as AT-SPI tells it
//! to the session's own screen reader, focus on the password field, what
//! the message row says spoken without moving focus, never the password,
//! and no bus, however silent, standing between the lock and the unlock.
//!
//! Each test locks a headless scoot with this test binary re-executed
//! into `common::child` (see `lock.rs`'s module docs). Its session bus is
//! a private `dbus-daemon` that is also its accessibility bus, with
//! stand-ins for `org.a11y.Bus` and the registry and a client reading the
//! tree as a screen reader does (`scoot_dbus::testdaemon::a11y`). Skips
//! as `lock.rs` does, and without `dbus-daemon`
//! (`SCOOTBAR_REQUIRE_DBUS_DAEMON=1` makes that a failure).

use std::io::Read;
use std::os::fd::{AsRawFd, BorrowedFd};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use scoot_dbus::atspi::{role, state};
use scoot_dbus::testdaemon::Daemon;
use scoot_dbus::testdaemon::a11y::{Client, Heard, Stack};
use scoot_dbus::testdaemon::hung::Hung;
use scootui::entry::FAILED;
use scootui::test_support::{PATIENCE, Reaper, Session, wait_exit};

mod common;

use common::wait;

const REQUIRE: &str = "SCOOTLOCK_REQUIRE_SCOOT";

/// The re-executed locker (`common::child`). A no-op in a normal run.
#[test]
fn child() {
    common::child();
}

const NODE: &str = "/org/a11y/atspi/accessible/";

/// The node paths the lock screen uses (`src/lock/a11y.rs`).
fn node(id: u16) -> String {
    format!("{NODE}{id}")
}
const FRAME: u16 = 1;
const NAME: u16 = 3;
const FIELD: u16 = 4;
const STATUS: u16 = 7;

const PASSWORD: &str = "correct-horse";
const WRONG: &str = "wrong-battery-staple";

/// The longest a typed password may take to unlock here: a locker that
/// answers keys at once takes milliseconds, and a bus set up by blocking
/// would hold it two seconds.
const PROMPT: Duration = Duration::from_millis(1200);

fn session(tag: &str) -> Option<Session> {
    Session::scoot_requiring(
        Path::new(env!("CARGO_BIN_EXE_scootlock")),
        tag,
        1,
        "",
        REQUIRE,
    )
}

/// A started locker: its process, when its ready line came, its stderr.
struct Locker {
    child: Reaper,
    ready: mpsc::Receiver<Option<Duration>>,
    log: PathBuf,
}

impl Locker {
    /// Locks `session` with a locker in `mode` whose session bus is
    /// `bus`, with a ready pipe timed from the spawn.
    fn start(session: &Session, mode: &str, tag: &str, bus: &str) -> Self {
        let exe = std::env::current_exe().unwrap();
        let log = session.scratch.0.join(format!("locker-{tag}.log"));
        let mut command = session.scratch.command(&exe);
        command
            .args(["child", "--exact", "--nocapture", "--test-threads=1"])
            .env("WAYLAND_DISPLAY", &session.wayland_display)
            .env("SCOOTLOCK_CHILD", mode)
            .env("SCOOTLOCK_CHILD_FONT", session.scratch.font())
            .env(common::KEEP_TYPED, "1")
            .env("DBUS_SESSION_BUS_ADDRESS", bus)
            .stdout(Stdio::null())
            .stderr(std::fs::File::create(&log).unwrap());
        let (reader, writer) = std::io::pipe().unwrap();
        let raw = writer.as_raw_fd();
        command.env("SCOOTLOCK_CHILD_READY_FD", raw.to_string());
        #[allow(unsafe_code)]
        // SAFETY: runs in the forked child before exec; `raw` is the
        // pipe's write end, open in the parent (and so in the child) until
        // spawn returns. `fcntl` is async-signal-safe and allocates
        // nothing. (As `ready.rs` does.)
        unsafe {
            command.pre_exec(move || {
                let fd = BorrowedFd::borrow_raw(raw);
                rustix::io::fcntl_setfd(fd, rustix::io::FdFlags::empty())
                    .map_err(std::io::Error::from)
            });
        }
        let started = Instant::now();
        let child = command.spawn().unwrap();
        drop(writer);
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut reader = reader;
            let mut byte = [0u8; 1];
            let got = reader.read(&mut byte).unwrap_or(0);
            let _ = tx.send((got == 1).then(|| started.elapsed()));
        });
        Self {
            child: Reaper(child),
            ready: rx,
            log,
        }
    }

    /// How long the lock screen took to be up on every output.
    #[track_caller]
    fn ready(&self) -> Duration {
        match self.ready.recv_timeout(PATIENCE) {
            Ok(Some(took)) => took,
            Ok(None) => panic!("no ready line; the locker said:\n{}", self.log()),
            Err(_) => panic!("never ready; the locker said:\n{}", self.log()),
        }
    }

    fn log(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap_or_default()
    }
}

fn ipc_ok(session: &Session, request: &str) {
    let reply = session.scoot_ipc(request);
    assert_eq!(reply["type"], "ok", "{request}: {reply}");
}

fn type_text(session: &Session, text: &str) {
    ipc_ok(
        session,
        &format!(
            r#"{{"type":"type","text":{}}}"#,
            serde_json::to_string(text).unwrap()
        ),
    );
}

fn key(session: &Session, keys: &str) {
    ipc_ok(session, &format!(r#"{{"type":"key","keys":"{keys}"}}"#));
}

fn locked(session: &Session) -> bool {
    session.scoot_ipc(r#"{"type":"locked"}"#)["locked"] == true
}

/// Types `password` and Enter; how long until the locker had unlocked
/// and exited 0.
#[track_caller]
fn unlock(session: &Session, locker: &mut Locker, password: &str) -> Duration {
    let started = Instant::now();
    type_text(session, password);
    key(session, "Return");
    let code = wait_exit(&mut locker.child.0).code();
    let took = started.elapsed();
    assert_eq!(code, Some(0), "the locker said:\n{}", locker.log());
    assert!(!locked(session));
    took
}

/// The paths that were told they have focus, in order.
fn focused(heard: &[Heard]) -> Vec<String> {
    heard
        .iter()
        .filter(|h| h.member == "StateChanged" && h.detail == "focused" && h.detail1 == 1)
        .map(|h| h.path.clone())
        .collect()
}

/// What was announced, in order.
fn announced(heard: &[Heard]) -> Vec<Heard> {
    heard
        .iter()
        .filter(|h| h.member == "Announcement")
        .cloned()
        .collect()
}

struct Reader {
    locker: Locker,
    client: Client,
    stack: Stack,
    /// The locker's unique name on the bus.
    app: String,
    session: Session,
    _daemon: Daemon,
}

/// A locked session whose locker's session bus carries a screen reader's
/// stack, with a screen reader listening; waits for the locker to
/// register and to say where focus is.
fn start(tag: &str, mode: &str) -> Option<Reader> {
    let daemon = Daemon::spawn()?;
    let session = session(tag)?;
    let stack = Stack::start(&daemon);
    let mut client = Client::connect(&daemon.path());
    let bus = format!("unix:path={}", daemon.path().display());
    let locker = Locker::start(&session, mode, tag, &bus);
    locker.ready();
    let app = stack.wait_embedded();
    client.wait_for("the password field focused", |heard| {
        focused(heard).last() == Some(&node(FIELD))
    });
    Some(Reader {
        locker,
        client,
        stack,
        app,
        session,
        _daemon: daemon,
    })
}

#[test]
fn a_screen_reader_reads_the_lock_screen_and_hears_the_password_field_focused() {
    let Some(mut r) = start("sr-walk", &format!("password:{PASSWORD}")) else {
        return;
    };
    assert!(
        r.client
            .heard()
            .iter()
            .any(|h| h.member == "Activate" && h.path == node(FRAME)),
        "the lock screen's window is activated: {:?}",
        r.client.heard()
    );
    let seen = r.client.walk(&r.app);
    let find = |id: u16| {
        seen.iter()
            .find(|s| s.path == node(id))
            .cloned()
            .unwrap_or_else(|| panic!("no node {id} in {seen:?}"))
    };
    assert_eq!(
        (seen[0].role, seen[0].name.as_str()),
        (role::APPLICATION, "scootlock")
    );
    let frame = find(FRAME);
    assert_eq!(
        (frame.role, frame.name.as_str()),
        (role::FRAME, "Lock screen")
    );
    assert_ne!(frame.states & state::ACTIVE, 0);
    let name = find(NAME);
    assert_eq!(name.role, role::HEADING);
    assert!(!name.name.is_empty(), "the user's name");
    let field = find(FIELD);
    assert_eq!(
        (field.role, field.name.as_str()),
        (role::PASSWORD_TEXT, "Password")
    );
    assert_ne!(field.states & state::FOCUSED, 0);
    assert_eq!(field.description, "Type your password to unlock");
    assert!(
        seen.iter().all(|s| s.role != role::PUSH_BUTTON),
        "the lock screen has no buttons: {seen:?}"
    );
    assert!(
        seen.iter().all(|s| s.states & state::SHOWING != 0),
        "only what is shown is in the tree"
    );
    let (_, interfaces) = r
        .client
        .call(
            &r.app,
            &node(FIELD),
            "org.a11y.atspi.Accessible",
            "GetInterfaces",
            "",
            &[],
        )
        .expect("its interfaces");
    assert!(
        interfaces.windows(4).any(|w| w == b"Text"),
        "the password field has text, as GTK's password entry does: its dots"
    );
    assert_eq!(text_of(&mut r, FIELD), "", "nothing typed yet");
    unlock(&r.session, &mut r.locker, PASSWORD);
}

/// What the field's text-changed insertions said, in order.
fn inserted(heard: &[Heard], id: u16) -> String {
    heard
        .iter()
        .filter(|h| h.member == "TextChanged" && h.detail == "insert" && h.path == node(id))
        .filter_map(|h| h.text.clone())
        .collect()
}

/// Field `id`'s whole text, read as a screen reader reads it.
fn text_of(r: &mut Reader, id: u16) -> String {
    let mut w = scoot_dbus::proto::Writer::new();
    w.i32(0);
    w.i32(-1);
    let (_, body) = r
        .client
        .call(
            &r.app,
            &node(id),
            "org.a11y.atspi.Text",
            "GetText",
            "ii",
            &w.take_body().unwrap(),
        )
        .expect("its text");
    scoot_dbus::proto::Reader::le(&body)
        .str()
        .unwrap()
        .to_owned()
}

#[test]
fn a_typed_password_is_heard_only_as_masks_and_a_wrong_one_is_spoken_without_moving_focus() {
    const MASK: char = '\u{25cf}';
    let Some(mut r) = start("sr-secret", &format!("password:{PASSWORD}")) else {
        return;
    };
    r.client.clear();
    let before = r.stack.keys().len();
    type_text(&r.session, WRONG);
    let masks: String = std::iter::repeat_n(MASK, WRONG.len()).collect();
    // Each key is heard, as GTK's password entry says one: a mask.
    r.client.wait_for("a mask for each key", |heard| {
        inserted(heard, FIELD) == masks
    });
    let walked = r.client.walk(&r.app);
    assert!(
        walked
            .iter()
            .all(|s| !s.name.contains(WRONG) && !s.description.contains(WRONG))
    );
    assert_eq!(text_of(&mut r, FIELD), masks, "its text is the dots");
    // Its keys went to the registry masked: none as itself.
    let typed: Vec<_> = r.stack.keys().into_iter().skip(before).collect();
    assert_eq!(typed.len(), 2 * WRONG.len(), "{typed:?}");
    for (key, _) in &typed {
        assert_eq!(
            (key.keysym, key.keycode, key.modifiers & 3),
            (scoot_dbus::atspi::key::MASK_KEYSYM, 0, 0),
            "{key:?}"
        );
    }
    key(&r.session, "Return");
    r.client
        .wait_for("the refusal spoken", |heard| !announced(heard).is_empty());
    let spoken = announced(r.client.heard());
    assert_eq!(spoken[0].path, node(STATUS), "spoken from the message row");
    assert_eq!(spoken[0].text.as_deref(), Some(FAILED), "{spoken:?}");
    assert!(
        focused(r.client.heard())
            .iter()
            .all(|path| *path == node(FIELD)),
        "the refusal moves no focus: {:?}",
        focused(r.client.heard())
    );
    assert_ne!(
        r.client.states(&r.app, &node(FIELD)) & state::FOCUSED,
        0,
        "the field keeps focus"
    );
    let took = unlock(&r.session, &mut r.locker, PASSWORD);
    assert!(took < PROMPT, "the unlock took {took:?}");
    for secret in [WRONG, PASSWORD] {
        let bytes = secret.as_bytes();
        assert!(
            r.client
                .heard()
                .iter()
                .all(|h| !h.body.windows(bytes.len()).any(|w| w == bytes)),
            "a signal carried {secret:?}"
        );
        assert!(
            !r.client.replies().windows(bytes.len()).any(|w| w == bytes),
            "a reply carried {secret:?}"
        );
    }
    // Nor any key of either: every key handed on is a mask or one that
    // types nothing.
    for (key, body) in r.stack.keys().into_iter().skip(before) {
        assert!(
            !WRONG
                .chars()
                .chain(PASSWORD.chars())
                .any(|c| key.keysym == u32::from(c)),
            "a key went as itself: {key:?}"
        );
        for secret in [WRONG, PASSWORD] {
            let bytes = secret.as_bytes();
            assert!(!body.windows(bytes.len()).any(|w| w == bytes));
        }
    }
    assert_eq!(r.stack.embedded().len(), 1, "registered once");
}

#[test]
fn caps_lock_is_spoken_once_as_it_turns_on() {
    let Some(mut r) = start("sr-caps", &format!("password:{PASSWORD}")) else {
        return;
    };
    r.client.clear();
    key(&r.session, "Caps_Lock");
    r.client.wait_for("Caps Lock spoken", |heard| {
        announced(heard)
            .iter()
            .any(|h| h.text.as_deref() == Some("Caps Lock is on"))
    });
    type_text(&r.session, "a");
    r.client.listen(Duration::from_millis(300));
    let times = announced(r.client.heard())
        .iter()
        .filter(|h| h.text.as_deref() == Some("Caps Lock is on"))
        .count();
    assert_eq!(times, 1);
    key(&r.session, "Caps_Lock");
    key(&r.session, "Escape");
    unlock(&r.session, &mut r.locker, PASSWORD);
}

#[test]
fn a_pam_message_is_spoken_as_it_arrives() {
    let Some(mut r) = start("sr-note", &format!("noted:{PASSWORD}")) else {
        return;
    };
    r.client.clear();
    type_text(&r.session, WRONG);
    key(&r.session, "Return");
    r.client.wait_for("PAM's line spoken", |heard| {
        announced(heard)
            .iter()
            .any(|h| h.text.as_deref() == Some(common::NOTE) && h.path == node(STATUS))
    });
    unlock(&r.session, &mut r.locker, PASSWORD);
}

#[test]
fn with_no_screen_reader_listening_the_lock_screen_says_nothing_and_answers_what_it_is_asked() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let Some(session) = session("sr-unheard") else {
        return;
    };
    let stack = Stack::start(&daemon);
    let mut client = Client::connect_unregistered(&daemon.path());
    let bus = format!("unix:path={}", daemon.path().display());
    let mut locker = Locker::start(&session, &format!("password:{PASSWORD}"), "unheard", &bus);
    locker.ready();
    let app = stack.wait_embedded();
    type_text(&session, "abc");
    client.listen(Duration::from_millis(300));
    assert!(
        client.heard().iter().all(|h| h.sender != app),
        "said with no one listening: {:?}",
        client.heard()
    );
    // Asked anyway, it answers with what it shows now.
    let seen = client.walk(&app);
    let field = seen
        .iter()
        .find(|s| s.path == node(FIELD))
        .expect("the password field");
    assert_eq!(field.role, role::PASSWORD_TEXT);
    assert_ne!(field.states & state::FOCUSED, 0, "{field:?}");
    // A screen reader starts while locked: it is told where focus is.
    client.register();
    client.wait_for("the focus told", |heard| {
        focused(heard).last() == Some(&node(FIELD))
    });
    key(&session, "Escape");
    unlock(&session, &mut locker, PASSWORD);
}

#[test]
fn a_session_bus_without_the_accessibility_service_changes_nothing_but_one_line() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let Some(session) = session("sr-none") else {
        return;
    };
    let bus = format!("unix:path={}", daemon.path().display());
    let mut locker = Locker::start(&session, &format!("password:{PASSWORD}"), "none", &bus);
    locker.ready();
    wait("the screen reader's one line", || {
        locker
            .log()
            .contains("a screen reader cannot read this screen")
    });
    unlock(&session, &mut locker, PASSWORD);
    let log = locker.log();
    let lines: Vec<_> = log
        .lines()
        .filter(|l| l.contains("screen reader"))
        .collect();
    assert_eq!(lines.len(), 1, "{log}");
    assert!(lines[0].contains("off"), "{log}");
}

/// Lock-to-ready and type-to-unlock, with no session bus, a screen
/// reader's, a session bus that takes the connection and never answers,
/// and an accessibility bus that does the same. The locker dials only
/// after its first frame, and on its poll: neither time may grow by the
/// two seconds a blocking set-up would hold it.
#[test]
fn a_bus_that_never_answers_delays_neither_the_lock_screen_nor_the_unlock() {
    let (Some(served), Some(pointing)) = (Daemon::spawn(), Daemon::spawn()) else {
        return;
    };
    let Some(session) = session("sr-hung") else {
        return;
    };
    let _stack = Stack::start(&served);
    let mut client = Client::connect(&served.path());
    let hung_session = Hung::start("lock-session");
    let hung_a11y = Hung::start("lock-a11y");
    let _pointing = Stack::start_at(&pointing, hung_a11y.address());
    let none = common::no_session_bus(&session.scratch.0);
    let reader = format!("unix:path={}", served.path().display());
    let a11y = format!("unix:path={}", pointing.path().display());
    let cases: [(&str, &str, Option<&Hung>); 4] = [
        ("no session bus", &none, None),
        ("a screen reader listening", &reader, None),
        (
            "a session bus that never answers",
            &hung_session.address(),
            Some(&hung_session),
        ),
        (
            "an accessibility bus that never answers",
            &a11y,
            Some(&hung_a11y),
        ),
    ];
    let mut base = None;
    for (at, (what, bus, hung)) in cases.into_iter().enumerate() {
        let mut locker = Locker::start(
            &session,
            &format!("password:{PASSWORD}"),
            &format!("hung-{at}"),
            bus,
        );
        let ready = locker.ready();
        if at == 1 {
            client.wait_for("the field focused", |heard| {
                focused(heard).last() == Some(&node(FIELD))
            });
        }
        if let Some(hung) = hung {
            // The locker is held mid-set-up now, with keys to answer.
            wait("the hung bus dialled", || hung.taken() > 0);
        }
        let took = unlock(&session, &mut locker, PASSWORD);
        eprintln!("{what}: ready after {ready:?}, unlocked {took:?} after the first key");
        assert!(took < PROMPT, "{what}: the unlock took {took:?}");
        let base = *base.get_or_insert(ready);
        assert!(
            ready < base + Duration::from_secs(1),
            "{what}: ready after {ready:?}, against {base:?} with no bus"
        );
    }
}

/// Context switches of the locker's poll thread over 60 s at idle, with
/// no session bus, a session bus without the accessibility service, and
/// a screen reader listening. Not a gate (a busy machine wakes it more);
/// run by hand for a change that adds a descriptor or a timer:
/// `cargo test -p scootlock --test screen_reader -- --ignored --nocapture
/// idle_wakeups` (nextest stops a test at two minutes).
#[test]
#[ignore = "takes three minutes; prints numbers"]
fn idle_wakeups_with_and_without_a_screen_reader() {
    let (Some(plain), Some(served)) = (Daemon::spawn(), Daemon::spawn()) else {
        return;
    };
    let Some(session) = session("sr-idle") else {
        return;
    };
    let _stack = Stack::start(&served);
    let mut client = Client::connect(&served.path());
    let none = common::no_session_bus(&session.scratch.0);
    let bare = format!("unix:path={}", plain.path().display());
    let reader = format!("unix:path={}", served.path().display());
    for (at, (what, bus)) in [
        ("no session bus", none.as_str()),
        ("no accessibility service", bare.as_str()),
        ("a screen reader listening", reader.as_str()),
    ]
    .into_iter()
    .enumerate()
    {
        let mut locker = Locker::start(
            &session,
            &format!("password:{PASSWORD}"),
            &format!("idle-{at}"),
            bus,
        );
        locker.ready();
        if at == 2 {
            client.wait_for("the field focused", |heard| {
                focused(heard).last() == Some(&node(FIELD))
            });
        }
        // Let the lock settle (the field's rest motion, the bus set-up).
        std::thread::sleep(Duration::from_secs(3));
        let pid = locker.child.0.id();
        let switches = || {
            let status = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap();
            status
                .lines()
                .filter(|l| l.contains("ctxt_switches"))
                .filter_map(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())
                .sum::<u64>()
        };
        let before = switches();
        std::thread::sleep(Duration::from_secs(60));
        let after = switches();
        eprintln!("{what}: {} context switches in 60 s", after - before);
        unlock(&session, &mut locker, PASSWORD);
    }
}
