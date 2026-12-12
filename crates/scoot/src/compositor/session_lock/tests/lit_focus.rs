//! While locked, the keyboard goes to a lock surface on a lit output.
//!
//! A powered-off output's lock surface is never drawn, so a password field
//! there takes every keystroke where the user cannot see it. The rule these
//! pin: the pointer's output if it is lit, otherwise the first lit output
//! with a lock surface; only when no lit output has one does the old
//! pointer-then-first rule answer. Powering an output off or on, or
//! unplugging one, while locked re-derives the focus under the same rule.
//!
//! Three side-by-side outputs, each `CANVAS` square: output `n` covers
//! `(n - 1) * CANVAS .. n * CANVAS` on `x`. Lock surfaces are created in
//! output order, so `Which::Lock(i)` is the surface on output `i + 1`.

use super::*;
use scoot_core::OutputId;

/// A live compositor with `count` side-by-side outputs and one client,
/// connected after the outputs exist so its registry indices follow them.
fn fixture_with_outputs(count: u32) -> Fixture {
    let mut fixture = Harness::headless(appearance(), CANVAS);
    for n in 2..=count {
        crate::compositor::headless::add_output(
            &mut fixture.state,
            &format!("headless-{n}"),
            CANVAS,
            CANVAS,
        )
        .expect("another headless output");
    }
    fixture.connect();
    fixture
}

/// Moves the pointer into the middle of output `n` (1-based).
fn point_at_output(fixture: &mut Fixture, n: u32) {
    let x = f64::from(n - 1) * f64::from(CANVAS) + f64::from(CANVAS) / 2.0;
    fixture.state.pointer_move(x, f64::from(CANVAS) / 2.0);
    fixture.settle();
}

/// Switches output `n` (1-based) on or off, the path IPC and the protocol share.
fn power(fixture: &mut Fixture, n: u32, on: bool) {
    fixture.state.set_output_powered(OutputId(u64::from(n)), on);
    fixture.settle();
}

/// Locks with one surface per output, in output order.
fn lock_every_output(fixture: &mut Fixture, count: u32) {
    fixture.run(Step::MapWindow);
    fixture.run(Step::Lock);
    for output in 0..count as usize {
        fixture.run(Step::LockSurfaceOn {
            lock: 0,
            output,
            color: Some(LOCK_BGRA),
        });
    }
}

/// The ticket's scenario: the pointer sits on a dark output when the lock
/// arrives. The keyboard goes to the first lit output's surface, not to the
/// dark one under the pointer and not to the (also dark) first surface.
#[test]
fn locking_with_the_pointer_on_a_dark_output_focuses_the_first_lit_output() {
    let mut fixture = fixture_with_outputs(3);
    point_at_output(&mut fixture, 2);
    power(&mut fixture, 1, false);
    power(&mut fixture, 2, false);

    lock_every_output(&mut fixture, 3);

    assert_eq!(
        fixture.report().keyboard_focus,
        Some(Which::Lock(2)),
        "outputs 1 and 2 are dark, so output 3's surface holds the keyboard"
    );
}

/// The control for the rule's first half: a lit pointer output still wins
/// over an earlier lit output.
#[test]
fn a_lit_pointer_output_keeps_the_keyboard_over_an_earlier_lit_output() {
    let mut fixture = fixture_with_outputs(3);
    point_at_output(&mut fixture, 3);
    power(&mut fixture, 1, false);

    lock_every_output(&mut fixture, 3);

    assert_eq!(
        fixture.report().keyboard_focus,
        Some(Which::Lock(2)),
        "the pointer's output is lit, so its surface holds the keyboard"
    );
}

/// Powering off the focused output while locked moves the keyboard to a lit
/// output's surface at once, without waiting for some other focus change.
#[test]
fn powering_off_the_focused_output_while_locked_moves_the_keyboard_to_a_lit_one() {
    let mut fixture = fixture_with_outputs(2);
    point_at_output(&mut fixture, 2);
    lock_every_output(&mut fixture, 2);
    assert_eq!(
        fixture.report().keyboard_focus,
        Some(Which::Lock(1)),
        "the control: the pointer's lit output holds the keyboard"
    );

    power(&mut fixture, 2, false);

    assert_eq!(
        fixture.report().keyboard_focus,
        Some(Which::Lock(0)),
        "output 2 went dark, so the keyboard moves to output 1's surface"
    );
}

/// With every output dark, the old rule answers unchanged: the pointer's
/// output. Powering one back on hands the keyboard to it.
#[test]
fn with_every_output_dark_the_pointer_output_keeps_the_keyboard_until_one_lights() {
    let mut fixture = fixture_with_outputs(2);
    point_at_output(&mut fixture, 2);
    lock_every_output(&mut fixture, 2);

    power(&mut fixture, 2, false);
    power(&mut fixture, 1, false);
    assert_eq!(
        fixture.report().keyboard_focus,
        Some(Which::Lock(1)),
        "every output is dark, so the pointer's output holds the keyboard as before"
    );

    power(&mut fixture, 1, true);
    assert_eq!(
        fixture.report().keyboard_focus,
        Some(Which::Lock(0)),
        "output 1 lit up, so the keyboard moves to it"
    );
}

/// Unplugging the focused output while locked -- the output a locker named
/// for its password field -- moves the keyboard to a lit output's surface.
/// The unplug brings the pointer back onto the remaining desktop, here onto
/// dark output 2, so the old pointer rule alone would pick a dark screen.
#[test]
fn unplugging_the_focused_output_while_locked_moves_the_keyboard_to_a_lit_one() {
    let mut fixture = fixture_with_outputs(3);
    point_at_output(&mut fixture, 3);
    power(&mut fixture, 2, false);
    lock_every_output(&mut fixture, 3);
    assert_eq!(
        fixture.report().keyboard_focus,
        Some(Which::Lock(2)),
        "the control: output 3 holds the keyboard before the unplug"
    );

    assert!(fixture.state.remove_output(OutputId(3)), "output 3 unplugs");
    fixture.settle();

    assert_eq!(
        fixture.report().keyboard_focus,
        Some(Which::Lock(0)),
        "output 2 is dark and output 3 is gone, so output 1's surface holds the keyboard"
    );
}
