//! The user picker's login line when it is too long for its row: the cut
//! keeps where each flagged login differs from the others and its first
//! escape within a hard width, the drawn lines are fitted before any
//! paint, and when two flagged rows would still draw the same line the
//! picker lists nobody and offers the typed name.

use std::time::{Duration, Instant};

use super::auth_chain::KeyMods;
use super::avatar::AvatarPainter;
use super::field_tests::{afterglow, linen, text};
use super::line::KEY_DOWN;
use super::login_line::{LINE_CHARS, LINE_SIZE, end_cut};
use super::user_picker::{PickerMode, PickerUser, UserPicker};
use super::user_picker_paint::{MENU_GAP, MENU_ROW, UserPickerPainter, UserPickerView};
use crate::color::Color;
use crate::ellipsis::{Cut, cut_run};
use crate::paint::{Canvas, Span};
use crate::surface::ROW_INSET;
use crate::surface::auth::{AVATAR_SMALL, FIELD_WIDTH, USER_NAME_MAX};
use crate::text::{Face, Run};

const ZWSP: &str = "\u{200b}";
const ESC_ZWSP: &str = "\u{2039}U+200B\u{203a}";

/// A line's width with every character one em of the line's size: what
/// the picker fits with before a painter measures it.
fn em(line: &str) -> u32 {
    LINE_SIZE * line.chars().count() as u32
}

fn listed_same<S: AsRef<str>>(logins: &[S]) -> UserPicker {
    UserPicker::listed(logins.iter().map(|l| (l.as_ref(), "Same")))
}

/// Every flagged row's (whole line, cut line).
fn lines(p: &UserPicker) -> Vec<(String, String)> {
    p.users()
        .iter()
        .map(|u| (u.sub().to_owned(), u.sub_cut().to_owned()))
        .collect()
}

/// The picker's promise: listed, every flagged row draws a line of its
/// own that fits the narrowest row by `measure`; else it lists nobody.
fn assert_never_drawn_alike(p: &UserPicker, room: u32, measure: impl Fn(&str) -> u32, case: &str) {
    if p.mode() == PickerMode::Typed {
        assert!(p.users().is_empty(), "{case}");
        assert!(p.chosen_user().is_none(), "{case}");
        return;
    }
    let drawn: Vec<&str> = p
        .users()
        .iter()
        .filter(|u| !u.sub().is_empty())
        .map(PickerUser::line)
        .collect();
    let mut seen = std::collections::HashSet::new();
    for a in &drawn {
        assert!(!a.trim_end_matches('\u{2026}').is_empty(), "{case}: {a:?}");
        assert!(measure(a) <= room, "{case}: {a:?} is wider than {room}");
        assert!(seen.insert(*a), "{case}: {a:?} twice");
    }
}

fn assert_listed_apart(p: &UserPicker, case: &str) {
    assert_eq!(p.mode(), PickerMode::Menu, "{case}");
    assert_never_drawn_alike(p, USER_NAME_MAX, em, case);
}

#[test]
fn two_long_logins_that_differ_only_past_the_cut_draw_different_lines() {
    let a = format!("{}1", "x".repeat(130));
    let b = format!("{}2", "x".repeat(130));
    let p = UserPicker::listed([(a.as_str(), "Same"), (b.as_str(), "Same")]);
    // Too long to draw whole (past the 128-byte line), so the cut line is
    // the line: the head, then the end where the two differ.
    assert_eq!(
        lines(&p),
        [
            (
                "xxxxxx\u{2026}xx1".to_owned(),
                "xxxxxx\u{2026}xx1".to_owned()
            ),
            (
                "xxxxxx\u{2026}xx2".to_owned(),
                "xxxxxx\u{2026}xx2".to_owned()
            ),
        ]
    );
    assert_listed_apart(&p, "end");
    assert_eq!(p.users()[0].line(), "xxxxxx\u{2026}xx1");
}

