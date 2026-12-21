//! `scootgreet greet`, the real program, on a headless scoot and against the
//! fake greetd: logins typed at it, what it shows, and everything that must
//! not stop it.
//!
//! The tests need a `scoot` binary beside `scootgreet` (`-p scoot`) and skip
//! without one, unless `SCOOTGREET_REQUIRE_SCOOT` is set (and the hotplug
//! one a `sway`, `SCOOTGREET_REQUIRE_SWAY`).
//!
//! `SCOOTGREET_SHOTS=DIR` has the `look_different` tests write a picture of
//! each state there, for review beside the lab's. `SCOOTGREET_SHOTS_LOOK`
//! names a rendered look (what `scoot look build NAME --out` writes) to draw
//! them in, with `wallpaper.png` beside its `greet.toml` as the picture.

#[allow(dead_code)] // The other tests use the rest.
mod support {
    pub mod desk;
    pub mod fake_greetd;
    pub mod virtual_keyboard;
}

use std::ffi::OsStr;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use scootui::test_support::{PATIENCE, TYPED_LAYOUTS};
use support::desk::{Caged, Desk, Greeter, Options, settings, where_they_differ};
use support::fake_greetd::{FakeGreetd, Pam};
use support::virtual_keyboard::{VirtualKeyboard, can_compose};

const PASSWORD: &str = "correct-horse";

fn password() -> Vec<Pam> {
    vec![Pam::Secret("Password: ", PASSWORD)]
}

#[test]
fn a_typed_username_and_password_start_the_session() {
    let Some(mut desk) = Desk::start("login", &[("alice", password())], &Options::default()) else {
        return;
    };
    desk.sign_in_as("alice");
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.assert_logged_in("alice");
    assert_eq!(
        desk.greetd.request_types(),
        [
            "cancel_session",
            "create_session",
            "post_auth_message_response",
            "start_session"
        ]
    );
    let log = desk.greeter.log();
    assert!(!log.contains(PASSWORD) && log.is_empty(), "{log}");
}

#[test]
fn a_wrong_password_is_asked_for_again_and_escape_changes_the_username() {
    let scripts = [("alice", password()), ("bob", password())];
    let Some(mut desk) = Desk::start("again", &scripts, &Options::default()) else {
        return;
    };
    desk.sign_in_as("alice");
    desk.type_text("wrong");
    desk.key("Return");
    desk.greetd
        .wait_for("the next attempt", |greetd| greetd.creates() == 2);
    desk.key("Escape");
    desk.greetd.wait_for("the cancel", |greetd| {
        greetd
            .request_types()
            .last()
            .is_some_and(|t| t == "cancel_session")
    });
    desk.key("ctrl+u");
    desk.sign_in_as("bob");
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.assert_logged_in("bob");
}

#[test]
fn a_second_prompt_is_answered_too() {
    let script = vec![
        Pam::Secret("Password: ", PASSWORD),
        Pam::Info("A code was sent to your phone."),
        Pam::Visible("Verification code: ", "123456"),
    ];
    let Some(mut desk) = Desk::start("otp", &[("alice", script)], &Options::default()) else {
        return;
    };
    desk.sign_in_as("alice");
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.greetd.wait_for("the code's prompt", |greetd| {
        greetd
            .responses()
            .last()
            .is_some_and(|r| r["auth_message_type"] == "visible")
    });
    // Answered once the screen shows it: what is typed at a check is dropped.
    desk.idle();
    desk.type_text("123456");
    desk.key("Return");
    desk.assert_logged_in("alice");
}

/// The pixels say how long a password is, as the lock screen's do, and
/// nothing else about it.
#[test]
fn a_screenshot_tells_two_passwords_of_one_length_apart_by_nothing() {
    let Some(desk) = Desk::start("secret", &[], &Options::default()) else {
        return;
    };
    desk.sign_in_as("alice");
    let empty = desk.settled(1);
    let shown = |text: &str| {
        desk.key("ctrl+u");
        desk.type_text(text);
        desk.changed(1, &empty)
    };
    // The clock may pass a minute between two pictures, but not twice.
    let same = (0..3).any(|_| shown("iiiiiiii") == shown("WWWWWWWW"));
    assert!(same, "the password shows");
    assert_ne!(shown("iiiiiiii"), empty);
    assert!(
        !desk.greeter.log().contains("iiii"),
        "{}",
        desk.greeter.log()
    );
}

#[test]
fn a_fingerprint_wait_ignores_escape_and_then_takes_the_password() {
    let script = vec![
        Pam::Info("Place your finger on the fingerprint reader"),
        Pam::Pause(Duration::from_millis(1500)),
        Pam::Secret("Password: ", PASSWORD),
    ];
    let Some(mut desk) = Desk::start("finger", &[("alice", script)], &Options::default()) else {
        return;
    };
    desk.type_text("alice");
    desk.key("Return");
    desk.greetd.wait_for("the acknowledgement", |greetd| {
        greetd
            .request_types()
            .last()
            .is_some_and(|t| t == "post_auth_message_response")
    });
    desk.key("Escape");
    desk.type_text("ignored");
    desk.key("Return");
    desk.greetd.wait_for("the prompt", |greetd| {
        greetd
            .responses()
            .last()
            .is_some_and(|r| r["auth_message_type"] == "secret")
    });
    std::thread::sleep(Duration::from_millis(1800));
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.assert_logged_in("alice");
    let cancels = desk.greetd.request_types();
    assert_eq!(cancels.iter().filter(|t| *t == "cancel_session").count(), 1);
}

