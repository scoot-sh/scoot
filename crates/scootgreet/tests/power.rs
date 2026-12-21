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
    pub mod hung;
    pub mod power;
}

use std::path::PathBuf;
use std::time::Duration;

use support::desk::{Desk, Options};
use support::fake_greetd::Pam;
use support::fake_logind::{FakeLogind, Reply, Script};
use support::hung::{Hung, PROMPT, name_reaches_greetd};
use support::power::{
    CLOSED, CONFIRM_ACTION, PASSWORD, PAST_GUARD, acted, answers, asked, buttons, corner, now,
    open_on, password, start, wait_told,
};

/// A login held by PAM (a fingerprint reader waiting for a finger) does not
/// hold the buttons: Suspend and Restart each from their confirm.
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

    // Tab to Suspend, Enter opens its confirm on Cancel; Tab to the action,
    // past the guard, Enter.
    desk.key("Tab");
    desk.key("Return");
    desk.quiet();
    assert!(logind.actions().is_empty(), "the confirm acts on nothing");
    std::thread::sleep(PAST_GUARD);
    desk.key("Tab");
    desk.key("Return");
    logind.wait_for("Suspend", |calls| {
        calls.iter().any(|c| c.member == "Suspend")
    });

    // Focus is back on Suspend: Tab to Restart, and the same.
    desk.key("Tab");
    desk.key("Return");
    desk.quiet();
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
    let peers = logind.peers_of(desk.greeter.pid());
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
    desk.quiet();
    assert!(logind.actions().is_empty(), "{:?}", logind.actions());
    // Escape from the row is back on the field: a login goes on as ever.
    desk.key("Escape");
    desk.key("Escape");
    desk.idle();
    desk.sign_in_as("alice");
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.assert_logged_in("alice");
    logind.heard_all_of(&peers);
    assert!(logind.actions().is_empty(), "{:?}", logind.actions());
}

/// What a click does: it opens the button's confirm (Suspend's too), a
/// click on the confirm's action past the guard acts, and a click away
/// closes it with nothing done.
#[test]
fn a_click_opens_the_confirm_and_a_click_away_closes_it() {
    let Some(logind) = FakeLogind::start(Script::all("challenge")) else {
        return;
    };
    let Some(desk) = start("power-click", &[("alice", password())], "", &logind) else {
        return;
    };
    asked(&desk, &logind);
    let (suspend, restart) = buttons();
    let row = now(&desk);
    desk.click(suspend.0, suspend.1);
    wait_told(&desk, &open_on("Suspend now?", "Cancel"));
    assert!(now(&desk) != row, "the click opened Suspend's confirm");
    desk.quiet();
    assert!(logind.actions().is_empty(), "{:?}", logind.actions());
    std::thread::sleep(PAST_GUARD);
    desk.click(CONFIRM_ACTION.0, CONFIRM_ACTION.1);
    logind.wait_for("Suspend", |calls| {
        calls.iter().any(|c| c.member == "Suspend")
    });
    let row = now(&desk);
    desk.click(restart.0, restart.1);
    let opened = desk.settled(1);
    assert_ne!(
        corner(&opened, (1280, 800)),
        row,
        "the click opened the confirm"
    );
    std::thread::sleep(PAST_GUARD);
    desk.click(640, 200);
    desk.idle();
    // Where the confirm's action was: with the confirm closed, nothing is
    // there (between Restart and Shut down).
    desk.click(CONFIRM_ACTION.0, CONFIRM_ACTION.1);
    desk.quiet();
    assert_eq!(
        logind.actions(),
        [acted("Suspend")],
        "the click away closed it"
    );
    // And the same click with the confirm open restarts: the spot is right.
    desk.click(restart.0, restart.1);
    desk.idle();
    std::thread::sleep(PAST_GUARD);
    desk.click(CONFIRM_ACTION.0, CONFIRM_ACTION.1);
    logind.wait_for("Reboot", |calls| calls.iter().any(|c| c.member == "Reboot"));
    assert_eq!(logind.actions(), [acted("Suspend"), acted("Reboot")]);
}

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
    desk.quiet();
    assert!(logind.actions().is_empty(), "{:?}", logind.actions());
    // Suspend, the first button, 24 px in from the left: its confirm opens
    // on Cancel; Tab to the action, past the guard, Enter.
    desk.click(24 + 20, suspend.1);
    desk.quiet();
    assert!(logind.actions().is_empty(), "{:?}", logind.actions());
    std::thread::sleep(PAST_GUARD);
    desk.key("Tab");
    desk.key("Return");
    logind.wait_for("Suspend", |calls| {
        calls.iter().any(|c| c.member == "Suspend")
    });
    assert_eq!(logind.actions(), [acted("Suspend")]);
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
    let peers = logind.peers_of(desk.greeter.pid());
    // Tab on the name submits it, as it always has.
    desk.type_text("alice");
    desk.key("Tab");
    desk.greetd
        .wait_for("the login", |greetd| greetd.creates() == 1);
    desk.idle();
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.assert_logged_in("alice");
    logind.heard_all_of(&peers);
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
    // Only Suspend is on: Shift+Tab lands there, Enter opens its confirm,
    // Tab to the action, past the guard, Enter.
    desk.key("shift+Tab");
    desk.key("Return");
    std::thread::sleep(PAST_GUARD);
    desk.key("Tab");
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
    desk.quiet();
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
    let peers = logind.peers_of(desk.greeter.pid());
    desk.type_text("alice");
    desk.key("Tab");
    desk.greetd
        .wait_for("the login", |greetd| greetd.creates() == 1);
    desk.idle();
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.assert_logged_in("alice");
    logind.heard_all_of(&peers);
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
    let peers = logind.peers_of(desk.greeter.pid());
    // To Shut down, then the name.
    desk.key("shift+Tab");
    desk.idle();
    desk.type_text("alice");
    desk.key("Return");
    desk.greetd
        .wait_for("the login", |greetd| greetd.creates() == 1);
    desk.idle();
    // On the password step Tab reaches the row; typing comes back.
    desk.key("Tab");
    desk.idle();
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.assert_logged_in("alice");
    logind.heard_all_of(&peers);
    assert!(logind.actions().is_empty(), "{:?}", logind.actions());
}

