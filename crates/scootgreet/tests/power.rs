//! The power buttons on the real login screen: `scootgreet greet` on a
//! headless scoot, with the fake greetd and a stand-in logind on a private
//! bus (`support/fake_logind.rs`). Keys and clicks go in through scoot's
//! input injection; what logind is asked comes out of the stand-in's record.
//! Nothing here can reach the machine's own logind.
//!
//! Skips without a `scoot` binary (`SCOOTGREET_REQUIRE_SCOOT`) or a
//! `dbus-daemon` (`SCOOTBAR_REQUIRE_DBUS_DAEMON`).

#[allow(dead_code)] // The other tests use the rest.
mod support {
    pub mod desk;
    pub mod fake_greetd;
    pub mod fake_logind;
}

use std::path::PathBuf;
use std::time::Duration;

use support::desk::{Desk, Options};
use support::fake_greetd::Pam;
use support::fake_logind::{Call, FakeLogind, Reply, Script};

/// The login screen up, with logind on its own bus answering `script`.
fn start(
    tag: &str,
    scripts: &[(&str, Vec<Pam>)],
    config: &str,
    logind: &FakeLogind,
) -> Option<Desk> {
    let address = logind.address();
    let env = [("DBUS_SYSTEM_BUS_ADDRESS", address.as_str())];
    Desk::start(
        tag,
        scripts,
        &Options {
            config,
            env: &env,
            ..Options::default()
        },
    )
}

fn acted(member: &str) -> Call {
    Call {
        member: member.to_owned(),
        signature: "b".to_owned(),
        interactive: Some(false),
    }
}

/// Waits until the screen has asked all three `Can*` and drawn what they
/// said.
fn asked(desk: &Desk, logind: &FakeLogind) {
    logind.wait_for("the three asks", |calls| {
        calls
            .iter()
            .filter(|call| call.member.starts_with("Can"))
            .count()
            >= 3
    });
    desk.settled(1);
}

/// Long enough for the confirm's guard (400 ms) to pass.
const PAST_GUARD: Duration = Duration::from_millis(600);

/// A login held by PAM (a fingerprint reader waiting for a finger) does not
/// hold the buttons: Suspend acts at once, and Restart from its confirm.
#[test]
fn the_buttons_work_while_greetd_holds_the_login() {
    let Some(logind) = FakeLogind::start(Script::all("yes")) else {
        return;
    };
    let Some(desk) = start("power-held", &[("alice", vec![Pam::Hold])], "", &logind) else {
        return;
    };
    asked(&desk, &logind);
    desk.type_text("alice");
    desk.key("Return");
    desk.greetd
        .wait_for("the held login", |greetd| greetd.creates() == 1);

    // Tab to Suspend, Enter: called at once.
    desk.key("Tab");
    desk.key("Return");
    logind.wait_for("Suspend", |calls| {
        calls.iter().any(|c| c.member == "Suspend")
    });

    // Tab to Restart, Enter opens its confirm on Cancel; Tab to the action,
    // past the guard, Enter.
    desk.key("Tab");
    desk.key("Return");
    desk.settled(1);
    assert_eq!(
        logind.actions(),
        [acted("Suspend")],
        "the confirm acts on nothing"
    );
    std::thread::sleep(PAST_GUARD);
    desk.key("Tab");
    desk.key("Return");
    logind.wait_for("Reboot", |calls| calls.iter().any(|c| c.member == "Reboot"));
    assert_eq!(logind.actions(), [acted("Suspend"), acted("Reboot")]);
    // And greetd still has the login it was holding.
    assert_eq!(desk.greetd.creates(), 1);
    assert!(
        std::path::Path::new(&format!("/proc/{}", desk.greeter.pid())).exists(),
        "the screen is still up: {}",
        desk.greeter.log()
    );
}

