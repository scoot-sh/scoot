//! Weights and italic: which face a run draws in, the body weight, the
//! cache slots each face keeps, and the synthetic slant.

use super::tests::{arc, text};
use super::{Digits, Face, MAX_FACES, Run, Text};
use crate::color::Color;
use crate::paint::{Canvas, Span};
use crate::testfont;

const FG: Color = Color {
    r: 0xff,
    g: 0xff,
    b: 0xff,
};

/// A face of `advance` units holding `3` and `x`: at a 50 em, `advance / 20`
/// pixels each, which tells the faces apart by width.
fn face(advance: u16) -> ab_glyph::FontArc {
    arc(testfont::build_symbols_advance(['3', 'x'], advance))
}

/// The test font (600 units) with medium (700 units) and bold (900 units)
/// faces.
fn family() -> Text {
    text()
        .with_face(500, false, face(700))
        .with_face(700, false, face(900))
}

/// `s` drawn in `face` on an 80 × 60 canvas.
fn pixels(text: &mut Text, s: &str, face: Face) -> Vec<u8> {
    let mut buf = vec![0u8; 80 * 60 * 4];
    text.draw_tracked(
        &mut Canvas::new(&mut buf, 80, 60).unwrap(),
        None,
        s,
        (50.0, face, 0.0),
        2,
        45,
        FG,
        Span { x: 0, width: 80 },
    );
    buf
}

#[test]
fn a_weight_draws_its_face_and_a_missing_one_the_nearest() {
    let text = family();
    let width = |weight| text.measure_face(None, "3", 50.0, Face::weight(weight));
    assert_eq!(width(400), 30);
    assert_eq!(width(500), 35, "medium");
    assert_eq!(width(700), 45, "bold");
    // 550: up to the bold (CSS looks heavier first above 500).
    assert_eq!(width(550), 45);
    // 450: up to 500 first; 300: down to regular.
    assert_eq!(width(450), 35);
    assert_eq!(width(300), 30);
    // 900: the heaviest there is.
    assert_eq!(width(900), 45);
    assert_eq!(text.drawn_weight(Face::weight(550)), 700);
    assert_eq!(text.drawn_weight(Face::weight(300)), 400);
    assert!(text.has_weight(Face::weight(450)));
    assert!(!text.has_weight(Face::weight(300)));
    assert!(!text.has_weight(Face::BODY));
}

#[test]
fn a_missing_weight_with_no_faces_is_regular() {
    let plain = text();
    for weight in [1, 100, 500, 550, 700, 900, 1000, u16::MAX] {
        assert_eq!(
            plain.measure_face(None, "3:07", 50.0, Face::weight(weight)),
            plain.measure(None, "3:07", 50.0),
            "{weight}"
        );
        assert_eq!(plain.drawn_weight(Face::weight(weight)), 400);
    }
    assert!(!plain.has_bold());
}

#[test]
fn the_body_weight_is_what_plain_draws_and_measures_use() {
    let mut text = family().with_body_weight(500);
    assert_eq!(text.body_weight(), 500);
    assert_eq!(text.measure(None, "3", 50.0), 35);
    assert!((text.advance('3', 50.0) - 35.0).abs() < 1e-3);
    // A tabular run of the body steps by the medium face's widest digit.
    let run = Run::new(50.0).with_digits(Digits::Tabular);
    assert_eq!(text.measure_run(None, "33", run), 70);
    // Drawn: the plain draw is the medium face's, not the regular's.
    let medium = pixels(&mut text, "3", Face::weight(500));
    let body = pixels(&mut text, "3", Face::BODY);
    assert_eq!(medium, body);
    let regular = pixels(&mut text, "3", Face::weight(400));
    assert_ne!(regular, body);
    // A body weight of 400 is the plain text, face for face.
    let mut plain = family();
    let mut regular_body = family().with_body_weight(400);
    assert_eq!(
        pixels(&mut plain, "3x1", Face::BODY),
        pixels(&mut regular_body, "3x1", Face::BODY)
    );
}

#[test]
fn each_face_keeps_its_own_cache_slot() {
    let mut text = family();
    let drawn = [400, 500, 700].map(|weight| pixels(&mut text, "3", Face::weight(weight)));
    // The primary's `3` is a seven-segment digit, the faces' a bar.
    assert_ne!(drawn[0], drawn[1]);
    // The same glyph id in three fonts (the two faces' outlines are even
    // the same): three entries, never one shared.
    assert_eq!(text.cached().0, 3);
    // Drawing them again adds none.
    for weight in [400, 500, 700, 550] {
        pixels(&mut text, "3", Face::weight(weight));
    }
    assert_eq!(text.cached().0, 3);
}

#[test]
fn a_glyph_a_face_lacks_comes_from_the_regular_chain() {
    let fallback = arc(testfont::build_symbols_advance(['y'], 800));
    let text = Text::with_fallbacks(arc(testfont::build()), vec![fallback]).with_face(
        600,
        false,
        face(700),
    );
    // `1` is only in the primary, `y` only in the fallback.
    assert_eq!(text.measure_face(None, "1", 50.0, Face::weight(600)), 30);
    assert_eq!(text.measure_face(None, "y", 50.0, Face::weight(600)), 40);
    assert_eq!(text.measure_face(None, "3", 50.0, Face::weight(600)), 35);
}

