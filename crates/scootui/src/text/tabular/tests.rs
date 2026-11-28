//! Tabular digits through the seven-segment test font and its
//! proportional-digit twin: widths that hold whatever the digits, ink
//! centered in the widest advance, and the chain's edge cases (a missing
//! digit, digits only a fallback has, a bold face).

use ab_glyph::{FontArc, FontVec};

use super::{Digits, Run};
use crate::color::Color;
use crate::paint::{Canvas, Span};
use crate::testfont;
use crate::text::{Face, Text};

const FG: Color = Color {
    r: 0xff,
    g: 0xff,
    b: 0xff,
};
const EM: f32 = 50.0;
/// One font unit at [`EM`], in pixels: the test fonts have 1000 to the em.
const UNIT: f32 = EM / 1000.0;

fn font(bytes: Vec<u8>) -> FontArc {
    FontArc::new(FontVec::try_from_vec(bytes).unwrap())
}

fn proportional() -> Text {
    Text::new(font(testfont::build_proportional()))
}

fn tabular() -> Run {
    Run::new(EM).with_digits(Digits::Tabular)
}

/// Every minute of a day as a 24-hour clock shows it, `00:00` to `23:59`.
fn minutes() -> impl Iterator<Item = String> {
    (0..24 * 60).map(|m| format!("{:02}:{:02}", m / 60, m % 60))
}

/// The number of times the width changes from one minute to the next.
fn width_changes(text: &Text, run: Run) -> usize {
    let widths: Vec<u32> = minutes().map(|m| text.measure_run(None, &m, run)).collect();
    widths.windows(2).filter(|w| w[0] != w[1]).count()
}

#[test]
fn a_tabular_clock_keeps_its_width_all_day() {
    let text = proportional();
    // Four digits at the widest (`8`, 700 units) and the colon (600).
    let expected = ((4 * 700 + 600) as f32 * UNIT).ceil() as u32;
    for minute in minutes() {
        assert_eq!(
            text.measure_run(None, &minute, tabular()),
            expected,
            "{minute}"
        );
    }
    assert_eq!(width_changes(&text, tabular()), 0);
    // The same clock with the font's own digits moves on most minutes:
    // the case this exists for.
    let moved = width_changes(&text, Run::new(EM));
    assert!(moved > 1000, "proportional moved only {moved} times");
}

#[test]
fn digits_take_the_widest_advance_and_nothing_else_changes() {
    let text = proportional();
    for c in '0'..='9' {
        let advance = text.advance_run(c, tabular());
        assert!((advance - 700.0 * UNIT).abs() < 1e-3, "{c}: {advance}");
        let own = text.advance_run(c, Run::new(EM));
        let expected = f32::from(testfont::proportional_advance(c)) * UNIT;
        assert!((own - expected).abs() < 1e-3, "{c}: {own}");
    }
    // Letters, the colon, `.notdef` and an icon keep their own advance.
    for s in [":", "apm", "Ω", " "] {
        assert_eq!(
            text.measure_run(None, s, tabular()),
            text.measure(None, s, EM),
            "{s:?}"
        );
    }
    assert_eq!(
        text.measure_run(Some('a'), "1", tabular()),
        ((600 + 600 + 700) as f32 * UNIT).ceil() as u32,
    );
    // Only ASCII digits: other numerals stay proportional.
    assert_eq!(
        text.measure_run(None, "\u{663}", tabular()),
        text.measure(None, "\u{663}", EM)
    );
    // Control characters still take no space.
    assert_eq!(text.measure_run(None, "1\n2\t", tabular()), 70);
    assert_eq!(text.measure_run(None, "", tabular()), 0);
}

#[test]
fn a_proportional_run_is_measure_exactly() {
    let text = proportional();
    for minute in minutes().step_by(7) {
        assert_eq!(
            text.measure_run(None, &minute, Run::new(EM)),
            text.measure(None, &minute, EM)
        );
    }
}

