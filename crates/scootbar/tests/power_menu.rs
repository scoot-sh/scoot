//! The power menu on a headless scoot: a click on the power button opens it
//! and a click on its first row, Lock, runs `lock-command` at once. The
//! command is a stand-in that writes a file, and the only other row is a
//! stand-in too: nothing here can lock, log out or stop anything.
//!
//! Skipped without a `scoot` binary (see `common`);
//! `SCOOTBAR_REQUIRE_SCOOT` makes that a failure.

#![cfg(all(feature = "power", feature = "popup"))]

mod common;

use std::fs;
use std::time::Duration;

use common::{Reaper, Session, rgb};

const BAR: &str = "#102030";
const FG: &str = "#f0f0f0";
const HEIGHT: u32 = 40;
/// The button, centered on the 1600-pixel output.
const BUTTON: (u32, u32) = (800, HEIGHT / 2);
/// Inside the menu's first row: past its frame and top padding.
const FIRST_ROW: (u32, u32) = (800, HEIGHT + 24);

fn click(session: &Session, (x, y): (u32, u32)) {
    let reply = session.scoot_ipc(&format!(
        r#"{{"type":"click","x":{x},"y":{y},"button":"left"}}"#
    ));
    assert_eq!(reply["type"], "ok", "{reply}");
}