#[test]
fn faces_are_capped_and_a_same_weight_replaces() {
    let mut text = text();
    for (i, weight) in [100u16, 200, 300, 500, 600].into_iter().enumerate() {
        text = text.with_face(weight, false, face(700 + 10 * i as u16));
    }
    assert_eq!(text.faces().count(), MAX_FACES);
    assert!(
        text.faces().all(|(weight, _)| weight != 600),
        "past the cap"
    );
    // A face at a weight it has replaces that face in place.
    let text = text.with_face(500, false, face(1000));
    assert_eq!(text.faces().count(), MAX_FACES);
    assert_eq!(text.measure_face(None, "3", 50.0, Face::weight(500)), 50);
    // Out-of-range weights are clamped, never a panic.
    let clamped = super::tests::text().with_face(u16::MAX, false, face(900));
    assert_eq!(clamped.faces().next(), Some((1000, false)));
}

#[test]
fn an_italic_face_is_picked_for_an_italic_run_only() {
    let text = family().with_face(400, true, face(800));
    let italic = Face::BODY.with_italic(true);
    assert_eq!(text.measure_face(None, "3", 50.0, italic), 40);
    assert_eq!(text.measure(None, "3", 50.0), 30, "upright stays upright");
    // A bold italic with one italic face: that face (nearest of its slant).
    assert_eq!(
        text.measure_face(None, "3", 50.0, Face::BOLD.with_italic(true)),
        40
    );
    assert_eq!(text.drawn_weight(Face::BOLD.with_italic(true)), 400);
}

#[test]
fn italic_without_an_italic_face_is_the_upright_face_slanted() {
    let mut text = family();
    let italic = Face::weight(700).with_italic(true);
    // Measured as the upright face: a slant does not change the advance.
    assert_eq!(text.measure_face(None, "3x", 50.0, italic), 90);
    let upright = pixels(&mut text, "3", Face::weight(700));
    let slanted = pixels(&mut text, "3", italic);
    assert_ne!(upright, slanted);
    // The same ink, moved: about as much coverage in all.
    let ink = |p: &[u8]| {
        p.as_chunks::<4>()
            .0
            .iter()
            .map(|px| u32::from(px[0]))
            .sum::<u32>()
    };
    let (a, b) = (ink(&upright), ink(&slanted));
    assert!(a.abs_diff(b) * 20 < a, "{a} {b}");
    // Its top leans right of the upright's: the rightmost inked column of
    // the top row with ink is further right.
    let right = |p: &[u8], y: usize| (0..80).rev().find(|&x| p[(y * 80 + x) * 4] > 0);
    let top = (0..60)
        .find(|&y| (0..80).any(|x| upright[(y * 80 + x) * 4] > 0))
        .unwrap();
    assert!(right(&slanted, top) > right(&upright, top));
    // Its own cache slot: upright and slanted `3` of the bold face.
    assert_eq!(text.cached().0, 2);
}

#[test]
fn a_slanted_glyph_too_big_to_cache_draws_without_a_panic() {
    let mut text = text();
    let mut buf = vec![0u8; 64 * 64 * 4];
    // A 2500-pixel em: the `3` is about 1000 × 1750 pixels, past the
    // cache's 1 MiB, so it is drawn straight to the canvas.
    text.draw_tracked(
        &mut Canvas::new(&mut buf, 64, 64).unwrap(),
        None,
        "38",
        (2500.0, Face::BODY.with_italic(true), 0.0),
        -700,
        900,
        FG,
        Span { x: 0, width: 64 },
    );
    assert_eq!(text.cached().0, 0, "too big to cache, drawn straight");
    assert!(buf.iter().any(|&b| b != 0));
}

#[test]
fn a_weighted_primary_is_picked_at_its_own_weight() {
    // The bar at 500: its Medium is the primary, a Bold beside it.
    let text = Text::new(face(700))
        .with_primary_weight(500)
        .with_face(700, false, face(900))
        .with_body_weight(500);
    assert_eq!(text.primary_weight(), 500);
    assert_eq!(text.drawn_weight(Face::BODY), 500);
    assert_eq!(text.measure(None, "3", 50.0), 35);
    // 400 is nearest the Medium primary, 650 the Bold.
    assert_eq!(text.drawn_weight(Face::weight(400)), 500);
    assert_eq!(text.measure_face(None, "3", 50.0, Face::weight(650)), 45);
}

#[test]
fn a_lazy_italic_loads_once_and_replaces_the_slant() {
    let mut text = text().with_lazy_italic(|| Some((400, face(800))));
    let italic = Face::BODY.with_italic(true);
    assert!(text.italic_pending());
    assert_eq!(text.measure_face(None, "3", 50.0, italic), 30);
    assert!(text.load_italic());
    assert!(!text.italic_pending());
    assert_eq!(text.measure_face(None, "3", 50.0, italic), 40);
    assert!(!text.load_italic());
    // A family with no italic: nothing added, never tried again.
    let mut none = super::tests::text().with_lazy_italic(|| None);
    assert!(!none.load_italic());
    assert!(!none.italic_pending());
}
