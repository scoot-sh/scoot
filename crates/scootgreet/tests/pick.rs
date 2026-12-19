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

use std::time::{Duration, Instant};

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

/// The screenshot's size and pixels, RGB, row by row.
fn rgb(png: &[u8]) -> (u32, u32, Vec<[u8; 3]>) {
    let decoder = png::Decoder::new(std::io::Cursor::new(png));
    let mut reader = decoder.read_info().expect("a screenshot");
    let mut pixels = vec![0; reader.output_buffer_size().expect("its size")];
    let info = reader.next_frame(&mut pixels).expect("its pixels");
    let bpp = info.line_size / info.width as usize;
    let mut out = Vec::with_capacity((info.width * info.height) as usize);
    for row in 0..info.height as usize {
        for x in 0..info.width as usize {
            let i = row * info.line_size + x * bpp;
            out.push([pixels[i], pixels[i + 1], pixels[i + 2]]);
        }
    }
    (info.width, info.height, out)
}

/// A rect of the screen, px: left, top, right, bottom (exclusive).
type Area = (u32, u32, u32, u32);

/// Whether two screenshots differ inside `area`.
fn differs(a: &[u8], b: &[u8], (x0, y0, x1, y1): Area) -> bool {
    let (w, h, a) = rgb(a);
    let (_, _, b) = rgb(b);
    (y0..y1.min(h))
        .any(|y| (x0..x1.min(w)).any(|x| a[(y * w + x) as usize] != b[(y * w + x) as usize]))
}

/// The topmost row where two screenshots differ inside `area`, if any.
fn first_change(a: &[u8], b: &[u8], (x0, y0, x1, y1): Area) -> Option<u32> {
    let (w, h, a) = rgb(a);
    let (_, _, b) = rgb(b);
    (y0..y1.min(h))
        .find(|&y| (x0..x1.min(w)).any(|x| a[(y * w + x) as usize] != b[(y * w + x) as usize]))
}

/// The next settled screenshot that `ok` accepts, within 20 s.
fn until(desk: &Desk, what: &str, ok: impl Fn(&[u8]) -> bool) -> Vec<u8> {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let png = desk.settled(1);
        if ok(&png) {
            return png;
        }
        assert!(Instant::now() < deadline, "never: {what}");
    }
}

/// The user row's band at `SIZE`, text on the left: where its ring draws,
/// above the field.
fn row_band() -> Area {
    let (screen, _) = layout::fitted(SIZE.0, SIZE.1, 1, 1.0, Side::Left);
    let card = screen.card.expect("a card");
    let (_, y) = row_avatar(Side::Left);
    let bottom = (y + AVATAR_SMALL + 6).min(card.field.y);
    (0, y.saturating_sub(6), SIZE.0 / 2, bottom)
}

/// The corner at `SIZE`, where the session chip is.
const CORNER: Area = (SIZE.0 / 2, SIZE.1 - 120, SIZE.0, SIZE.1);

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

/// The ring is where focus is, and only there: on the user row after
/// Shift+Tab or Escape from a picked person's password (her login goes on,
/// nothing cancelled), gone when Tab comes back to the field, on the chip
/// alone after the next Tab. A password typed on the row goes into the
/// field.
#[test]
fn shift_tab_or_escape_from_a_picked_persons_password_goes_to_the_row() {
    let options = Options {
        passwd: PEOPLE,
        state: Some("last-user alice\nsession alice scoot\n"),
        sessions: SWAY,
        size: SIZE,
        ..Options::default()
    };
    let scripts = [("alice", password())];
    let Some(mut desk) = Desk::start("pick-ring", &scripts, &options) else {
        return;
    };
    desk.greetd
        .wait_for("alice's login", |greetd| greetd.creates() == 1);
    desk.greetd.wait_for("her prompt", |greetd| {
        greetd.responses().len() == greetd.requests().len()
    });
    let base = desk.settled(1);
    let asked = desk.greetd.requests().len();
    let row = row_band();
    desk.key("shift+Tab");
    let ringed = until(&desk, "the row's ring", |png| differs(&base, png, row));
    assert!(!differs(&base, &ringed, CORNER), "the chip has no ring");
    desk.key("Tab");
    let field = until(&desk, "the row's ring gone", |png| {
        !differs(&base, png, row)
    });
    assert!(!differs(&base, &field, CORNER), "no ring on the chip");
    desk.key("Tab");
    let chip = until(&desk, "the chip's ring", |png| differs(&base, png, CORNER));
    assert!(!differs(&base, &chip, row), "one ring: the row has none");
    desk.key("Escape");
    until(&desk, "no ring", |png| {
        !differs(&base, png, CORNER) && !differs(&base, png, row)
    });
    desk.key("Escape");
    let escaped = until(&desk, "the row's ring after Escape", |png| {
        differs(&base, png, row)
    });
    assert!(!differs(&base, &escaped, CORNER), "the chip has no ring");
    assert_eq!(
        desk.greetd.requests().len(),
        asked,
        "alice's login is not cancelled"
    );
    let cmd = finish(&mut desk, "alice");
    assert_eq!(cmd, ["scoot-session"]);
}