#[test]
fn a_long_login_and_the_same_with_a_zero_width_space_keep_the_escape_visible() {
    let x = "abcdefghijklmnopqrstuvwxyz0123456789ABCD";
    let spoof = format!("{x}{ZWSP}");
    let p = UserPicker::listed([(x, "Same"), (spoof.as_str(), "Same")]);
    let rows = lines(&p);
    // Short enough to draw whole where the row is wide enough...
    assert_eq!(rows[0].0, x);
    assert_eq!(rows[1].0, format!("{x}{ESC_ZWSP}"));
    // ...and cut, the escape stays: where the two differ.
    assert_eq!(rows[0].1, "abcdef\u{2026}CD");
    assert_eq!(rows[1].1, format!("abcdef\u{2026}CD{ESC_ZWSP}"));
    // 40 characters are wider than the row: each draws its cut.
    assert_eq!(p.users()[0].line(), rows[0].1);
    assert_eq!(p.users()[1].line(), rows[1].1);
    assert_listed_apart(&p, "escape");
}

#[test]
fn a_difference_in_the_middle_of_four_long_logins_stays_visible() {
    // Each differs from one other only in the middle and from another only
    // at the end: a cut around one point alone draws two of them alike.
    let mk = |mid: char, end: char| format!("{}{mid}{}{end}", "x".repeat(50), "x".repeat(49));
    let logins = [mk('a', '1'), mk('b', '1'), mk('a', '2'), mk('b', '2')];
    let p = UserPicker::listed(logins.iter().map(|l| (l.as_str(), "Same")));
    let cuts: Vec<&str> = p.users().iter().map(PickerUser::sub_cut).collect();
    assert_eq!(
        cuts,
        [
            "xxxxxx\u{2026}xxa\u{2026}xx1",
            "xxxxxx\u{2026}xxb\u{2026}xx1",
            "xxxxxx\u{2026}xxa\u{2026}xx2",
            "xxxxxx\u{2026}xxb\u{2026}xx2",
        ]
    );
    assert_listed_apart(&p, "middle");
}

#[test]
fn a_lone_flagged_long_login_keeps_its_first_escape_when_cut() {
    // Flagged by its name alone (it reads as Other…): no other login to
    // differ from, so the cut keeps the first escape.
    let login = format!("{}{ZWSP}{}", "y".repeat(60), "z".repeat(10));
    let p = UserPicker::listed([(login.as_str(), "Other\u{2026}"), ("ada", "Ada")]);
    assert_eq!(
        p.users()[0].sub_cut(),
        format!("yyyyyy\u{2026}yy{ESC_ZWSP}zzz\u{2026}")
    );
    assert_eq!(p.users()[1].sub_cut(), "");
}

#[test]
fn a_login_that_fits_draws_whole_and_an_unflagged_row_draws_none() {
    let p = UserPicker::listed([
        ("sam", "Sam Okafor"),
        ("sokafor", "Sam Okafor"),
        ("ada", "Ada"),
    ]);
    assert_eq!(
        lines(&p),
        [
            ("sam".to_owned(), "sam".to_owned()),
            ("sokafor".to_owned(), "sokafor".to_owned()),
            (String::new(), String::new()),
        ]
    );
    // Short enough for the row: drawn whole.
    assert_eq!(p.users()[1].line(), "sokafor");
    assert_eq!(p.users()[2].line(), "");
}

#[test]
fn a_logins_own_ellipsis_is_revealed_so_no_cut_reads_as_it() {
    // A short login spelling out another's cut line.
    let long = format!("{}1", "x".repeat(130));
    let p = UserPicker::listed([(long.as_str(), "Same"), ("xxxxxx\u{2026}xx1", "Same")]);
    assert_eq!(p.users()[1].sub(), "xxxxxx\u{2039}U+2026\u{203a}xx1");
    assert_listed_apart(&p, "ellipsis");
}

#[test]
fn a_long_name_is_checked_against_logins_in_full() {
    let long = "a".repeat(200);
    let p = UserPicker::listed([(long.as_str(), "Root"), ("mallory", long.as_str())]);
    assert!(!p.users()[0].sub().is_empty(), "the long login's row");
    assert_eq!(p.users()[1].sub(), "mallory");
}

/// A small deterministic generator: no dependency, same run every time.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self, n: u64) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) % n) as usize
    }
}