/// Escape, Cancel and a Tab out of the confirm each call nothing, and the
/// field has its keys back after.
#[test]
fn a_cancelled_confirm_calls_nothing() {
    let Some(logind) = FakeLogind::start(Script::all("yes")) else {
        return;
    };
    let Some(mut desk) = start("power-cancel", &[("alice", password())], "", &logind) else {
        return;
    };
    asked(&desk, &logind);
    // Shift+Tab to Shut down; Escape.
    desk.key("shift+Tab");
    desk.key("Return");
    std::thread::sleep(PAST_GUARD);
    desk.key("Escape");
    // Enter on Cancel, where the confirm opens.
    desk.key("Return");
    std::thread::sleep(PAST_GUARD);
    desk.key("Return");
    // Out of it with Tab, Tab.
    desk.key("Return");
    std::thread::sleep(PAST_GUARD);
    desk.key("Tab");
    desk.key("Tab");
    desk.settled(1);
    assert!(logind.actions().is_empty(), "{:?}", logind.actions());
    // Escape from the row is back on the field: a login goes on as ever.
    desk.key("Escape");
    desk.key("Escape");
    desk.settled(1);
    desk.sign_in_as("alice");
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.assert_logged_in("alice");
    assert!(logind.actions().is_empty(), "{:?}", logind.actions());
}

/// What a click does: Suspend at once; Restart's confirm opened by a click
/// and closed by a click away calls nothing, and a click on its action
/// past the guard restarts.
#[test]
fn a_click_suspends_and_a_click_away_closes_the_confirm() {
    let Some(logind) = FakeLogind::start(Script::all("challenge")) else {
        return;
    };
    let Some(desk) = start("power-click", &[("alice", password())], "", &logind) else {
        return;
    };
    asked(&desk, &logind);
    let (suspend, restart) = buttons();
    desk.click(suspend.0, suspend.1);
    logind.wait_for("Suspend", |calls| {
        calls.iter().any(|c| c.member == "Suspend")
    });
    let row = corner(&desk.settled(1), (1280, 800));
    desk.click(restart.0, restart.1);
    let opened = desk.settled(1);
    assert_ne!(
        corner(&opened, (1280, 800)),
        row,
        "the click opened the confirm"
    );
    std::thread::sleep(PAST_GUARD);
    desk.click(640, 200);
    desk.settled(1);
    // Where the confirm's action was: with the confirm closed, nothing is
    // there (between Restart and Shut down).
    desk.click(CONFIRM_ACTION.0, CONFIRM_ACTION.1);
    desk.settled(1);
    assert_eq!(
        logind.actions(),
        [acted("Suspend")],
        "the click away closed it"
    );
    // And the same click with the confirm open restarts: the spot is right.
    desk.click(restart.0, restart.1);
    desk.settled(1);
    std::thread::sleep(PAST_GUARD);
    desk.click(CONFIRM_ACTION.0, CONFIRM_ACTION.1);
    logind.wait_for("Reboot", |calls| calls.iter().any(|c| c.member == "Reboot"));
    assert_eq!(logind.actions(), [acted("Suspend"), acted("Reboot")]);
}

/// The middle of the confirm's action button ("Restart") on a 1280×800
/// output at scale 1: the capsule's right end 24 px in, the button 4 px
/// inside it and about 84 px wide.
const CONFIRM_ACTION: (u32, u32) = (1280 - 24 - 46, 800 - 24 - 20);

/// With the text column on the right, the row is in the bottom-left corner,
/// as the lab has it.
#[test]
fn the_row_moves_left_when_the_text_is_on_the_right() {
    let Some(logind) = FakeLogind::start(Script::all("yes")) else {
        return;
    };
    let Some(desk) = start(
        "power-left",
        &[("alice", password())],
        "text-side = \"right\"\n",
        &logind,
    ) else {
        return;
    };
    asked(&desk, &logind);
    let (suspend, _) = buttons();
    // Where Suspend is on the right, nothing.
    desk.click(suspend.0, suspend.1);
    desk.settled(1);
    assert!(logind.actions().is_empty(), "{:?}", logind.actions());
    // Suspend, the first button, 24 px in from the left.
    desk.click(24 + 20, suspend.1);
    logind.wait_for("Suspend", |calls| {
        calls.iter().any(|c| c.member == "Suspend")
    });
    assert_eq!(logind.actions(), [acted("Suspend")]);
}

