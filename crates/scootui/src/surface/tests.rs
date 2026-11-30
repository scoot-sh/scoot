//! The surface tokens: the spacing ladder, the radius rules and the wash.

use super::*;

#[test]
fn the_pads_are_steps() {
    assert_eq!(PAD, 2 * STEP);
    assert_eq!(PAD_COMPACT, STEP);
}

#[test]
fn nested_radii_run_parallel_and_never_underflow() {
    assert_eq!(inner_radius(22, 6), 16);
    assert_eq!(inner_radius(4, 6), 0);
    assert_eq!(inner_radius(0, 0), 0);
    assert_eq!(inner_radius(u32::MAX, 1), u32::MAX - 1);
}

#[test]
fn the_wash_fades_from_its_alpha_to_nothing_at_its_reach() {
    assert_eq!(wash_at(0, 400), WASH_ALPHA);
    assert_eq!(wash_reach(400), 232);
    assert_eq!(wash_at(232, 400), 0);
    assert_eq!(wash_at(10_000, 400), 0);
    assert!(wash_at(66, 400) < WASH_ALPHA && wash_at(66, 400) > 0);
    // Degenerate widths never divide by zero or overflow.
    assert_eq!(wash_at(0, 0), WASH_ALPHA);
    assert_eq!(wash_at(1, 0), 0);
    assert_eq!(wash_reach(u32::MAX), u32::MAX / 100);
    let _ = wash_at(u32::MAX, u32::MAX);
}

#[test]
fn a_lift_is_half_a_hover_step() {
    let fill = Color {
        r: 0x1b,
        g: 0x1d,
        b: 0x1c,
    };
    let ink = Color {
        r: 0xf1,
        g: 0xef,
        b: 0xea,
    };
    let state = StateColors::ladder(ink);
    assert_eq!(
        lift(fill, ink, &state),
        fill.mix(ink, StateColors::HOVER / 2)
    );
    assert_ne!(lift(fill, ink, &state), fill);
}

/// The desktop's one gap is the compositor's: a bar or notification stack
/// following it without an answer from scoot falls back to this, so the two
/// must never drift apart.
#[test]
fn the_gap_is_scoot_cores_default_layout_gap() {
    assert_eq!(i64::from(GAP), i64::from(scoot_core::Config::default().gap));
}
