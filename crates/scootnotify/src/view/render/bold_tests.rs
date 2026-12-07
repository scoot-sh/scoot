//! The bold face: summaries and `<b>` runs are measured and drawn with it
//! when the look's family has one, and with the old synthetic strike when
//! not. The default (no bold face) bytes are pinned in `tests`.

use std::collections::HashMap;

use ab_glyph::{FontArc, FontVec};
use scootui::paint::Canvas;
use scootui::text::{Face, Text};

use super::tests::{make_text, note};
use super::*;
use crate::look::Look;
use crate::model::store::Notification;
use crate::view::layout;

/// The test font plus a bold face of `8` and `x`, 900 units wide.
fn bold_text() -> Text {
    make_text().with_bold(FontArc::new(
        FontVec::try_from_vec(scootui::testfont::build_symbols_advance(['8', 'x'], 900)).unwrap(),
    ))
}

fn stack_of(text: &Text, look: &Look, notes: &[Notification]) -> layout::Stack {
    let live: Vec<&Notification> = notes.iter().collect();
    layout::layout_styled(
        &live,
        &Config::default(),
        text,
        14.0,
        2_000,
        look,
        &crate::view::clock::Wall::utc(),
    )
}

fn paint_with(text: &mut Text, stack: &layout::Stack, look: &Look) -> Vec<u8> {
    let urgencies = HashMap::from([(1, Urgency::Normal)]);
    let mut pixels = vec![0u8; stack.width as usize * stack.height as usize * 4];
    let mut canvas = Canvas::new(&mut pixels, stack.width, stack.height).unwrap();
    paint(
        &mut canvas,
        text,
        stack,
        &Config::default(),
        look,
        &urgencies,
        None,
        &HashMap::new(),
        None,
        Dev::UNIT,
        &mut crate::view::under::Flat::default().under(),
        None,
        false,
    );
    pixels
}

#[test]
fn a_regular_title_weight_makes_a_regular_summary() {
    let notes = [note(1, "88", "")];
    let mut look = Look::default();
    // The default title (600) draws in the nearest face: the bold one.
    let stack = stack_of(&make_text(), &look, &notes);
    assert_ne!(
        paint_with(&mut bold_text(), &stack, &look),
        paint_with(&mut make_text(), &stack, &look)
    );
    // At 400 the summary draws as the body does: the bold face is never
    // picked, and nothing is struck twice.
    look.title_weight = 400;
    let stack = stack_of(&make_text(), &look, &notes);
    assert_eq!(
        paint_with(&mut bold_text(), &stack, &look),
        paint_with(&mut make_text(), &stack, &look)
    );
}

/// The test font plus a face at `weight` holding `8` and `x`, 900 units.
fn weighted(weight: u16, italic: bool) -> Text {
    make_text().with_face(
        weight,
        italic,
        FontArc::new(
            FontVec::try_from_vec(scootui::testfont::build_symbols_advance(['8', 'x'], 900))
                .unwrap(),
        ),
    )
}

#[test]
fn a_real_face_as_heavy_as_asked_is_never_struck_again() {
    let title = |weight: u16| Face::weight(weight);
    // No face heavier than regular: the synthetic strikes.
    assert_eq!(strikes(&make_text(), title(600), 2), 2);
    assert_eq!(strikes(&make_text(), title(900), 3), 3);
    // A semibold face for a 600 title, a bold one for `<b>`: drawn once.
    assert_eq!(strikes(&weighted(600, false), title(600), 2), 1);
    assert_eq!(strikes(&bold_text(), Face::BOLD, 2), 1);
    // A medium face for a 550 title: CSS looks heavier first, finds none,
    // and takes the medium: lighter than asked, so one strike less.
    assert_eq!(strikes(&weighted(500, false), title(550), 2), 1);
    // A 900 title with only the bold face: the bold struck twice.
    assert_eq!(strikes(&bold_text(), title(900), 3), 2);
    // A bold italic with only a regular italic face: struck, as with no
    // bold face.
    let italic = weighted(400, true);
    assert_eq!(strikes(&italic, Face::BOLD.with_italic(true), 2), 2);
    // A light title is the regular face, never struck.
    assert_eq!(strikes(&make_text(), title(300), 1), 1);
}