/// Where Suspend and Restart sit on a 1280×800 output at scale 1: the row's
/// bottom-right corner 24 px in, three 40 px buttons 12 px apart.
fn buttons() -> ((u32, u32), (u32, u32)) {
    let y = 800 - 24 - 20;
    let shut_down = 1280 - 24 - 20;
    let restart = shut_down - 52;
    let suspend = restart - 52;
    ((suspend, y), (restart, y))
}

/// What logind does not offer is not offered: with nothing offered, Tab is
/// the field's, as before the buttons.
#[test]
fn nothing_offered_leaves_tab_to_the_login() {
    let Some(logind) = FakeLogind::start(Script {
        can_suspend: Reply::Word("na"),
        can_reboot: Reply::Word("no"),
        can_power_off: Reply::Error("org.freedesktop.DBus.Error.AccessDenied"),
        act: Reply::Done,
    }) else {
        return;
    };
    let Some(mut desk) = start("power-none", &[("alice", password())], "", &logind) else {
        return;
    };
    asked(&desk, &logind);
    // Tab on the name submits it, as it always has.
    desk.type_text("alice");
    desk.key("Tab");
    desk.greetd
        .wait_for("the login", |greetd| greetd.creates() == 1);
    desk.settled(1);
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.assert_logged_in("alice");
    assert!(logind.actions().is_empty(), "{:?}", logind.actions());
}