/// The output's screenshot at `$SCOOTBAR_POPUP_SHOTS/NAME.png`, when set.
fn save(session: &Session, name: &str) {
    use base64::Engine as _;
    let Some(dir) = std::env::var_os("SCOOTBAR_POPUP_SHOTS") else {
        return;
    };
    let reply = session.scoot_ipc(r#"{"type":"screenshot","output":1,"cursor":false}"#);
    let png = base64::engine::general_purpose::STANDARD
        .decode(reply["png"].as_str().unwrap())
        .unwrap();
    fs::create_dir_all(&dir).unwrap();
    fs::write(std::path::Path::new(&dir).join(format!("{name}.png")), png).unwrap();
}

#[test]
fn one_click_on_lock_runs_the_lock_command_through_its_shell() {
    let Some(session) = Session::scoot(&common::scootbar_bin(), "power-lock", 1, "") else {
        return;
    };
    let locked = session.runtime_dir().join("locked");
    let left = session.runtime_dir().join("left");
    let file = session.runtime_dir().join("bar.toml");
    // The command's shape is the Nix desktop profile's: one string for a shell.
    fs::write(
        &file,
        format!(
            "[bar]\nheight = {HEIGHT}\nfont-size = 20\ntooltip-delay = 0\n\
             [colors]\nbackground = \"{BAR}\"\nforeground = \"{FG}\"\n\
             [power]\non-click = \"popup\"\nrows = [\"lock\", \"logout\"]\n\
             lock-command = [\"/bin/sh\", \"-c\", \"echo ran >> '{}'\"]\n\
             logout-command = [\"/bin/sh\", \"-c\", \"echo ran >> '{}'\"]\n",
            locked.display(),
            left.display(),
        ),
    )
    .unwrap();
    let args = ["--config", file.to_str().unwrap(), "--center", "power"];
    let mut bar = Reaper(session.bar_with_env(&args, &[]));
    session.wait_for(&mut bar.0, "the power button shown", |session| {
        let shot = session.scoot_screenshot(1);
        (0..shot.width)
            .any(|x| shot.at(x, BUTTON.1) == rgb(FG))
            .then_some(())
    });

    click(&session, BUTTON);
    session.wait_for(&mut bar.0, "the menu open", |session| {
        (session.scoot_screenshot(1).at(BUTTON.0, HEIGHT + 2) == rgb(BAR)).then_some(())
    });
    save(&session, "power-menu-lock");
    assert!(!locked.exists(), "opening the menu locks nothing");

    click(&session, FIRST_ROW);
    session.wait_for(&mut bar.0, "the lock command run", |_| {
        fs::read_to_string(&locked)
            .ok()
            .filter(|ran| !ran.is_empty())
    });
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(
        fs::read_to_string(&locked).unwrap(),
        "ran\n",
        "one click, one run"
    );
    assert!(!left.exists(), "no other row ran");
    let log = session.bar_stderr();
    assert!(!log.contains("error"), "{log}");
}

/// A menu that appears under a resting pointer (`invoke` opens one from a
/// key) lights no row, so its selection is not whatever landed under the
/// mouse. A press still takes the row pressed.
#[test]
fn a_menu_opened_under_a_resting_pointer_lights_no_row() {
    let Some(session) = Session::scoot(&common::scootbar_bin(), "power-rest", 1, "") else {
        return;
    };
    let locked = session.runtime_dir().join("locked");
    let file = session.runtime_dir().join("bar.toml");
    fs::write(
        &file,
        format!(
            "[bar]\nheight = {HEIGHT}\nfont-size = 20\ntooltip-delay = 0\n\
             [colors]\nbackground = \"{BAR}\"\nforeground = \"{FG}\"\n\
             [power]\non-click = \"popup\"\nrows = [\"lock\", \"logout\"]\n\
             lock-command = [\"/bin/sh\", \"-c\", \"echo ran >> '{}'\"]\n",
            locked.display(),
        ),
    )
    .unwrap();
    let args = ["--config", file.to_str().unwrap(), "--center", "power"];
    let mut bar = Reaper(session.bar_with_env(&args, &[]));
    session.wait_for(&mut bar.0, "the power button shown", |session| {
        let shot = session.scoot_screenshot(1);
        (0..shot.width)
            .any(|x| shot.at(x, BUTTON.1) == rgb(FG))
            .then_some(())
    });
    let point = |(x, y): (u32, u32)| {
        let reply = session.scoot_ipc(&format!(r#"{{"type":"pointer_move","x":{x},"y":{y}}}"#));
        assert_eq!(reply["type"], "ok", "{reply}");
    };
    let toggle = || {
        let output = session
            .scootbar()
            .args(["msg", "invoke", "power", "popup"])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    };
    // The menu's first row, once its entrance is over: a "nothing changes"
    // wait, so a settled frame is read.
    let row = |session: &Session, bar: &mut Reaper| {
        session.wait_for(&mut bar.0, "the menu open", |session| {
            (session.scoot_screenshot(1).at(BUTTON.0, HEIGHT + 2) == rgb(BAR)).then_some(())
        });
        std::thread::sleep(Duration::from_millis(500));
        let shot = session.scoot_screenshot(1);
        (FIRST_ROW.0 - 40..FIRST_ROW.0 + 40)
            .flat_map(|x| (FIRST_ROW.1 - 6..FIRST_ROW.1 + 6).map(move |y| (x, y)))
            .map(|(x, y)| shot.at(x, y))
            .collect::<Vec<_>>()
    };

    point((200, 600));
    toggle();
    let unlit = row(&session, &mut bar);
    toggle();
    session.wait_for(&mut bar.0, "the menu closed", |session| {
        (session.scoot_screenshot(1).at(BUTTON.0, HEIGHT + 2) != rgb(BAR)).then_some(())
    });

    point(FIRST_ROW);
    toggle();
    assert_eq!(row(&session, &mut bar), unlit, "a row lit by no motion");

    // The first pixel of `unlit`, once it is something else.
    let lit = |what: &str, bar: &mut Reaper| {
        session.wait_for(&mut bar.0, what, |session| {
            let shot = session.scoot_screenshot(1);
            (shot.at(FIRST_ROW.0 - 40, FIRST_ROW.1 - 6) != unlit[0]).then_some(())
        });
    };
    point((FIRST_ROW.0 + 1, FIRST_ROW.1));
    lit("the row lit once moved", &mut bar);
    assert!(!locked.exists(), "nothing ran");
    toggle();
    session.wait_for(&mut bar.0, "the menu closed again", |session| {
        (session.scoot_screenshot(1).at(BUTTON.0, HEIGHT + 2) != rgb(BAR)).then_some(())
    });

    // A press with no motion before it takes the row under it: drawn pressed
    // while held, run on release.
    point(FIRST_ROW);
    toggle();
    assert_eq!(row(&session, &mut bar), unlit, "a row lit by no motion");
    let button = |pressed: bool| {
        let reply = session.scoot_ipc(&format!(
            r#"{{"type":"pointer_button","button":"left","pressed":{pressed}}}"#
        ));
        assert_eq!(reply["type"], "ok", "{reply}");
    };
    button(true);
    lit("the row drawn pressed", &mut bar);
    button(false);
    session.wait_for(&mut bar.0, "the lock command run", |_| {
        fs::read_to_string(&locked)
            .ok()
            .filter(|ran| !ran.is_empty())
    });
    let log = session.bar_stderr();
    assert!(!log.contains("error"), "{log}");
}
