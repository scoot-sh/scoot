//! The keys an open cycle takes, and the modifiers it waits on.

use smithay::input::keyboard::{Keysym, ModifiersState};

use super::super::{CycleKey, Direction, cycle_key, hold_of, still_held};
use crate::compositor::keybindings::Modifiers;

#[test]
fn tab_steps_and_shift_reverses() {
    assert_eq!(
        cycle_key(Keysym::Tab, false),
        CycleKey::Step(Direction::Next)
    );
    assert_eq!(
        cycle_key(Keysym::Tab, true),
        CycleKey::Step(Direction::Prev)
    );
    assert_eq!(
        cycle_key(Keysym::ISO_Left_Tab, true),
        CycleKey::Step(Direction::Prev)
    );
}

#[test]
fn arrows_step_return_commits_escape_cancels() {
    for (key, expected) in [
        (Keysym::Right, CycleKey::Step(Direction::Next)),
        (Keysym::Down, CycleKey::Step(Direction::Next)),
        (Keysym::Left, CycleKey::Step(Direction::Prev)),
        (Keysym::Up, CycleKey::Step(Direction::Prev)),
        (Keysym::Return, CycleKey::Commit),
        (Keysym::KP_Enter, CycleKey::Commit),
        (Keysym::Escape, CycleKey::Cancel),
    ] {
        assert_eq!(cycle_key(key, false), expected, "{key:?}");
        // Shift does not turn an arrow around: only Tab reverses.
        if let CycleKey::Step(_) = expected {
            assert_eq!(cycle_key(key, true), expected, "shift+{key:?}");
        }
    }
}

#[test]
fn modifiers_pass_and_everything_else_cancels() {
    for key in [
        Keysym::Shift_L,
        Keysym::Shift_R,
        Keysym::Alt_L,
        Keysym::Super_L,
        Keysym::Control_R,
        Keysym::ISO_Level3_Shift,
    ] {
        assert_eq!(cycle_key(key, false), CycleKey::Modifier, "{key:?}");
    }
    for key in [Keysym::q, Keysym::F4, Keysym::space, Keysym::_1] {
        assert_eq!(cycle_key(key, false), CycleKey::Other, "{key:?}");
    }
}

#[test]
fn the_cycle_waits_on_the_binds_modifiers_less_shift() {
    let alt_shift = Modifiers {
        super_: false,
        shift: true,
        ctrl: false,
        alt: true,
    };
    let hold = hold_of(alt_shift);
    assert!(!hold.shift && hold.alt);
    let mut state = ModifiersState::default();
    assert!(!still_held(hold, &state));
    state.alt = true;
    assert!(still_held(hold, &state));
    // Shift coming up is not a release.
    state.shift = false;
    assert!(still_held(hold, &state));
    state.alt = false;
    state.shift = true;
    assert!(!still_held(hold, &state));
    // A two-modifier bind commits only once both are up.
    let ctrl_alt = Modifiers {
        super_: false,
        shift: false,
        ctrl: true,
        alt: true,
    };
    let mut state = ModifiersState {
        ctrl: true,
        ..ModifiersState::default()
    };
    assert!(still_held(ctrl_alt, &state));
    state.ctrl = false;
    assert!(!still_held(ctrl_alt, &state));
}
