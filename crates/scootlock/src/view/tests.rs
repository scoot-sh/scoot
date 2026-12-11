use scootui::paint::Canvas;
use scootui::text::{Face, Text};

use super::*;
use crate::auth::policy::{Progress, UiState};
use crate::layout::{self, Side};
use crate::look::Look;

/// The test font, written once per process so a test never reads it half-written.
fn test_font() -> &'static std::path::Path {
    static FONT: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    FONT.get_or_init(|| {
        let path =
            std::env::temp_dir().join(format!("scootlock-view-font-{}.ttf", std::process::id()));
        std::fs::write(&path, scootui::testfont::build()).unwrap();
        path
    })
}

fn test_text() -> Text {
    scootui::font::text(Some(test_font()), &[]).unwrap()
}

fn content(state: UiState) -> CardContent<'static> {
    CardContent {
        name: "Ada Lovelace",
        typed: 0,
        state,
        message: None,
        caps_lock: false,
        layout: None,
    }
}

fn message(content: &CardContent<'_>) -> (String, Face) {
    let mut buf = [0u8; 200];
    let (s, face) = message_line(&mut buf, content);
    (s.to_owned(), face)
}

#[test]
fn every_state_says_the_specs_line() {
    assert_eq!(
        message(&content(UiState::Idle)).0,
        "Type your password to unlock"
    );
    let caps = CardContent {
        caps_lock: true,
        ..content(UiState::Idle)
    };
    assert_eq!(message(&caps), ("Caps Lock is on".into(), MEDIUM_FACE));
    assert_eq!(message(&content(UiState::Typing)).0, "");
    assert_eq!(
        message(&CardContent {
            caps_lock: true,
            ..content(UiState::Typing)
        })
        .0,
        "Caps Lock is on"
    );
    let quiet = UiState::Checking {
        progress: Progress::Quiet,
    };
    assert_eq!(message(&content(quiet)).0, "");
    assert_eq!(
        message(&content(UiState::Checking {
            progress: Progress::Working
        }))
        .0,
        "Unlocking…"
    );
    assert_eq!(
        message(&content(UiState::Checking {
            progress: Progress::Slow
        }))
        .0,
        "Still checking…"
    );
    assert_eq!(
        message(&content(UiState::Failed { failures: 2 })).0,
        "That password didn't work. Try again."
    );
    assert_eq!(
        message(&CardContent {
            message: Some("Account locked"),
            ..content(UiState::Failed { failures: 0 })
        })
        .0,
        "Account locked"
    );
    assert_eq!(
        message(&content(UiState::Lockout {
            seconds: 1,
            failures: 3
        }))
        .0,
        "Too many attempts. Try again in 1 second."
    );
    assert_eq!(
        message(&content(UiState::Lockout {
            seconds: 12,
            failures: 3
        }))
        .0,
        "Too many attempts. Try again in 12 seconds."
    );
    assert_eq!(
        message(&content(UiState::Lockout {
            seconds: 61,
            failures: 9
        }))
        .0,
        "Too many attempts. Try again in 2 minutes."
    );
    assert_eq!(message(&content(UiState::Disabled)).0, "");
}

#[test]
fn no_line_ever_carries_a_count_of_attempts_or_the_secret() {
    let (line, _) = message(&content(UiState::Failed { failures: 7 }));
    assert!(!line.contains('7'));
}

#[test]
fn a_long_message_is_cut_on_a_character_boundary() {
    let long: String = "é".repeat(500);
    let c = CardContent {
        message: Some(&long),
        ..content(UiState::Failed { failures: 1 })
    };
    let mut buf = [0u8; 201];
    let (s, _) = message_line(&mut buf, &c);
    assert!(s.len() <= 201);
    assert!(s.chars().all(|ch| ch == 'é'));
}

#[test]
fn layout_chips_are_short() {
    assert_eq!(short_layout("English (US)"), "US");
    assert_eq!(short_layout("German"), "Ger");
    assert_eq!(short_layout("Russian (phonetic)"), "Rus");
    assert_eq!(short_layout("日本語"), "日本語");
    assert_eq!(short_layout(""), "");
    assert_eq!(short_layout("(x"), "(x");
    assert_eq!(short_layout(")("), ")(");
}

#[test]
fn capitals_fit_their_buffer() {
    let mut buf = [0u8; 8];
    assert_eq!(ascii_upper("tuesday, december", &mut buf), "TUESDAY,");
    let mut buf = [0u8; 3];
    assert_eq!(ascii_upper("aé", &mut buf), "Aé");
    let mut buf = [0u8; 2];
    assert_eq!(ascii_upper("aé", &mut buf), "A");
}