/// A group of `n` distinct look-alike logins: one base over `alphabet`
/// (picking from its first `base_from` letters), each with a few letters
/// inserted.
fn look_alikes(rng: &mut Lcg, alphabet: &[&str], base_from: usize, n: usize) -> Vec<String> {
    let base: String = (0..rng.next(140))
        .map(|_| alphabet[rng.next(base_from as u64)])
        .collect();
    let mut logins: Vec<String> = Vec::new();
    while logins.len() < n {
        let mut login = base.clone();
        for _ in 0..1 + rng.next(4) {
            let at = rng.next(login.chars().count() as u64 + 1);
            let i = login.char_indices().nth(at).map_or(login.len(), |(i, _)| i);
            login.insert_str(i, alphabet[rng.next(alphabet.len() as u64)]);
        }
        if !logins.contains(&login) {
            logins.push(login);
        }
    }
    logins
}

#[test]
fn flagged_rows_never_draw_the_same_login_line() {
    // Groups of 2 to 10 long look-alike logins over tiny alphabets, every
    // row flagged (one name) and most pairs sharing long runs. The
    // escape-heavy ones (each escape is ten characters drawn) are where a
    // row can run out of room before where it differs: there the picker
    // must fall back to typed, never list two rows alike.
    let alphabets: [&[&str]; 3] = [
        &["x", "y", ZWSP, "\u{2026}", "\u{5b57}", "\u{202e}"],
        &[ZWSP, "\u{200c}", "\u{200d}", "\u{2060}", "x"],
        &["\u{202e}", "\u{2026}", "\u{feff}", "\u{10ffff}", "a"],
    ];
    let mut rng = Lcg(7);
    let (mut listed, mut typed) = (0, 0);
    for case in 0..3_000 {
        let alphabet = alphabets[case % alphabets.len()];
        let n = 2 + rng.next(9);
        let logins = look_alikes(&mut rng, alphabet, 2, n);
        let p = listed_same(&logins);
        let name = format!("case {case}: {logins:?}");
        for u in p.users() {
            assert!(u.sub_cut().chars().count() <= LINE_CHARS, "{name}");
        }
        assert_never_drawn_alike(&p, USER_NAME_MAX, em, &name);
        match p.mode() {
            PickerMode::Menu => listed += 1,
            PickerMode::Typed => typed += 1,
        }
    }
    // Both outcomes are exercised.
    assert!(
        listed > 100 && typed > 100,
        "{listed} listed, {typed} typed"
    );
}

#[test]
fn two_look_alikes_with_nothing_revealed_are_always_listed_apart() {
    // Two rows: each keeps its one point, where they differ, so the
    // fallback is only for many rows or escapes.
    let alphabet = ["x", "y", "\u{5b57}"];
    let mut rng = Lcg(11);
    for case in 0..2_000 {
        let logins = look_alikes(&mut rng, &alphabet, 2, 2);
        let p = listed_same(&logins);
        assert_listed_apart(&p, &format!("case {case}: {logins:?}"));
    }
}

#[test]
fn rows_that_run_out_of_room_before_they_differ_fall_back_to_typed() {
    // Each of five differs from the plain one at its own place, ten apart:
    // the later ones keep the first three places, run out of room, and
    // would draw alike.
    let mut logins = vec!["a".repeat(70)];
    for i in 1..=5 {
        let mut login = "a".repeat(70);
        login.replace_range(10 * i..10 * i + 1, "b");
        logins.push(login);
    }
    let mut p = listed_same(&logins);
    assert_eq!(p.mode(), PickerMode::Typed);
    assert!(p.lines_alike());
    assert!(p.users().is_empty());
    assert!(!p.open(), "a typed picker has no menu");
    // A row wide enough for every whole line lists them again.
    p.fit_login_lines(10_000, em);
    assert_eq!(p.mode(), PickerMode::Menu);
    assert!(!p.lines_alike());
    assert_never_drawn_alike(&p, 10_000, em, "wide");
}

#[test]
fn escape_heavy_rows_whose_lines_overflow_fall_back_to_typed() {
    // Four logins of zero-width characters that differ in their last two:
    // each escape is eight characters drawn, so after the first escape
    // and the first difference no line has room for the second.
    let marks = [ZWSP, "\u{200c}"];
    let logins: Vec<String> = marks
        .iter()
        .flat_map(|a| {
            marks
                .iter()
                .map(move |b| format!("{}{a}{b}", ZWSP.repeat(8)))
        })
        .collect();
    let p = listed_same(&logins);
    assert_eq!(p.mode(), PickerMode::Typed);
    assert!(p.lines_alike());
}

