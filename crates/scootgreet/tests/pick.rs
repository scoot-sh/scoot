//! Picking who signs in and which session starts, on the real login
//! screen on a headless scoot against the fake greetd: the card's user row
//! and its menu, the session chip and its popup, by keyboard and pointer,
//! and what greetd is asked to start and the screen remembers.
//!
//! Needs a `scoot` binary beside `scootgreet`, as `screen.rs`.

#[allow(dead_code)] // The other tests use the rest.
mod support {
    pub mod desk;
    pub mod fake_greetd;
}

use scootui::auth_screen::layout::{self, Side};
use scootui::entry::{MENU_GAP, MENU_ROW};
use scootui::surface::ROW_INSET;
use scootui::surface::auth::AVATAR_SMALL;
use support::desk::{Desk, Options};
use support::fake_greetd::Pam;

const PASSWORD: &str = "correct-horse";
const PEOPLE: &str = "root:x:0:0:root:/root:/bin/bash\n\
                      alice:x:1000:1000:Alice Liddell:/home/user:/bin/bash\n\
                      bob:x:1001:1001:Bob:/home/user:/bin/zsh\n";
const SWAY: &[(&str, &str)] = &[("sway", "sway-session")];
const SIZE: (u32, u32) = (1280, 800);

fn password() -> Vec<Pam> {
    vec![Pam::Secret("Password: ", PASSWORD)]
}

fn state(desk: &Desk) -> String {
    let path = desk
        .session
        .runtime_dir()
        .join("root/var/lib/scootgreet/state");
    std::fs::read_to_string(path).unwrap_or_default()
}

/// Types the password into the field and waits for greetd to start the
/// session: who, and the command.
fn finish(desk: &mut Desk, who: &str) -> Vec<String> {
    desk.type_text(PASSWORD);
    desk.key("Return");
    desk.greetd
        .wait_for("the session", |greetd| greetd.scheduled().is_some());
    let scheduled = desk.greetd.scheduled().unwrap();
    assert_eq!(scheduled.user, who);
    assert_eq!(desk.greeter.status(), Some(0), "{}", desk.greeter.log());
    desk.greeter.assert_accepted();
    scheduled.cmd
}

/// The user row's avatar, logical px, at `SIZE` with the text on `side`:
/// the avatar's place on the left, the field's left edge elsewhere.
fn row_avatar(side: Side) -> (u32, u32) {
    let (screen, _) = layout::fitted(SIZE.0, SIZE.1, 1, 1.0, side);
    let card = screen.card.expect("a card");
    match side {
        Side::Left => (card.avatar.x, card.avatar.y),
        Side::Right | Side::Center => (card.field.x, card.avatar.y),
    }
}

/// Clicks the user row open and picks the menu's first row.
fn click_first(desk: &Desk, side: Side) {
    let before = desk.settled(1);
    let (x, y) = row_avatar(side);
    desk.click(x + AVATAR_SMALL / 2, y + AVATAR_SMALL / 2);
    desk.changed(1, &before);
    let first = y + AVATAR_SMALL + MENU_GAP + ROW_INSET + MENU_ROW / 2;
    desk.click(x + 120, first);
}

#[test]
fn shift_tab_reaches_the_user_row_and_the_menu_picks_someone() {
    let options = Options {
        passwd: PEOPLE,
        sessions: SWAY,
        ..Options::default()
    };
    let scripts = [("bob", password())];
    let Some(mut desk) = Desk::start("pick-keys", &scripts, &options) else {
        return;
    };
    let before = desk.settled(1);
    assert!(
        desk.greetd.requests().is_empty(),
        "nobody is picked: Other…"
    );
    // The field, then the user row; Enter opens its menu on Other…, Up
    // moves to bob and Enter picks him: his password is asked at once.
    desk.key("shift+Tab");
    let ring = desk.changed(1, &before);
    desk.key("Return");
    let open = desk.changed(1, &ring);
    desk.key("Up");
    desk.changed(1, &open);
    desk.key("Return");
    desk.greetd
        .wait_for("bob's login", |greetd| greetd.creates() == 1);
    desk.greetd.wait_for("his prompt", |greetd| {
        greetd.responses().len() == greetd.requests().len()
    });
    let cmd = finish(&mut desk, "bob");
    assert_eq!(cmd, ["scoot-session"], "the default session");
    let state = state(&desk);
    assert!(state.contains("last-user bob\n"), "{state}");
    assert!(state.contains("session bob scoot\n"), "{state}");
    let log = desk.greeter.log();
    assert!(log.is_empty(), "{log}");
}