/// A caller walking `advance_run` lands where `measure_run` ends, the way
/// the workspaces module walks advances.
#[test]
fn advances_sum_to_the_measure() {
    let text = proportional();
    for s in ["12:34", "100%", "1 11 111", "8:08 pm"] {
        let sum: f32 = s.chars().map(|c| text.advance_run(c, tabular())).sum();
        assert_eq!(
            sum.ceil() as u32,
            text.measure_run(None, s, tabular()),
            "{s}"
        );
    }
}

/// In a font whose digits are already one width, tabular is the font's
/// own layout to the pixel: no change by construction.
#[test]
fn a_font_with_tabular_digits_is_unchanged() {
    let mut text = Text::new(font(testfont::build()));
    for minute in minutes() {
        assert_eq!(
            text.measure_run(None, &minute, tabular()),
            text.measure(None, &minute, EM),
            "{minute}"
        );
    }
    for s in ["12:34", "0123456789", "3:07 pm"] {
        assert_eq!(
            draw(&mut text, s, tabular()),
            draw(&mut text, s, Run::new(EM)),
            "{s}"
        );
    }
}

fn draw(text: &mut Text, s: &str, run: Run) -> Vec<u8> {
    let (width, height) = (400, 60);
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    let mut canvas = Canvas::new(&mut pixels, width, height).unwrap();
    let baseline = text.metrics(run.em).baseline(height);
    text.draw_run(
        &mut canvas,
        None,
        s,
        run,
        10,
        baseline,
        FG,
        Span { x: 0, width },
    );
    pixels
}

/// The columns with any ink.
fn inked(pixels: &[u8]) -> Vec<u32> {
    let width = 400;
    let mut columns: Vec<u32> = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .filter(|(_, p)| p[0] > 128)
        .map(|(i, _)| i as u32 % width)
        .collect();
    columns.sort_unstable();
    columns.dedup();
    columns
}

#[test]
fn a_narrow_digit_is_centered_in_the_widest_advance() {
    let mut text = proportional();
    // `1` is the right-hand segments, 400 to 500 units: 20 to 25 pixels
    // from its origin. Proportional, the origin is the pen (10).
    let own = inked(&draw(&mut text, "1", Run::new(EM)));
    assert_eq!(own, (30..35).collect::<Vec<_>>());
    // Tabular, it is inset by half of 700 - 400 units (7.5 pixels,
    // rounded to 8).
    let centered = inked(&draw(&mut text, "1", tabular()));
    assert_eq!(centered, (38..43).collect::<Vec<_>>());
    // A second digit starts one widest advance (35 pixels) later, inset
    // the same.
    let two = inked(&draw(&mut text, "11", tabular()));
    assert_eq!(two, (38..43).chain(73..78).collect::<Vec<_>>());
    // The widest digit has no inset.
    let eight = inked(&draw(&mut text, "8", tabular()));
    assert_eq!(eight, inked(&draw(&mut text, "8", Run::new(EM))));
}

#[test]
fn every_digit_is_narrower_than_the_widest_and_inside_its_cell() {
    let mut text = proportional();
    for c in '0'..='9' {
        let s = c.to_string();
        let columns = inked(&draw(&mut text, &s, tabular()));
        let cell = 10..10 + text.measure_run(None, &s, tabular());
        assert!(
            columns.iter().all(|x| cell.contains(x)),
            "{c} inks {columns:?} outside {cell:?}"
        );
    }
}

/// A digit no font has draws `.notdef`, whose advance counts like a
/// digit's: here it is not the widest, so every digit, the missing one
/// too, takes the widest real digit's advance.
#[test]
fn a_missing_digit_draws_notdef_at_the_same_width() {
    let mut text = Text::new(font(testfont::build_proportional_without(Some('8'))));
    // With `8` gone, `4` (640 units) is the widest.
    for c in '0'..='9' {
        let advance = text.advance_run(c, tabular());
        assert!((advance - 640.0 * UNIT).abs() < 1e-3, "{c}: {advance}");
    }
    assert_eq!(width_changes(&text, tabular()), 0);
    // The box draws, inside its cell (not a blank).
    let columns = inked(&draw(&mut text, "8", tabular()));
    assert!(!columns.is_empty());
    assert!(
        columns.iter().all(|&x| (10..10 + 32).contains(&x)),
        "{columns:?}"
    );
}

