//! The power row's state, from the outcomes: Suspend acts at once,
//! Restart and Shut down arm a confirm with Cancel focused, the action
//! goes through once and never inside the guard, Cancel, Escape, a Tab
//! out and the revert close it with nothing done, an action not offered
//! does nothing, and nothing is ever performed on the widget's own.

use super::auth_chain::{
    AuthChain, ChainOutcome, KEY_ISO_LEFT_TAB, KEY_KP_SPACE, KEY_SPACE, KeyMods, Stop, StopKind,
};
use super::line::{KEY_ESCAPE, KEY_KP_ENTER, KEY_RETURN, KEY_TAB};
use super::power::{ConfirmFocus, PowerAction, PowerActions, PowerCan, PowerOutcome};
use crate::surface::auth::{CONFIRM_GUARD_MS, CONFIRM_REVERT_MS};

const NONE: KeyMods = KeyMods {
    shift: false,
    ctrl: false,
    alt: false,
    logo: false,
};
const SHIFT: KeyMods = KeyMods {
    shift: true,
    ..NONE
};
const CTRL: KeyMods = KeyMods { ctrl: true, ..NONE };

/// A clock start far from zero, so wrapping arithmetic is exercised.
const T0: u32 = 1_000_000;

fn row() -> PowerActions {
    PowerActions::new(PowerCan::default())
}

/// The row with `action` armed at [`T0`].
fn armed(action: PowerAction) -> PowerActions {
    let mut p = row();
    assert_eq!(p.press(action, T0), PowerOutcome::Armed(action));
    p
}

// Outcome 1: Suspend acts at once.

#[test]
fn suspend_is_performed_at_once_with_no_confirm() {
    let mut p = row();
    assert_eq!(
        p.press(PowerAction::Suspend, T0),
        PowerOutcome::Perform(PowerAction::Suspend)
    );
    assert_eq!(p.armed(), None);
    assert_eq!(p.next_wake(T0), None, "nothing left to wake for");
}

// Outcome 2: Restart and Shut down arm the confirm, Cancel focused.

#[test]
fn restart_and_shut_down_arm_a_confirm_with_cancel_focused_and_perform_nothing() {
    for action in [PowerAction::Restart, PowerAction::ShutDown] {
        let p = armed(action);
        assert_eq!(p.armed(), Some(action));
        assert_eq!(p.confirm_focus(), Some(ConfirmFocus::Cancel));
        assert!(p.stop(action).open, "its chain stop is open");
    }
}

#[test]
fn the_confirm_asks_in_the_words_the_lab_uses() {
    assert_eq!(PowerAction::Restart.question(), "Restart now?");
    assert_eq!(PowerAction::ShutDown.question(), "Shut down now?");
    let labels = PowerAction::ALL.map(PowerAction::label);
    assert_eq!(labels, ["Suspend", "Restart", "Shut down"]);
    assert!(!labels.contains(&"Reboot"), "Restart, never Reboot");
}

#[test]
fn while_a_confirm_is_open_the_row_takes_no_press() {
    let mut p = armed(PowerAction::Restart);
    let later = T0 + CONFIRM_GUARD_MS + 1;
    for action in PowerAction::ALL {
        assert_eq!(p.press(action, later), PowerOutcome::Ignored, "{action:?}");
    }
    assert_eq!(p.armed(), Some(PowerAction::Restart));
}

// Outcome 3: the action goes through exactly once.

#[test]
fn the_confirms_action_is_performed_once_and_closes_it() {
    for action in [PowerAction::Restart, PowerAction::ShutDown] {
        let mut p = armed(action);
        let at = T0 + CONFIRM_GUARD_MS;
        assert_eq!(p.confirm(at), PowerOutcome::Perform(action));
        assert_eq!(p.armed(), None);
        assert_eq!(p.confirm(at + 1), PowerOutcome::Ignored, "only once");
        assert!(!p.stop(action).open);
    }
}

