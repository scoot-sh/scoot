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
use scootui::entry::{MENU_GAP, MENU_ROW, POPUP_GAP};
use scootui::surface::ROW_INSET;
use scootui::surface::auth::AVATAR_SMALL;
use support::desk::{Desk, Options, QUIET, QUIET_ENV, card};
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

/// Whether two screenshots differ inside `area` outside the box `skip`
/// (the clock's, whose minute may turn between them). Above, below, left
/// and right of the box still count.
fn differs_off(a: &[u8], b: &[u8], (x0, y0, x1, y1): Area, skip: Area) -> bool {
    let (sx0, sy0, sx1, sy1) = skip;
    let (top, bottom) = (y0.max(sy0), y1.min(sy1));
    differs(a, b, (x0, y0, x1, y1.min(sy0)))
        || differs(a, b, (x0, y0.max(sy1), x1, y1))
        || differs(a, b, (x0, top, x1.min(sx0), bottom))
        || differs(a, b, (x0.max(sx1), top, x1, bottom))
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

/// The rows the clock and its date take at `size` and `scale`, text on
/// the left: what a minute's turn (or midnight's) changes.
fn clock_rows(size: (u32, u32), scale: u32) -> (u32, u32) {
    let (screen, _) = layout::fitted(size.0, size.1, scale, 1.0, Side::Left);
    let rects = [screen.clock, screen.time.rect, screen.date.rect];
    let top = rects.iter().map(|r| r.y).min().unwrap_or(0);
    let bottom = rects.iter().map(|r| r.bottom()).max().unwrap_or(0);
    (top, bottom)
}

/// `png` with the rows `(top, bottom)` blanked: a screenshot to compare
/// with another taken a minute later.
fn without_rows(png: &[u8], (top, bottom): (u32, u32)) -> Vec<u8> {
    let (w, h, mut pixels) = rgb(png);
    for y in top..bottom.min(h) {
        for x in 0..w {
            pixels[(y * w + x) as usize] = [0, 0, 0];
        }
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, w, h);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::NoCompression);
    let mut writer = encoder.write_header().expect("a header");
    writer
        .write_image_data(pixels.as_flattened())
        .expect("the pixels");
    writer.finish().expect("the picture");
    out
}

/// As [`until`], on screenshots with the clock's rows blanked.
fn until_unclocked(
    desk: &Desk,
    rows: (u32, u32),
    what: &str,
    ok: impl Fn(&[u8]) -> bool,
) -> Vec<u8> {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let png = without_rows(&desk.settled(1), rows);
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
/// scrolls to the last session, which is the one started. On an upright
/// screen, the row in the top corner, it opens downward, the room under the
/// chip, and stays off the bottom edge.
#[test]
fn a_long_session_list_opens_within_the_screen_and_scrolls() {
    let names: Vec<(String, String)> = (0..32)
        .map(|i| (format!("s{i:02}"), format!("s{i:02}-session")))
        .collect();
    let sessions: Vec<(&str, &str)> = names
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    for (scale, size, down) in [
        ("1", (800, 600), false),
        ("2", (1600, 1200), false),
        ("1", (480, 800), true),
    ] {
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
        // Every shot leaves out the clock's rows: a minute can turn between
        // two of them, and nothing here is about the clock.
        let s: u32 = scale.parse().unwrap();
        let rows = clock_rows(size, s);
        let closed = without_rows(&desk.settled(1), rows);
        let (w, h, _) = rgb(&closed);
        // The clock's box never counts: on the upright screen the popup
        // opens over the time, whose minute may turn between two shots.
        let (screen, _) = layout::fitted(w, h, s, 1.0, Side::Left);
        let c = screen.clock;
        let clock = (c.x, c.y, c.right(), c.bottom());
        // The chip's corner: on the row's line or above it, or in the top
        // corner.
        let corner = if down {
            (w / 2, 0, w, h / 2)
        } else {
            (w / 2, h / 2, w, h)
        };
        desk.key("Tab");
        let focused = until_unclocked(&desk, rows, "the chip's ring", |png| {
            differs_off(&closed, png, corner, clock)
        });
        desk.key("Return");
        let open = until_unclocked(&desk, rows, "the popup", |png| {
            differs_off(&focused, png, (w / 2, 0, w, h), clock)
        });
        let at = format!("{}x{} at {scale}", size.0, size.1);
        if let Some(dir) = std::env::var_os("SCOOTGREET_SHOTS") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).unwrap();
            let name = format!("pick-many-{}x{}-at-{scale}.png", size.0, size.1);
            // As drawn, the clock too.
            std::fs::write(dir.join(name), desk.settled(1)).unwrap();
        }
        // The screen's left edge stays the wallpaper's: the window did
        // not move.
        assert!(
            !differs(&focused, &open, (0, 0, 2, h)),
            "{at}: the window moved"
        );
        // The popup's column, right of the clock.
        let column = (w / 2, 0, w, h);
        let top = first_change(&focused, &open, column).expect("the popup draws");
        let chip_top = first_change(&closed, &focused, column).expect("the ring");
        if down {
            let (_, _, a) = rgb(&focused);
            let (_, _, b) = rgb(&open);
            let bottom = (0..h)
                .rev()
                .find(|&y| (w / 2..w).any(|x| a[(y * w + x) as usize] != b[(y * w + x) as usize]))
                .expect("the popup draws");
            assert!(
                top >= chip_top,
                "{at}: the popup opens under the chip ({top})"
            );
            assert!(
                bottom > h / 2,
                "{at}: the popup uses the room under the chip ({bottom})"
            );
            assert!(
                bottom < h - 8,
                "{at}: the popup stays off the bottom edge ({bottom})"
            );
        } else {
            assert!(
                top < h / 2,
                "{at}: the popup uses the room above the chip ({top})"
            );
            assert!(top >= 8, "{at}: the popup stays off the top edge ({top})");
        }
        for _ in 0..31 {
            desk.key("Down");
        }
        // The popup scrolled with the cursor: the last session's row, lit,
        // is drawn just above the chip (on the row's line or its own, by
        // its focus ring), where s00's popup showed another.
        if !down {
            let bottom_row = (
                w / 2,
                chip_top - s * (POPUP_GAP + 40),
                w,
                chip_top - s * POPUP_GAP,
            );
            until_unclocked(&desk, rows, "the last session's row", |png| {
                differs(&open, png, bottom_row)
            });
        } else {
            until_unclocked(&desk, rows, "the cursor moved", |png| {
                differs_off(&open, png, column, clock)
            });
        }
        desk.key("Return");
        // Where the popup drew, not the chip, which now names s31.
        let popup = if down {
            (w / 2, chip_top + s * 56, w, h / 2)
        } else {
            (w / 2, 0, w, h / 2)
        };
        until_unclocked(&desk, rows, "the popup closed", |png| {
            !differs_off(&focused, png, popup, clock)
        });
        let cmd = finish(&mut desk, "alice");
        assert_eq!(cmd, ["s31-session"], "{at}");
    }
}