#[test]
fn a_login_service_that_drops_the_connection_is_reached_again() {
    let script = vec![Pam::HangUp, Pam::Secret("Password: ", PASSWORD)];
    let Some(mut desk) = Desk::start("gone", &[("alice", script)], &Options::default()) else {
        return;
    };
    desk.type_text("alice");
    desk.key("Return");
    desk.greetd.wait_for("the second connection", |greetd| {
        greetd.connections() == 2 && greetd.creates() == 2
    });
    desk.idle();
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.assert_logged_in("alice");
}

/// greetd breaks the connection whenever this name is typed: the next
/// person, or the same one with another name, still gets in.
#[test]
fn a_name_that_breaks_the_login_service_traps_nobody() {
    let mut shots = Shots::new();
    let start = || {
        let scripts = [("alcie", vec![Pam::HangUpAlways]), ("alice", password())];
        let desk = shots.start("typo", &scripts, "", Options::default())?;
        desk.type_text("alcie");
        Some(desk)
    };
    let log_in = |desk: &mut Desk| {
        desk.type_text("alice");
        desk.key("Return");
        desk.greetd.wait_for("the password", |greetd| {
            let asked = greetd.responses().pop();
            asked.is_some_and(|r| r["auth_message_type"] == "secret")
        });
        assert_eq!(desk.greetd.requests().last().unwrap()["username"], "alice");
        desk.idle();
        desk.type_text(PASSWORD);
        desk.key("Return");
        desk.assert_logged_in("alice");
    };
    let Some(mut desk) = start() else {
        return;
    };
    let tried = |greetd: &FakeGreetd, times: usize| {
        greetd.creates() == times && greetd.connections() == times + 1
    };
    // Escape, while the service is away: for as long as this test needs.
    let away = desk.greetd.path().with_extension("away");
    std::fs::rename(desk.greetd.path(), &away).unwrap();
    let typed = desk.settled(1);
    desk.key("Return");
    desk.greetd
        .wait_for("the first try", |greetd| greetd.creates() == 1);
    let offline = desk.changed(1, &typed);
    desk.key("Escape");
    desk.changed(1, &offline);
    std::fs::rename(&away, desk.greetd.path()).unwrap();
    desk.greetd
        .wait_for("the connection after it", |greetd| tried(greetd, 1));
    log_in(&mut desk);
    // Or nothing at all.
    let Some(mut desk) = start() else {
        return;
    };
    desk.key("Return");
    desk.greetd
        .wait_for("the last try", |greetd| tried(greetd, 3));
    shots.keep(desk.settled(1), "name-dropped");
    log_in(&mut desk);
}

/// The wait itself, at its real length: nothing but a clock ends it.
#[test]
fn a_login_service_that_never_answers_is_said_and_escape_leaves() {
    let scripts = [("alice", vec![Pam::Hold])];
    let mut shots = Shots::new();
    let Some(mut desk) = shots.start("hung", &scripts, "", Options::default()) else {
        return;
    };
    let began = Instant::now();
    desk.type_text("alice");
    desk.key("Return");
    desk.greetd
        .wait_for("the login", |greetd| greetd.creates() == 1);
    // Too early to mean the text login.
    desk.key("Escape");
    // "Still checking…" from 10 s on, then not a frame until it is said.
    std::thread::sleep(Duration::from_secs(20));
    let checking = desk.settled(1);
    std::thread::sleep(Duration::from_secs(44).saturating_sub(began.elapsed()));
    shots.keep(desk.changed(1, &checking), "not-answering");
    assert!(began.elapsed() >= Duration::from_secs(45), "too early");
    desk.key("Escape");
    assert_eq!(desk.greeter.status(), Some(1), "{}", desk.greeter.log());
    assert!(desk.greeter.log().contains("does not answer"));
    assert!(!desk.greeter.signs().contains(&b'S'));
}

#[test]
fn messages_without_end_end_the_attempt_and_not_the_screen() {
    let scripts = [
        ("noisy", vec![Pam::Chatter("Still here.")]),
        ("alice", password()),
    ];
    let Some(mut desk) = Desk::start("noisy", &scripts, &Options::default()) else {
        return;
    };
    desk.type_text("noisy");
    desk.key("Return");
    desk.greetd.wait_for("the cancel", |greetd| {
        greetd.creates() == 1 && greetd.request_types().last().unwrap() == "cancel_session"
    });
    let answers = desk.greetd.requests().len();
    assert!(answers < 200, "{answers} requests");
    desk.idle();
    desk.key("ctrl+u");
    desk.sign_in_as("alice");
    desk.idle();
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.assert_logged_in("alice");
}

/// Each way the settings can be wrong, alone and all together: the screen
/// comes up, says so, and logs in.
#[test]
fn no_wrong_setting_keeps_anyone_out() {
    let broken_look = "not [ toml";
    let everything = "nonsense = 1\ntext-scale = 99\noutput = \"NO-SUCH\"\nsession = \"gone\"\n\
                      font = \"No Such Font\"\n[wallpaper]\nimage = \"/no/such.png\"";
    let cases: [(&str, &str, Option<&str>, bool); 8] = [
        ("toml", "this is not toml", None, true),
        ("key", "text-scale = \"huge\"", None, true),
        ("look", "", Some(broken_look), true),
        ("wall", "[wallpaper]\nimage = \"/no/such.png\"", None, true),
        (
            "notpic",
            "[wallpaper]\nimage = \"/proc/self/status\"",
            None,
            true,
        ),
        ("session", "session = \"gone\"", None, true),
        ("output", "output = \"NO-SUCH\"", None, false),
        ("all", everything, Some(broken_look), true),
    ];
    for (tag, config, look, says) in cases {
        let options = Options {
            config,
            look,
            ..Options::default()
        };
        let Some(mut desk) = Desk::start(tag, &[("alice", password())], &options) else {
            return;
        };
        if says {
            desk.greeter
                .wait("said", |greeter| !greeter.log().is_empty());
        }
        desk.sign_in_as("alice");
        desk.type_text(PASSWORD);
        desk.key("Return");
        desk.assert_logged_in("alice");
        assert_eq!(
            desk.greeter.log().is_empty(),
            !says,
            "{tag}: {}",
            desk.greeter.log()
        );
    }
}