#[test]
fn enter_or_space_on_the_focused_action_performs_it() {
    for key in [KEY_RETURN, KEY_KP_ENTER, KEY_SPACE, KEY_KP_SPACE] {
        let mut p = armed(PowerAction::ShutDown);
        assert_eq!(p.key(KEY_TAB, NONE, T0 + 10), PowerOutcome::Moved);
        assert_eq!(p.confirm_focus(), Some(ConfirmFocus::Action));
        assert_eq!(
            p.key(key, NONE, T0 + CONFIRM_GUARD_MS + 10),
            PowerOutcome::Perform(PowerAction::ShutDown),
            "{key:#x}"
        );
    }
}

// Outcome 4: the guard.

#[test]
fn an_activation_inside_the_guard_is_ignored_and_the_confirm_stays_open() {
    for action in [PowerAction::Restart, PowerAction::ShutDown] {
        for dt in [0, 1, 150, CONFIRM_GUARD_MS - 1] {
            let mut p = armed(action);
            assert_eq!(
                p.confirm(T0 + dt),
                PowerOutcome::Ignored,
                "{action:?} +{dt}"
            );
            assert_eq!(p.armed(), Some(action));
            // And from the keyboard, focus on the action.
            let mut p = armed(action);
            p.key(KEY_TAB, NONE, T0);
            assert_eq!(p.key(KEY_RETURN, NONE, T0 + dt), PowerOutcome::Ignored);
            assert_eq!(p.armed(), Some(action));
        }
        let mut p = armed(action);
        assert_eq!(
            p.confirm(T0 + CONFIRM_GUARD_MS),
            PowerOutcome::Perform(action),
            "the guard ends at its length"
        );
    }
}

#[test]
fn a_double_click_on_the_row_button_never_carries_through() {
    // The second click of a double click lands where the confirm now is.
    let mut p = row();
    assert_eq!(
        p.press(PowerAction::ShutDown, T0),
        PowerOutcome::Armed(PowerAction::ShutDown)
    );
    assert_eq!(p.confirm(T0 + 120), PowerOutcome::Ignored);
    // A double Enter: the second lands on Cancel, which closes it.
    let mut p = row();
    p.press(PowerAction::Restart, T0);
    assert_eq!(
        p.key(KEY_RETURN, NONE, T0 + 60),
        PowerOutcome::Disarmed(PowerAction::Restart)
    );
}

#[test]
fn a_stamp_just_before_the_arming_reads_as_inside_the_guard() {
    // Two clocks read out of order: `now` a little before `at`.
    let mut p = armed(PowerAction::ShutDown);
    assert_eq!(p.confirm(T0 - 3), PowerOutcome::Ignored);
    // Across the clock's wrap, the guard still counts from the arming.
    let mut p = row();
    let at = u32::MAX - 100;
    p.press(PowerAction::ShutDown, at);
    assert_eq!(p.confirm(at.wrapping_add(200)), PowerOutcome::Ignored);
    assert_eq!(
        p.confirm(at.wrapping_add(CONFIRM_GUARD_MS + 300)),
        PowerOutcome::Perform(PowerAction::ShutDown)
    );
}

// Outcome 5: Cancel, Escape and the revert do nothing.

#[test]
fn cancel_escape_and_the_revert_close_the_confirm_with_nothing_done() {
    for action in [PowerAction::Restart, PowerAction::ShutDown] {
        let mut p = armed(action);
        assert_eq!(p.cancel(), PowerOutcome::Disarmed(action));
        let mut p = armed(action);
        assert_eq!(
            p.key(KEY_ESCAPE, NONE, T0 + 5_000),
            PowerOutcome::Disarmed(action)
        );
        // Escape with focus on the action, past the guard: still nothing.
        let mut p = armed(action);
        p.key(KEY_TAB, NONE, T0);
        assert_eq!(
            p.key(KEY_ESCAPE, NONE, T0 + 5_000),
            PowerOutcome::Disarmed(action)
        );
        for key in [KEY_RETURN, KEY_SPACE] {
            let mut p = armed(action);
            assert_eq!(p.key(key, NONE, T0 + 5_000), PowerOutcome::Disarmed(action));
        }
        let mut p = armed(action);
        assert_eq!(p.tick(T0 + CONFIRM_REVERT_MS - 1), PowerOutcome::Ignored);
        assert_eq!(
            p.tick(T0 + CONFIRM_REVERT_MS),
            PowerOutcome::Disarmed(action)
        );
        assert_eq!(p.armed(), None);
    }
    assert_eq!(row().cancel(), PowerOutcome::Ignored);
}