/// One thing a person does at the screen.
type Step = &'static dyn Fn(&Desk);

/// The screen with greet.toml's `user-list = false`, on a machine with
/// people, a remembered person and a picture: each state is the card of a
/// machine with nobody to list and nothing remembered, pixel for pixel,
/// and the system log names nobody.
#[test]
fn a_hidden_user_list_shows_and_logs_nobody_the_person_did_not_type() {
    const BROKEN: &[u8] = b"not a picture";
    let remembered = "last-user bob\nsession alice sway\n";
    let hidden = Options {
        config: "user-list = false\n",
        passwd: PEOPLE,
        state: Some(remembered),
        pictures: &[("bob", BROKEN)],
        sessions: SWAY,
        ..Options::default()
    };
    // The same machine with the list on says who it read: the probes are
    // real.
    let listed = Options {
        config: "",
        ..hidden
    };
    let Some(shown) = Desk::start("pick-listed", &[("bob", password())], &listed) else {
        return;
    };
    shown
        .greetd
        .wait_for("bob's login", |greetd| greetd.creates() == 1);
    let log = shown.greeter.log();
    assert!(log.contains("bob"), "the broken picture is said: {log}");
    drop(shown);

    let nobody = Options {
        passwd: "root:x:0:0:root:/root:/bin/bash\n",
        sessions: SWAY,
        ..Options::default()
    };
    let scripts = [("zed", password()), ("alice", password())];
    let Some(mut desk) = Desk::start("pick-hidden", &scripts, &hidden) else {
        return;
    };
    let Some(plain) = Desk::start("pick-nobody", &scripts, &nobody) else {
        return;
    };
    let same = |step: &str, a: &[u8], b: &[u8]| {
        assert!(
            card(a) == card(b),
            "{step}: the hidden list's screen differs from a machine with nobody listed"
        );
    };
    let (mut at, mut was) = (desk.settled(1), plain.settled(1));
    same("at start", &at, &was);
    assert!(desk.greetd.requests().is_empty(), "nobody is begun");
    let steps: &[(&str, Step)] = &[
        ("a typed name", &|d| d.type_text("zed")),
        ("the password asked", &|d| d.key("Return")),
        ("a wrong password", &|d| {
            d.type_text("wrong");
            d.key("Return");
        }),
        ("the chip", &|d| d.key("Tab")),
        ("the session popup", &|d| d.key("Return")),
        ("the popup closed", &|d| d.key("Escape")),
        ("back to the field", &|d| d.key("Tab")),
        ("back to the name", &|d| d.key("Escape")),
    ];
    for (step, act) in steps {
        act(&desk);
        act(&plain);
        at = desk.changed(1, &at);
        was = plain.changed(1, &was);
        same(step, &at, &was);
    }
    let log = desk.greeter.log();
    for name in ["alice", "Alice", "Liddell", "bob", "Bob"] {
        assert!(!log.contains(name), "the log names {name}: {log}");
    }
    drop(plain);
    // A typed person gets what the chip shows, not their own remembered
    // session, and the login is the machine's to remember, not theirs.
    desk.key("ctrl+u");
    desk.sign_in_as("alice");
    let cmd = finish(&mut desk, "alice");
    assert_eq!(cmd, ["scoot-session"], "what the chip showed");
    let state = state(&desk);
    assert!(state.contains("last-user bob\n"), "{state}");
    assert!(state.contains("session alice sway\n"), "{state}");
    assert!(state.contains("last-session scoot\n"), "{state}");
    assert!(!state.contains("session alice scoot"), "{state}");
    let log = desk.greeter.log();
    for name in ["bob", "Bob", "Liddell"] {
        assert!(!log.contains(name), "the log names {name}: {log}");
    }
}