#[test]
fn a_setting_that_was_not_used_is_named_on_the_screen() {
    let start = |tag: &str, config: &str| {
        Desk::start(
            tag,
            &[],
            &Options {
                config,
                ..Options::default()
            },
        )
    };
    let (Some(fine), Some(wrong)) = (start("fine", ""), start("wrong", "text-scale = 9")) else {
        return;
    };
    // Where each of three pairs of pictures differs, and the last pair, or
    // None once a pair is alike. The clock may pass a minute between two
    // pictures, but not three times.
    let differ = |a: &Desk, b: &Desk| {
        let mut boxes = Vec::new();
        let mut pair = (Vec::new(), Vec::new());
        for _ in 0..3 {
            pair = (a.settled(1), b.settled(1));
            boxes.push(where_they_differ(&pair.0, &pair.1)?);
        }
        Some((boxes, pair))
    };
    assert!(differ(&fine, &wrong).is_some(), "nothing says so");
    drop(wrong);
    let Some(same) = start("same", "") else {
        return;
    };
    if let Some((boxes, failing)) = differ(&fine, &same) {
        // Said before the third screen starts: if that one fails to come
        // up, its own assertion is the panic, and this line is all that
        // is left of the boxes.
        let what =
            format!("two pictures of one screen differ, in (left, top, right, bottom) {boxes:?}");
        eprintln!("{what}");
        panic!(
            "{what}: {}",
            which_is_behind(&fine, &same, &failing, start("now", ""))
        );
    }
}

/// Which of two screens that should look alike is behind a third started
/// now, which shows the minute it is: `same` behind is a minute written at
/// start-up and never redrawn, `fine` behind a minute's tick late or lost.
/// The comparison uses new pictures of both, taken after the failure. Those
/// and the failing pair are written to TMPDIR, and the message says where.
/// CI uploads no artifacts, so there only this text survives.
fn which_is_behind(
    fine: &Desk,
    same: &Desk,
    (failing_fine, failing_same): &(Vec<u8>, Vec<u8>),
    now: Option<Desk>,
) -> String {
    let (fine, same) = (fine.settled(1), same.settled(1));
    let kept = std::env::temp_dir().join(format!("scootgreet-differ-{}", std::process::id()));
    let saved = std::fs::create_dir_all(&kept)
        .and_then(|()| std::fs::write(kept.join("fine-failing.png"), failing_fine))
        .and_then(|()| std::fs::write(kept.join("same-failing.png"), failing_same))
        .and_then(|()| std::fs::write(kept.join("fine-after.png"), &fine))
        .and_then(|()| std::fs::write(kept.join("same-after.png"), &same))
        .map_or_else(
            |e| format!("pictures not kept: {e}"),
            |()| format!("pictures in {}", kept.display()),
        );
    let Some(now) = now else {
        return format!("no third screen to tell which is behind; {saved}");
    };
    let now = now.settled(1);
    let verdict = match (
        where_they_differ(&fine, &now).is_some(),
        where_they_differ(&same, &now).is_some(),
    ) {
        (false, true) => {
            "`same` is behind a screen started now: its start-up minute was never redrawn"
        }
        (true, false) => {
            "`fine` is behind a screen started now: its minute's tick was late or lost"
        }
        (false, false) => "all three alike by now: the difference passed",
        (true, true) => "neither looks like a screen started now",
    };
    format!("{verdict}; {saved}")
}

#[test]
fn every_output_is_covered_and_the_card_goes_where_the_settings_say() {
    let two = |tag: &str, config: &str| {
        Desk::start(
            tag,
            &[],
            &Options {
                config,
                outputs: 2,
                ..Options::default()
            },
        )
    };
    let Some(desk) = two("two", "") else {
        return;
    };
    let names: Vec<String> = desk
        .session
        .scoot_outputs()
        .iter()
        .map(|o| o["name"].as_str().unwrap().to_owned())
        .collect();
    let (one, other) = (desk.settled(1), desk.settled(2));
    assert_ne!(one, other, "one card");
    drop(desk);
    for (index, name) in names.iter().enumerate() {
        let Some(desk) = two("named", &format!("output = \"{name}\"")) else {
            return;
        };
        let output = index as u64 + 1;
        let before = desk.settled(output);
        desk.type_text("abc");
        // Never, if this output does not have the card.
        desk.changed(output, &before);
    }
}