/// A configured command runs instead of logind's call.
#[test]
fn a_configured_command_runs_instead_of_logind() {
    let Some(logind) = FakeLogind::start(Script::all("no")) else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let ran = dir.path().join("ran");
    let config = format!(
        "[power]\nsuspend-command = [\"/bin/sh\", \"-c\", \"{{ env; pwd; }} > \\\"$0\\\"\", \"{}\"]\n",
        ran.display()
    );
    let Some(desk) = start("power-command", &[("alice", password())], &config, &logind) else {
        return;
    };
    asked(&desk, &logind);
    // Only Suspend is on: Shift+Tab lands there.
    desk.key("shift+Tab");
    desk.key("Return");
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    while !std::fs::read_to_string(&ran).is_ok_and(|said| said.ends_with('\n')) {
        assert!(
            std::time::Instant::now() < deadline,
            "the command never ran: {}",
            desk.greeter.log()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    desk.settled(1);
    assert!(logind.actions().is_empty(), "{:?}", logind.actions());
    // From /, without the greeter's own sockets.
    let said = std::fs::read_to_string(&ran).unwrap();
    assert_eq!(said.lines().last(), Some("/"), "{said}");
    for gone in ["GREETD_SOCK=", "WAYLAND_DISPLAY=", "SCOOTGREET_ALIVE_FD="] {
        assert!(
            !said.lines().any(|line| line.starts_with(gone)),
            "{gone} in {said}"
        );
    }
}

/// The common habit, name, Tab, password, Enter, with every action
/// offered: Tab enters the name and the login goes on; nothing is asked of
/// logind.
#[test]
fn name_tab_password_enter_logs_in_and_calls_nothing() {
    let Some(logind) = FakeLogind::start(Script::all("yes")) else {
        return;
    };
    let Some(mut desk) = start("power-habit", &[("alice", password())], "", &logind) else {
        return;
    };
    asked(&desk, &logind);
    desk.type_text("alice");
    desk.key("Tab");
    desk.greetd
        .wait_for("the login", |greetd| greetd.creates() == 1);
    desk.settled(1);
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.assert_logged_in("alice");
    assert!(logind.actions().is_empty(), "{:?}", logind.actions());
}

/// A key typed while a power button has focus goes back to the field,
/// typed there: the name, then the password, log in.
#[test]
fn typing_on_a_power_button_types_into_the_field() {
    let Some(logind) = FakeLogind::start(Script::all("yes")) else {
        return;
    };
    let Some(mut desk) = start("power-typing", &[("alice", password())], "", &logind) else {
        return;
    };
    asked(&desk, &logind);
    // To Shut down, then the name.
    desk.key("shift+Tab");
    desk.settled(1);
    desk.type_text("alice");
    desk.key("Return");
    desk.greetd
        .wait_for("the login", |greetd| greetd.creates() == 1);
    desk.settled(1);
    // On the password step Tab reaches the row; typing comes back.
    desk.key("Tab");
    desk.settled(1);
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.assert_logged_in("alice");
    assert!(logind.actions().is_empty(), "{:?}", logind.actions());
}

/// Name, Tab, password, Tab, Enter: Tab with the password typed submits
/// it, as on the name; the Enter after it lands nowhere. Nothing is asked
/// of logind.
#[test]
fn name_tab_password_tab_enter_logs_in_and_calls_nothing() {
    let Some(logind) = FakeLogind::start(Script::all("yes")) else {
        return;
    };
    let Some(mut desk) = start("power-tab-tab", &[("alice", password())], "", &logind) else {
        return;
    };
    asked(&desk, &logind);
    desk.type_text("alice");
    desk.key("Tab");
    desk.greetd
        .wait_for("the login", |greetd| greetd.creates() == 1);
    desk.settled(1);
    desk.type_text(PASSWORD);
    desk.key("Tab");
    desk.key("Return");
    desk.assert_logged_in("alice");
    quiet(&desk);
    assert!(logind.actions().is_empty(), "{:?}", logind.actions());
    assert_eq!(answers(&desk), [PASSWORD]);
}

/// Name, Enter, password, Tab, Enter: the same, with Enter on the name.
#[test]
fn name_enter_password_tab_enter_logs_in_and_calls_nothing() {
    let Some(logind) = FakeLogind::start(Script::all("yes")) else {
        return;
    };
    let Some(mut desk) = start("power-enter-tab", &[("alice", password())], "", &logind) else {
        return;
    };
    asked(&desk, &logind);
    desk.sign_in_as("alice");
    desk.settled(1);
    desk.type_text(PASSWORD);
    desk.key("Tab");
    desk.key("Return");
    desk.assert_logged_in("alice");
    quiet(&desk);
    assert!(logind.actions().is_empty(), "{:?}", logind.actions());
    assert_eq!(answers(&desk), [PASSWORD]);
}

/// Space on a focused power button presses it, as Enter does: it opens
/// Shut down's confirm, it suspends from Suspend, and it never reaches
/// the field, so the password sent afterwards is exactly what was typed.
#[test]
fn space_on_a_focused_button_presses_it_and_never_reaches_greetd() {
    let Some(logind) = FakeLogind::start(Script::all("yes")) else {
        return;
    };
    let Some(mut desk) = start("power-space", &[("alice", password())], "", &logind) else {
        return;
    };
    asked(&desk, &logind);
    desk.sign_in_as("alice");
    desk.settled(1);
    // Shut down's confirm opens (a second Space would press its Cancel).
    desk.key("shift+Tab");
    let focused = corner(&desk.settled(1), (1280, 800));
    desk.key("space");
    let confirm = desk.settled(1);
    assert_ne!(
        corner(&confirm, (1280, 800)),
        focused,
        "Space opened the confirm"
    );
    desk.key("Escape");
    desk.key("Escape");
    // From the empty field Tab reaches Suspend; Space presses it.
    desk.key("Tab");
    desk.key("space");
    logind.wait_for("Suspend", |calls| {
        calls.iter().any(|c| c.member == "Suspend")
    });
    // Typing goes back to the field, with no space before it.
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.assert_logged_in("alice");
    assert_eq!(logind.actions(), [acted("Suspend")]);
    assert_eq!(answers(&desk), [PASSWORD]);
}

/// Where the sweep starts: an empty field at each step greetd can ask.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Step {
    Username,
    Password,
    /// A second, visible prompt (a one-time code).
    Code,
}

const CODE: &str = "424242";

fn two_prompts() -> Vec<Pam> {
    vec![
        Pam::Secret("Password: ", PASSWORD),
        Pam::Visible("Code: ", CODE),
    ]
}

/// Every key a login is typed with, from the field with text in it and
/// empty, then Enter, at `step`: only Tab from an empty field reaches a
/// button (Suspend, which Enter then presses). Shift+Tab lands on Shut
/// down, whose Enter only opens its confirm. Nothing else calls logind.
fn sweep(step: Step, text: bool) {
    let typed = match step {
        Step::Username => "alice",
        Step::Password => PASSWORD,
        Step::Code => CODE,
    };
    {
        for key in ["Tab", "shift+Tab", "space", "Return", "Escape"] {
            let case = format!(
                "{step:?}, {}, {key}, Return",
                if text { "typed" } else { "empty" }
            );
            let Some(logind) = FakeLogind::start(Script::all("yes")) else {
                return;
            };
            let tag = format!("power-sweep-{step:?}-{text}-{key}").to_lowercase();
            let Some(desk) = start(&tag, &[("alice", two_prompts())], "", &logind) else {
                return;
            };
            asked(&desk, &logind);
            if step != Step::Username {
                desk.sign_in_as("alice");
                desk.settled(1);
            }
            if step == Step::Code {
                desk.type_text(PASSWORD);
                desk.key("Return");
                desk.greetd.wait_for("the code prompt", |greetd| {
                    greetd.responses().len() == greetd.requests().len()
                        && greetd
                            .request_types()
                            .iter()
                            .any(|t| t == "post_auth_message_response")
                });
                desk.settled(1);
            }
            if text {
                desk.type_text(typed);
            }
            desk.key(key);
            desk.settled(1);
            desk.key("Return");
            if !text && key == "Tab" {
                logind.wait_for("Suspend", |calls| {
                    calls.iter().any(|c| c.member == "Suspend")
                });
                quiet(&desk);
                assert_eq!(logind.actions(), [acted("Suspend")], "{case}");
            } else {
                quiet(&desk);
                assert!(
                    logind.actions().is_empty(),
                    "{case}: {:?}",
                    logind.actions()
                );
            }
        }
    }
}

#[test]
fn each_key_from_a_typed_username_then_enter_calls_nothing() {
    sweep(Step::Username, true);
}

#[test]
fn each_key_from_an_empty_username_then_enter_suspends_only_by_tab() {
    sweep(Step::Username, false);
}

#[test]
fn each_key_from_a_typed_password_then_enter_calls_nothing() {
    sweep(Step::Password, true);
}

#[test]
fn each_key_from_an_empty_password_then_enter_suspends_only_by_tab() {
    sweep(Step::Password, false);
}

#[test]
fn each_key_from_a_typed_code_then_enter_calls_nothing() {
    sweep(Step::Code, true);
}

#[test]
fn each_key_from_an_empty_code_then_enter_suspends_only_by_tab() {
    sweep(Step::Code, false);
}

/// Long enough after the last key for any call it made to reach the
/// stand-in.
fn quiet(desk: &Desk) {
    desk.settled(1);
    std::thread::sleep(Duration::from_millis(300));
}

/// The answers greetd was sent, in order.
fn answers(desk: &Desk) -> Vec<String> {
    desk.greetd
        .requests()
        .iter()
        .filter(|r| r["type"] == "post_auth_message_response")
        .map(|r| r["response"].as_str().unwrap_or("").to_owned())
        .collect()
}

const PASSWORD: &str = "correct-horse";

fn password() -> Vec<Pam> {
    vec![Pam::Secret("Password: ", PASSWORD)]
}

/// Each state of the row looks different, in the corner and only there:
/// offered, a ring on Suspend, Restart's confirm, a refusal said, and one
/// action not offered. `SCOOTGREET_SHOTS=DIR` keeps each picture (at
/// 1920×1080, in the look `SCOOTGREET_SHOTS_LOOK` names), for review beside
/// the lab's.
#[test]
fn each_state_of_the_row_is_drawn() {
    let Some(logind) = FakeLogind::start(Script {
        can_suspend: Reply::Word("yes"),
        can_reboot: Reply::Word("challenge"),
        can_power_off: Reply::Word("no"),
        act: Reply::Error("org.freedesktop.login1.BlockedByInhibitorLock"),
    }) else {
        return;
    };
    let shots = std::env::var_os("SCOOTGREET_SHOTS").map(PathBuf::from);
    let look_dir = std::env::var_os("SCOOTGREET_SHOTS_LOOK").map(PathBuf::from);
    let look = look_dir
        .as_ref()
        .map(|dir| std::fs::read_to_string(dir.join("greet.toml")).unwrap());
    let wallpaper = look_dir
        .map(|dir| dir.join("wallpaper.png"))
        .filter(|picture| picture.is_file())
        .map(|picture| format!("[wallpaper]\nimage = \"{}\"\n", picture.display()))
        .unwrap_or_default();
    let size = if shots.is_some() {
        (1920, 1080)
    } else {
        (1280, 800)
    };
    let address = logind.address();
    let env = [("DBUS_SYSTEM_BUS_ADDRESS", address.as_str())];
    let Some(desk) = Desk::start(
        "power-looks",
        &[("alice", password())],
        &Options {
            config: &wallpaper,
            look: look.as_deref(),
            size,
            env: &env,
            ..Options::default()
        },
    ) else {
        return;
    };
    logind.wait_for("the three asks", |calls| calls.len() >= 3);
    let mut seen: Vec<Vec<u8>> = Vec::new();
    let mut take = |name: &str| {
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        let mut png = desk.settled(1);
        while seen
            .iter()
            .any(|other| corner(other, size) == corner(&png, size))
        {
            assert!(
                std::time::Instant::now() < deadline,
                "{name} looks like a state before it"
            );
            png = desk.settled(1);
        }
        if let Some(dir) = &shots {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join(format!("power-{name}.png")), &png).unwrap();
        }
        seen.push(png);
    };
    take("offered");
    // On the username step Tab enters the name; Shift+Tab reaches the row
    // (Restart: Shut down is not offered here).
    desk.key("shift+Tab");
    take("focused");
    desk.key("Return");
    take("confirm");
    desk.key("Escape");
    desk.key("shift+Tab");
    desk.key("Return");
    logind.wait_for("Suspend", |calls| {
        calls.iter().any(|c| c.member == "Suspend")
    });
    take("refused");
}

/// The bottom-right quarter of a screenshot: where the row is.
fn corner(png: &[u8], size: (u32, u32)) -> Vec<u8> {
    let decoder = png::Decoder::new(std::io::Cursor::new(png));
    let mut reader = decoder.read_info().expect("a screenshot");
    let mut pixels = vec![0; reader.output_buffer_size().expect("its size")];
    let info = reader.next_frame(&mut pixels).expect("its pixels");
    let bpp = info.line_size / info.width as usize;
    let (w, h) = (size.0 as usize, size.1 as usize);
    let mut out = Vec::new();
    for row in h * 3 / 4..h.min(info.height as usize) {
        let start = row * info.line_size + w / 2 * bpp;
        out.extend_from_slice(
            &pixels[start..row * info.line_size + w.min(info.width as usize) * bpp],
        );
    }
    out
}