#[test]
fn any_key_or_pointer_press_restarts_the_revert() {
    let mut p = armed(PowerAction::ShutDown);
    p.input(T0 + 9_000);
    assert_eq!(p.tick(T0 + CONFIRM_REVERT_MS + 100), PowerOutcome::Ignored);
    assert_eq!(p.next_wake(T0 + 9_500), Some(CONFIRM_REVERT_MS - 500));
    // A swallowed key counts as input too.
    assert_eq!(
        p.key(u32::from(b'a'), NONE, T0 + 18_000),
        PowerOutcome::Ignored
    );
    assert_eq!(p.tick(T0 + 27_999), PowerOutcome::Ignored);
    assert_eq!(
        p.tick(T0 + 28_000),
        PowerOutcome::Disarmed(PowerAction::ShutDown)
    );
    // A guarded activation is input as well.
    let mut p = armed(PowerAction::Restart);
    p.confirm(T0 + 100);
    assert_eq!(p.next_wake(T0 + 100), Some(CONFIRM_REVERT_MS));
}

#[test]
fn input_after_the_wait_ran_out_finds_the_confirm_closed_even_with_no_tick_between() {
    let late = T0 + CONFIRM_REVERT_MS + 1;
    for action in [PowerAction::Restart, PowerAction::ShutDown] {
        // The action, from the pointer or from Enter on it: never performed.
        let mut p = armed(action);
        assert_eq!(p.confirm(late), PowerOutcome::Disarmed(action));
        assert_eq!(p.armed(), None);
        let mut p = armed(action);
        // Tab to the action at the arming, then nothing for the wait.
        p.key(KEY_TAB, NONE, T0);
        assert_eq!(
            p.key(KEY_RETURN, NONE, late),
            PowerOutcome::Disarmed(action)
        );
        assert_eq!(p.armed(), None);
        // Any other key, a pointer press, a row press: closed, not kept.
        let mut p = armed(action);
        assert_eq!(
            p.key(u32::from(b'a'), NONE, late),
            PowerOutcome::Disarmed(action)
        );
        let mut p = armed(action);
        assert_eq!(p.input(late), PowerOutcome::Disarmed(action));
        assert_eq!(p.tick(late + 1), PowerOutcome::Ignored, "already closed");
        let mut p = armed(action);
        assert_eq!(
            p.press(PowerAction::Suspend, late),
            PowerOutcome::Disarmed(action)
        );
        // Just before the deadline, the input still counts and keeps it.
        let mut p = armed(action);
        assert_eq!(p.input(late - 2), PowerOutcome::Ignored);
        assert_eq!(p.armed(), Some(action));
    }
}

#[test]
fn the_revert_is_the_only_wake_and_it_draws_no_countdown() {
    let p = row();
    assert_eq!(p.next_wake(T0), None, "the row at rest never wakes");
    let p = armed(PowerAction::Restart);
    assert_eq!(p.next_wake(T0), Some(CONFIRM_REVERT_MS));
    assert_eq!(p.next_wake(T0 + 4_000), Some(CONFIRM_REVERT_MS - 4_000));
    assert_eq!(p.next_wake(T0 + 60_000), Some(0), "overdue: tick now");
    // Ticks before the revert change nothing a frame would draw.
    let mut q = p;
    for ms in (0..CONFIRM_REVERT_MS).step_by(250) {
        assert_eq!(q.tick(T0 + ms), PowerOutcome::Ignored);
        assert_eq!(q, p, "state unchanged at +{ms}");
    }
}

// Outcome 6: focus inside the confirm and leaving it.

