//! An open window switcher and a virtual keyboard with `[virtual_input]
//! binds` on: the virtual keys reach the cycle the way physical ones do
//! (`input::key`) -- Escape cancels, Return commits, the arrows step, and
//! any other key cancels it and goes where it would have. A virtual
//! keyboard that goes away while it holds the cycle's modifier cancels it;
//! a cycle another keyboard still holds stays open.

use scoot_core::WindowId;

use super::*;

/// Three mapped windows and an uploaded `us` virtual keyboard, with a
/// switcher cycle opened by a virtual Alt+Tab whose Alt is still down.
/// Returns the cycle's windows, most recent (the focused one) first.
fn open_cycle(fixture: &mut Fixture) -> [WindowId; 3] {
    fixture.state.switcher.settings.command.clear();
    fixture.run(Step::Bind);
    for _ in 0..3 {
        fixture.run(Step::MapWindow);
    }
    fixture.run(Step::CreateKeyboard);
    fixture.run(Step::UploadKeymap {
        layout: "us".to_owned(),
    });
    fixture.take_log();
    press_chord(
        fixture,
        "us",
        &[("Alt_L", true), ("Tab", true), ("Tab", false)],
    );
    assert!(
        fixture.state.switcher.cycle.is_open(),
        "a virtual Alt+Tab opens the switcher with binds on"
    );
    let windows: [WindowId; 3] = fixture
        .state
        .switcher
        .cycle
        .windows()
        .try_into()
        .expect("all three windows are in the cycle");
    assert_eq!(fixture.state.focus, Some(windows[0]));
    assert_eq!(fixture.state.switcher.cycle.selected_id(), Some(windows[1]));
    windows
}

/// Only Alt's press and release reached the client: every other key the
/// cycle took, press and release.
fn assert_only_alt_heard(fixture: &mut Fixture) {
    let alt = seat_evdev(fixture, "Alt_L");
    assert_eq!(
        fixture.take_log(),
        [
            Seen::Key {
                code: alt,
                pressed: true
            },
            Seen::Key {
                code: alt,
                pressed: false
            },
        ],
        "the cycle's keys must not reach the client"
    );
    assert!(
        fixture.state.virtual_suppressed.is_empty(),
        "every swallowed release must clear its suppression entry"
    );
}

#[test]
fn virtual_escape_cancels_the_switcher() {
    let mut fixture = Fixture::with_binds();
    let windows = open_cycle(&mut fixture);
    press_chord(&mut fixture, "us", &[("Escape", true)]);
    assert!(
        !fixture.state.switcher.cycle.is_open(),
        "a virtual Escape cancels the switcher"
    );
    press_chord(&mut fixture, "us", &[("Escape", false), ("Alt_L", false)]);
    assert_eq!(
        fixture.state.focus,
        Some(windows[0]),
        "a cancelled cycle's modifier release switched windows"
    );
    assert_only_alt_heard(&mut fixture);
}

#[test]
fn virtual_arrows_step_and_return_commits_with_the_modifier_held() {
    let mut fixture = Fixture::with_binds();
    let windows = open_cycle(&mut fixture);
    let selected = |fixture: &Fixture| fixture.state.switcher.cycle.selected_id();
    press_chord(&mut fixture, "us", &[("Right", true), ("Right", false)]);
    assert_eq!(selected(&fixture), Some(windows[2]));
    press_chord(&mut fixture, "us", &[("Left", true), ("Left", false)]);
    assert_eq!(selected(&fixture), Some(windows[1]));
    press_chord(&mut fixture, "us", &[("Left", true), ("Left", false)]);
    assert_eq!(selected(&fixture), Some(windows[0]));
    press_chord(&mut fixture, "us", &[("Down", true), ("Down", false)]);
    press_chord(&mut fixture, "us", &[("Down", true), ("Down", false)]);
    assert_eq!(selected(&fixture), Some(windows[2]));
    press_chord(&mut fixture, "us", &[("Return", true)]);
    assert!(!fixture.state.switcher.cycle.is_open());
    assert_eq!(
        fixture.state.focus,
        Some(windows[2]),
        "a virtual Return commits while Alt is still down"
    );
    press_chord(&mut fixture, "us", &[("Return", false), ("Alt_L", false)]);
    assert_eq!(fixture.state.focus, Some(windows[2]));
    assert_only_alt_heard(&mut fixture);
}

#[test]
fn another_virtual_key_cancels_and_is_forwarded() {
    let mut fixture = Fixture::with_binds();
    let windows = open_cycle(&mut fixture);
    press_chord(&mut fixture, "us", &[("q", true)]);
    assert!(!fixture.state.switcher.cycle.is_open());
    press_chord(&mut fixture, "us", &[("q", false), ("Alt_L", false)]);
    assert_eq!(fixture.state.focus, Some(windows[0]));
    let (alt, q) = (seat_evdev(&fixture, "Alt_L"), seat_evdev(&fixture, "q"));
    assert_eq!(
        fixture.take_log(),
        [
            Seen::Key {
                code: alt,
                pressed: true
            },
            Seen::Key {
                code: q,
                pressed: true
            },
            Seen::Key {
                code: q,
                pressed: false
            },
            Seen::Key {
                code: alt,
                pressed: false
            },
        ],
        "the cancelling key reaches the client whole"
    );
}