#[test]
fn the_session_chip_picks_the_session_greetd_starts_and_it_is_remembered() {
    let options = Options {
        passwd: PEOPLE,
        state: Some("last-user alice\nsession alice scoot\n"),
        sessions: SWAY,
        ..Options::default()
    };
    let scripts = [("alice", password())];
    let Some(mut desk) = Desk::start("pick-session", &scripts, &options) else {
        return;
    };
    desk.greetd
        .wait_for("alice's login", |greetd| greetd.creates() == 1);
    let before = desk.settled(1);
    // Tab from the field reaches the chip; Enter opens its popup, Down
    // moves to sway, Enter picks it. A typed key goes back to the field.
    desk.key("Tab");
    desk.key("Return");
    desk.key("Down");
    desk.key("Return");
    desk.changed(1, &before);
    let cmd = finish(&mut desk, "alice");
    assert_eq!(cmd, ["sway-session"]);
    let state = state(&desk);
    assert!(state.contains("session alice sway\n"), "{state}");
}

#[test]
fn a_click_opens_the_user_menu_and_a_click_on_a_person_picks_them() {
    let options = Options {
        passwd: PEOPLE,
        state: Some("last-user bob\nsession bob scoot\n"),
        ..Options::default()
    };
    let scripts = [("bob", password()), ("alice", password())];
    let Some(mut desk) = Desk::start("pick-click", &scripts, &options) else {
        return;
    };
    desk.greetd
        .wait_for("bob's login", |greetd| greetd.creates() == 1);
    // alice is the menu's first row.
    click_first(&desk, Side::Left);
    desk.greetd
        .wait_for("alice's login", |greetd| greetd.creates() == 2);
    desk.greetd.wait_for("her prompt", |greetd| {
        greetd.responses().len() == greetd.requests().len()
    });
    let cmd = finish(&mut desk, "alice");
    assert_eq!(cmd, ["scoot-session"]);
    assert!(state(&desk).contains("last-user alice\n"));
}

/// With the text on the right the corner is bottom-left and the chip
/// leads it from the edge; in the hero the row starts at the field. Both
/// pick by pointer and keyboard as on the left. `SCOOTGREET_SHOTS` keeps
/// a picture of each, popup open.
#[test]
fn the_row_and_the_chip_pick_with_the_text_on_the_right_and_in_the_hero() {
    let fonts = tempfile::tempdir().unwrap();
    let font = fonts.path().join("seven.ttf");
    std::fs::write(&font, scootui::testfont::build()).unwrap();
    for (side, name) in [(Side::Right, "right"), (Side::Center, "center")] {
        let look = format!(
            "font-file = \"{}\"\ntext-side = \"{name}\"\n",
            font.display()
        );
        let options = Options {
            passwd: PEOPLE,
            state: Some("last-user bob\nsession bob scoot\n"),
            sessions: SWAY,
            look: Some(&look),
            size: SIZE,
            ..Options::default()
        };
        let scripts = [("bob", password()), ("alice", password())];
        let Some(mut desk) = Desk::start(name, &scripts, &options) else {
            return;
        };
        desk.greetd
            .wait_for("bob's login", |greetd| greetd.creates() == 1);
        click_first(&desk, side);
        desk.greetd
            .wait_for("alice's login", |greetd| greetd.creates() == 2);
        desk.greetd.wait_for("her prompt", |greetd| {
            greetd.responses().len() == greetd.requests().len()
        });
        let before = desk.settled(1);
        desk.key("Tab");
        desk.key("Return");
        let open = desk.changed(1, &before);
        if let Some(dir) = std::env::var_os("SCOOTGREET_SHOTS") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(format!("pick-{name}.png")), &open).unwrap();
        }
        desk.key("Down");
        desk.key("Return");
        desk.changed(1, &open);
        let cmd = finish(&mut desk, "alice");
        assert_eq!(cmd, ["sway-session"], "{name}");
    }
}