#[test]
fn the_screen_comes_up_on_an_output_that_arrives_late_and_outlives_one_that_goes() {
    let Some(session) = scootui::test_support::Session::sway_requiring(
        std::path::Path::new(env!("CARGO_BIN_EXE_scootgreet")),
        "plug",
        0,
        "SCOOTGREET_REQUIRE_SWAY",
    ) else {
        return;
    };
    let dir = session.runtime_dir().to_owned();
    settings(&dir, "", None);
    let greetd = FakeGreetd::start(&[]);
    let mut greeter = Greeter::start(
        &dir,
        &[
            ("WAYLAND_DISPLAY", OsStr::new(&session.wayland_display)),
            ("GREETD_SOCK", greetd.path().as_os_str()),
        ],
    );
    greetd.wait_for("the screen", |greetd| greetd.connections() == 1);
    std::thread::sleep(Duration::from_millis(500));
    assert!(greeter.signs().is_empty(), "nothing is on screen yet");
    session.swaymsg(&["create_output"]);
    greeter.wait("drawn", |greeter| !greeter.signs().is_empty());
    let covered = |session: &scootui::test_support::Session| {
        session
            .sway_usable()
            .iter()
            .all(|(name, _)| session.screencopy(name).colors().len() > 2)
    };
    greeter.wait("on the output", |_| covered(&session));
    session.swaymsg(&["create_output"]);
    greeter.wait("on both outputs", |_| {
        session.sway_usable().len() == 2 && covered(&session)
    });
    // All of them go, and one comes back.
    let names: Vec<String> = session
        .sway_usable()
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    for name in &names {
        session.swaymsg(&["output", name, "unplug"]);
    }
    greeter.wait("without outputs", |_| session.sway_usable().is_empty());
    session.swaymsg(&["create_output"]);
    greeter.wait("back", |_| {
        !session.sway_usable().is_empty() && covered(&session)
    });
    assert_eq!(greeter.log(), "");
}

#[test]
fn what_it_cannot_log_in_without_ends_it() {
    let dir = tempfile::tempdir().unwrap();
    settings(dir.path(), "", None);
    let greetd = FakeGreetd::start(&[]);
    let sock = ("GREETD_SOCK", greetd.path().as_os_str());
    let nowhere = ("WAYLAND_DISPLAY", OsStr::new("wayland-none"));
    for (envs, why) in [
        (vec![nowhere], "GREETD_SOCK"),
        (vec![sock, nowhere], "no compositor"),
    ] {
        let mut greeter = Greeter::start(dir.path(), &envs);
        assert_eq!(greeter.status(), Some(2), "{why}");
        assert!(greeter.log().contains(why), "{why}: {}", greeter.log());
        assert!(greeter.signs().is_empty(), "{why}");
    }
}

#[test]
fn with_no_session_installed_the_screen_says_where_it_looked_and_escape_leaves() {
    let options = Options {
        env: &[("XDG_DATA_DIRS", "/nonexistent")],
        ..Options::default()
    };
    let Some(mut desk) = Desk::start("nosession", &[("alice", password())], &options) else {
        return;
    };
    desk.greeter.wait("said", |greeter| {
        greeter
            .log()
            .contains("no session installed; looked in /nonexistent/wayland-sessions")
    });
    // Nothing typed reaches greetd: the field is closed.
    desk.type_text("alice");
    desk.key("Return");
    desk.quiet();
    assert!(desk.greetd.requests().is_empty());
    desk.key("Escape");
    assert_eq!(desk.greeter.status(), Some(1));
    assert!(
        desk.greeter
            .log()
            .contains("no session is installed; leaving for the text login")
    );
    assert!(!desk.greeter.signs().contains(&b'S'));
}

#[test]
fn with_no_session_installed_the_fallback_command_starts() {
    let options = Options {
        config: "fallback-session = \"scoot-session\"",
        env: &[("XDG_DATA_DIRS", "/nonexistent")],
        ..Options::default()
    };
    let Some(mut desk) = Desk::start("fallback", &[("alice", password())], &options) else {
        return;
    };
    desk.sign_in_as("alice");
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.assert_logged_in("alice");
    assert!(desk.greeter.log().contains("starting fallback-session"));
}

const PEOPLE: &str = "root:x:0:0:root:/root:/bin/bash\n\
                      alice:x:1000:1000:Alice Liddell:/home/user:/bin/bash\n\
                      bob:x:1001:1001:Bob:/home/user:/bin/zsh\n";

#[test]
fn the_only_listed_user_is_asked_for_their_password_at_once_and_remembered() {
    let options = Options {
        passwd: "alice:x:1000:1000:Alice Liddell:/home/user:/bin/bash\n",
        ..Options::default()
    };
    let Some(mut desk) = Desk::start("picked", &[("alice", password())], &options) else {
        return;
    };
    desk.greetd
        .wait_for("alice's login", |greetd| greetd.creates() == 1);
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.assert_logged_in("alice");
    let state = desk
        .session
        .runtime_dir()
        .join("root/var/lib/scootgreet/state");
    let state = std::fs::read_to_string(state).unwrap();
    assert!(state.contains("last-user alice\n"), "{state}");
    assert!(state.contains("session alice scoot\n"), "{state}");
    let log = desk.greeter.log();
    assert!(log.is_empty(), "{log}");
}

#[test]
fn with_several_users_and_none_remembered_the_name_is_typed() {
    let options = Options {
        passwd: PEOPLE,
        ..Options::default()
    };
    let Some(mut desk) = Desk::start("several", &[("bob", password())], &options) else {
        return;
    };
    desk.quiet();
    assert!(desk.greetd.requests().is_empty(), "nobody is picked");
    desk.sign_in_as("bob");
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.assert_logged_in("bob");
    let state = desk
        .session
        .runtime_dir()
        .join("root/var/lib/scootgreet/state");
    assert!(
        std::fs::read_to_string(state)
            .unwrap()
            .contains("last-user bob\n")
    );
}