/// Space on a focused power button presses it, as Enter does: it opens
/// Shut down's and Suspend's confirms, presses the confirm's action, and
/// never reaches the field, so the password sent afterwards is exactly
/// what was typed.
#[test]
fn space_on_a_focused_button_presses_it_and_never_reaches_greetd() {
    let Some(logind) = FakeLogind::start(Script::all("yes")) else {
        return;
    };
    let Some(mut desk) = start("power-space", &[("alice", password())], "", &logind) else {
        return;
    };
    asked(&desk, &logind);
    let peers = logind.peers_of(desk.greeter.pid());
    // From the username Shift+Tab reaches Shut down; Space opens its
    // confirm (a second Space would press its Cancel).
    desk.key("shift+Tab");
    desk.key("space");
    wait_told(&desk, &open_on("Shut down now?", "Cancel"));
    desk.key("Escape");
    desk.key("Escape");
    wait_told(&desk, CLOSED);
    desk.sign_in_as("alice");
    desk.idle();
    // Tab reaches Suspend; Space opens its confirm, and on its action,
    // past the guard, suspends.
    desk.key("Tab");
    desk.key("space");
    desk.quiet();
    assert!(logind.actions().is_empty(), "{:?}", logind.actions());
    std::thread::sleep(PAST_GUARD);
    desk.key("Tab");
    desk.key("space");
    logind.wait_for("Suspend", |calls| {
        calls.iter().any(|c| c.member == "Suspend")
    });
    // Typing goes back to the field, with no space before it.
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.assert_logged_in("alice");
    logind.heard_all_of(&peers);
    assert_eq!(logind.actions(), [acted("Suspend")]);
    assert_eq!(answers(&desk), [PASSWORD]);
}

/// Each state of the row looks different, in the corner and only there:
/// offered, a ring on Restart, Restart's confirm, Suspend's confirm, a
/// refusal said, and one action not offered. `SCOOTGREET_SHOTS=DIR` keeps each picture (at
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
    take("confirm-suspend");
    std::thread::sleep(PAST_GUARD);
    desk.key("Tab");
    desk.key("Return");
    logind.wait_for("Suspend", |calls| {
        calls.iter().any(|c| c.member == "Suspend")
    });
    take("refused");
}