#[test]
fn a_row_too_narrow_to_tell_lines_apart_falls_back_to_typed() {
    let mut p = listed_same(&["adam", "adah"]);
    assert_eq!(p.mode(), PickerMode::Menu);
    p.pick(1);
    // Two characters' room: both draw "a…".
    p.fit_login_lines(2 * LINE_SIZE, em);
    assert_eq!(p.mode(), PickerMode::Typed);
    assert!(p.chosen_user().is_none());
    assert!(p.identity().is_none(), "nothing typed yet");
    // Back to the row's room: listed, still on the second.
    p.fit_login_lines(USER_NAME_MAX, em);
    assert_eq!(p.mode(), PickerMode::Menu);
    assert_eq!(p.chosen_user().map(PickerUser::login), Some("adah"));
}

#[test]
fn the_end_cut_never_splits_an_escape() {
    let mut chars = |l: &str| l.chars().count() as u32;
    let line = format!("ab{ESC_ZWSP}cd");
    assert_eq!(end_cut(&line, 12, &mut chars), line);
    for room in 3..11 {
        assert_eq!(end_cut(&line, room, &mut chars), "ab\u{2026}", "{room}");
    }
    assert_eq!(
        end_cut(&line, 11, &mut chars),
        format!("ab{ESC_ZWSP}\u{2026}")
    );
    // A cut line's own `…` is not doubled.
    assert_eq!(end_cut("abc\u{2026}xyz", 5, &mut chars), "abc\u{2026}");
    assert_eq!(end_cut(&line, 1, &mut chars), "\u{2026}");
    assert_eq!(end_cut(&line, 0, &mut chars), "");
}

#[test]
fn many_flagged_rows_take_linear_time() {
    // Look-alikes, twice: one long shared run, and a comb whose
    // differences fall everywhere. Sixteen times the rows takes about
    // sixteen times as long in a linear pass and 256 in a quadratic one,
    // at any opt-level, where a fixed limit holds only for the build it was
    // tuned on. The bound is three times linear. The two sizes are timed
    // in turn, up to three rounds, and the fastest of each compared after
    // every round: a load that comes and goes slows both alike, and one
    // round under the bound passes. The floor absorbs the scheduler.
    fn shared(n: usize) -> Vec<String> {
        (0..n)
            .map(|i| format!("{}{i:05}", "x".repeat(100)))
            .collect()
    }
    fn comb(n: usize) -> Vec<String> {
        (0..n)
            .map(|i| format!("{}b{i}", "a".repeat(i % 400)))
            .collect()
    }
    type Logins = fn(usize) -> Vec<String>;
    let lists: [(&str, Logins); 2] = [("shared", shared), ("comb", comb)];
    for (name, list) in lists {
        let time = |n: usize| {
            let logins = list(n);
            let start = Instant::now();
            let p = listed_same(&logins);
            let took = start.elapsed();
            assert_never_drawn_alike(&p, USER_NAME_MAX, em, name);
            took
        };
        let (mut small, mut big) = (time(1_000), time(16_000));
        let mut rounds = vec![(small, big)];
        while rounds.len() < 3 && big >= small * 48 + Duration::from_millis(20) {
            let round = (time(1_000), time(16_000));
            small = small.min(round.0);
            big = big.min(round.1);
            rounds.push(round);
        }
        assert!(
            big < small * 48 + Duration::from_millis(20),
            "{name}: (1000 rows, 16000 rows) took {rounds:?}"
        );
    }
}

// Drawn: the row and the menu show the fitted line, so look-alike rows
// read differently in pixels too.

const W: u32 = 520;
const H: u32 = 400;
const X: u32 = 40;
const Y: u32 = 30;

fn paint(style: super::field::FieldStyle, picker: &UserPicker) -> Vec<u8> {
    let mut painter = UserPickerPainter::new(style, 1.0);
    let mut picker = picker.clone();
    picker.prepare_login_lines(&painter, &text());
    let picker = &picker;
    let mut pixels = vec![0u8; (W * H * 4) as usize];
    let mut canvas = Canvas::new(&mut pixels, W, H).unwrap();
    let ink = Color {
        r: 40,
        g: 60,
        b: 80,
    };
    canvas.fill_rect(Span { x: 0, width: W }, 0, H, ink);
    painter.paint(
        &mut canvas,
        &mut text(),
        picker,
        &UserPickerView::default(),
        X,
        Y,
    );
    pixels
}