/// With nobody else listed (one person on the machine), Escape from the
/// remembered person's password asks for a typed name. (With a list it
/// moves to the list: `tests/pick.rs`.)
#[test]
fn the_remembered_user_is_picked_and_escape_lets_another_in() {
    let options = Options {
        passwd: "root:x:0:0:root:/root:/bin/bash\n\
                 bob:x:1001:1001:Bob:/home/user:/bin/zsh\n",
        state: Some("last-user bob\nsession bob scoot\n"),
        ..Options::default()
    };
    let Some(mut desk) = Desk::start(
        "remembered",
        &[("bob", password()), ("alice", password())],
        &options,
    ) else {
        return;
    };
    desk.greetd
        .wait_for("bob's login", |greetd| greetd.creates() == 1);
    desk.key("Escape");
    desk.greetd.wait_for("the cancel", |greetd| {
        greetd
            .request_types()
            .last()
            .is_some_and(|t| t == "cancel_session")
    });
    desk.key("ctrl+u");
    desk.sign_in_as("alice");
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.assert_logged_in("alice");
}

#[test]
fn a_lost_compositor_is_a_failure_not_a_login() {
    let Some(mut desk) = Desk::start("lost", &[("alice", password())], &Options::default()) else {
        return;
    };
    desk.sign_in_as("alice");
    desk.type_text("half");
    desk.session.kill_compositor();
    assert_eq!(desk.greeter.status(), Some(1));
    assert!(!desk.greeter.signs().contains(&b'S'));
}

