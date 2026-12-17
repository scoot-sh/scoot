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
