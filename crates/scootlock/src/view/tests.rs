use scootui::bound_text::LOCK_MESSAGE;
use scootui::entry::{
    Avatar, FAILED, LOCKOUT_OVER, MessageKind, MessageLine, PasswordEntry, STILL_CHECKING,
    UNLOCKING,
};
use scootui::paint::Canvas;
use scootui::text::Text;

use super::*;
use crate::auth::policy::{Progress, UiState};
use crate::layout::{self, Rect, Side};
use crate::look::Look;

/// Restore `rect` from `under` (the pristine backdrop of `under_rect`)
/// into `scene` (`width` px wide): a full-frame
/// repaint. The locker restores a band from its frame (`band::restore`).
fn restore(scene: &mut [u8], width: u32, under: &[u8], under_rect: Rect, rect: Rect) {
    let rect = intersect(rect, under_rect);
    if rect.is_empty() {
        return;
    }
    let stride = width as usize * 4;
    let under_stride = under_rect.w as usize * 4;
    let run = rect.w as usize * 4;
    for y in rect.y..rect.bottom() {
        let dst = y as usize * stride + rect.x as usize * 4;
        let src = (y - under_rect.y) as usize * under_stride + (rect.x - under_rect.x) as usize * 4;
        if let (Some(d), Some(s)) = (scene.get_mut(dst..dst + run), under.get(src..src + run)) {
            d.copy_from_slice(s);
        }
    }
}

/// Copy `under_rect` of `scene` into `under`: the pristine backdrop,
/// taken before anything is painted over it.
fn capture(scene: &[u8], width: u32, under: &mut [u8], under_rect: Rect) {
    let stride = width as usize * 4;
    let run = under_rect.w as usize * 4;
    for row in 0..under_rect.h as usize {
        let src = (under_rect.y as usize + row) * stride + under_rect.x as usize * 4;
        let dst = row * run;
        if let (Some(s), Some(d)) = (scene.get(src..src + run), under.get_mut(dst..dst + run)) {
            d.copy_from_slice(s);
        }
    }
}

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

const WORKING: UiState = UiState::Checking {
    progress: Progress::Working,
};

/// What the row's line says for `row`, once its fade has landed.
fn said(row: Row<'_>) -> Option<String> {
    let mut line = MessageLine::new(LOCK_MESSAGE);
    show_row(&mut line, 0, row);
    line.observe(1);
    line.text().map(str::to_owned)
}

#[test]
fn every_state_says_the_kits_line() {
    let hint = Row::Line(MessageKind::Hint, REST_HINT);
    assert_eq!(row_for(UiState::Idle, false, None), hint);
    assert_eq!(row_for(UiState::Typing, false, None), Row::Empty);
    assert_eq!(row_for(UiState::Disabled, false, None), Row::Empty);
    assert_eq!(
        row_for(
            UiState::Checking {
                progress: Progress::Quiet
            },
            false,
            None
        ),
        Row::Empty,
        "a quick check flashes nothing"
    );
    assert_eq!(
        row_for(WORKING, false, None),
        Row::Line(MessageKind::Info, UNLOCKING)
    );
    // A module speaking while it works ("place your finger") is shown.
    assert_eq!(
        row_for(WORKING, false, Some("Place your finger")),
        Row::Line(MessageKind::Info, "Place your finger")
    );
    assert_eq!(
        row_for(
            UiState::Checking {
                progress: Progress::Slow
            },
            false,
            Some("Place your finger")
        ),
        Row::Line(MessageKind::Info, STILL_CHECKING)
    );
    assert_eq!(
        row_for(UiState::Failed { failures: 1 }, false, None),
        Row::Line(MessageKind::Error, FAILED)
    );
    assert_eq!(
        row_for(
            UiState::Failed { failures: 0 },
            false,
            Some("PAM cannot start")
        ),
        Row::Line(MessageKind::Error, "PAM cannot start")
    );
    assert_eq!(
        said(row_for(
            UiState::Lockout {
                seconds: 8,
                failures: 3
            },
            false,
            None
        ))
        .as_deref(),
        Some("Too many attempts. Try again in 8 seconds.")
    );
    assert_eq!(
        said(row_for(
            UiState::Lockout {
                seconds: 90,
                failures: 9
            },
            false,
            None
        ))
        .as_deref(),
        Some("Too many attempts. Try again in 2 minutes.")
    );
    // pam_faillock's own words win for the lock's (known) account.
    let faillock = "Account temporarily locked (10 minutes left to unlock)";
    assert_eq!(
        said(row_for(
            UiState::Lockout {
                seconds: 8,
                failures: 3
            },
            false,
            Some(faillock)
        ))
        .as_deref(),
        Some(faillock)
    );
}