#[test]
fn the_test_hang_shows_nothing_and_stays() {
    let dir = tempfile::tempdir().unwrap();
    settings(dir.path(), "", None);
    let greeter = Greeter::start(dir.path(), &[("SCOOTGREET_TEST_HANG", OsStr::new("1"))]);
    let until = Instant::now() + Duration::from_millis(700);
    while Instant::now() < until {
        assert!(std::path::Path::new(&format!("/proc/{}/stat", greeter.pid())).exists());
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(greeter.signs().is_empty() && greeter.log().is_empty());
}

#[test]
fn nothing_wakes_it_while_it_waits() {
    let Some(desk) = Desk::start("idle", &[], &Options::default()) else {
        return;
    };
    desk.idle();
    let wakeups = || scootui::test_support::wakeups(desk.greeter.pid());
    let before = wakeups();
    std::thread::sleep(Duration::from_secs(5));
    // At most one minute passes, and one frame for it.
    let woken = wakeups() - before;
    assert!(woken <= 8, "{woken} wakeups in 5 s");
}

/// Text no one planned for: it is shown, or not, and the login goes on.
#[test]
fn long_and_odd_names_and_messages_do_not_stop_a_login() {
    const LONG: &str = "Your password expires very soon and here is a great deal to read about \
                        it, far more than a line under a password field has room for, on and on.";
    const RTL: &str = "\u{202e}\u{0645}\u{0631}\u{062d}\u{0628}\u{0627}\u{1b}[31m \u{1f600}";
    let name = "a-very-long-name-".repeat(12);
    let script = vec![
        Pam::Info(LONG),
        Pam::Error(RTL),
        Pam::Info(""),
        Pam::Secret(LONG, PASSWORD),
    ];
    for size in [(1280, 800), (320, 240)] {
        let options = Options {
            size,
            ..Options::default()
        };
        let Some(mut desk) = Desk::start("odd", &[(name.as_str(), script.clone())], &options)
        else {
            return;
        };
        desk.sign_in_as(&name);
        desk.greetd.wait_for("the prompt", |greetd| {
            greetd
                .responses()
                .last()
                .is_some_and(|r| r["auth_message_type"] == "secret")
        });
        desk.idle();
        desk.type_text(PASSWORD);
        desk.key("Return");
        desk.assert_logged_in(&name);
    }
}

#[test]
fn every_scale_and_the_smallest_screens_show_what_is_typed_and_log_in() {
    let cases = [
        ("1", (640, 480)),
        ("1", (320, 240)),
        ("1.5", (1280, 800)),
        ("2", (1280, 800)),
        ("3", (1920, 1080)),
        ("3", (640, 480)),
    ];
    let mut shots = Shots::new();
    for (scale, size) in cases {
        let options = Options {
            look: shots.look.as_deref(),
            size,
            scoot: &format!("[output]\nscale = {scale}\n"),
            ..Options::default()
        };
        let Some(mut desk) = Desk::start("scale", &[("alice", password())], &options) else {
            return;
        };
        let at = format!("{}x{}-at-{scale}", size.0, size.1);
        shots.take(&desk, 1, &format!("{at}-empty"));
        desk.type_text("alice");
        shots.take(&desk, 1, &format!("{at}-typed"));
        desk.key("Return");
        desk.type_text(PASSWORD);
        desk.key("Return");
        desk.assert_logged_in("alice");
    }
}

/// What a login is typed with: a layout, its variant and options, the keys
/// (a name in full, or the characters of a text) and what they spell.
struct Typing {
    layout: (&'static str, &'static str, &'static str),
    keys: &'static [&'static str],
    text: &'static str,
}

const LOCALE: &str = "en_US.UTF-8";

/// Every layout the keyboard passes on its own, and the two ways to compose
/// a character.
fn typings() -> Vec<Typing> {
    let mut all: Vec<_> = TYPED_LAYOUTS
        .iter()
        .map(|case| Typing {
            layout: (case.layout, case.variant, ""),
            keys: std::slice::from_ref(&case.text),
            text: case.text,
        })
        .collect();
    assert!(can_compose(LOCALE), "no Compose table for {LOCALE}");
    all.push(Typing {
        layout: ("us", "intl", ""),
        keys: &["caf", "dead_acute", "e"],
        text: "café",
    });
    all.push(Typing {
        layout: ("us", "", "compose:ralt"),
        keys: &["stra", "Multi_key", "ss", "e"],
        text: "straße",
    });
    all
}

/// A named key, or the characters of a text.
enum Stroke {
    Key(&'static str),
    Text(&'static str),
}

/// Types a name and a password, the same text, and has greetd check both.
fn log_in_with(typing: &Typing, greetd: &FakeGreetd, mut press: impl FnMut(Stroke)) {
    for _ in 0..2 {
        for keys in typing.keys {
            press(match *keys {
                name @ ("dead_acute" | "Multi_key") => Stroke::Key(name),
                text => Stroke::Text(text),
            });
        }
        press(Stroke::Key("Return"));
    }
    let layout = typing.layout;
    greetd.wait_for(&format!("the session, typed on {layout:?}"), |greetd| {
        greetd.scheduled().is_some()
    });
    assert_eq!(greetd.scheduled().unwrap().user, typing.text, "{layout:?}");
}

#[test]
fn every_layout_types_a_name_and_a_password() {
    for typing in typings() {
        let (layout, variant, options) = typing.layout;
        let options = Options {
            env: &[
                ("LC_ALL", LOCALE),
                ("XKB_DEFAULT_RULES", "evdev"),
                ("XKB_DEFAULT_MODEL", "pc105"),
                ("XKB_DEFAULT_LAYOUT", layout),
                ("XKB_DEFAULT_VARIANT", variant),
                ("XKB_DEFAULT_OPTIONS", options),
            ],
            ..Options::default()
        };
        let scripts = [(typing.text, vec![Pam::Secret("Password: ", typing.text)])];
        let Some(mut desk) = Desk::start("typing", &scripts, &options) else {
            return;
        };
        log_in_with(&typing, &desk.greetd, |stroke| match stroke {
            Stroke::Key(name) => desk.key(name),
            Stroke::Text(text) => desk.type_text(text),
        });
        desk.assert_logged_in(typing.text);
    }
}

#[test]
fn every_layout_types_a_name_and_a_password_under_cage() {
    for typing in typings() {
        let (layout, variant, options) = typing.layout;
        let scripts = [(typing.text, vec![Pam::Secret("Password: ", typing.text)])];
        let Some(mut cage) = Caged::start(&scripts, &[("LC_ALL", LOCALE)]) else {
            return;
        };
        let mut keyboard = VirtualKeyboard::plug_in(&cage.socket, layout, variant, options);
        cage.wait_for_focus();
        log_in_with(&typing, &cage.greetd, |stroke| match stroke {
            Stroke::Key(name) => keyboard.key(name),
            Stroke::Text(text) => keyboard.type_text(text),
        });
        // cage ends with what it runs, and with its status.
        assert_eq!(cage.greeter.status(), Some(0), "{}", cage.greeter.log());
        cage.greeter.assert_accepted();
    }
}

/// Pictures of states, no two of which may be the same.
struct Shots {
    dir: Option<PathBuf>,
    look: Option<String>,
    wallpaper: String,
    seen: Vec<(String, Vec<u8>)>,
}

impl Shots {
    fn new() -> Self {
        let look = std::env::var_os("SCOOTGREET_SHOTS_LOOK").map(PathBuf::from);
        Self {
            dir: std::env::var_os("SCOOTGREET_SHOTS").map(PathBuf::from),
            look: look
                .as_ref()
                .map(|look| std::fs::read_to_string(look.join("greet.toml")).unwrap()),
            wallpaper: look
                .map(|look| look.join("wallpaper.png"))
                .filter(|picture| picture.is_file())
                .map(|picture| format!("[wallpaper]\nimage = \"{}\"\n", picture.display()))
                .unwrap_or_default(),
            seen: Vec::new(),
        }
    }

    fn start(
        &self,
        tag: &str,
        scripts: &[(&str, Vec<Pam>)],
        config: &str,
        options: Options<'_>,
    ) -> Option<Desk> {
        let size = if self.dir.is_some() {
            (1920, 1080)
        } else {
            options.size
        };
        Desk::start(
            tag,
            scripts,
            &Options {
                config: &format!("{config}\n{}", self.wallpaper),
                look: self.look.as_deref(),
                size,
                ..options
            },
        )
    }

    /// The picture of a new state: one that no state before looked like.
    fn take(&mut self, desk: &Desk, output: u64, name: &str) {
        let deadline = Instant::now() + 2 * PATIENCE;
        let mut png = desk.settled(output);
        while self.same_as(&png).is_some() && Instant::now() < deadline {
            png = desk.settled(output);
        }
        self.keep(png, name);
    }

    /// As `take`, once the screen has stopped changing for a second: the
    /// first state, with the wallpaper, the rows and their surfaces in.
    fn take_steady(&mut self, desk: &Desk, output: u64, name: &str) {
        let deadline = Instant::now() + 2 * PATIENCE;
        let mut png = desk.settled(output);
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let next = desk.settled(output);
            if next == png || Instant::now() >= deadline {
                break;
            }
            png = next;
        }
        self.keep(png, name);
    }

    fn same_as(&self, png: &[u8]) -> Option<&str> {
        let same = self.seen.iter().find(|(_, other)| other == png)?;
        Some(&same.0)
    }

    /// As `take`, with `text` typed into the empty field. A half-typed
    /// answer is dropped after a while, so a picture that took long may show
    /// the field empty again: typed and taken once more then.
    fn take_typed(&mut self, desk: &Desk, text: &str, name: &str) {
        for _ in 0..5 {
            desk.key("ctrl+u");
            let empty = desk.settled(1);
            let typed = Instant::now();
            desk.type_text(text);
            let png = desk.changed(1, &empty);
            if typed.elapsed() < Duration::from_secs(8) {
                return self.keep(png, name);
            }
        }
        panic!("{name}: no picture before the answer was dropped");
    }

    fn keep(&mut self, png: Vec<u8>, name: &str) {
        if let Some(dir) = &self.dir {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join(format!("{name}.png")), &png).unwrap();
        }
        if let Some(same) = self.same_as(&png) {
            panic!("{name} looks like {same}");
        }
        self.seen.push((name.to_owned(), png));
    }
}

fn scripts() -> Vec<(&'static str, Vec<Pam>)> {
    vec![
        ("alice", password()),
        (
            "otp",
            vec![
                Pam::Info("A code was sent to your phone."),
                Pam::Visible("Verification code: ", "1"),
            ],
        ),
        (
            "token",
            vec![Pam::Secret("PIN for your security key: ", "1")],
        ),
        (
            "finger",
            vec![
                Pam::Info("Place your finger on the fingerprint reader"),
                Pam::Hold,
                Pam::Secret("Password: ", PASSWORD),
            ],
        ),
        (
            "expired",
            vec![
                Pam::Error("Your password has expired. Choose a new one."),
                Pam::Secret("New password: ", "1"),
            ],
        ),
        (
            "slow",
            vec![
                Pam::Secret("Password: ", "1"),
                Pam::Hold,
                Pam::Secret("Password: ", "1"),
            ],
        ),
        ("\u{645}\u{631}\u{64a}\u{645}", password()),
        (
            "bartholomew.featherstonehaugh-cholmondeley",
            vec![
                Pam::Info(
                    "Your account is managed by your organisation. Contact the service desk before \
                 it expires at the end of the month.",
                ),
                Pam::Secret("Password: ", PASSWORD),
            ],
        ),
        ("drops", vec![Pam::HangUp]),
    ]
}

/// A picture for an account: a soft diagonal gradient, like a photo.
fn portrait() -> Vec<u8> {
    const SIDE: u32 = 96;
    let mut pixels = Vec::with_capacity((SIDE * SIDE * 3) as usize);
    for y in 0..SIDE {
        for x in 0..SIDE {
            pixels.extend_from_slice(&[
                (40 + x * 2) as u8,
                (90 + y) as u8,
                (200 - x - y / 2) as u8,
            ]);
        }
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, SIDE, SIDE);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&pixels)
        .unwrap();
    out
}