/// greetd stops answering while a remembered person is picked: once the
/// screen says so, one Escape leaves for the text login whether focus is
/// on the password, the user row or the session chip. With a confirm or a
/// popup open, the first Escape closes it, as ever, and the next leaves.
#[test]
fn escape_leaves_a_login_service_that_stopped_answering_from_any_control() {
    let options = Options {
        // Suspend is live without logind, so its confirm opens.
        config: "[power]\nsuspend-command = [\"/bin/false\"]\n",
        passwd: PEOPLE,
        state: Some("last-user alice\n"),
        sessions: SWAY,
        env: QUIET_ENV,
        ..Options::default()
    };
    let scripts = [("alice", vec![Pam::Hold])];
    let mut desks = Vec::new();
    // Where focus goes first, and what opens once greetd is quiet (a
    // confirm left open closes by itself before then).
    let quiet: [(&str, &[&str], Option<&str>); 6] = [
        ("quiet-field", &[], None),
        ("quiet-row", &["shift+Tab"], None),
        ("quiet-chip", &["Tab"], None),
        ("quiet-users", &["shift+Tab"], Some("Return")),
        ("quiet-sessions", &["Tab"], Some("Return")),
        ("quiet-confirm", &["Tab", "Tab"], Some("Return")),
    ];
    for (tag, keys, open) in quiet {
        let Some(desk) = Desk::start(tag, &scripts, &options) else {
            return;
        };
        desk.greetd
            .wait_for("alice's login", |greetd| greetd.creates() == 1);
        let mut before = desk.settled(1);
        for key in keys {
            desk.key(key);
            before = desk.changed(1, &before);
        }
        desks.push((tag, open, Instant::now(), desk));
    }
    // greetd's silence is said at QUIET.
    let said = QUIET + Duration::from_secs(2);
    let (_, _, first, _) = &desks[0];
    std::thread::sleep(said.saturating_sub(first.elapsed()));
    for (tag, open, began, mut desk) in desks {
        std::thread::sleep(said.saturating_sub(began.elapsed()));
        if let Some(key) = open {
            let calm = desk.settled(1);
            desk.key(key);
            let before = desk.changed(1, &calm);
            desk.key("Escape");
            desk.changed(1, &before);
            // Still running (not a zombie) after the first.
            let stat = std::fs::read_to_string(format!("/proc/{}/stat", desk.greeter.pid()))
                .unwrap_or_default();
            let state = stat
                .rsplit(") ")
                .next()
                .and_then(|rest| rest.chars().next());
            assert!(
                state.is_some_and(|state| state != 'Z'),
                "{tag}: the first Escape only closes: {}",
                desk.greeter.log()
            );
        }
        desk.key("Escape");
        assert_eq!(
            desk.greeter.status(),
            Some(1),
            "{tag}: {}",
            desk.greeter.log()
        );
        assert!(desk.greeter.log().contains("does not answer"), "{tag}");
    }
}

const LONG_NAMES: &[(&str, &str, &str)] = &[
    (
        "gnome-classic-xorg",
        "GNOME on Xorg (Classic)",
        "gnome-session",
    ),
    ("plasma", "Plasma (Wayland)", "startplasma-wayland"),
];
const SHORT_NAMES: &[(&str, &str, &str)] = &[
    ("scoot", "Scoot", "scoot-session"),
    ("sway", "sway", "sway-session"),
];

/// Where the power row goes: in a bottom corner, a top one, or nowhere.
#[derive(Clone, Copy, PartialEq)]
enum Corner {
    Bottom,
    Top,
    None,
}