/// Presses or releases `keysym_name` on the physical keyboard (the seat's
/// own source), through the same path a real key takes.
fn physical(fixture: &mut Fixture, keysym_name: &str, pressed: bool) {
    let code = smithay::input::keyboard::Keycode::new(seat_evdev(fixture, keysym_name) + 8);
    let key_state = if pressed {
        smithay::backend::input::KeyState::Pressed
    } else {
        smithay::backend::input::KeyState::Released
    };
    fixture.state.key(code, key_state);
}

#[test]
fn destroying_the_virtual_keyboard_holding_alt_cancels_the_switcher() {
    let mut fixture = Fixture::with_binds();
    let windows = open_cycle(&mut fixture);
    fixture.run(Step::DestroyKeyboard);
    assert!(
        !fixture.state.switcher.cycle.is_open(),
        "a keyboard that went away mid-cycle closes the switcher"
    );
    assert_eq!(
        fixture.state.focus,
        Some(windows[0]),
        "a keyboard that went away switched windows nobody confirmed"
    );
    // The held Alt still comes up on the client: no stuck modifier.
    assert_only_alt_heard(&mut fixture);
}

#[test]
fn destroying_a_virtual_keyboard_keeps_a_cycle_the_physical_alt_still_holds() {
    let mut fixture = Fixture::with_binds();
    let windows = open_cycle(&mut fixture);
    physical(&mut fixture, "Alt_L", true);
    fixture.run(Step::DestroyKeyboard);
    assert!(
        fixture.state.switcher.cycle.is_open(),
        "the physical Alt still holds the cycle open"
    );
    assert_eq!(fixture.state.focus, Some(windows[0]));
    physical(&mut fixture, "Alt_L", false);
    assert!(!fixture.state.switcher.cycle.is_open());
    assert_eq!(
        fixture.state.focus,
        Some(windows[1]),
        "letting go of the physical Alt switches as usual"
    );
}

#[test]
fn destroying_a_virtual_keyboard_without_the_modifier_keeps_a_physical_cycle() {
    let mut fixture = Fixture::with_binds();
    fixture.state.switcher.settings.command.clear();
    fixture.run(Step::Bind);
    for _ in 0..3 {
        fixture.run(Step::MapWindow);
    }
    fixture.run(Step::CreateKeyboard);
    fixture.run(Step::UploadKeymap {
        layout: "us".to_owned(),
    });
    // The virtual keyboard holds Shift, which is no part of the cycle's hold.
    press_chord(&mut fixture, "us", &[("Shift_L", true)]);
    physical(&mut fixture, "Alt_L", true);
    physical(&mut fixture, "Tab", true);
    physical(&mut fixture, "Tab", false);
    assert!(fixture.state.switcher.cycle.is_open());
    let windows = fixture.state.switcher.cycle.windows().to_vec();
    let selected = fixture.state.switcher.cycle.selected_id();
    fixture.run(Step::DestroyKeyboard);
    assert!(
        fixture.state.switcher.cycle.is_open(),
        "a keyboard that held none of the hold modifiers leaves the cycle open"
    );
    assert_eq!(fixture.state.focus, Some(windows[0]));
    physical(&mut fixture, "Alt_L", false);
    assert_eq!(fixture.state.focus, selected);
}

#[test]
fn with_binds_off_a_cycle_held_only_by_a_vanished_virtual_alt_closes_without_switching() {
    let mut fixture = Fixture::enabled();
    fixture.state.switcher.settings.command.clear();
    fixture.run(Step::Bind);
    for _ in 0..3 {
        fixture.run(Step::MapWindow);
    }
    fixture.run(Step::CreateKeyboard);
    fixture.run(Step::UploadKeymap {
        layout: "us".to_owned(),
    });
    physical(&mut fixture, "Alt_L", true);
    physical(&mut fixture, "Tab", true);
    physical(&mut fixture, "Tab", false);
    assert!(fixture.state.switcher.cycle.is_open());
    let focused = fixture.state.focus;
    // The virtual Alt takes over the hold: the physical one comes up, and
    // the cycle stays open because the seat still has Alt down.
    press_chord(&mut fixture, "us", &[("Alt_L", true)]);
    physical(&mut fixture, "Alt_L", false);
    assert!(
        fixture.state.switcher.cycle.is_open(),
        "the virtual Alt still holds the cycle"
    );
    fixture.run(Step::DestroyKeyboard);
    assert!(!fixture.state.switcher.cycle.is_open());
    assert_eq!(
        fixture.state.focus, focused,
        "the vanished keyboard's Alt coming up switched windows"
    );
}

#[test]
fn destroying_a_virtual_keyboard_leaves_an_ipc_cycle_alone() {
    let mut fixture = Fixture::with_binds();
    fixture.state.switcher.settings.command.clear();
    fixture.run(Step::Bind);
    for _ in 0..3 {
        fixture.run(Step::MapWindow);
    }
    fixture.run(Step::CreateKeyboard);
    fixture.run(Step::UploadKeymap {
        layout: "us".to_owned(),
    });
    press_chord(&mut fixture, "us", &[("a", true)]);
    fixture
        .state
        .run_shell(
            scoot_ipc::ShellAction::Switcher {
                step: scoot_ipc::SwitcherStep::Next,
                window: None,
            },
            super::super::super::switcher::Origin::Ipc,
        )
        .expect("an IPC step opens the switcher");
    let focused = fixture.state.focus;
    fixture.run(Step::DestroyKeyboard);
    assert!(
        fixture.state.switcher.cycle.is_open(),
        "an IPC cycle waits on no modifier, so a vanished keyboard leaves it be"
    );
    assert_eq!(fixture.state.focus, focused);
}