/// The closed row's login band: under the title, right of the avatar.
fn login_band(pixels: &[u8]) -> Vec<u8> {
    (Y + 26..Y + AVATAR_SMALL)
        .flat_map(|y| {
            let start = ((y * W + X + AVATAR_SMALL) * 4) as usize;
            pixels[start..start + (300 * 4)].to_vec()
        })
        .collect()
}

#[test]
fn the_closed_row_draws_two_long_look_alike_logins_differently() {
    let a = format!("{}1", "x".repeat(130));
    let b = format!("{}2", "x".repeat(130));
    let spoof = format!("{}{ZWSP}", "abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGH");
    let pairs = [
        UserPicker::listed([(a.as_str(), "Same"), (b.as_str(), "Same")]),
        UserPicker::listed([
            (&spoof[..spoof.len() - 3], "Same"),
            (spoof.as_str(), "Same"),
        ]),
    ];
    for style in [afterglow(), linen()] {
        for picker in &pairs {
            let mut first = picker.clone();
            first.pick(0);
            let mut second = picker.clone();
            second.pick(1);
            assert_ne!(
                login_band(&paint(style, &first)),
                login_band(&paint(style, &second)),
                "{:?}",
                lines(picker)
            );
        }
    }
}

/// Menu row `k`'s login band: the lower half of the row, right of its
/// avatar.
fn menu_login_band(pixels: &[u8], k: u32) -> Vec<u8> {
    let left = X + ROW_INSET + 10 + 32 + 12;
    let top = Y + AVATAR_SMALL + MENU_GAP + ROW_INSET + k * MENU_ROW + MENU_ROW / 2;
    (top..top + MENU_ROW / 2)
        .flat_map(|y| {
            let start = ((y * W + left) * 4) as usize;
            pixels[start..start + (200 * 4)].to_vec()
        })
        .collect()
}

#[test]
fn the_open_menu_draws_long_look_alike_logins_differently() {
    let a = format!("{}1", "x".repeat(130));
    let b = format!("{}2", "x".repeat(130));
    let mut p = UserPicker::listed([(a.as_str(), "Same"), (b.as_str(), "Same"), ("cy", "Cy")]);
    p.pick(2);
    p.key(KEY_DOWN, KeyMods::default(), "");
    assert!(p.is_open());
    for style in [afterglow(), linen()] {
        let pixels = paint(style, &p);
        let (first, second) = (menu_login_band(&pixels, 0), menu_login_band(&pixels, 1));
        assert!(
            first.chunks(4).any(|px| px != &first[..4]),
            "row 0 draws a line"
        );
        assert_ne!(first, second);
    }
}

#[test]
fn prepared_lines_fit_the_narrowest_row_in_the_font() {
    let painter = UserPickerPainter::new(afterglow(), 1.0);
    let text = text();
    let run = Run::new(LINE_SIZE as f32).with_face(Face::weight(400));
    let wide = "W".repeat(60);
    let logins = [
        format!("{wide}1"),
        format!("{wide}2"),
        "sam".to_owned(),
        "s\u{200b}am".to_owned(),
    ];
    let mut p = listed_same(&logins);
    p.prepare_login_lines(&painter, &text);
    let room = USER_NAME_MAX;
    assert_never_drawn_alike(&p, room, |l| text.measure_run(None, l, run), "font");
    assert_eq!(p.mode(), PickerMode::Menu);
    // A short login draws whole; a long one its cut.
    assert_eq!(p.users()[2].line(), "sam");
    assert_eq!(p.users()[0].line(), p.users()[0].sub_cut());
}

/// The chosen menu row's text room at `scale`, placed term by term as the
/// paint places it: the list less the row's pads, the avatar, its gap,
/// and the check and its gap.
fn chosen_menu_room(scale: f32) -> u32 {
    let px = |n: u32| (n as f32 * scale).round() as u32;
    let avatar = AvatarPainter::new(afterglow(), 32, scale).diameter();
    let list = px(FIELD_WIDTH) - 2 * px(ROW_INSET);
    list - 2 * px(10) - avatar - px(12) - px(16) - px(12)
}