#[test]
fn tab_walks_cancel_then_the_action_and_passes_at_either_end() {
    let mut p = armed(PowerAction::Restart);
    assert_eq!(p.key(KEY_ISO_LEFT_TAB, NONE, T0), PowerOutcome::Pass);
    assert_eq!(p.key(KEY_TAB, SHIFT, T0), PowerOutcome::Pass);
    assert_eq!(p.confirm_focus(), Some(ConfirmFocus::Cancel));
    assert_eq!(p.key(KEY_TAB, NONE, T0), PowerOutcome::Moved);
    assert_eq!(p.confirm_focus(), Some(ConfirmFocus::Action));
    assert_eq!(p.key(KEY_TAB, NONE, T0), PowerOutcome::Pass);
    assert_eq!(p.key(KEY_ISO_LEFT_TAB, NONE, T0), PowerOutcome::Moved);
    assert_eq!(p.confirm_focus(), Some(ConfirmFocus::Cancel));
    // A Tab with Ctrl is a shortcut, not a move: swallowed.
    assert_eq!(p.key(KEY_TAB, CTRL, T0), PowerOutcome::Ignored);
    assert_eq!(
        p.armed(),
        Some(PowerAction::Restart),
        "a Pass closes nothing"
    );
}

#[test]
fn with_nothing_armed_every_key_is_the_chains() {
    let mut p = row();
    for key in [KEY_TAB, KEY_ESCAPE, KEY_RETURN, KEY_SPACE, u32::from(b'x')] {
        assert_eq!(p.key(key, NONE, T0), PowerOutcome::Pass);
    }
}

#[test]
fn other_keys_are_swallowed_while_the_confirm_is_open() {
    let mut p = armed(PowerAction::ShutDown);
    for key in [u32::from(b'x'), 0xff52, 0xff54, KEY_RETURN] {
        let mods = if key == KEY_RETURN { CTRL } else { NONE };
        assert_eq!(
            p.key(key, mods, T0 + 5_000),
            PowerOutcome::Ignored,
            "{key:#x}"
        );
    }
    assert_eq!(p.armed(), Some(PowerAction::ShutDown));
}

/// The greeter's chain: the field, then the three power buttons.
fn chain(p: &PowerActions) -> AuthChain {
    let mut stops = [Stop::new(StopKind::Field); 4];
    for action in PowerAction::ALL {
        stops[1 + action.index()] = p.stop(action);
    }
    AuthChain::new(&stops)
}

#[test]
fn the_confirm_closes_in_place_with_focus_back_on_the_button_that_opened_it() {
    let mut p = row();
    let mut c = chain(&p);
    // Tab twice to Restart, Enter arms it.
    c.key(KEY_TAB, NONE, "");
    assert_eq!(c.key(KEY_TAB, NONE, ""), ChainOutcome::Moved(2));
    assert_eq!(c.key(KEY_RETURN, NONE, "\r"), ChainOutcome::Activate(2));
    assert_eq!(
        p.press(PowerAction::Restart, T0),
        PowerOutcome::Armed(PowerAction::Restart)
    );
    c.set_stop(2, p.stop(PowerAction::Restart));
    // Escape goes to the confirm first and closes it; the chain's focus
    // never left the Restart stop, ring and all.
    assert_eq!(
        p.key(KEY_ESCAPE, NONE, T0 + 50),
        PowerOutcome::Disarmed(PowerAction::Restart)
    );
    c.set_stop(2, p.stop(PowerAction::Restart));
    assert_eq!(c.focused(), Some(2));
    assert!(c.ring_on(2));
}

#[test]
fn a_tab_out_of_the_confirm_leaves_through_the_chain_and_closes_it() {
    let mut p = row();
    let mut c = chain(&p);
    assert_eq!(c.pointer_focus(3), ChainOutcome::Moved(3));
    p.press(PowerAction::ShutDown, T0);
    c.set_stop(3, p.stop(PowerAction::ShutDown));
    assert_eq!(p.key(KEY_TAB, NONE, T0), PowerOutcome::Moved);
    assert_eq!(p.key(KEY_TAB, NONE, T0), PowerOutcome::Pass);
    match c.key(KEY_TAB, NONE, "") {
        ChainOutcome::LeftOpen { closed: 3, to } => {
            assert_ne!(to, 3);
            assert_eq!(p.cancel(), PowerOutcome::Disarmed(PowerAction::ShutDown));
        }
        other => panic!("expected LeftOpen from the Shut down stop, got {other:?}"),
    }
    assert!(!p.stop(PowerAction::ShutDown).open);
}

