//! A screen reader at the login screen: the card as AT-SPI tells it, focus
//! moves in the order the screen draws, what the message row says spoken
//! without moving focus, and never the password. Each test runs
//! `scootgreet greet` on a headless scoot with the fake greetd, and a
//! private `dbus-daemon` as both its session bus and its accessibility bus,
//! with stand-ins for `org.a11y.Bus` and the registry and a client reading
//! the tree as a screen reader does (`scoot_dbus::testdaemon::a11y`).
//! Skips as `tests/power.rs` does, and without `dbus-daemon`.

#[allow(dead_code)] // The other tests use the rest.
mod support {
    pub mod desk;
    pub mod fake_greetd;
    pub mod fake_logind;
    pub mod hung;
    pub mod power;
    pub mod virtual_keyboard;
}

use scoot_dbus::atspi::{role, state};
use scoot_dbus::testdaemon::Daemon;
use scoot_dbus::testdaemon::a11y::{Client, Heard, Stack};
use support::desk::{Desk, Options};
use support::fake_greetd::Pam;
use support::fake_logind::{FakeLogind, Script};
use support::hung::{Hung, PROMPT, name_reaches_greetd};
use support::power::{PASSWORD, asked, buttons, password};
use support::virtual_keyboard::VirtualKeyboard;

const NODE: &str = "/org/a11y/atspi/accessible/";

/// The node paths the screen uses (`src/screen/a11y.rs`).
fn node(id: u16) -> String {
    format!("{NODE}{id}")
}
const USERNAME: u16 = 5;
const SECRET: u16 = 6;
const STATUS: u16 = 8;
const SUSPEND: u16 = 11;
const RESTART: u16 = 12;
const CONFIRM: u16 = 14;
const CANCEL: u16 = 15;
const USERS: u16 = 3;
const SESSIONS: u16 = 9;
/// The user list's first entry.
const USER_ITEMS: u16 = 49;

const PEOPLE: &str = "root:x:0:0:root:/root:/bin/bash\n\
                      alice:x:1000:1000:Alice Liddell:/home/user:/bin/bash\n\
                      bob:x:1001:1001:Bob:/home/user:/bin/zsh\n";

/// The paths that were told they have focus, in order.
fn focused(heard: &[Heard]) -> Vec<String> {
    heard
        .iter()
        .filter(|h| h.member == "StateChanged" && h.detail == "focused" && h.detail1 == 1)
        .map(|h| h.path.clone())
        .collect()
}

struct Reader {
    desk: Desk,
    stack: Stack,
    client: Client,
    /// The screen's unique name on the bus.
    app: String,
    _daemon: Daemon,
}

/// The login screen up with a screen reader's stack on its session bus,
/// and logind's, if one, on the system bus; waits for the screen to
/// register and to say where focus is.
fn start(tag: &str, scripts: &[(&str, Vec<Pam>)], logind: Option<&FakeLogind>) -> Option<Reader> {
    start_with(tag, scripts, logind, &Options::default(), USERNAME)
}

/// As [`start`], with `options`, the first focus on `first`.
fn start_with(
    tag: &str,
    scripts: &[(&str, Vec<Pam>)],
    logind: Option<&FakeLogind>,
    options: &Options<'_>,
    first: u16,
) -> Option<Reader> {
    let daemon = Daemon::spawn()?;
    let stack = Stack::start(&daemon);
    let mut client = Client::connect(&daemon.path());
    let session = format!("unix:path={}", daemon.path().display());
    let system = logind.map(FakeLogind::address);
    let mut env = vec![("DBUS_SESSION_BUS_ADDRESS", session.as_str())];
    if let Some(system) = &system {
        env.push(("DBUS_SYSTEM_BUS_ADDRESS", system.as_str()));
    }
    let desk = Desk::start(
        tag,
        scripts,
        &Options {
            env: &env,
            config: options.config,
            passwd: options.passwd,
            sessions: options.sessions,
            scoot: options.scoot,
            ..Options::default()
        },
    )?;
    let app = stack.wait_embedded();
    client.wait_for("the first focus", |heard| {
        focused(heard).last() == Some(&node(first))
    });
    Some(Reader {
        desk,
        stack,
        client,
        app,
        _daemon: daemon,
    })
}

impl Reader {
    /// Waits until the last focus told is `id`'s.
    #[track_caller]
    fn focus_on(&mut self, id: u16, what: &str) {
        let want = node(id);
        self.client
            .wait_for(what, |heard| focused(heard).last() == Some(&want));
    }
}