#[test]
fn the_capsule_distance_is_negative_inside() {
    let r = Rect {
        x: 10,
        y: 10,
        w: 100,
        h: 40,
    };
    assert!(capsule_distance(60.0, 30.0, r) < 0.0);
    assert!((capsule_distance(60.0, 10.0, r)).abs() < 1e-4);
    assert!(capsule_distance(5.0, 30.0, r) > 0.0);
    // A corner sits outside a capsule.
    assert!(capsule_distance(11.0, 11.0, r) > 0.0);
}

#[test]
fn restore_and_capture_round_trip_and_clip() {
    let (w, h) = (20u32, 10u32);
    let mut scene: Vec<u8> = (0..w * h * 4).map(|i| i as u8).collect();
    let rect = Rect {
        x: 2,
        y: 3,
        w: 5,
        h: 4,
    };
    let mut under = vec![0u8; (rect.w * rect.h * 4) as usize];
    capture(&scene, w, &mut under, rect);
    let original = scene.clone();
    scene.iter_mut().for_each(|b| *b = 0);
    restore(&mut scene, w, &under, rect, rect);
    let at = |x: u32, y: u32| ((y * w + x) * 4) as usize;
    assert_eq!(scene[at(2, 3)], original[at(2, 3)]);
    assert_eq!(scene[at(6, 6)], original[at(6, 6)]);
    assert_eq!(scene[at(7, 6)], 0);
    // A region past the strip restores only what the strip holds.
    restore(
        &mut scene,
        w,
        &under,
        rect,
        Rect {
            x: 0,
            y: 0,
            w: 100,
            h: 100,
        },
    );
    restore(&mut scene, w, &[], rect, rect);
}

fn frame(
    look: &Look,
    state: UiState,
    typed: usize,
    caps: bool,
    text: Option<&mut Text>,
) -> (Vec<u8>, layout::Card) {
    let (w, h) = (1920u32, 1080u32);
    let l = layout::layout(w, h, 1, Side::Left, true);
    let card = l.card.unwrap();
    let mut scene = vec![0u8; (w * h * 4) as usize];
    let mut canvas = Canvas::new(&mut scene, w, h).unwrap();
    let c = CardContent {
        typed,
        caps_lock: caps,
        layout: Some("US"),
        ..content(state)
    };
    let inks = Inks::new(look, look.background, true);
    paint_card(&mut canvas, text, look, &card, &c, inks);
    (scene, card)
}

fn px(scene: &[u8], x: u32, y: u32) -> [u8; 3] {
    let at = ((y * 1920 + x) * 4) as usize;
    [scene[at + 2], scene[at + 1], scene[at]]
}

fn rgb(c: scootui::color::Color) -> [u8; 3] {
    [c.r, c.g, c.b]
}

#[test]
fn the_ring_says_the_state() {
    let look = Look::default();
    let mut text = test_text();
    // The ring's middle, just outside the field's top edge, halfway along.
    let probe = |card: &layout::Card| (card.field.x + card.field.w / 2, card.field.y - 1);
    let (typing, card) = frame(&look, UiState::Typing, 3, false, Some(&mut text));
    let (x, y) = probe(&card);
    assert_eq!(px(&typing, x, y), rgb(look.accent));
    let (failed, _) = frame(
        &look,
        UiState::Failed { failures: 1 },
        0,
        false,
        Some(&mut text),
    );
    assert_eq!(px(&failed, x, y), rgb(look.urgent));
    let (idle, _) = frame(&look, UiState::Idle, 0, false, Some(&mut text));
    assert_ne!(px(&idle, x, y), rgb(look.accent));
    assert_ne!(px(&idle, x, y), rgb(look.urgent));
    let (checking, _) = frame(
        &look,
        UiState::Checking {
            progress: Progress::Working,
        },
        3,
        false,
        Some(&mut text),
    );
    assert_eq!(px(&checking, x, y), rgb(look.dim));
}

#[test]
fn one_dot_per_character_never_more_than_fit() {
    let look = Look::default();
    let count_dots = |scene: &[u8], card: &layout::Card| {
        let y = card.field.y + card.field.h / 2;
        let mut dots = 0;
        let mut inside = false;
        for x in card.field.x..card.field.right() {
            let on = px(scene, x, y) == rgb(look.foreground);
            if on && !inside {
                dots += 1;
            }
            inside = on;
        }
        dots
    };
    for typed in [1, 5, 12] {
        let (scene, card) = frame(&look, UiState::Typing, typed, false, None);
        assert_eq!(count_dots(&scene, &card), typed);
    }
    let (scene, card) = frame(&look, UiState::Typing, 10_000, true, None);
    let fits = ((card.field.w - 2 * card.pad) / card.dot_step) as usize;
    assert!(count_dots(&scene, &card) <= fits);
}