/// A shot's name, `/etc/passwd`, the pictures and the environment.
type Case<'a> = (
    &'a str,
    &'a str,
    &'a [(&'a str, &'a [u8])],
    &'a [(&'a str, &'a str)],
);

#[test]
fn a_picked_user_and_no_session_look_different() {
    let mut shots = Shots::new();
    let picture = portrait();
    let one = "alice:x:1000:1000:Alice Liddell:/home/user:/bin/bash\n";
    let cases: [Case<'_>; 3] = [
        ("picked-picture", one, &[("alice", &picture)], &[]),
        ("picked-initials", one, &[], &[]),
        (
            "no-session",
            "",
            &[],
            // As long as the usual two, which do exist on the test machine.
            &[(
                "XDG_DATA_DIRS",
                "/nonexistent/local/share:/nonexistent/share",
            )],
        ),
    ];
    for (name, passwd, pictures, env) in cases {
        let options = Options {
            passwd,
            pictures,
            env,
            ..Options::default()
        };
        let Some(desk) = shots.start(name, &[("alice", password())], "", options) else {
            return;
        };
        if name != "no-session" {
            desk.greetd
                .wait_for("alice's login", |greetd| greetd.creates() == 1);
        }
        shots.take(&desk, 1, name);
    }
}

#[test]
fn the_user_row_its_menu_and_the_session_popup_look_different() {
    let mut shots = Shots::new();
    let picture = portrait();
    let options = Options {
        passwd: PEOPLE,
        pictures: &[("alice", &picture)],
        state: Some("last-user alice\nsession alice scoot\n"),
        sessions: &[("sway", "sway-session"), ("gnome", "gnome-session")],
        ..Options::default()
    };
    let Some(desk) = shots.start("pick", &[("alice", password())], "", options) else {
        return;
    };
    desk.greetd
        .wait_for("alice's login", |greetd| greetd.creates() == 1);
    desk.greetd.wait_for("her prompt", |greetd| {
        greetd.responses().len() == greetd.requests().len()
    });
    shots.take_steady(&desk, 1, "pick-row");
    desk.key("shift+Tab");
    shots.take(&desk, 1, "pick-row-focused");
    desk.key("Return");
    shots.take(&desk, 1, "pick-menu");
    // Escape shuts the menu; Tab past the field reaches the chip.
    desk.key("Escape");
    desk.key("Tab");
    desk.key("Tab");
    shots.take(&desk, 1, "pick-chip-focused");
    desk.key("Return");
    shots.take(&desk, 1, "pick-sessions");
}

/// Back to an empty username.
fn back(desk: &Desk) {
    desk.key("Escape");
    desk.greetd
        .wait_for("the cancel", |greetd| !greetd.configuring());
    desk.key("ctrl+u");
}

#[test]
fn every_prompt_and_message_looks_different() {
    let mut shots = Shots::new();
    let Some(desk) = shots.start("one", &scripts(), "", Options::default()) else {
        return;
    };
    shots.take(&desk, 1, "username");
    desk.type_text("ali");
    shots.take(&desk, 1, "username-typed");
    desk.sign_in_as("ce");
    shots.take(&desk, 1, "password");
    shots.take_typed(&desk, "hunter2x", "password-typed");
    desk.key("Caps_Lock");
    shots.take_typed(&desk, "HUNTER2X", "caps-lock");
    desk.key("Caps_Lock");
    back(&desk);
    for (name, shot) in [
        ("otp", "visible-prompt"),
        ("token", "second-prompt"),
        ("expired", "error-message"),
        (
            "bartholomew.featherstonehaugh-cholmondeley",
            "long-name-and-message",
        ),
    ] {
        desk.sign_in_as(name);
        if shot == "visible-prompt" {
            desk.idle();
            shots.take_typed(&desk, "4821", shot);
        } else {
            shots.take(&desk, 1, shot);
        }
        back(&desk);
    }
}

