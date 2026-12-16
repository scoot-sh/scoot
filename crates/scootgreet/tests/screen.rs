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
}

use std::ffi::OsStr;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use support::desk::{Desk, Greeter, Options, settings};
use support::fake_greetd::{FakeGreetd, Pam};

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
    desk.settled(1);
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
        desk.settled(1)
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
    desk.settled(1);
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
    let differ = |a: &Desk, b: &Desk| (0..3).all(|_| a.settled(1) != b.settled(1));
    assert!(differ(&fine, &wrong), "nothing says so");
    drop(wrong);
    let Some(same) = start("same", "") else {
        return;
    };
    assert!(!differ(&fine, &same), "two pictures of one screen differ");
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
        let before = [desk.settled(1), desk.settled(2)];
        desk.type_text("abc");
        let changed =
            |output: usize| (0..2).all(|_| desk.settled(output as u64 + 1) != before[output]);
        assert!(changed(index), "{name} has the card");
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
        (
            vec![sock, nowhere, ("XDG_DATA_DIRS", OsStr::new("/nonexistent"))],
            "no session to start",
        ),
    ] {
        let mut greeter = Greeter::start(dir.path(), &envs);
        assert_eq!(greeter.status(), Some(2), "{why}");
        assert!(greeter.log().contains(why), "{why}: {}", greeter.log());
        assert!(greeter.signs().is_empty(), "{why}");
    }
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
    desk.settled(1);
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
        desk.settled(1);
        desk.type_text(PASSWORD);
        desk.key("Return");
        desk.assert_logged_in(&name);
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

    fn take(&mut self, desk: &Desk, output: u64, name: &str) {
        self.keep(desk.settled(output), name);
    }

    fn keep(&mut self, png: Vec<u8>, name: &str) {
        if let Some(dir) = &self.dir {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join(format!("{name}.png")), &png).unwrap();
        }
        if let Some((same, _)) = self.seen.iter().find(|(_, other)| *other == png) {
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
                Pam::Pause(Duration::from_secs(8)),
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
                Pam::Pause(Duration::from_secs(8)),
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
    desk.type_text("hunter2x");
    shots.take(&desk, 1, "password-typed");
    desk.key("Caps_Lock");
    // Half-typed passwords go after a while.
    desk.key("ctrl+u");
    desk.type_text("HUNTER2X");
    shots.take(&desk, 1, "caps-lock");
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
            desk.settled(1);
            desk.type_text("4821");
        }
        shots.take(&desk, 1, shot);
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
    desk.key("Return");
    std::thread::sleep(Duration::from_millis(700));
    shots.take(&desk, 1, "fingerprint");
    desk.greetd.wait_for("the prompt", |greetd| {
        greetd
            .responses()
            .last()
            .is_some_and(|r| r["auth_message_type"] == "secret")
    });
    std::thread::sleep(Duration::from_secs(8));
    back(&desk);
    desk.sign_in_as("slow");
    desk.settled(1);
    desk.type_text("1");
    desk.key("Return");
    std::thread::sleep(Duration::from_millis(900));
    shots.take(&desk, 1, "checking");
    std::thread::sleep(Duration::from_secs(8));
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
        desk.settled(1);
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