#[test]
fn painting_without_a_font_still_draws_the_field() {
    let look = Look::default();
    let (scene, card) = frame(&look, UiState::Typing, 4, true, None);
    assert_eq!(
        px(&scene, card.field.x + card.field.w / 2, card.field.y - 1),
        rgb(look.accent)
    );
}

#[test]
fn a_keystroke_repaint_allocates_nothing_after_warm_up() {
    let look = Look::default();
    let mut text = test_text();
    let (w, h) = (1920u32, 1080u32);
    let l = layout::layout(w, h, 1, Side::Left, true);
    let card = l.card.unwrap();
    let mut scene = vec![0u8; (w * h * 4) as usize];
    let mut under = vec![0u8; (card.rect.w * card.rect.h * 4) as usize];
    capture(&scene, w, &mut under, card.rect);
    let inks = Inks::new(&look, look.background, true);
    let mut clock = crate::clock::ClockText::default();
    clock.update(1_796_134_050, &scoot_rt::tz::tzif::Tz::utc());
    let paint = |typed: usize, scene: &mut Vec<u8>, text: &mut Text| {
        restore(scene, w, &under, card.rect, card.rect);
        let mut canvas = Canvas::new(scene, w, h).unwrap();
        let c = CardContent {
            typed,
            caps_lock: true,
            layout: Some("US"),
            ..content(UiState::Typing)
        };
        paint_card(&mut canvas, Some(text), &look, &card, &c, inks);
        paint_clock(&mut canvas, Some(text), &look, &l, &clock, inks);
    };
    // Warm the glyph cache with every glyph the frames draw.
    for typed in 0..3 {
        paint(typed, &mut scene, &mut text);
    }
    let ((), count) = scootbg_mem::count_allocations(|| {
        for typed in 3..20 {
            paint(typed, &mut scene, &mut text);
        }
    });
    assert_eq!(count, 0, "a keystroke frame allocated");
}

const LONG_NOTE: &str = "The account is locked due to 3 failed logins. (10 minutes left to unlock) \
     and then a great deal more text that a chatty PAM module might add, \
     Supercalifragilisticexpialidociousandthensomeuntilitcannotfit";
const LONG_NAME: &str = "Maximiliana Wilhelmina Theodora von Hohenzollern-Sigmaringen der Dritte";

fn card_scene(
    message: Option<&str>,
    name: &'static str,
    text: &mut Text,
) -> (Vec<u8>, layout::Card) {
    let look = Look::default();
    let (w, h) = (1920u32, 1080u32);
    let card = layout::layout(w, h, 1, Side::Left, true).card.unwrap();
    let mut scene = vec![0u8; (w * h * 4) as usize];
    let mut canvas = Canvas::new(&mut scene, w, h).unwrap();
    let c = CardContent {
        name,
        message,
        ..content(UiState::Failed { failures: 1 })
    };
    paint_card(
        &mut canvas,
        Some(text),
        &look,
        &card,
        &c,
        Inks::new(&look, look.background, true),
    );
    (scene, card)
}

/// Every pixel painted outside `rect`.
fn outside(scene: &[u8], rect: Rect) -> usize {
    let mut count = 0;
    for y in 0..1080u32 {
        for x in 0..1920u32 {
            let inside = x >= rect.x && x < rect.right() && y >= rect.y && y < rect.bottom();
            let at = ((y * 1920 + x) * 4) as usize;
            if !inside && scene[at..at + 3] != [0, 0, 0] {
                count += 1;
            }
        }
    }
    count
}

#[test]
fn a_long_note_and_a_long_name_stay_inside_the_card() {
    let path = std::path::Path::new("/usr/share/fonts/opentype/inter/Inter-Regular.otf");
    let mut text = if path.is_file() {
        scootui::font::text(Some(path), &[]).unwrap()
    } else {
        test_text()
    };
    let (scene, card) = card_scene(Some(LONG_NOTE), LONG_NAME, &mut text);
    assert_eq!(outside(&scene, card.rect), 0, "pixels outside the card");
    // The message stays in its two lines, the name in its one.
    let below = Rect {
        y: card.message.rect.bottom(),
        h: card
            .rect
            .bottom()
            .saturating_sub(card.message.rect.bottom()),
        ..card.rect
    };
    let painted_below = (below.y..below.bottom())
        .flat_map(|y| (below.x..below.right()).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let at = ((y * 1920 + x) * 4) as usize;
            scene[at..at + 3] != [0, 0, 0]
        })
        .count();
    assert_eq!(painted_below, 0, "the message ran past its second line");
}