/// Scale, size, greet.toml's text scale (which the card keeps), the
/// sessions, the one set, and where the row goes.
type Case<'a> = (
    u32,
    (u32, u32),
    f32,
    &'a [(&'a str, &'a str, &'a str)],
    &'a str,
    Corner,
);

/// The session chip, the power row and its confirms never cover the card,
/// what it says under its field or the clock, and never move the window:
/// at 800 and 640 logical px wide and at 1280×800 at scale 2, with long
/// session names and short ones, closed and with Shut down's confirm open,
/// over a PAM message long enough to wrap to two lines. A short name sits
/// beside the buttons where the text leaves it room (800 px), a long one
/// on its own line above them. At 640 logical px the bottom corner leaves
/// too little room, and the row takes the top one. At 640×480 at scale 3
/// there is no room for the row: neither it nor the chip is drawn, and a
/// click where Shut down would be asks nothing.
#[test]
fn the_session_chip_keeps_the_row_and_the_window_inside_narrow_screens() {
    use Corner::{Bottom, Top};
    let (long, short) = (LONG_NAMES, SHORT_NAMES);
    let gnome = "gnome-classic-xorg";
    narrow(&[
        (1, (800, 600), 1.0, long, gnome, Bottom),
        (1, (800, 600), 1.0, short, "scoot", Bottom),
        (1, (640, 480), 1.0, long, gnome, Top),
        (1, (640, 480), 1.0, short, "scoot", Top),
        (2, (1280, 800), 1.0, long, gnome, Top),
        (2, (1280, 800), 1.0, short, "scoot", Top),
        (3, (640, 480), 1.0, long, gnome, Corner::None),
    ]);
}

/// As narrow screens', at greet.toml's text scales 1.25, 1.5 and 2. The
/// card's text always keeps the scale; the row is drawn at it where it
/// fits, else at the output's own, else in the top corner, and where none
/// has room it is left out.
#[test]
fn a_larger_text_scale_keeps_the_row_and_the_window_inside_the_screen() {
    use Corner::{Bottom, Top};
    let long = LONG_NAMES;
    let gnome = "gnome-classic-xorg";
    narrow(&[
        (1, (800, 600), 1.25, long, gnome, Top),
        (1, (800, 600), 1.5, long, gnome, Top),
        (1, (1280, 800), 2.0, long, gnome, Bottom),
        (1, (800, 600), 2.0, long, gnome, Corner::None),
    ]);
}

/// As narrow screens', on phones and tablets held upright: the row in the
/// top corner, the chip beside or under it.
#[test]
fn on_an_upright_screen_the_row_keeps_to_the_top_corner() {
    use Corner::Top;
    let (long, short) = (LONG_NAMES, SHORT_NAMES);
    narrow(&[
        (1, (360, 640), 1.0, long, "gnome-classic-xorg", Top),
        (1, (480, 800), 1.0, short, "scoot", Top),
        (2, (720, 1280), 1.0, long, "gnome-classic-xorg", Top),
    ]);
}

