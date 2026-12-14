//! The user picker's login line when it is too long for its row: the cut
//! keeps where each flagged login differs from the others and its first
//! escape, and no two flagged rows draw the same line, cut or whole.

use super::field_tests::{afterglow, linen, text};
use super::user_picker::{PickerUser, UserPicker};
use super::user_picker_paint::{UserPickerPainter, UserPickerView};
use crate::color::Color;
use crate::paint::{Canvas, Span};
use crate::surface::auth::AVATAR_SMALL;

const ZWSP: &str = "\u{200b}";
const ESC_ZWSP: &str = "\u{2039}U+200B\u{203a}";

/// Every flagged row's (whole line, cut line).
fn lines(p: &UserPicker) -> Vec<(String, String)> {
    p.users()
        .iter()
        .map(|u| (u.sub().to_owned(), u.sub_cut().to_owned()))
        .collect()
}

/// What each row can draw: its whole line where it fits, else its cut
/// line. No row's either may equal another row's either.
fn assert_never_drawn_alike(p: &UserPicker, case: &str) {
    let drawn: Vec<[&str; 2]> = p
        .users()
        .iter()
        .filter(|u| !u.sub().is_empty())
        .map(|u| [u.sub(), u.sub_cut()])
        .collect();
    for (i, a) in drawn.iter().enumerate() {
        for b in &drawn[i + 1..] {
            for x in a {
                for y in b {
                    assert_ne!(x, y, "{case}: {drawn:?}");
                }
            }
        }
    }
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
    assert_never_drawn_alike(&p, "end");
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
    assert_never_drawn_alike(&p, "escape");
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
            "xxxxxx\u{2026}xxax\u{2026}xx1",
            "xxxxxx\u{2026}xxbx\u{2026}xx1",
            "xxxxxx\u{2026}xxax\u{2026}xx2",
            "xxxxxx\u{2026}xxbx\u{2026}xx2",
        ]
    );
    assert_never_drawn_alike(&p, "middle");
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
}

#[test]
fn a_logins_own_ellipsis_is_revealed_so_no_cut_reads_as_it() {
    // A short login spelling out another's cut line.
    let long = format!("{}1", "x".repeat(130));
    let p = UserPicker::listed([(long.as_str(), "Same"), ("xxxxxx\u{2026}xx1", "Same")]);
    assert_eq!(p.users()[1].sub(), "xxxxxx\u{2039}U+2026\u{203a}xx1");
    assert_never_drawn_alike(&p, "ellipsis");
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

#[test]
fn flagged_rows_never_draw_the_same_login_line() {
    // Groups of up to four long look-alike logins over a tiny alphabet (an
    // invisible, an ellipsis and a wide letter among them), all sharing
    // one name, so every row is flagged and most pairs share long runs.
    // (Past four, a row's four earliest points can all come before where
    // two of them differ.)
    let alphabet = ["x", "y", ZWSP, "\u{2026}", "\u{5b57}", "\u{202e}"];
    let mut rng = Lcg(7);
    for case in 0..2_000 {
        let base: String = (0..rng.next(140)).map(|_| alphabet[rng.next(2)]).collect();
        let n = 2 + rng.next(3);
        let mut logins: Vec<String> = Vec::new();
        while logins.len() < n {
            let mut login = base.clone();
            for _ in 0..rng.next(4) {
                let at = rng.next(login.chars().count() as u64 + 1);
                let i = login.char_indices().nth(at).map_or(login.len(), |(i, _)| i);
                login.insert_str(i, alphabet[rng.next(alphabet.len() as u64)]);
            }
            if !logins.contains(&login) && !login.is_empty() {
                logins.push(login);
            }
        }
        let p = UserPicker::listed(logins.iter().map(|l| (l.as_str(), "Same")));
        assert!(p.users().iter().all(|u| !u.sub_cut().is_empty()), "{case}");
        assert_never_drawn_alike(&p, &format!("case {case}: {logins:?}"));
    }
}

// Drawn: the row and the menu show the cut line where the whole is too
// wide, so the two rows read differently in pixels too.

const W: u32 = 520;
const H: u32 = 400;
const X: u32 = 40;
const Y: u32 = 30;

fn paint(style: super::field::FieldStyle, picker: &UserPicker) -> Vec<u8> {
    let mut painter = UserPickerPainter::new(style, 1.0);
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