#[test]
fn a_screen_reader_reads_the_card_and_hears_focus_move_in_the_order_drawn() {
    let Some(logind) = FakeLogind::start(Script::all("yes")) else {
        return;
    };
    let Some(mut r) = start("reader-walk", &[("alice", password())], Some(&logind)) else {
        return;
    };
    asked(&r.desk, &logind);
    r.desk.idle();
    let seen = r.client.walk(&r.app);
    let find = |path: &str| seen.iter().find(|s| s.path.ends_with(path)).cloned();
    let root = &seen[0];
    assert_eq!(
        (root.role, root.name.as_str()),
        (role::APPLICATION, "scootgreet")
    );
    let frame = find("/1").expect("the card's window");
    assert_eq!((frame.role, frame.name.as_str()), (role::FRAME, "Login"));
    assert_ne!(frame.states & state::ACTIVE, 0, "the window is active");
    let field = find(&format!("/{USERNAME}")).expect("the username field");
    assert_eq!((field.role, field.name.as_str()), (role::ENTRY, "Username"));
    assert_ne!(field.states & state::FOCUSED, 0);
    assert_eq!(field.description, "Type your username to sign in");
    let buttons: Vec<_> = seen
        .iter()
        .filter(|s| s.role == role::PUSH_BUTTON)
        .map(|s| s.name.as_str())
        .collect();
    assert_eq!(buttons, ["Suspend", "Restart", "Shut down"]);
    assert!(
        seen.iter().all(|s| s.states & state::SHOWING != 0),
        "only what is shown is in the tree"
    );

    r.client.clear();
    r.desk.type_text("alice");
    r.desk.key("Return");
    r.focus_on(SECRET, "the password field focused");
    let secret = r.client.role(&r.app, &node(SECRET));
    assert_eq!(secret, role::PASSWORD_TEXT);
    assert_eq!(r.client.string(&r.app, &node(SECRET), "Name"), "Password");

    r.desk.key("Tab");
    r.focus_on(SUSPEND, "Tab to Suspend");
    r.desk.key("Tab");
    r.focus_on(RESTART, "Tab to Restart");
    r.desk.key("shift+Tab");
    r.focus_on(SUSPEND, "Shift+Tab back to Suspend");
    r.desk.key("Return");
    r.focus_on(CANCEL, "the confirm opens on Cancel");
    assert_eq!(r.client.role(&r.app, &node(CONFIRM)), role::DIALOG);
    assert_eq!(
        r.client.string(&r.app, &node(CONFIRM), "Name"),
        "Suspend now?"
    );
    r.desk.key("Escape");
    r.client.wait_for("the confirm gone", |heard| {
        heard.iter().any(|h| {
            h.member == "ChildrenChanged"
                && h.detail == "remove"
                && h.body.windows(14).any(|w| w == b"accessible/14\0")
        })
    });
    let order = focused(r.client.heard());
    let dedup: Vec<_> = order.iter().fold(Vec::<String>::new(), |mut out, path| {
        if out.last() != Some(path) {
            out.push(path.clone());
        }
        out
    });
    assert_eq!(
        &dedup[..5],
        [
            node(SECRET),
            node(SUSPEND),
            node(RESTART),
            node(SUSPEND),
            node(CANCEL)
        ],
        "{order:?}"
    );
    assert!(logind.actions().is_empty(), "nothing was powered off");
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
fn a_typed_username_is_heard_as_typed_and_its_keys_are_handed_on() {
    let Some(mut r) = start("reader-name", &[("alice", password())], None) else {
        return;
    };
    r.client.clear();
    r.desk.type_text("alice");
    r.client.wait_for("each letter heard", |heard| {
        inserted(heard, USERNAME) == "alice"
    });
    assert_eq!(text_of(&mut r, USERNAME), "alice");
    r.desk.key("BackSpace");
    r.client.wait_for("the last letter deleted", |heard| {
        heard.iter().any(|h| {
            h.member == "TextChanged"
                && h.detail == "delete"
                && h.path == node(USERNAME)
                && (h.detail1, h.text.as_deref()) == (4, Some("e"))
        })
    });
    let pressed: Vec<u32> = r
        .stack
        .keys()
        .into_iter()
        .filter(|(key, _)| !key.released)
        .map(|(key, _)| key.keysym)
        .collect();
    assert_eq!(
        pressed,
        [0x61, 0x6c, 0x69, 0x63, 0x65, 0xff08],
        "{pressed:x?}"
    );
}

#[test]
fn a_key_let_go_after_focus_moved_goes_as_its_press_did() {
    let options = Options {
        scoot: "[virtual_input]\nenabled = true\n",
        ..Options::default()
    };
    let Some(mut r) = start_with(
        "reader-let-go",
        &[("alice", password())],
        None,
        &options,
        USERNAME,
    ) else {
        return;
    };
    let socket = r
        .desk
        .session
        .runtime_dir()
        .join(&r.desk.session.wayland_display);
    let mut keyboard = VirtualKeyboard::plug_in(&socket, "us", "", "");
    // A name's last letter still down as Enter takes the screen on to the
    // password: let go there, it goes as itself.
    keyboard.type_text("alic");
    keyboard.hold("e");
    keyboard.key("Return");
    r.focus_on(SECRET, "the password field focused");
    keyboard.let_go("e");
    // A password's key still down as Escape takes the screen back to the
    // name: let go there, it still is not itself.
    keyboard.hold("x");
    r.client.wait_for("a mask in the field", |heard| {
        inserted(heard, SECRET).starts_with('\u{25cf}')
    });
    keyboard.key("Escape");
    r.focus_on(USERNAME, "Escape back to the name");
    keyboard.let_go("x");
    // A key typed after, as a mark: once its release is in (KEY_Z is
    // evdev 44), so is x's.
    keyboard.type_text("z");
    let keys = |r: &Reader| -> Vec<(bool, u32, u32)> {
        r.stack
            .keys()
            .into_iter()
            .map(|(key, _)| (key.released, key.keysym, key.keycode))
            .collect()
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !keys(&r).contains(&(true, u32::from(b'z'), 52)) {
        assert!(std::time::Instant::now() < deadline, "{:x?}", keys(&r));
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let keys = keys(&r);
    assert!(
        keys.iter().all(|&(_, keysym, _)| keysym != u32::from(b'x')),
        "a password key went as itself: {keys:x?}"
    );
    // KEY_E is evdev 18.
    let e: Vec<_> = keys
        .iter()
        .filter(|&&(_, keysym, _)| keysym == u32::from(b'e'))
        .collect();
    assert_eq!(e.first(), Some(&&(false, u32::from(b'e'), 26)), "{keys:x?}");
    assert_eq!(e.last(), Some(&&(true, u32::from(b'e'), 26)), "{keys:x?}");
}

#[test]
fn a_key_typed_on_a_power_button_goes_into_the_password_masked() {
    let Some(logind) = FakeLogind::start(Script::all("yes")) else {
        return;
    };
    let Some(mut r) = start("reader-row-typed", &[("alice", password())], Some(&logind)) else {
        return;
    };
    asked(&r.desk, &logind);
    r.desk.sign_in_as("alice");
    r.focus_on(SECRET, "the password field focused");
    r.desk.key("Tab");
    r.focus_on(SUSPEND, "Tab to Suspend");
    let before = r.stack.keys().len();
    r.client.clear();
    // Typed on the button, it is the field's: focus goes back, the key in.
    r.desk.type_text("q");
    r.client.wait_for("a mask in the field", |heard| {
        inserted(heard, SECRET) == "\u{25cf}"
    });
    let typed: Vec<_> = r.stack.keys().into_iter().skip(before).collect();
    assert!(!typed.is_empty());
    for (key, _) in &typed {
        assert_eq!(key.keysym, scoot_dbus::atspi::key::MASK_KEYSYM, "{key:?}");
    }
}

#[test]
fn a_typed_password_is_heard_only_as_masks_and_a_wrong_one_is_spoken_where_focus_is() {
    const WRONG: &str = "wrong-battery-staple";
    const MASK: char = '\u{25cf}';
    let Some(mut r) = start(
        "reader-secret",
        &[("alice", password()), ("alice", password())],
        None,
    ) else {
        return;
    };
    r.desk.sign_in_as("alice");
    r.focus_on(SECRET, "the password field focused");
    r.client.clear();
    let before = r.stack.keys().len();
    r.desk.type_text(WRONG);
    let masks: String = std::iter::repeat_n(MASK, WRONG.len()).collect();
    // Each key is heard, as GTK's password entry says one: a mask.
    r.client.wait_for("a mask for each key", |heard| {
        inserted(heard, SECRET) == masks
    });
    r.desk.idle();
    let walked = r.client.walk(&r.app);
    assert!(
        walked
            .iter()
            .all(|s| !s.name.contains(WRONG) && !s.description.contains(WRONG))
    );
    assert_eq!(text_of(&mut r, SECRET), masks, "its text is the dots");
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
    r.desk.key("Return");
    r.client.wait_for("the refusal spoken", |heard| {
        heard.iter().any(|h| h.member == "Announcement")
    });
    let spoken: Vec<_> = r
        .client
        .heard()
        .iter()
        .filter(|h| h.member == "Announcement")
        .cloned()
        .collect();
    let first = &spoken[0];
    assert!(
        first.text.as_deref().is_some_and(|t| !t.is_empty()),
        "{first:?}"
    );
    assert_eq!(first.path, node(STATUS), "spoken from the message row");
    assert!(
        focused(r.client.heard())
            .iter()
            .all(|path| *path == node(SECRET)),
        "the refusal moves no focus: {:?}",
        focused(r.client.heard())
    );
    r.desk.type_text(PASSWORD);
    r.desk.key("Return");
    r.desk.assert_logged_in("alice");
    r.client.listen(std::time::Duration::from_millis(200));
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
    // Nor any key of either: every key handed on since the field took
    // focus is a mask or one that types nothing.
    let handed: Vec<_> = r.stack.keys().into_iter().skip(before).collect();
    for (key, body) in &handed {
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
    let Some(mut r) = start("reader-caps", &[("alice", password())], None) else {
        return;
    };
    r.client.clear();
    r.desk.key("Caps_Lock");
    r.client.wait_for("Caps Lock spoken", |heard| {
        heard
            .iter()
            .any(|h| h.member == "Announcement" && h.text.as_deref() == Some("Caps Lock is on"))
    });
    r.desk.type_text("a");
    r.desk.idle();
    r.client.listen(std::time::Duration::from_millis(200));
    let times = r
        .client
        .heard()
        .iter()
        .filter(|h| h.text.as_deref() == Some("Caps Lock is on") && h.member == "Announcement")
        .count();
    assert_eq!(times, 1);
    r.desk.key("Caps_Lock");
}

#[test]
fn a_session_bus_without_the_accessibility_service_changes_nothing_but_one_line() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let session = format!("unix:path={}", daemon.path().display());
    let env = [("DBUS_SESSION_BUS_ADDRESS", session.as_str())];
    let Some(mut desk) = Desk::start(
        "reader-none",
        &[("alice", password())],
        &Options {
            env: &env,
            ..Options::default()
        },
    ) else {
        return;
    };
    // The screen dials on its poll: the line comes once the bus has said
    // there is no accessibility service.
    desk.greeter
        .wait("the screen reader's one line", |greeter| {
            greeter
                .log()
                .contains("a screen reader cannot read this screen")
        });
    desk.sign_in_as("alice");
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.assert_logged_in("alice");
    let log = desk.greeter.log();
    let lines: Vec<_> = log
        .lines()
        .filter(|l| l.contains("screen reader"))
        .collect();
    assert_eq!(lines.len(), 1, "{log}");
    assert!(lines[0].contains("off"), "{log}");
}

#[test]
fn the_user_row_names_each_person_and_focus_follows_the_list_cursor() {
    let options = Options {
        passwd: PEOPLE,
        sessions: &[("sway", "sway-session")],
        ..Options::default()
    };
    let Some(mut r) = start_with(
        "reader-people",
        &[("bob", password())],
        None,
        &options,
        USERNAME,
    ) else {
        return;
    };
    r.desk.idle();
    assert_eq!(r.client.string(&r.app, &node(USERS), "Name"), "User Other…");
    assert_eq!(r.client.role(&r.app, &node(USERS)), role::COMBO_BOX);
    assert_eq!(r.client.role(&r.app, &node(SESSIONS)), role::COMBO_BOX);
    assert!(
        r.client
            .string(&r.app, &node(SESSIONS), "Name")
            .starts_with("Session "),
        "the chip names its session"
    );
    r.desk.key("shift+Tab");
    r.focus_on(USERS, "the user row");
    assert_ne!(r.client.states(&r.app, &node(USERS)) & state::COLLAPSED, 0);
    r.desk.key("Return");
    r.focus_on(USER_ITEMS + 2, "the list open on Other…");
    let names: Vec<_> = r
        .client
        .children(&r.app, &node(4))
        .iter()
        .map(|path| r.client.string(&r.app, path, "Name"))
        .collect();
    assert_eq!(names, ["Alice Liddell", "Bob", "Other…"]);
    r.desk.key("Up");
    r.focus_on(USER_ITEMS + 1, "Up to Bob");
    r.desk.key("Return");
    r.focus_on(SECRET, "Bob's password");
    assert_eq!(r.client.string(&r.app, &node(USERS), "Name"), "User Bob");
}

#[test]
fn a_pam_question_is_named_by_its_prompt_and_pam_s_info_is_spoken() {
    let script = vec![
        Pam::Secret("Password: ", PASSWORD),
        Pam::Info("Enter the code from your app"),
        Pam::Visible("Verification code: ", "123456"),
    ];
    let Some(mut r) = start("reader-otp", &[("alice", script)], None) else {
        return;
    };
    r.desk.sign_in_as("alice");
    r.focus_on(SECRET, "the password field focused");
    r.desk.type_text(PASSWORD);
    r.desk.key("Return");
    r.focus_on(USERNAME, "the code's field");
    assert_eq!(r.client.role(&r.app, &node(USERNAME)), role::ENTRY);
    assert_eq!(
        r.client.string(&r.app, &node(USERNAME), "Name"),
        "Verification code"
    );
    r.client.wait_for("PAM's info spoken", |heard| {
        heard.iter().any(|h| {
            h.member == "Announcement"
                && h.text
                    .as_deref()
                    .is_some_and(|t| t.contains("Enter the code from your app"))
        })
    });
    r.desk.type_text("123456");
    r.desk.key("Return");
    r.desk.assert_logged_in("alice");
}

/// A stand-in screen reader: says its pid and what it was handed in
/// `dir/said`, then waits to be stopped. The greet.toml lines for it.
fn stand_in(dir: &std::path::Path, start: bool) -> String {
    let script = dir.join("reader");
    scoot_rt::test_support::write_executable(
        &script,
        format!(
            "#!/bin/sh\necho \"$$ ${{GREETD_SOCK:-none}} ${{WAYLAND_DISPLAY:-none}} $*\" > {0}/said.part\n\
             mv {0}/said.part {0}/said\nexec sleep 600\n",
            dir.display()
        ),
    )
    .unwrap();
    format!(
        "[screen-reader]\nstart = {start}\ncommand = [\"{}\", \"--from-test\"]\n",
        script.display()
    )
}

/// What the stand-in said, once it has.
#[track_caller]
fn said(dir: &std::path::Path) -> (i32, String, String, String) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    loop {
        if let Ok(text) = std::fs::read_to_string(dir.join("said")) {
            let mut words = text.split_whitespace().map(str::to_owned);
            let pid = words.next().unwrap().parse().unwrap();
            let sock = words.next().unwrap();
            let display = words.next().unwrap();
            let args = words.collect::<Vec<_>>().join(" ");
            return (pid, sock, display, args);
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the screen reader never started"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// Whether the process is still running (a zombie has ended).
fn alive(pid: i32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|stat| {
        stat.rsplit(')')
            .next()
            .is_some_and(|rest| !rest.trim_start().starts_with('Z'))
    })
}

#[track_caller]
fn wait_gone(pid: i32, what: &str) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while alive(pid) {
        assert!(std::time::Instant::now() < deadline, "{what}");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[test]
fn super_alt_s_starts_the_screen_reader_and_stops_it_and_types_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let config = stand_in(dir.path(), false);
    let Some(mut desk) = Desk::start(
        "reader-toggle",
        &[("alice", password())],
        &Options {
            config: &config,
            ..Options::default()
        },
    ) else {
        return;
    };
    desk.idle();
    assert!(!dir.path().join("said").exists(), "off until asked");
    desk.key("super+alt+s");
    let (pid, sock, display, args) = said(dir.path());
    assert_eq!(sock, "none", "never greetd's socket");
    assert_ne!(display, "none", "it reads the screen's compositor");
    assert_eq!(args, "--from-test");
    assert!(alive(pid));
    desk.key("super+alt+s");
    wait_gone(pid, "Super+Alt+S again stops it");
    std::fs::remove_file(dir.path().join("said")).unwrap();
    desk.key("super+alt+s");
    let (again, ..) = said(dir.path());
    assert!(alive(again), "and starts it again");
    // None of it was typed: the name is what was typed after.
    desk.sign_in_as("alice");
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.assert_logged_in("alice");
    wait_gone(again, "it ends with the login screen");
    let log = desk.greeter.log();
    assert!(log.contains("screen reader: started"), "{log}");
}

#[test]
fn start_true_starts_the_screen_reader_with_the_screen_and_it_dies_with_it() {
    let dir = tempfile::tempdir().unwrap();
    let config = stand_in(dir.path(), true);
    let Some(mut desk) = Desk::start(
        "reader-start",
        &[("alice", password())],
        &Options {
            config: &config,
            ..Options::default()
        },
    ) else {
        return;
    };
    let (pid, ..) = said(dir.path());
    assert!(alive(pid));
    let greeter = desk.greeter.pid();
    // Killed outright: no Drop runs, only the kernel's parent-death signal.
    std::process::Command::new("kill")
        .args(["-KILL", &greeter.to_string()])
        .status()
        .unwrap();
    wait_gone(pid, "the screen reader outlived a killed login screen");
    let _ = desk.greeter.status();
}

#[test]
fn a_session_bus_that_never_answers_holds_up_neither_the_screen_nor_a_name() {
    let hung = Hung::start("hung-session");
    let session = hung.address();
    let env = [("DBUS_SESSION_BUS_ADDRESS", session.as_str())];
    let Some(mut desk) = Desk::start(
        "reader-hung-session",
        &[("alice", password())],
        &Options {
            env: &env,
            ..Options::default()
        },
    ) else {
        return;
    };
    let took = name_reaches_greetd(&desk);
    assert!(took < PROMPT, "the name took {took:?}");
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.assert_logged_in("alice");
}

#[test]
fn an_accessibility_bus_that_never_answers_holds_up_neither_the_screen_nor_a_name() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let hung = Hung::start("hung-a11y");
    let stack = Stack::start_at(&daemon, hung.address());
    let session = format!("unix:path={}", daemon.path().display());
    let env = [("DBUS_SESSION_BUS_ADDRESS", session.as_str())];
    let Some(mut desk) = Desk::start(
        "reader-hung-a11y",
        &[("alice", password())],
        &Options {
            env: &env,
            ..Options::default()
        },
    ) else {
        return;
    };
    // The screen has asked where the accessibility bus is, and dials it
    // (and redials it) with the name typed meanwhile.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while stack.asks().is_empty() {
        assert!(
            std::time::Instant::now() < deadline,
            "never asked for the bus"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let took = name_reaches_greetd(&desk);
    assert!(took < PROMPT, "the name took {took:?}");
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.assert_logged_in("alice");
}

#[test]
fn a_click_on_a_power_button_is_heard_as_focus_on_its_confirm() {
    let Some(logind) = FakeLogind::start(Script::all("yes")) else {
        return;
    };
    let Some(mut r) = start("reader-click", &[("alice", password())], Some(&logind)) else {
        return;
    };
    asked(&r.desk, &logind);
    r.desk.idle();
    let (suspend, _) = buttons();
    r.client.clear();
    r.desk.click(suspend.0, suspend.1);
    r.focus_on(CANCEL, "focus on the confirm's Cancel after the click");
    let name = r.client.string(&r.app, &node(CONFIRM), "Name");
    assert_eq!(name, "Suspend now?");
}

#[test]
fn with_no_screen_reader_listening_the_screen_says_nothing_and_answers_what_it_is_asked() {
    let Some(daemon) = Daemon::spawn() else {
        return;
    };
    let stack = Stack::start(&daemon);
    let mut client = Client::connect_unregistered(&daemon.path());
    let session = format!("unix:path={}", daemon.path().display());
    let env = [("DBUS_SESSION_BUS_ADDRESS", session.as_str())];
    let Some(desk) = Desk::start(
        "reader-unheard",
        &[("alice", password())],
        &Options {
            env: &env,
            ..Options::default()
        },
    ) else {
        return;
    };
    let app = stack.wait_embedded();
    desk.sign_in_as("alice");
    desk.idle();
    client.listen(std::time::Duration::from_millis(300));
    assert!(
        client.heard().iter().all(|h| h.sender != app),
        "said with no one listening: {:?}",
        client.heard()
    );
    // Asked anyway, it answers with what it shows now: the password.
    let seen = client.walk(&app);
    let field = seen
        .iter()
        .find(|s| s.path == node(SECRET))
        .expect("the password field");
    assert_eq!(field.role, role::PASSWORD_TEXT);
    assert_ne!(field.states & state::FOCUSED, 0, "{field:?}");
    // A screen reader starts: it is told where focus is.
    client.register();
    client.wait_for("the focus told", |heard| {
        focused(heard).last() == Some(&node(SECRET))
    });
}
