//! CSS's weight-matching rule, case by case.

use super::{BOLD, Face, MAX_WEIGHT, MIN_WEIGHT, REGULAR, Weight, clamp, nearest};

/// The weight `nearest` picks for `want` out of `have`.
fn pick(want: u16, have: &[u16]) -> Option<u16> {
    nearest(want, have.iter().copied()).map(|i| have[i])
}

#[test]
fn an_exact_weight_is_picked() {
    let have = [400, 500, 600, 700];
    for want in have {
        assert_eq!(pick(want, &have), Some(want));
    }
}

#[test]
fn between_400_and_500_looks_up_to_500_then_down_then_up() {
    // 450: 500 is within the band above it.
    assert_eq!(pick(450, &[400, 500, 700]), Some(500));
    // 500 missing: down to regular before up to semibold.
    assert_eq!(pick(500, &[400, 600, 700]), Some(400));
    // Nothing at or below: the lightest above 500.
    assert_eq!(pick(500, &[700, 600]), Some(600));
    // 400 missing: the next lighter, not the medium.
    assert_eq!(pick(400, &[300, 500]), Some(500));
    assert_eq!(pick(400, &[300, 600]), Some(300));
}

#[test]
fn above_500_looks_up_then_down() {
    assert_eq!(pick(550, &[400, 500, 600, 700]), Some(600));
    assert_eq!(pick(550, &[400, 500, 700]), Some(700));
    assert_eq!(pick(600, &[400, 500]), Some(500));
    assert_eq!(pick(900, &[400, 700]), Some(700));
    assert_eq!(pick(800, &[400, 700, 900]), Some(900));
}

#[test]
fn below_400_looks_down_then_up() {
    assert_eq!(pick(300, &[200, 400]), Some(200));
    assert_eq!(pick(300, &[400, 500]), Some(400));
    assert_eq!(pick(100, &[400, 700]), Some(400));
}

#[test]
fn a_missing_weight_is_the_nearest_face_and_none_is_none() {
    // Only the regular face: every weight draws it.
    for want in [MIN_WEIGHT, 100, 400, 500, 550, 700, 900, MAX_WEIGHT] {
        assert_eq!(pick(want, &[REGULAR]), Some(REGULAR), "{want}");
    }
    assert_eq!(pick(500, &[]), None);
    // Equal weights: the first.
    assert_eq!(nearest(700, [400, 700, 700]), Some(1));
}

#[test]
fn weights_out_of_range_are_clamped() {
    assert_eq!(clamp(0), MIN_WEIGHT);
    assert_eq!(clamp(u16::MAX), MAX_WEIGHT);
    assert_eq!(clamp(550), 550);
    assert_eq!(pick(0, &[100, 400]), Some(100));
    assert_eq!(pick(u16::MAX, &[400, 900]), Some(900));
}

#[test]
fn a_face_is_built_from_a_weight_and_a_slant() {
    assert_eq!(Face::default(), Face::BODY);
    assert_eq!(Face::BOLD.weight, Weight::Exact(BOLD));
    let italic = Face::weight(600).with_italic(true);
    assert!(italic.italic);
    assert_eq!(italic.weight, Weight::Exact(600));
    assert!(!italic.with_italic(false).italic);
}