#[test]
fn a_click_away_from_the_confirm_leaves_through_the_chain_and_closes_it() {
    let mut p = row();
    let mut c = chain(&p);
    assert_eq!(c.pointer_focus(3), ChainOutcome::Moved(3));
    p.press(PowerAction::ShutDown, T0);
    c.set_stop(3, p.stop(PowerAction::ShutDown));
    // The pointer picks the password field (stop 0) with the confirm armed.
    match c.pointer_focus(0) {
        ChainOutcome::LeftOpen { closed: 3, to: 0 } => {
            assert_eq!(p.cancel(), PowerOutcome::Disarmed(PowerAction::ShutDown));
        }
        other => panic!("expected LeftOpen from the Shut down stop, got {other:?}"),
    }
    assert!(!p.stop(PowerAction::ShutDown).open);
    assert!(!c.stop(3).unwrap().open);
}

// Outcome 7: an action not offered.

#[test]
fn an_action_not_offered_is_disabled_skipped_and_does_nothing() {
    for action in PowerAction::ALL {
        let mut can = PowerCan::default();
        match action {
            PowerAction::Suspend => can.suspend = false,
            PowerAction::Restart => can.restart = false,
            PowerAction::ShutDown => can.shut_down = false,
        }
        let mut p = PowerActions::new(can);
        assert!(!p.allows(action));
        assert!(!p.stop(action).enabled, "the chain skips it");
        assert_eq!(p.press(action, T0), PowerOutcome::Ignored);
        assert_eq!(p.armed(), None);
        for other in PowerAction::ALL.into_iter().filter(|o| *o != action) {
            assert!(p.stop(other).enabled, "{other:?} stays");
        }
    }
}

#[test]
fn withdrawing_the_armed_action_closes_its_confirm_and_others_keep_it() {
    let mut p = armed(PowerAction::ShutDown);
    let mut can = PowerCan {
        restart: false,
        ..PowerCan::default()
    };
    assert_eq!(
        p.set_can(can),
        PowerOutcome::Ignored,
        "Restart is not armed"
    );
    assert_eq!(p.armed(), Some(PowerAction::ShutDown));
    can.shut_down = false;
    assert_eq!(
        p.set_can(can),
        PowerOutcome::Disarmed(PowerAction::ShutDown)
    );
    assert_eq!(p.confirm(T0 + 5_000), PowerOutcome::Ignored);
}

// Outcome 8: the widget never acts on its own.

#[test]
fn nothing_is_ever_performed_without_an_activation() {
    // Every tick, wake and swallowed key over a long sweep, armed both
    // ways, never yields Perform.
    for action in [PowerAction::Restart, PowerAction::ShutDown] {
        for focus_action in [false, true] {
            let mut p = armed(action);
            if focus_action {
                p.key(KEY_TAB, NONE, T0);
            }
            for ms in (0..40_000u32).step_by(37) {
                let now = T0.wrapping_add(ms);
                assert!(!matches!(p.tick(now), PowerOutcome::Perform(_)));
                assert!(!matches!(
                    p.key(u32::from(b'q'), NONE, now),
                    PowerOutcome::Perform(_)
                ));
                let _ = p.next_wake(now);
                p.input(now);
            }
        }
    }
    // Over a whole wrap of the clock, ticks alone close it, never act.
    let mut p = armed(PowerAction::ShutDown);
    for step in 0..=64u32 {
        let now = T0.wrapping_add(step.wrapping_mul(u32::MAX / 64));
        assert!(!matches!(p.tick(now), PowerOutcome::Perform(_)));
    }
}