fn narrow(cases: &[Case<'_>]) {
    const WRAPS: &str = "Your password expires in 3 days. Change it soon, or ask \
                         whoever looks after this machine to change it for you.";
    // A poweroff command, so Shut down is live without logind.
    const POWER: &str = "user-list = false\n[power]\npoweroff-command = [\"/bin/false\"]\n";
    for &(scale, size, text_scale, named, session, corner) in cases {
        let room = corner != Corner::None;
        let top = corner == Corner::Top;
        let scoot = format!("[output]\nscale = {scale}\n");
        let script = [(
            "alice",
            vec![Pam::Error(WRAPS), Pam::Secret("Password: ", PASSWORD)],
        )];
        let shot = |named: &[(&str, &str, &str)], config: &str| {
            let options = Options {
                config,
                passwd: PEOPLE,
                named_sessions: named,
                size,
                scoot: &scoot,
                ..Options::default()
            };
            let desk = Desk::start("pick-narrow", &script, &options)?;
            let png = desk.settled(1);
            Some((desk, png))
        };
        let config = format!("session = \"{session}\"\ntext-scale = {text_scale}\n{POWER}");
        let bare_config = format!("text-scale = {text_scale}\n{POWER}");
        let (Some((desk, chip)), Some((bare, plain))) =
            (shot(named, &config), shot(&[], &bare_config))
        else {
            return;
        };
        let (w, h, _) = rgb(&chip);
        let s = scale;
        let at = format!(
            "{}x{} at {scale}, text scale {text_scale}, {}",
            size.0, size.1, named[0].1
        );
        let save = |png: &[u8], what: &str| {
            if let Some(dir) = std::env::var_os("SCOOTGREET_SHOTS") {
                let dir = std::path::PathBuf::from(dir);
                std::fs::create_dir_all(&dir).unwrap();
                let name = format!(
                    "narrow-{}x{}-at-{scale}-text-{text_scale}-{}-{what}.png",
                    size.0,
                    size.1,
                    if named == SHORT_NAMES {
                        "short"
                    } else {
                        "long"
                    }
                );
                std::fs::write(dir.join(name), png).unwrap();
            }
        };
        save(&chip, "chip");
        save(&plain, "no-chip");
        let (screen, drawn) = layout::fitted(w, h, s, text_scale, Side::Left);
        // The card, what it can say under its field and the clock (below
        // its time and date, whose minute may turn between the shots),
        // and beside them the 24 px the row keeps less its controls' rings
        // and soft shadows.
        let text = screen.text_extent();
        let gap = s * 16;
        let card_area = (
            text.x.saturating_sub(gap),
            screen.clock.bottom(),
            (text.right() + gap).min(w),
            text.bottom().min(h),
        );
        assert!(
            !differs(&chip, &plain, (0, 0, 2, h)),
            "{at}: the window moved"
        );
        assert!(
            !differs(&chip, &plain, card_area),
            "{at}: the chip covers the card"
        );
        // A PAM message in two lines: nothing covers its second line.
        for desk in [&desk, &bare] {
            desk.type_text("alice");
            desk.key("Return");
        }
        let told = desk.changed(1, &chip);
        let plain_told = bare.changed(1, &plain);
        save(&told, "message");
        let message = screen.card.expect("a card").message.rect;
        let line = (layout::MESSAGE_LINE * drawn) as u32;
        assert!(
            differs(
                &plain_told,
                &plain,
                (
                    message.x,
                    message.y + line,
                    message.right(),
                    message.y + 2 * line
                )
            ),
            "{at}: the message takes two lines"
        );
        assert!(
            !differs(&told, &plain_told, card_area),
            "{at}: the chip or the row covers the message"
        );
        if !room {
            // No row: the corner is as bare as with no sessions, and a
            // click on Shut down's place asks nothing.
            assert!(
                !differs(&told, &plain_told, (0, screen.clock.bottom(), w, h)),
                "{at}: something drawn where there is no room"
            );
            desk.click(size.0 / scale - 44, size.1 / scale - 44);
            std::thread::sleep(Duration::from_millis(500));
            desk.settled(1);
            assert!(
                !desk.greeter.log().contains("confirm"),
                "{at}: {}",
                desk.greeter.log()
            );
            continue;
        }
        // Shut down's place, in the bottom corner or the top one: the
        // row's own scale may be the output's or the text's.
        let row_scale = |zoom: f32| {
            let side = (40.0 * zoom).round() as u32;
            let inset = s * 24;
            if top {
                (w - inset - side, inset, w - inset, inset + side)
            } else {
                (w - inset - side, h - inset - side, w - inset, h - inset)
            }
        };
        let (_, _, chip_px) = rgb(&chip);
        let filled = |r: (u32, u32, u32, u32)| {
            // Shut down drawn there: unlike the backdrop in the inset
            // beside it.
            let (x, y) = ((r.0 + r.2) / 2, (r.1 + r.3) / 2);
            chip_px[(y * w + x) as usize] != chip_px[(y * w + r.2 + s * 4) as usize]
        };
        let shut_down = [row_scale(s as f32 * text_scale), row_scale(s as f32)]
            .into_iter()
            .find(|&r| filled(r))
            .unwrap_or_else(|| panic!("{at}: no Shut down in its corner"));
        assert!(
            !differs(&chip, &plain, shut_down),
            "{at}: Shut down left its corner"
        );
        // Nothing in the inset right of Shut down: the strip looks like the
        // wallpaper just above the row, or, by a top one (the backdrop
        // brightens toward the clock), at the output's edge.
        let (_, _, px) = rgb(&chip);
        let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 8);
        for y in shut_down.1..shut_down.3 {
            for x in (w - s * 22)..w {
                let other = if top {
                    y * w + w - 1
                } else {
                    (y - s * 50) * w + x
                };
                assert!(
                    near(px[(y * w + x) as usize], px[other as usize]),
                    "{at}: the row reaches into its inset at ({x}, {y})"
                );
            }
        }
        // Where the chip goes: the band over the buttons, right of the
        // text, is the wallpaper's unless the chip took its own line.
        if !top && text_scale == 1.0 && s * 40 == shut_down.3 - shut_down.1 {
            let over = ((text.right() + s * 24).min(w), h - s * 120, w, h - s * 72);
            let above = differs(&chip, &plain, over);
            let beside = size.0 / scale >= 800 && named == SHORT_NAMES;
            assert_eq!(above, !beside, "{at}: the chip on its own line");
        }
        // Shut down's confirm, whole or without its question, keeps off
        // the card and the message too, and the window stays put. The
        // field loses its caret to the confirm: all but the field and its
        // ring is as it was.
        desk.click(
            (shut_down.0 + shut_down.2) / 2 / s,
            (shut_down.1 + shut_down.3) / 2 / s,
        );
        let armed = desk.changed(1, &told);
        save(&armed, "confirm");
        assert!(desk.greeter.log().contains("confirm"), "{at}: no confirm");
        let field = screen.card.expect("a card").field;
        let ring = s * 8;
        let (x0, y0, x1, y1) = card_area;
        for (part, area) in [
            (
                "above the field",
                (x0, y0, x1, field.y.saturating_sub(ring)),
            ),
            ("under the field", (x0, field.bottom() + ring, x1, y1)),
            (
                "beside the field",
                ((field.right() + ring).min(x1), y0, x1, y1),
            ),
        ] {
            assert!(
                !differs(&armed, &told, area),
                "{at}: the confirm covers the card {part}"
            );
        }
        let date = screen.date.rect;
        assert!(
            !differs(
                &armed,
                &plain_told,
                (date.x, date.y, date.right(), date.bottom())
            ),
            "{at}: the confirm moved the window"
        );
        assert!(
            !differs(&armed, &plain_told, (0, 0, s * 2, h)),
            "{at}: the confirm is cut at the window's left edge"
        );
    }
}