/// A key that types, pressed on the closed user row, goes into the field
/// with focus: the person stays who they are, and the password is whole.
#[test]
fn typing_on_the_closed_user_row_goes_into_the_password() {
    let options = Options {
        passwd: PEOPLE,
        state: Some("last-user alice\nsession alice scoot\n"),
        ..Options::default()
    };
    let scripts = [("alice", vec![Pam::Secret("Password: ", "hunter2")])];
    let Some(desk) = Desk::start("pick-type", &scripts, &options) else {
        return;
    };
    desk.greetd
        .wait_for("alice's login", |greetd| greetd.creates() == 1);
    desk.greetd.wait_for("her prompt", |greetd| {
        greetd.responses().len() == greetd.requests().len()
    });
    desk.key("shift+Tab");
    desk.type_text("hunter2");
    desk.key("Return");
    desk.greetd
        .wait_for("the session", |greetd| greetd.scheduled().is_some());
    assert_eq!(desk.greetd.scheduled().unwrap().user, "alice");
    assert_eq!(desk.greetd.creates(), 1, "nobody else was picked");
}

/// Many sessions on a small screen, and at scale 2: the popup opens within
/// the window (the card does not move), uses the room above the chip, and
/// scrolls to the last session, which is the one started.
#[test]
fn a_long_session_list_opens_within_the_screen_and_scrolls() {
    let names: Vec<(String, String)> = (0..32)
        .map(|i| (format!("s{i:02}"), format!("s{i:02}-session")))
        .collect();
    let sessions: Vec<(&str, &str)> = names
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    for (scale, size) in [("1", (640, 480)), ("2", (1280, 800))] {
        let scoot = format!("[output]\nscale = {scale}\n");
        let options = Options {
            passwd: PEOPLE,
            state: Some("last-user alice\n"),
            sessions: &sessions,
            size,
            scoot: &scoot,
            ..Options::default()
        };
        let scripts = [("alice", password())];
        let Some(mut desk) = Desk::start("pick-many", &scripts, &options) else {
            return;
        };
        desk.greetd
            .wait_for("alice's login", |greetd| greetd.creates() == 1);
        desk.greetd.wait_for("her prompt", |greetd| {
            greetd.responses().len() == greetd.requests().len()
        });
        let closed = desk.settled(1);
        let (w, h, _) = rgb(&closed);
        let corner = (w / 2, h - h / 4, w, h);
        desk.key("Tab");
        let focused = until(&desk, "the chip's ring", |png| {
            differs(&closed, png, corner)
        });
        desk.key("Return");
        let open = until(&desk, "the popup", |png| {
            differs(&focused, png, (w / 2, 0, w, h))
        });
        let at = format!("{}x{} at {scale}", size.0, size.1);
        if let Some(dir) = std::env::var_os("SCOOTGREET_SHOTS") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).unwrap();
            let name = format!("pick-many-{}x{}-at-{scale}.png", size.0, size.1);
            std::fs::write(dir.join(name), &open).unwrap();
        }
        // The field, under the clock (which may turn a minute meanwhile),
        // stays put: the window did not move.
        assert!(
            !differs(&focused, &open, (0, h / 2, w / 3, h)),
            "{at}: the window moved"
        );
        // The popup's column, right of the clock.
        let column = (w - w / 4, 0, w, h);
        let top = first_change(&focused, &open, column).expect("the popup draws");
        assert!(
            top < h / 2,
            "{at}: the popup uses the room above the chip ({top})"
        );
        assert!(top >= 8, "{at}: the popup stays off the top edge ({top})");
        for _ in 0..31 {
            desk.key("Down");
        }
        desk.key("Return");
        until(&desk, "the popup closed", |png| {
            !differs(&focused, png, (w - w / 4, 0, w, h / 2))
        });
        let cmd = finish(&mut desk, "alice");
        assert_eq!(cmd, ["s31-session"], "{at}");
    }
}
