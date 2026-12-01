//! An open window switcher and a virtual keyboard with `[virtual_input]
//! binds` on: the virtual keys reach the cycle the way physical ones do
//! (`input::key`) -- Escape cancels, Return commits, the arrows step, and
//! any other key cancels it and goes where it would have.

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