/// The output's pixels, RGB, row by row.
fn rgb(png: &[u8]) -> (u32, u32, Vec<[u8; 3]>) {
    let decoder = png::Decoder::new(std::io::Cursor::new(png));
    let mut reader = decoder.read_info().expect("a screenshot");
    let mut pixels = vec![0; reader.output_buffer_size().expect("its size")];
    let info = reader.next_frame(&mut pixels).expect("its pixels");
    let bpp = info.line_size / info.width as usize;
    let mut out = Vec::new();
    for row in 0..info.height as usize {
        for x in 0..info.width as usize {
            let i = row * info.line_size + x * bpp;
            out.push([pixels[i], pixels[i + 1], pixels[i + 2]]);
        }
    }
    (info.width, info.height, out)
}

/// At 1280×800, the default output: the focus label of Shut down, the
/// button in the corner, keeps clear of the screen's edge (it lines up
/// with the button, 24 px in, rather than reaching to within a few pixels
/// of the edge). `SCOOTGREET_SHOTS=DIR` keeps the offered, focused and
/// refused pictures (in the look `SCOOTGREET_SHOTS_LOOK` names).
#[test]
fn at_1280_by_800_the_corner_label_keeps_clear_of_the_edge() {
    let Some(logind) = FakeLogind::start(Script {
        can_suspend: Reply::Word("yes"),
        can_reboot: Reply::Word("yes"),
        can_power_off: Reply::Word("yes"),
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
    let address = logind.address();
    let env = [("DBUS_SYSTEM_BUS_ADDRESS", address.as_str())];
    let Some(desk) = Desk::start(
        "power-1280",
        &[("alice", password())],
        &Options {
            config: &wallpaper,
            look: look.as_deref(),
            size: (1280, 800),
            env: &env,
            ..Options::default()
        },
    ) else {
        return;
    };
    logind.wait_for("the three asks", |calls| calls.len() >= 3);
    let keep = |name: &str, png: &[u8]| {
        if let Some(dir) = &shots {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join(format!("power-1280-{name}.png")), png).unwrap();
        }
    };
    let offered = desk.settled(1);
    keep("offered", &offered);
    // From the username, Shift+Tab reaches the last button: Shut down.
    desk.key("shift+Tab");
    let mut focused = desk.settled(1);
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    while corner(&focused, (1280, 800)) == corner(&offered, (1280, 800)) {
        assert!(
            std::time::Instant::now() < deadline,
            "the ring never showed"
        );
        focused = desk.settled(1);
    }
    keep("focused", &focused);
    let (w, h, before) = rgb(&offered);
    let (_, _, after) = rgb(&focused);
    // The label's soft shadow may reach a few pixels into the inset; the
    // capsule itself stays out of it.
    let clear = 16;
    let touched: Vec<(u32, u32)> = (0..h)
        .flat_map(|y| (w - clear..w).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let i = (y * w + x) as usize;
            before[i] != after[i]
        })
        .collect();
    assert!(
        touched.is_empty(),
        "the focus label reaches within {clear} px of the edge: {:?}",
        &touched[..touched.len().min(8)]
    );
    // Its confirm, its action past the guard, and logind's refusal said.
    desk.key("Return");
    std::thread::sleep(PAST_GUARD);
    desk.key("Tab");
    desk.key("Return");
    logind.wait_for("PowerOff", |calls| {
        calls.iter().any(|c| c.member == "PowerOff")
    });
    let mut refused = desk.settled(1);
    while corner(&refused, (1280, 800)) == corner(&focused, (1280, 800)) {
        assert!(
            std::time::Instant::now() < deadline + Duration::from_secs(20),
            "no refusal shown"
        );
        refused = desk.settled(1);
    }
    keep("refused", &refused);
}

/// The look `SCOOTGREET_SHOTS_LOOK` names (its `greet.toml`, with the text
/// on `side`), its wallpaper as greet.toml's, and where to keep pictures:
/// `SCOOTGREET_SHOTS`.
fn shots_look(side: &str) -> (Option<String>, String, Option<PathBuf>) {
    let shots = std::env::var_os("SCOOTGREET_SHOTS").map(PathBuf::from);
    let look_dir = std::env::var_os("SCOOTGREET_SHOTS_LOOK").map(PathBuf::from);
    let look = look_dir.as_ref().map(|dir| {
        let look = std::fs::read_to_string(dir.join("greet.toml")).unwrap();
        look.lines()
            .map(|line| {
                if line.starts_with("text-side") {
                    format!("text-side = \"{side}\"\n")
                } else {
                    format!("{line}\n")
                }
            })
            .collect()
    });
    let wallpaper = look_dir
        .map(|dir| dir.join("wallpaper.png"))
        .filter(|picture| picture.is_file())
        .map(|picture| format!("[wallpaper]\nimage = \"{}\"\n", picture.display()))
        .unwrap_or_default();
    (look, wallpaper, shots)
}