#[test]
fn a_semibold_title_paints_once_in_its_own_face() {
    let notes = [note(1, "88", "")];
    let look = Look::default();
    let stack = stack_of(&make_text(), &look, &notes);
    // With a 600 face the summary is that face once: no 1 px double.
    let once = paint_with(&mut weighted(600, false), &stack, &look);
    let doubled = paint_with(&mut make_text(), &stack, &look);
    assert_ne!(once, doubled);
    // And it is exactly the 600 face's ink, the same as a text whose only
    // heavier face is that one at 700 (the same file): one strike each.
    assert_eq!(once, paint_with(&mut weighted(700, false), &stack, &look));
}

#[test]
fn an_italic_run_draws_its_italic_face_or_slants() {
    let look = Look::default();
    let plain = [note(1, "", "88")];
    let italic = [note(1, "", "<i>88</i>")];
    let stack = stack_of(&make_text(), &look, &plain);
    let upright = paint_with(&mut make_text(), &stack, &look);
    let stack = stack_of(&make_text(), &look, &italic);
    assert!(stack.cards[0].body[0].runs[0].italic);
    // No italic face: the upright glyphs slanted.
    let slanted = paint_with(&mut make_text(), &stack, &look);
    assert_ne!(upright, slanted);
    // An italic face: its own glyphs (the bar of the symbols font).
    let face = paint_with(&mut weighted(400, true), &stack, &look);
    assert_ne!(face, slanted);
    // The wrap measures an italic run with the face it draws: thirty
    // italic `8` fit one line upright-wide, not italic-face-wide.
    let long = [note(1, "", &format!("<i>{}</i>", "8".repeat(30)))];
    let narrow = stack_of(&make_text(), &look, &long);
    let wide = stack_of(&weighted(400, true), &look, &long);
    assert!(wide.cards[0].body.len() > narrow.cards[0].body.len());
}

#[test]
fn the_wrap_measures_bold_text_with_the_bold_face() {
    // Thirty `8` fit on one line in regular (8.4 px each at 14 px) and not
    // in bold (12.6 px each): the summary wraps to a second line only
    // because the wrap used the face the line is drawn with.
    let notes = [note(1, &"8".repeat(30), "")];
    let look = Look::default();
    let regular = stack_of(&make_text(), &look, &notes);
    let bold = stack_of(&bold_text(), &look, &notes);
    assert_eq!(regular.cards[0].summary.len(), 1);
    assert_eq!(bold.cards[0].summary.len(), 2);
}

#[test]
fn a_bold_run_draws_in_the_bold_face_and_a_regular_run_does_not() {
    let look = Look::default();
    let plain = [note(1, "", "88")];
    let marked = [note(1, "", "<b>88</b>")];
    for (notes, differs) in [(&plain, false), (&marked, true)] {
        let with_bold = bold_text();
        let without = make_text();
        // The same stack (laid out with one text) painted with each text,
        // so only the face drawn can differ.
        let stack = stack_of(&without, &look, notes);
        let a = paint_with(&mut bold_text(), &stack, &look);
        let b = paint_with(&mut make_text(), &stack, &look);
        assert_eq!(a != b, differs, "bold: {differs}");
        assert!(with_bold.has_bold() && !without.has_bold());
    }
}

#[test]
fn a_heavier_title_adds_a_strike_to_the_bold_face() {
    let notes = [note(1, "88", "")];
    let mut look = Look::default();
    let mut paint_at = |weight: u16| {
        look.title_weight = weight;
        let text = bold_text();
        let stack = stack_of(&text, &look, &notes);
        paint_with(&mut bold_text(), &stack, &look)
    };
    let bold = paint_at(700);
    let heavy = paint_at(900);
    assert_ne!(bold, heavy, "900 strikes the bold face again");
    assert_eq!(bold, paint_at(600), "600 and 700 are both bold");
}