#[test]
fn every_fitted_line_draws_whole_on_the_chosen_menu_row_at_fractional_scales() {
    // At 1.25x and the like the chosen menu row, rounded term by term, is
    // a pixel or two narrower than the closed row: a line fitted to the
    // closed row alone is cut again there, losing where it differs.
    let text = text();
    // Pairs whose whole lines step through the widths near the row's,
    // some with an escape (a revealed `…`) before where they differ, at
    // every scale from 1x to 3x in twentieths.
    let mut sets: Vec<[String; 2]> = Vec::new();
    for fill in ["x", "i"] {
        for step in ["", "\u{2026}"] {
            for k in 15..45 {
                for j in 0..2 {
                    let base = format!("{}{}", fill.repeat(k), step.repeat(j));
                    sets.push([format!("{base}1"), format!("{base}2")]);
                }
            }
        }
    }
    let mut in_gap = 0;
    for scale in (20..=60).map(|n| n as f32 * 0.05) {
        let painter = UserPickerPainter::new(afterglow(), scale);
        let run = Run::new((LINE_SIZE as f32 * scale).round()).with_face(Face::weight(400));
        let room = chosen_menu_room(scale);
        let closed = (USER_NAME_MAX as f32 * scale).round() as u32;
        for logins in &sets {
            let mut p = UserPicker::listed(logins.iter().map(|l| (l.as_str(), "Build runner")));
            p.prepare_login_lines(&painter, &text);
            assert_eq!(p.mode(), PickerMode::Menu, "{scale}x: {logins:?}");
            for u in p.users() {
                let whole = text.measure_run(None, u.sub(), run);
                if whole > room && whole <= closed {
                    in_gap += 1;
                }
                let mut buf = [0u8; crate::class::MAX_TEXT];
                let drawn = match cut_run(&text, u.line(), run, room, &mut buf) {
                    Cut::Fits => u.line(),
                    Cut::Blank => "",
                    Cut::Shown(cut) => cut,
                };
                assert_eq!(drawn, u.line(), "{scale}x: {logins:?}");
            }
        }
    }
    // Some lines fall in the gap between the two rooms, where a fit to
    // the closed row alone would draw whole there but cut here.
    assert!(in_gap > 0);
}

#[test]
fn the_same_login_listed_twice_is_one_row_not_a_fallback() {
    // NSS can return a user from /etc/passwd and from LDAP alike.
    let p = UserPicker::listed([("jdoe", "Jane Doe"), ("jdoe", "Jane Doe"), ("ada", "Ada")]);
    assert_eq!(p.mode(), PickerMode::Menu);
    let rows: Vec<(&str, &str)> = p.users().iter().map(|u| (u.login(), u.sub())).collect();
    assert_eq!(rows, [("jdoe", ""), ("ada", "")]);
    // The first wins, whatever the repeat's name.
    let p = UserPicker::listed([("jdoe", "Jane Doe"), ("jdoe", "Mallory")]);
    assert_eq!(p.users().len(), 1);
    assert_eq!(p.users()[0].title(), "Jane Doe");
}

#[test]
fn a_refit_never_swaps_a_typed_name_for_a_listed_user() {
    let mut logins = vec!["a".repeat(70)];
    for i in 1..=5 {
        let mut login = "a".repeat(70);
        login.replace_range(10 * i..10 * i + 1, "b");
        logins.push(login);
    }
    let mut p = listed_same(&logins);
    assert_eq!(p.mode(), PickerMode::Typed);
    // Held back, the picker reads as "Other…": nothing listed to count.
    assert_eq!((p.entries(), p.chosen()), (1, 0));
    p.key(0x61, KeyMods::default(), "a");
    assert_eq!(p.identity(), Some("a"));
    // A refit that could list them leaves the typed name be.
    p.fit_login_lines(10_000, em);
    assert_eq!(p.mode(), PickerMode::Typed);
    assert_eq!(p.identity(), Some("a"));
    // A new list decides afresh.
    p.set_users([("ada", "Ada")]);
    assert_eq!(p.mode(), PickerMode::Menu);
}