#[test]
fn every_wait_looks_different() {
    let mut shots = Shots::new();
    let Some(desk) = shots.start("one", &scripts(), "", Options::default()) else {
        return;
    };
    desk.type_text("finger");
    let typed = desk.settled(1);
    desk.key("Return");
    let acknowledged = |greetd: &FakeGreetd| {
        let last = greetd.request_types().pop();
        last.is_some_and(|last| last == "post_auth_message_response")
    };
    desk.greetd.wait_for("the message", acknowledged);
    let finger = desk.changed(1, &typed);
    shots.keep(finger.clone(), "fingerprint");
    // Shift+Tab while PAM waits for a finger: PAM's words stay, and the
    // line says the screen goes back once the check is done.
    desk.key("shift+Tab");
    shots.keep(desk.changed(1, &finger), "going-back-finger");
    let asked = |greetd: &FakeGreetd| {
        greetd
            .responses()
            .last()
            .is_some_and(|r| r["auth_message_type"] == "secret")
    };
    // PAM's next prompt comes, and the screen goes back: it cancels.
    desk.greetd.release();
    desk.greetd
        .wait_for("the going back", |greetd| !greetd.configuring());
    desk.idle();
    desk.key("ctrl+u");
    desk.sign_in_as("slow");
    desk.greetd.wait_for("the password", asked);
    desk.idle();
    let answers = desk.greetd.responses().len();
    desk.type_text("1");
    desk.key("Return");
    desk.greetd.wait_for("the answer", acknowledged);
    // The spinner comes after a moment and turns, so it never settles.
    std::thread::sleep(Duration::from_millis(900));
    shots.keep(desk.png(1), "checking");
    // Shift+Tab meanwhile waits for PAM, and says so.
    desk.key("shift+Tab");
    std::thread::sleep(Duration::from_millis(300));
    shots.keep(desk.png(1), "going-back");
    desk.greetd.release();
    desk.greetd.wait_for("the next prompt", |greetd| {
        greetd.responses().len() > answers
    });
    back(&desk);
    // The service gone, and back.
    let away = desk.greetd.path().with_extension("away");
    desk.sign_in_as("alice");
    back(&desk);
    std::fs::rename(desk.greetd.path(), &away).unwrap();
    desk.type_text("drops");
    desk.key("Return");
    std::thread::sleep(Duration::from_millis(700));
    shots.take(&desk, 1, "service-gone");
    std::fs::rename(&away, desk.greetd.path()).unwrap();
}

#[test]
fn refusals_and_layouts_look_different() {
    let mut shots = Shots::new();
    let env = [
        ("XKB_DEFAULT_LAYOUT", "us,de"),
        ("XKB_DEFAULT_OPTIONS", "grp:alt_shift_toggle"),
    ];
    let Some(desk) = shots.start(
        "two",
        &scripts(),
        "",
        Options {
            env: &env,
            ..Options::default()
        },
    ) else {
        return;
    };
    desk.sign_in_as("alice");
    shots.take(&desk, 1, "two-layouts");
    let wrong = |desk: &Desk| {
        let before = desk.greetd.creates();
        desk.idle();
        desk.type_text("wrong");
        desk.key("Return");
        desk.greetd.wait_for("the refusal", |greetd| {
            greetd
                .responses()
                .last()
                .is_some_and(|r| r["type"] == "error")
        });
        before
    };
    let before = wrong(&desk);
    shots.take(&desk, 1, "wrong-password");
    desk.greetd
        .wait_for("the next attempt", |greetd| greetd.creates() > before);
    // Until the wait is long enough to take a picture of.
    for _ in 0..2 {
        let before = wrong(&desk);
        desk.greetd
            .wait_for("the next attempt", |greetd| greetd.creates() > before);
    }
    let before = wrong(&desk);
    // Past the shake; the countdown changes every second, so it never settles.
    std::thread::sleep(Duration::from_secs(1));
    shots.keep(desk.png(1), "lockout");
    desk.greetd
        .wait_for("the next attempt", |greetd| greetd.creates() > before);
    shots.take(&desk, 1, "lockout-over");
}

#[test]
fn odd_names_and_settings_look_different() {
    let mut shots = Shots::new();
    let two = Options {
        outputs: 2,
        ..Options::default()
    };
    let Some(desk) = shots.start("pair", &scripts(), "", two) else {
        return;
    };
    // The newest window has the keyboard, and so the card.
    shots.take(&desk, 1, "other-output");
    drop(desk);
    let arabic = Options {
        env: &[("XKB_DEFAULT_LAYOUT", "ara")],
        ..Options::default()
    };
    let Some(desk) = shots.start("rtl", &scripts(), "", arabic) else {
        return;
    };
    desk.sign_in_as("\u{645}\u{631}\u{64a}\u{645}");
    shots.take(&desk, 1, "right-to-left-name");
    drop(desk);

    for (name, config) in [
        ("settings-error", "text-scale = 9"),
        ("high-contrast", "high-contrast = true"),
        ("larger-text", "text-scale = 1.5"),
        ("largest-text", "text-scale = 2"),
    ] {
        let Some(desk) = shots.start("set", &scripts(), config, Options::default()) else {
            return;
        };
        desk.sign_in_as("alice");
        desk.type_text("abc");
        shots.take(&desk, 1, name);
    }
}