#[test]
fn a_shorter_message_after_a_long_one_leaves_nothing_behind() {
    let mut text = test_text();
    let (w, h) = (1920u32, 1080u32);
    let look = Look::default();
    let card = layout::layout(w, h, 1, Side::Left, true).card.unwrap();
    let inks = Inks::new(&look, look.background, true);
    let paint = |scene: &mut Vec<u8>, message: &str, text: &mut Text| {
        let mut canvas = Canvas::new(scene, w, h).unwrap();
        let c = CardContent {
            message: Some(message),
            ..content(UiState::Failed { failures: 1 })
        };
        paint_card(&mut canvas, Some(text), &look, &card, &c, inks);
    };
    // The repaint path: restore the card's region from the pristine
    // strip, paint again.
    let blank = vec![0u8; (w * h * 4) as usize];
    let mut under = vec![0u8; (card.rect.w * card.rect.h * 4) as usize];
    capture(&blank, w, &mut under, card.rect);
    let mut scene = blank.clone();
    paint(&mut scene, LONG_NOTE, &mut text);
    restore(&mut scene, w, &under, card.rect, card.rect);
    paint(&mut scene, "Short.", &mut text);
    let mut fresh = blank;
    paint(&mut fresh, "Short.", &mut text);
    assert!(scene == fresh, "the long message left pixels behind");
}

#[test]
fn wrapping_breaks_at_spaces_then_inside_long_words() {
    let text = test_text();
    let em = 14.0;
    let room = text.advance(' ', em) * 10.0;
    assert_eq!(wrap_point(&text, "short", em, Face::BODY, room), None);
    let (end, next) = wrap_point(&text, "aaaa bbbb cccc", em, Face::BODY, room).unwrap();
    assert_eq!((end, next), (9, 10));
    let (end, next) = wrap_point(&text, &"x".repeat(40), em, Face::BODY, room).unwrap();
    assert_eq!(end, next);
    assert!(end > 0 && end < 40);
    // A combining mark stays with its base.
    let accented = "e\u{0301}".repeat(30);
    let (end, _) = wrap_point(&text, &accented, em, Face::BODY, room).unwrap();
    assert!(accented.is_char_boundary(end));
    assert_ne!(accented[end..].chars().next(), Some('\u{0301}'));
}

#[test]
fn initials_take_two_words() {
    let mut buf = [0u8; 8];
    assert_eq!(initials("ada lovelace byron", &mut buf), "AL");
    assert_eq!(initials("root", &mut buf), "R");
    assert_eq!(initials("", &mut buf), "");
    assert_eq!(initials("élan ünder", &mut buf), "ÉÜ");
}

#[test]
fn the_time_draws_in_the_display_face_and_the_layout_measures_it() {
    let look = Look::default();
    let (w, h) = (1920u32, 1080u32);
    let l = layout::layout(w, h, 1, Side::Left, true);
    let inks = Inks::new(&look, look.background, true);
    let mut clock = crate::clock::ClockText::default();
    clock.update(1_796_134_050, &scoot_rt::tz::tzif::Tz::utc());
    // A display face whose digits differ in width from the text face's.
    let path =
        std::env::temp_dir().join(format!("scootlock-view-display-{}.ttf", std::process::id()));
    std::fs::write(&path, scootui::testfont::build_proportional()).unwrap();
    let display = scootui::font::load(&path).unwrap().face;
    let _ = std::fs::remove_file(&path);
    let draw = |mut text: Text| {
        let mut scene = vec![0u8; (w * h * 4) as usize];
        let mut canvas = Canvas::new(&mut scene, w, h).unwrap();
        paint_clock(&mut canvas, Some(&mut text), &look, &l, &clock, inks);
        scene
    };
    let plain = draw(test_text());
    let shown = draw(test_text().with_display_face(400, display.clone()));
    let differs = |rect: Rect| {
        (rect.y..rect.bottom())
            .any(|y| (rect.x..rect.right()).any(|x| px(&plain, x, y) != px(&shown, x, y)))
    };
    assert!(differs(l.time.rect), "the time is in the display face");
    assert!(!differs(l.date.rect), "the kicker stays in the text face");
    // The clock's ink is measured in the face that draws it.
    let with = test_text().with_display_face(400, display);
    let run = time_run(l.time.em);
    assert_ne!(
        with.measure_run(None, "00:00", run),
        test_text().measure_run(None, "00:00", run)
    );
}