/// A font with no digits at all: every digit is `.notdef`, so the widest
/// is `.notdef`'s advance and the clock still holds its width.
#[test]
fn a_font_with_no_digits_is_tabular_on_notdef() {
    let text = Text::new(font(testfont::build_symbols_advance([':'], 450)));
    assert_eq!(
        text.measure_run(None, "12:34", tabular()),
        (5.0 * 450.0 * UNIT).ceil() as u32
    );
    assert_eq!(width_changes(&text, tabular()), 0);
}

/// Digits only a fallback has: the widest is found where the draw finds
/// them, in the fallback.
#[test]
fn digits_from_a_fallback_are_tabular_in_it() {
    let text = Text::with_fallbacks(
        font(testfont::build_symbols([':'])),
        vec![font(testfont::build_proportional())],
    );
    assert!((text.advance_run('1', tabular()) - 700.0 * UNIT).abs() < 1e-3);
    assert_eq!(width_changes(&text, tabular()), 0);
}

/// One digit the primary lacks, wider in the fallback that has it: that
/// fallback's digit is the widest, and sets every digit's advance.
#[test]
fn a_wider_digit_in_a_fallback_sets_the_width() {
    let text = Text::with_fallbacks(
        font(testfont::build_proportional_without(Some('8'))),
        vec![font(testfont::build_symbols_advance(['8'], 900))],
    );
    for c in '0'..='9' {
        let advance = text.advance_run(c, tabular());
        assert!((advance - 900.0 * UNIT).abs() < 1e-3, "{c}: {advance}");
    }
    assert_eq!(width_changes(&text, tabular()), 0);
}

/// The bold face has its own widest digit; regular keeps its own.
#[test]
fn a_bold_face_has_its_own_widest_digit() {
    let digits: Vec<char> = ('0'..='9').collect();
    let text = proportional().with_bold(font(testfont::build_symbols_advance(digits, 800)));
    let bold = tabular().with_face(Face::Bold);
    assert!((text.advance_run('1', bold) - 800.0 * UNIT).abs() < 1e-3);
    assert!((text.advance_run('1', tabular()) - 700.0 * UNIT).abs() < 1e-3);
    // No bold file: bold is the regular chain, widest included.
    let plain = proportional();
    assert_eq!(
        plain.advance_run('1', bold),
        plain.advance_run('1', tabular())
    );
}

/// Degenerate sizes: nothing is measured, nothing panics.
#[test]
fn a_zero_or_bad_em_measures_nothing() {
    let mut text = proportional();
    for em in [0.0, -5.0, f32::NAN] {
        let run = Run::new(em).with_digits(Digits::Tabular);
        assert_eq!(text.measure_run(None, "12:34", run), 0, "{em}");
        draw(&mut text, "12:34", run);
    }
    // Huge: saturates, no panic.
    let run = Run::new(f32::MAX).with_digits(Digits::Tabular);
    let _ = text.measure_run(None, "12:34", run);
}

/// A warm tabular draw and measure allocate nothing: the widest digit was
/// found when the text was built.
#[test]
fn warm_tabular_draws_allocate_nothing() {
    let mut text = proportional();
    let (width, height) = (400, 60);
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    let clip = Span { x: 0, width };
    {
        let mut canvas = Canvas::new(&mut pixels, width, height).unwrap();
        text.draw_run(
            &mut canvas,
            None,
            "0123456789:",
            tabular(),
            10,
            45,
            FG,
            clip,
        );
    }
    let ((), allocations) = scootbg_mem::count_allocations(|| {
        for minute in ["12:34", "09:59", "23:18", "00:00"] {
            let mut canvas = Canvas::new(&mut pixels, width, height).unwrap();
            text.draw_run(&mut canvas, None, minute, tabular(), 10, 45, FG, clip);
            std::hint::black_box(text.measure_run(None, minute, tabular()));
        }
    });
    assert_eq!(allocations, 0);
}