fn keep_shot(shots: &Option<PathBuf>, name: &str, png: &[u8]) {
    if let Some(dir) = shots {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join(format!("{name}.png")), png).unwrap();
    }
}

/// A small screen with large text on the right still has the row, in the
/// bottom-left corner, as it does with the text on the left: Shift+Tab
/// from the username reaches Shut down, whose confirm shuts down.
/// `SCOOTGREET_SHOTS` keeps the row and its confirm.
#[test]
fn a_small_screen_with_large_text_on_the_right_keeps_the_row() {
    let Some(logind) = FakeLogind::start(Script::all("yes")) else {
        return;
    };
    let (look, wallpaper, shots) = shots_look("right");
    let address = logind.address();
    let env = [("DBUS_SYSTEM_BUS_ADDRESS", address.as_str())];
    let Some(desk) = Desk::start(
        "power-small-right",
        &[("alice", password())],
        &Options {
            config: &format!("text-scale = 1.5\ntext-side = \"right\"\n{wallpaper}"),
            look: look.as_deref(),
            size: (800, 480),
            env: &env,
            ..Options::default()
        },
    ) else {
        return;
    };
    asked(&desk, &logind);
    keep_shot(&shots, "small-right", &desk.settled(1));
    assert!(
        !desk.greeter.log().contains("no room"),
        "{}",
        desk.greeter.log()
    );
    desk.key("shift+Tab");
    desk.key("Return");
    desk.idle();
    keep_shot(&shots, "small-right-confirm", &desk.settled(1));
    std::thread::sleep(PAST_GUARD);
    desk.key("Tab");
    desk.key("Return");
    logind.wait_for("PowerOff", |calls| {
        calls.iter().any(|c| c.member == "PowerOff")
    });
    assert_eq!(logind.actions(), [acted("PowerOff")]);
}

/// On an upright phone, the row in the top corner with the session on its
/// own line under it: Tab from the empty username goes to Suspend first,
/// as drawn, not to the session. `SCOOTGREET_SHOTS` keeps the corner with
/// Suspend focused.
#[test]
fn in_a_top_corner_tab_reaches_the_buttons_before_the_session_under_them() {
    let Some(logind) = FakeLogind::start(Script::all("yes")) else {
        return;
    };
    let (look, wallpaper, shots) = shots_look("left");
    let address = logind.address();
    let env = [("DBUS_SYSTEM_BUS_ADDRESS", address.as_str())];
    let Some(desk) = Desk::start(
        "power-top",
        &[("alice", password())],
        &Options {
            config: &wallpaper,
            look: look.as_deref(),
            size: (360, 640),
            env: &env,
            named_sessions: &[
                ("gnome-classic", "GNOME on Xorg (Classic)", "gnome-session"),
                ("plasma", "Plasma (Wayland)", "plasma-session"),
            ],
            ..Options::default()
        },
    ) else {
        return;
    };
    asked(&desk, &logind);
    desk.key("Tab");
    desk.idle();
    keep_shot(&shots, "top-corner-suspend-focused", &desk.settled(1));
    desk.key("Return");
    desk.quiet();
    assert!(logind.actions().is_empty(), "the confirm acts on nothing");
    std::thread::sleep(PAST_GUARD);
    desk.key("Tab");
    desk.key("Return");
    logind.wait_for("Suspend", |calls| {
        calls.iter().any(|c| c.member == "Suspend")
    });
    assert_eq!(logind.actions(), [acted("Suspend")]);
}

/// A system bus that takes the connection and never answers: the screen
/// draws, takes the name at once and logs in, the power row waiting on.
#[test]
fn a_system_bus_that_never_answers_holds_up_neither_the_screen_nor_a_name() {
    let hung = Hung::start("hung-system");
    let system = hung.address();
    let env = [("DBUS_SYSTEM_BUS_ADDRESS", system.as_str())];
    let Some(mut desk) = Desk::start(
        "power-hung",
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