#[test]
fn a_finished_lockout_says_you_can_try_again_now() {
    assert_eq!(LOCKOUT_OVER, "You can try again now.");
    for state in [UiState::Idle, UiState::Typing] {
        assert_eq!(
            row_for(state, true, None),
            Row::Line(MessageKind::Info, LOCKOUT_OVER)
        );
        assert_eq!(
            said(row_for(state, true, None)).as_deref(),
            Some(LOCKOUT_OVER)
        );
    }
    // A new attempt's own lines still take over.
    assert_eq!(
        row_for(WORKING, true, None),
        Row::Line(MessageKind::Info, UNLOCKING)
    );
}

#[test]
fn no_line_ever_carries_a_count_of_attempts_or_the_secret() {
    let line = said(row_for(UiState::Failed { failures: 7 }, false, None)).unwrap();
    assert!(!line.contains('7'));
}

#[test]
fn a_long_message_is_bounded_on_a_character_boundary() {
    let long: String = "é".repeat(500);
    let line = said(Row::Line(MessageKind::Error, &long)).unwrap();
    assert!(line.chars().count() <= 120);
    assert!(line.ends_with('…'));
    assert!(line.chars().all(|ch| ch == 'é' || ch == '…'));
}

#[test]
fn the_kicker_is_full_foreground_and_nothing_draws_bold() {
    let look = Look::default();
    let inks = Inks::new(&look, look.background, true);
    assert_eq!(inks.kicker, look.foreground);
    // The colon stays translucent.
    assert_ne!(inks.colon, look.foreground);
    assert_eq!(WEIGHTS, [450, 500, 600]);
    assert!(!WEIGHTS.contains(&scootui::text::face::BOLD));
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

/// One card on a 1920x1080 output, painted fresh: the field holds
/// `typed` characters (`disabled` while a check runs).
#[allow(clippy::too_many_arguments)]
fn frame(
    look: &Look,
    state: UiState,
    typed: usize,
    disabled: bool,
    caps: bool,
    row: Row<'_>,
    name: &str,
    text: Option<&mut Text>,
) -> (Vec<u8>, layout::Card) {
    let (w, h) = (1920u32, 1080u32);
    let l = layout::layout(w, h, 1, Side::Left, true);
    let card = l.card.unwrap();
    let mut scene = vec![0u8; (w * h * 4) as usize];
    let mut canvas = Canvas::new(&mut scene, w, h).unwrap();
    let mut store = [0u8; 256];
    let mut entry = PasswordEntry::new(&mut store[..]);
    entry.insert_text(&"x".repeat(typed.min(256)));
    entry.set_disabled(disabled);
    let mut line = MessageLine::new(LOCK_MESSAGE);
    show_row(&mut line, 0, row);
    line.observe(1);
    let c = CardContent {
        name,
        entry: &entry,
        field: field_view(state, caps, Some("US")),
        message: &line,
    };
    let kit = Kit::new(look, true, 1, &card);
    let avatar = Avatar::new("alex", name);
    paint_card(&mut canvas, text, look, &card, &c, &kit, &avatar);
    (scene, card)
}

fn px(scene: &[u8], x: u32, y: u32) -> [u8; 3] {
    let at = ((y * 1920 + x) * 4) as usize;
    [scene[at + 2], scene[at + 1], scene[at]]
}

fn rgb(c: scootui::color::Color) -> [u8; 3] {
    [c.r, c.g, c.b]
}

/// The kit's ring: 2 px wide, 2 px outside the field, which lifts 4 px
/// when active. Its middle row, halfway along.
fn ring_probe(card: &layout::Card) -> (u32, u32) {
    (card.field.x + card.field.w / 2, card.field.y - 4 - 2 - 1)
}

#[test]
fn the_ring_says_the_state() {
    let look = Look::default();
    let mut text = test_text();
    let at = |state, typed, disabled, text: &mut Text| {
        let (scene, card) = frame(
            &look,
            state,
            typed,
            disabled,
            false,
            Row::Empty,
            "A",
            Some(text),
        );
        let (x, y) = ring_probe(&card);
        px(&scene, x, y)
    };
    assert_eq!(at(UiState::Typing, 3, false, &mut text), rgb(look.accent));
    assert_eq!(
        at(UiState::Failed { failures: 1 }, 0, false, &mut text),
        rgb(look.urgent)
    );
    assert_eq!(at(WORKING, 3, true, &mut text), rgb(look.dim));
    let idle = at(UiState::Idle, 0, false, &mut text);
    assert_ne!(idle, rgb(look.accent));
    assert_ne!(idle, rgb(look.urgent));
}

/// The dots the field shows: on each row inside the field, the runs of
/// pixels between the dots' lead and their right edge that are neither
/// the field's fill nor the caret, at most over all rows (so a dimmed
/// dot counts, the lift does not matter, and the chip is never reached).
fn count_dots(scene: &[u8], card: &layout::Card, look: &Look) -> usize {
    let kit = Kit::new(look, true, 1, card);
    let view = FieldView {
        compact: card.compact,
        ..field_view(UiState::Typing, false, Some("US"))
    };
    let g = kit.field.geometry(&view);
    let accent = rgb(look.accent);
    let (from, to) = (card.field.x + g.lead, card.field.x + g.right + g.dot);
    let mut best = 0;
    for y in card.field.y.saturating_sub(8)..card.field.y + g.height {
        let fill = px(scene, card.field.x + g.lead - 3, y);
        let mut dots = 0;
        let mut inside = false;
        for x in from..to {
            let c = px(scene, x, y);
            let on = c != fill && c != accent;
            if on && !inside {
                dots += 1;
            }
            inside = on;
        }
        best = best.max(dots);
    }
    best
}

#[test]
fn the_field_draws_one_dot_per_character_from_the_entry_never_more_than_fit() {
    let look = Look::default();
    let mut text = test_text();
    for typed in [1, 5, 12] {
        let (scene, card) = frame(
            &look,
            UiState::Typing,
            typed,
            false,
            false,
            Row::Empty,
            "A",
            Some(&mut text),
        );
        assert_eq!(count_dots(&scene, &card, &look), typed);
    }
    let (scene, card) = frame(
        &look,
        UiState::Typing,
        200,
        false,
        true,
        Row::Empty,
        "A",
        Some(&mut text),
    );
    let kit = Kit::new(&look, true, 1, &card);
    let view = FieldView {
        compact: card.compact,
        ..field_view(UiState::Typing, true, Some("US"))
    };
    let fit = kit.field.geometry(&view).fit as usize;
    let shown = count_dots(&scene, &card, &look);
    assert!(shown > 0 && shown <= fit, "{shown} dots, {fit} fit");
}

#[test]
fn a_running_check_keeps_the_dots_of_the_held_entry() {
    let look = Look::default();
    let mut text = test_text();
    let (scene, card) = frame(
        &look,
        WORKING,
        6,
        true,
        false,
        Row::Empty,
        "A",
        Some(&mut text),
    );
    assert_eq!(count_dots(&scene, &card, &look), 6);
}

#[test]
fn painting_without_a_font_still_draws_the_field_its_ring_and_dots() {
    let look = Look::default();
    let (scene, card) = frame(
        &look,
        UiState::Typing,
        4,
        false,
        true,
        Row::Empty,
        "A",
        None,
    );
    let (cx, cy) = (
        card.avatar.x + card.avatar.w / 2,
        card.avatar.y + card.avatar.h / 2,
    );
    // The user's own tile, without its initials (they are text).
    assert_eq!(px(&scene, cx, cy), rgb(tile_of(&look, "alex").fill));
    // The ring, 2 px outside the field (settled: no lift).
    let ring = (card.field.x + card.field.w / 2, card.field.y - 3);
    assert_eq!(px(&scene, ring.0, ring.1), rgb(look.accent));
    assert_eq!(count_dots(&scene, &card, &look), 4);
    let (scene, card) = frame(
        &look,
        UiState::Failed { failures: 1 },
        0,
        false,
        false,
        Row::Empty,
        "A",
        None,
    );
    let ring = (card.field.x + card.field.w / 2, card.field.y - 3);
    assert_eq!(px(&scene, ring.0, ring.1), rgb(look.urgent));
    // A failure wipes the field: its middle row is the plain fill.
    let mid = card.field.y + card.field.h / 2;
    let fill = px(&scene, card.field.x + card.field.h / 2, mid);
    let inner = card.field.x + card.field.h / 2..card.field.x + card.field.w / 2;
    assert!(inner.into_iter().all(|x| px(&scene, x, mid) == fill));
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
    let kit = Kit::new(&look, true, 1, &card);
    let mut avatar =
        Avatar::new("ada", "Ada Lovelace").with_picture(solid_picture([255, 0, 0, 255]));
    assert!(avatar.prepare(card.avatar.w));
    let mut clock = crate::clock::ClockText::default();
    clock.update(1_796_134_050, &scoot_rt::tz::tzif::Tz::utc());
    let mut store = [0u8; 64];
    let mut entry = PasswordEntry::new(&mut store[..]);
    let mut line = MessageLine::new(LOCK_MESSAGE);
    let paint = |entry: &PasswordEntry<&mut [u8]>,
                 line: &mut MessageLine,
                 now: u32,
                 scene: &mut Vec<u8>,
                 text: &mut Text| {
        show_row(line, now, row_for(UiState::Typing, false, None));
        line.observe(now);
        restore(scene, w, &under, card.rect, card.rect);
        let mut canvas = Canvas::new(scene, w, h).unwrap();
        let c = CardContent {
            name: "Ada Lovelace",
            entry,
            field: field_view(UiState::Typing, true, Some("US")),
            message: line,
        };
        paint_card(&mut canvas, Some(text), &look, &card, &c, &kit, &avatar);
        paint_clock(&mut canvas, Some(text), &look, &l, &clock, inks);
    };
    // Warm the glyph cache with every glyph the frames draw.
    for now in 0..3 {
        entry.insert_text("x");
        paint(&entry, &mut line, now, &mut scene, &mut text);
    }
    let ((), count) = scootbg_mem::count_allocations(|| {
        for now in 3..20 {
            entry.insert_text("x");
            paint(&entry, &mut line, now, &mut scene, &mut text);
        }
    });
    assert_eq!(count, 0, "a keystroke frame allocated");
}

const LONG_NOTE: &str = "The account is locked due to 3 failed logins. (10 minutes left to unlock) \
     and then a great deal more text that a chatty PAM module might add, \
     Supercalifragilisticexpialidociousandthensomeuntilitcannotfit";
const LONG_NAME: &str = "Maximiliana Wilhelmina Theodora von Hohenzollern-Sigmaringen der Dritte";

fn card_scene(message: &str, name: &str, text: &mut Text) -> (Vec<u8>, layout::Card) {
    let look = Look::default();
    let row = Row::Line(MessageKind::Error, message);
    frame(
        &look,
        UiState::Failed { failures: 1 },
        0,
        false,
        true,
        row,
        name,
        Some(text),
    )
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
    let (scene, card) = card_scene(LONG_NOTE, LONG_NAME, &mut text);
    assert_eq!(outside(&scene, card.rect), 0, "pixels outside the card");
    // The row stays in its band under the field: nothing below it.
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
    assert_eq!(painted_below, 0, "the message ran past its band");
}

#[test]
fn a_shorter_message_after_a_long_one_leaves_nothing_behind() {
    let mut text = test_text();
    let (w, h) = (1920u32, 1080u32);
    let (long, card) = card_scene(LONG_NOTE, "A", &mut text);
    // The repaint path: restore the card's region from the pristine
    // strip, paint again.
    let blank = vec![0u8; (w * h * 4) as usize];
    let mut under = vec![0u8; (card.rect.w * card.rect.h * 4) as usize];
    capture(&blank, w, &mut under, card.rect);
    let mut scene = long;
    restore(&mut scene, w, &under, card.rect, card.rect);
    let (short, _) = card_scene("Short.", "A", &mut text);
    // What the restore left, painted over, must equal a fresh paint:
    // the restored region is blank everywhere the long one drew.
    assert_eq!(outside(&scene, card.rect), 0);
    assert!(
        scene.iter().all(|&b| b == 0),
        "the restore left pixels behind"
    );
    assert_ne!(short, scene);
}

/// The tile `login` gets on `look` (dark).
fn tile_of(look: &Look, login: &str) -> scootui::app_color::Accent {
    scootui::app_color::AvatarPalette::new(true, look.background, look.foreground)
        .of_hue(scoot_look::avatar_color::avatar_hue(login))
}

/// An 8x8 picture of one premultiplied `b, g, r, a` color.
fn solid_picture(bgra: [u8; 4]) -> scootui::entry::AvatarPicture {
    scootui::entry::AvatarPicture::new(&bgra.repeat(64), 8, 8).unwrap()
}

/// The card on a 1920x1080 output with `avatar`, the font given.
fn avatar_scene(avatar: &Avatar, text: Option<&mut Text>) -> (Vec<u8>, layout::Card) {
    let look = Look::default();
    let (w, h) = (1920u32, 1080u32);
    let card = layout::layout(w, h, 1, Side::Left, true).card.unwrap();
    let mut scene = vec![0u8; (w * h * 4) as usize];
    let mut canvas = Canvas::new(&mut scene, w, h).unwrap();
    let mut store = [0u8; 8];
    let entry = PasswordEntry::new(&mut store[..]);
    let line = MessageLine::new(LOCK_MESSAGE);
    let c = CardContent {
        name: "Alex Rivera",
        entry: &entry,
        field: field_view(UiState::Idle, false, None),
        message: &line,
    };
    let kit = Kit::new(&look, true, 1, &card);
    paint_card(&mut canvas, text, &look, &card, &c, &kit, avatar);
    (scene, card)
}

#[test]
fn with_no_picture_the_avatar_is_the_logins_own_tile_not_the_accent() {
    let look = Look::default();
    let mut text = test_text();
    let avatar = Avatar::new("alex", "Alex Rivera");
    let (scene, card) = avatar_scene(&avatar, Some(&mut text));
    // Inside the disc, clear of the hairline and the initials.
    let probe = (card.avatar.x + card.avatar.w / 2, card.avatar.y + 4);
    let tile = tile_of(&look, "alex");
    assert_eq!(px(&scene, probe.0, probe.1), rgb(tile.fill));
    assert_ne!(tile.fill, look.accent);
    // The initials are drawn, in the tile's ink.
    let disc = card.avatar;
    let inked = (disc.y..disc.bottom())
        .flat_map(|y| (disc.x..disc.right()).map(move |x| (x, y)))
        .filter(|&(x, y)| px(&scene, x, y) == rgb(tile.ink))
        .count();
    assert!(inked > 0, "no initials");
    // Another login, another color.
    let other = Avatar::new("grace", "Alex Rivera");
    let (scene, _) = avatar_scene(&other, Some(&mut text));
    assert_eq!(
        px(&scene, probe.0, probe.1),
        rgb(tile_of(&look, "grace").fill)
    );
}

#[test]
fn with_a_picture_the_avatar_shows_it() {
    let mut text = test_text();
    let card = layout::layout(1920, 1080, 1, Side::Left, true)
        .card
        .unwrap();
    let mut avatar =
        Avatar::new("alex", "Alex Rivera").with_picture(solid_picture([255, 0, 0, 255]));
    assert!(avatar.prepare(card.avatar.w));
    let (scene, card) = avatar_scene(&avatar, Some(&mut text));
    let (cx, cy) = (
        card.avatar.x + card.avatar.w / 2,
        card.avatar.y + card.avatar.h / 2,
    );
    assert_eq!(px(&scene, cx, cy), [0, 0, 255], "the picture's blue");
    // Without a font the tile stands in (the painter's picture path needs
    // its text): the screen still shows whose lock it is by color.
    let (scene, _) = avatar_scene(&avatar, None);
    assert_eq!(
        px(&scene, cx, cy),
        rgb(tile_of(&Look::default(), "alex").fill)
    );
}

#[test]
fn the_card_region_holds_the_avatars_shadow() {
    let look = Look::default();
    for (w, h) in [(1920u32, 1080u32), (1080, 1920), (1280, 800), (1024, 1280)] {
        for scale in 1..=8u32 {
            let l = layout::layout(w * scale, h * scale, scale, Side::Left, true);
            let card = l.card.unwrap();
            let kit = Kit::new(&look, true, scale, &card);
            let d = kit.avatar_diameter();
            // The disc fills its box at every scale, past the painter's 4x too.
            assert_eq!(d, card.avatar.w, "{w}x{h}@{scale}");
            let (x, y) = kit.avatar_origin(card.avatar);
            assert_eq!(
                (x - card.avatar.x, y - card.avatar.y),
                ((card.avatar.w - d) / 2, (card.avatar.h - d) / 2),
                "{w}x{h}@{scale}: centred in its box"
            );
            let reach = kit.avatar_damage(card.avatar);
            let r = card.rect;
            assert!(
                reach.x >= r.x
                    && reach.y >= r.y
                    && reach.x + reach.width <= r.right()
                    && reach.y + reach.height <= r.bottom(),
                "{w}x{h}@{scale}: the shadow {reach:?} leaves the card {r:?}"
            );
        }
    }
}

#[test]
fn a_kit_fits_the_card_it_was_built_for_at_every_scale() {
    let look = Look::default();
    for (w, h) in [(1920u32, 1080u32), (1280, 800), (1080, 1920)] {
        for scale in 1..=8u32 {
            let card = layout::layout(w * scale, h * scale, scale, Side::Left, true)
                .card
                .unwrap();
            let kit = Kit::new(&look, true, scale, &card);
            assert!(kit.fits(scale, &card), "{w}x{h}@{scale}");
            assert!(!kit.fits(scale + 1, &card));
        }
    }
}

#[test]
fn a_keystroke_repaint_allocates_nothing_at_any_scale() {
    let look = Look::default();
    let mut text = test_text();
    // A small output keeps the 8x scene near 64 MiB; the card still fits.
    for scale in [1u32, 4, 5, 8] {
        let (w, h) = (640 * scale, 400 * scale);
        let card = layout::layout(w, h, scale, Side::Left, true).card.unwrap();
        let mut scene = vec![0u8; (w * h * 4) as usize];
        // The kit as `output.rs` keeps it: rebuilt only when it no longer fits.
        let mut kit = Some(Kit::new(&look, true, scale, &card));
        let mut avatar =
            Avatar::new("ada", "Ada Lovelace").with_picture(solid_picture([255, 0, 0, 255]));
        let mut store = [0u8; 64];
        let mut entry = PasswordEntry::new(&mut store[..]);
        let mut line = MessageLine::new(LOCK_MESSAGE);
        let mut frame = |entry: &PasswordEntry<&mut [u8]>,
                         line: &mut MessageLine,
                         now: u32,
                         scene: &mut Vec<u8>,
                         text: &mut Text| {
            show_row(line, now, row_for(UiState::Typing, false, None));
            line.observe(now);
            let k = match kit.take() {
                Some(k) if k.fits(scale, &card) => k,
                _ => Kit::new(&look, true, scale, &card),
            };
            avatar.prepare(k.avatar_diameter());
            let mut canvas = Canvas::new(scene, w, h).unwrap();
            let c = CardContent {
                name: "Ada Lovelace",
                entry,
                field: field_view(UiState::Typing, true, Some("US")),
                message: line,
            };
            paint_card(&mut canvas, Some(text), &look, &card, &c, &k, &avatar);
            kit = Some(k);
        };
        for now in 0..3 {
            entry.insert_text("x");
            frame(&entry, &mut line, now, &mut scene, &mut text);
        }
        let ((), count) = scootbg_mem::count_allocations(|| {
            for now in 3..10 {
                entry.insert_text("x");
                frame(&entry, &mut line, now, &mut scene, &mut text);
            }
        });
        assert_eq!(count, 0, "a keystroke frame allocated at {scale}x");
    }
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
    let run = time_run(l.time.em, true);
    assert_ne!(
        with.measure_run(None, "00:00", run),
        test_text().measure_run(None, "00:00", run)
    );
}

#[test]
fn the_time_is_light_on_dark_looks_and_regular_on_light_ones() {
    assert_eq!(time_weight(true), 300);
    assert_eq!(time_weight(false), 400);
    assert_eq!(
        time_face(true),
        scootui::text::Face::weight(300).with_display(true)
    );
    let look = Look::default();
    let (w, h) = (1920u32, 1080u32);
    let l = layout::layout(w, h, 1, Side::Left, true);
    let mut clock = crate::clock::ClockText::default();
    clock.update(1_796_134_050, &scoot_rt::tz::tzif::Tz::utc());
    // Display faces at 300 (proportional digits) and 400 (the text face's
    // own font): only a 300 pick draws the time differently from plain.
    let path =
        std::env::temp_dir().join(format!("scootlock-view-weights-{}.ttf", std::process::id()));
    std::fs::write(&path, scootui::testfont::build_proportional()).unwrap();
    let light = scootui::font::load(&path).unwrap().face;
    let _ = std::fs::remove_file(&path);
    let regular = scootui::font::load(test_font()).unwrap().face;
    let draw = |text: &mut Text, dark: bool| {
        let mut scene = vec![0u8; (w * h * 4) as usize];
        let mut canvas = Canvas::new(&mut scene, w, h).unwrap();
        let inks = Inks::new(&look, look.background, dark);
        paint_clock(&mut canvas, Some(text), &look, &l, &clock, inks);
        scene
    };
    let both = || {
        test_text()
            .with_display_face(300, light.clone())
            .with_display_face(400, regular.clone())
    };
    let differs = |a: &[u8], b: &[u8]| {
        let r = l.time.rect;
        (r.y..r.bottom()).any(|y| (r.x..r.right()).any(|x| px(a, x, y) != px(b, x, y)))
    };
    assert!(
        differs(&draw(&mut both(), true), &draw(&mut test_text(), true)),
        "a dark look's time draws the 300 display face"
    );
    assert!(
        !differs(&draw(&mut both(), false), &draw(&mut test_text(), false)),
        "a light look's time draws the 400 display face"
    );
}
