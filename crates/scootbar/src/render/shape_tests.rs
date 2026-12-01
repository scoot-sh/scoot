use super::{BarShape, CHIP_GAP, CHIP_INSET, Chrome, SECTION_GAP, chip_rows, spacing};
use crate::density::Scale;

#[test]
fn the_numbers_are_the_surface_languages() {
    assert_eq!(CHIP_GAP, scootui::surface::STEP / 2);
    assert_eq!(SECTION_GAP, scootui::surface::GAP);
    assert_eq!(CHIP_INSET, scootui::surface::STEP / 2);
}

#[test]
fn the_names_round_trip_and_nothing_else_parses() {
    for (name, shape) in
        BarShape::NAMES
            .iter()
            .zip([BarShape::Span, BarShape::Islands, BarShape::Island])
    {
        assert_eq!(BarShape::parse(name), Some(shape));
    }
    for (name, chrome) in
        Chrome::NAMES
            .iter()
            .zip([Chrome::None, Chrome::Chips, Chrome::Separators])
    {
        assert_eq!(Chrome::parse(name), Some(chrome));
    }
    for bad in ["", "Span", "islands ", "chip", "separator"] {
        assert_eq!(BarShape::parse(bad), None);
        assert_eq!(Chrome::parse(bad), None);
    }
    // The look's allowlist names the same sets, in the same order.
    assert_eq!(scoot_look::allowlist::BAR_SHAPES, BarShape::NAMES);
    assert_eq!(scoot_look::allowlist::BAR_CHROMES, Chrome::NAMES);
}

#[test]
fn the_chrome_keeps_its_gaps_open() {
    assert_eq!(spacing(0, 0, Chrome::None), 0);
    assert_eq!(spacing(0, 0, Chrome::Chips), CHIP_GAP);
    assert_eq!(spacing(9, 0, Chrome::Chips), 9);
    assert_eq!(spacing(0, 0, Chrome::Separators), 1);
    assert_eq!(spacing(2, 3, Chrome::Separators), 3);
}

#[test]
fn a_chip_is_never_shorter_than_the_line() {
    assert_eq!(chip_rows(28, 17, Scale::Integer(1)), (4, 24));
    // Not enough room for the inset: cut back to the line.
    assert_eq!(chip_rows(20, 17, Scale::Integer(1)), (1, 19));
    assert_eq!(chip_rows(10, 17, Scale::Integer(1)), (0, 10));
    assert_eq!(chip_rows(56, 34, Scale::Integer(2)), (8, 48));
    assert_eq!(chip_rows(0, 0, Scale::Integer(1)), (0, 0));
}