/// greet.toml's power commands, each leaving a mark in `dir` when run.
fn marking(dir: &std::path::Path) -> String {
    let mut config = String::from("user-list = false\n[power]\n");
    for key in ["suspend-command", "reboot-command", "poweroff-command"] {
        let mark = dir.join(key);
        config.push_str(&format!(
            "{key} = [\"/bin/sh\", \"-c\", \"echo ran > \\\"$0\\\"\", {:?}]\n",
            mark.to_str().unwrap()
        ));
    }
    config
}

/// The commands that ran.
fn ran(dir: &std::path::Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect()
}

/// Sets the first output's scale (`None`: the config's again), as a
/// `scoot msg` would; the screen follows as it would a hotplug.
fn rescale(desk: &Desk, scale: Option<f64>) {
    let scale = scale.map_or("null".to_owned(), |s| format!("{s:?}"));
    let outputs = desk.session.scoot_ipc(r#"{"type":"outputs"}"#);
    let id = &outputs["outputs"][0]["id"];
    assert!(id.is_u64(), "{outputs}");
    let request = format!(r#"{{"type":"output_scale","output":{id},"scale":{scale}}}"#);
    let reply = desk.session.scoot_ipc(&request);
    assert_ne!(reply["type"], "error", "{request}: {reply}");
}

/// Waits until the screen's log says `what` past its first `seen` bytes.
fn log_says(desk: &Desk, seen: usize, what: &str) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !desk.greeter.log()[seen..].contains(what) {
        assert!(
            Instant::now() < deadline,
            "never said {what:?}: {}",
            desk.greeter.log()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// On an output too small for the row (320×240), the row and the chip are
/// not drawn and do nothing: the screen is the one with no power actions
/// and no sessions to pick, pixel for pixel outside the clock's time; Tab,
/// Shift+Tab and Return ask nothing and run nothing, and a typed letter
/// lands in the field.
#[test]
fn a_row_with_no_room_draws_nothing_and_does_nothing() {
    const SESSIONS: &[(&str, &str, &str)] = &[
        ("plasma", "Plasma (Wayland)", "startplasma-wayland"),
        ("sway", "sway", "sway-session"),
    ];
    let marks = tempfile::tempdir().unwrap();
    let config = marking(marks.path());
    let options = Options {
        config: &config,
        passwd: PEOPLE,
        named_sessions: SESSIONS,
        size: (320, 240),
        ..Options::default()
    };
    let Some(desk) = Desk::start("no-room-inert", &[], &options) else {
        return;
    };
    let bare_options = Options {
        config: "user-list = false\n",
        named_sessions: &[],
        ..options
    };
    let Some(bare) = Desk::start("no-room-bare", &[], &bare_options) else {
        return;
    };
    let (calm, plain) = (desk.settled(1), bare.settled(1));
    let (w, h, _) = rgb(&calm);
    let (screen, _) = layout::fitted(w, h, 1, 1.0, Side::Left);
    let time = screen.time.rect;
    for area in [(0, 0, w, time.y), (0, time.bottom(), w, h)] {
        assert!(
            !differs(&calm, &plain, area),
            "the screen differs from one with nothing to offer in {area:?}"
        );
    }
    // The journal says why there are no power buttons.
    log_says(
        &desk,
        0,
        "no room on this 320x240 output for the power buttons",
    );
    let seen = desk.greeter.log().len();
    for key in ["Tab", "Tab", "shift+Tab", "Return", "Tab", "Return"] {
        for desk in [&desk, &bare] {
            desk.key(key);
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    std::thread::sleep(Duration::from_millis(600));
    for desk in [&desk, &bare] {
        desk.key("Return");
    }
    let after = desk.settled(1);
    let bare_after = bare.settled(1);
    let log = &desk.greeter.log()[seen..];
    assert!(!log.contains("confirm"), "{log}");
    assert!(ran(marks.path()).is_empty(), "{:?}", ran(marks.path()));
    // The keys moved nothing: a letter lands in the field.
    desk.type_text("a");
    bare.type_text("a");
    let typed = desk.changed(1, &after);
    let bare_typed = bare.changed(1, &bare_after);
    assert!(
        !differs(&typed, &bare_typed, (0, time.bottom(), w, h)),
        "the letter is not in the field"
    );
}

/// An output that loses the room for the row (its scale raised, as a
/// hotplug onto a smaller one would) while Shut down's confirm or the
/// session popup is open closes it and gives the field focus: the keys
/// that would have pressed the action or picked a session run and pick
/// nothing, and with the room back the row is as it was before.
#[test]
fn losing_the_rows_room_closes_its_confirm_or_popup_and_runs_nothing() {
    const SESSIONS: &[(&str, &str, &str)] = &[
        ("plasma", "Plasma (Wayland)", "startplasma-wayland"),
        ("sway", "sway", "sway-session"),
    ];
    let marks = tempfile::tempdir().unwrap();
    let config = marking(marks.path());
    let options = Options {
        config: &config,
        passwd: PEOPLE,
        named_sessions: SESSIONS,
        size: (1280, 800),
        ..Options::default()
    };
    let Some(desk) = Desk::start("lost-room", &[], &options) else {
        return;
    };
    let calm = desk.settled(1);
    let (w, h, _) = rgb(&calm);
    let corner = (w - 420, h - 200, w, h);
    let save = |png: &[u8], what: &str| {
        if let Some(dir) = std::env::var_os("SCOOTGREET_SHOTS") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(format!("lost-room-{what}.png")), png).unwrap();
        }
    };
    save(&calm, "calm");

    // Shut down's confirm, its action focused and past its guard.
    let seen = desk.greeter.log().len();
    desk.click(w - 44, h - 44);
    log_says(&desk, seen, "confirm \"Shut down now?\" open");
    desk.key("Tab");
    std::thread::sleep(Duration::from_millis(600));
    let seen = desk.greeter.log().len();
    rescale(&desk, Some(4.0));
    log_says(&desk, seen, "confirm closed");
    log_says(&desk, seen, "no room on this 320x200 output");
    desk.key("Return");
    desk.key("Tab");
    desk.key("Return");
    std::thread::sleep(Duration::from_millis(600));
    desk.settled(1);
    assert!(ran(marks.path()).is_empty(), "{:?}", ran(marks.path()));
    assert!(
        !desk.greeter.log()[seen..].contains("open"),
        "{}",
        desk.greeter.log()
    );
    save(&desk.settled(1), "confirm-closed");
    rescale(&desk, None);
    log_says(&desk, seen, "room for the buttons again");
    // The pointer off Shut down, which it would light.
    desk.click(w - 300, 40);
    let back = until(&desk, "the row back", |png| {
        rgb(png).0 == w && !differs(png, &calm, corner)
    });
    assert!(!differs(&back, &calm, corner));

    // The session popup, open on the chip.
    desk.key("Escape");
    desk.key("Tab");
    let focused = desk.changed(1, &back);
    desk.key("Return");
    let open = desk.changed(1, &focused);
    save(&open, "popup-open");
    assert!(
        differs(&open, &focused, (w - 420, 0, w, h - 120)),
        "the popup opened"
    );
    rescale(&desk, Some(4.0));
    std::thread::sleep(Duration::from_millis(600));
    desk.settled(1);
    // Down would move the popup's cursor; in the field it moves nothing.
    desk.key("Down");
    std::thread::sleep(Duration::from_millis(300));
    save(&desk.settled(1), "popup-hidden");
    rescale(&desk, None);
    let back = until(&desk, "the row back", |png| {
        rgb(png).0 == w && !differs(png, &calm, corner)
    });
    assert!(
        !differs(&back, &calm, corner),
        "the popup closed, its session kept"
    );
    assert!(ran(marks.path()).is_empty(), "{:?}", ran(marks.path()));
}

/// On a tall narrow screen (360×840) the row fits under what the card can
/// say, but not lifted over a refusal: the card says it, in its message
/// row, and the row stays where it was.
#[test]
fn a_refusal_the_row_has_no_room_for_is_said_on_the_card() {
    let options = Options {
        config: "[power]\npoweroff-command = [\"/bin/false\"]\n",
        passwd: PEOPLE,
        size: (360, 840),
        ..Options::default()
    };
    let Some(desk) = Desk::start("refused-on-card", &[], &options) else {
        return;
    };
    let calm = desk.settled(1);
    let (w, h, _) = rgb(&calm);
    desk.click(w - 44, h - 44);
    let armed = desk.changed(1, &calm);
    assert!(
        desk.greeter.log().contains("confirm"),
        "{}",
        desk.greeter.log()
    );
    // Past the confirm's guard, its action: the right end of the capsule.
    std::thread::sleep(Duration::from_millis(600));
    desk.click(w - 24 - 30, h - 24 - 24);
    let refused = until(&desk, "the refusal", |png| {
        let (screen, _) = layout::fitted(w, h, 1, 1.0, Side::Left);
        let m = screen.card.expect("a card").message.rect;
        differs(png, &armed, (m.x, m.y, m.right(), m.y + 20))
    });
    if let Some(dir) = std::env::var_os("SCOOTGREET_SHOTS") {
        std::fs::write(
            std::path::PathBuf::from(dir).join("refused-360x840.png"),
            &refused,
        )
        .unwrap();
    }
    // The row is back where it was, nothing under or over it.
    let corner = (w / 2, h - 120, w, h);
    assert!(
        !differs(&refused, &calm, corner),
        "the row moved or said it"
    );
}

/// With the list hidden, a typed name that has signed in here with a
/// session of its own and a name that never has look alike until the login
/// succeeds: the chip, the row's corner and the log, step by step. Both get
/// the machine's last session, which is what greetd starts.
#[test]
fn a_hidden_user_list_shows_a_remembered_name_and_an_unknown_one_alike() {
    let options = Options {
        config: "user-list = false\n",
        passwd: PEOPLE,
        state: Some("last-user alice\nsession alice sway\n"),
        sessions: SWAY,
        ..Options::default()
    };
    let scripts = [("alice", password()), ("zed", password())];
    let Some(mut known) = Desk::start("hidden-known", &scripts, &options) else {
        return;
    };
    let Some(unknown) = Desk::start("hidden-unknown", &scripts, &options) else {
        return;
    };
    let (mut a, mut b) = (known.settled(1), unknown.settled(1));
    let (w, h, _) = rgb(&a);
    // Right of the card: the chip and the power row, whatever is typed.
    let corner = (w / 2, h / 2, w, h);
    assert!(!differs(&a, &b, corner), "at start");
    let steps: &[(&str, Step)] = &[
        ("the password asked", &|d| d.key("Return")),
        ("a wrong password", &|d| {
            d.type_text("wrong");
            d.key("Return");
        }),
        ("the session chip", &|d| d.key("Tab")),
    ];
    known.type_text("alice");
    unknown.type_text("zed");
    a = known.changed(1, &a);
    b = unknown.changed(1, &b);
    assert!(!differs(&a, &b, corner), "a typed name");
    for (step, act) in steps {
        act(&known);
        act(&unknown);
        a = known.changed(1, &a);
        b = unknown.changed(1, &b);
        assert!(!differs(&a, &b, corner), "{step}");
        assert_eq!(known.greeter.log(), unknown.greeter.log(), "{step}");
    }
    drop(unknown);
    known.key("Escape");
    known.changed(1, &a);
    let cmd = finish(&mut known, "alice");
    assert_eq!(cmd, ["scoot-session"], "the chip's, not alice's own");
    let after = state(&known);
    assert!(after.contains("session alice sway\n"), "{after}");
    assert!(after.contains("last-session scoot\n"), "{after}");

    // The machine's last session is the next screen's, for anyone.
    let options = Options {
        state: Some("last-session sway\nsession zed scoot\n"),
        ..options
    };
    let Some(mut next) = Desk::start("hidden-last", &[("zed", password())], &options) else {
        return;
    };
    next.sign_in_as("zed");
    assert_eq!(finish(&mut next, "zed"), ["sway-session"]);

    // A last session no longer installed gives way to the configured one,
    // and nothing is said about it.
    let options = Options {
        config: "user-list = false\nsession = \"sway\"\n",
        state: Some("last-session gone\n"),
        ..options
    };
    let Some(mut gone) = Desk::start("hidden-gone", &[("zed", password())], &options) else {
        return;
    };
    gone.sign_in_as("zed");
    assert_eq!(finish(&mut gone, "zed"), ["sway-session"]);
    assert!(
        !gone.greeter.log().contains("gone"),
        "{}",
        gone.greeter.log()
    );
}
