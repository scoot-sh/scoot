//! Locking before the screens go dark (`lock_command/dark.rs`): with idle
//! locking on, the last lit output's power-off waits until the lock is
//! accepted, the locker exits, or the grace passes -- and never longer.
//!
//! The command is `sleep 30` where a test needs a locker that stays up
//! without locking; the lock itself comes from a `test_support` locker
//! client, as in the parent suite.

use super::*;
use crate::compositor::headless;
use crate::compositor::lock_command::dark::dark_wait_timeout;
use scoot_core::OutputId;

/// A two-output headless harness with idle locking on and `command`.
fn two_outputs(command: Vec<String>) -> (Harness<(), ()>, OutputId, OutputId) {
    let mut harness: Harness<(), ()> = Harness::headless(Appearance::default(), 100);
    headless::add_output(&mut harness.state, "headless-2", 100, 100).expect("a second output");
    configure(&mut harness, command, Duration::from_secs(3600));
    let ids: Vec<_> = harness
        .state
        .outputs
        .iter_with_ids()
        .map(|(id, _)| id)
        .collect();
    assert_eq!(ids.len(), 2);
    (harness, ids[0], ids[1])
}

fn sleeper() -> Vec<String> {
    vec!["sleep".to_owned(), "30".to_owned()]
}

/// The locker the hold waits for.
fn starting_pid(state: &State) -> u32 {
    state.lock_command.starting.expect("a locker starting").0
}

/// The order this exists for: the last screen stays lit until the lock is
/// in place, then goes dark. One of several going dark is not held.
#[test]
fn the_last_output_goes_dark_only_once_the_lock_is_accepted() {
    let (mut harness, first, last) = two_outputs(sleeper());

    harness.state.set_output_powered(first, false);
    assert!(
        harness.state.output_power.is_off(first),
        "one of two going dark is not held"
    );
    assert!(harness.state.lock_command.starting.is_none());

    harness.state.set_output_powered(last, false);
    let locker_pid = starting_pid(&harness.state);
    assert!(
        !harness.state.output_power.is_off(last),
        "the last screen must stay lit until the lock is in place"
    );
    assert!(harness.state.lock_command.dark_timer.is_some());
    // The daemon re-asserting "off" while held changes nothing.
    harness.state.set_output_powered(last, false);
    assert!(!harness.state.output_power.is_off(last));
    assert_eq!(harness.state.spawned_children.len(), 1);

    lock_session(&mut harness);
    assert!(
        harness.state.output_power.is_off(last),
        "the lock accepted, the held power-off goes ahead"
    );
    assert!(harness.state.lock_command.dark_wait.is_empty());
    assert!(harness.state.lock_command.dark_timer.is_none());
    kill_child(&mut harness.state, locker_pid);
}

/// A locker that exits without locking: the screens go dark (unlocked, as
/// before) at the sweep that reaps it, not at the grace.
#[test]
fn a_locker_that_exits_without_locking_releases_the_hold() {
    let (mut harness, first, last) = two_outputs(vec!["true".to_owned()]);
    harness.state.set_output_powered(first, false);
    harness.state.set_output_powered(last, false);
    assert!(!harness.state.output_power.is_off(last), "held");

    let deadline = Instant::now() + PATIENCE;
    while !harness.state.spawned_children.is_empty() {
        assert!(Instant::now() < deadline, "the locker was never reaped");
        harness.state.reap_children();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        harness.state.output_power.is_off(last),
        "the locker gone, nothing is left to wait for"
    );
    assert!(harness.state.lock_command.dark_timer.is_none());
    assert!(!harness.state.session_lock.is_locked());
}

/// A locker that hangs: the grace timer switches the screens off anyway.
#[test]
fn a_hung_locker_holds_the_screens_only_for_the_grace() {
    let (mut harness, first, last) = two_outputs(sleeper());
    harness.state.set_output_powered(first, false);
    harness.state.set_output_powered(last, false);
    let locker_pid = starting_pid(&harness.state);
    assert!(harness.state.lock_command.dark_timer.is_some());
    assert!(!harness.state.output_power.is_off(last));

    // The timer's own callback, driven by hand rather than waiting ten
    // seconds.
    assert!(matches!(
        dark_wait_timeout(Instant::now(), &mut (), &mut harness.state),
        TimeoutAction::Drop
    ));
    assert!(harness.state.output_power.is_off(last));
    assert!(harness.state.lock_command.dark_wait.is_empty());
    kill_child(&mut harness.state, locker_pid);
}

/// A command that cannot start holds nothing: waiting for a lock that can
/// never come would only keep the screens lit.
#[test]
fn a_command_that_cannot_start_holds_nothing() {
    let (mut harness, first, last) =
        two_outputs(vec!["/nonexistent/scoot-test-no-such-locker".to_owned()]);
    harness.state.set_output_powered(first, false);
    harness.state.set_output_powered(last, false);
    assert!(harness.state.output_power.is_off(last));
    assert!(harness.state.lock_command.dark_wait.is_empty());
    assert!(harness.state.lock_command.dark_timer.is_none());
}

/// Switching a held output back on drops its hold: the lock landing later
/// must not switch it off.
#[test]
fn switching_a_held_output_on_cancels_the_hold() {
    let (mut harness, first, last) = two_outputs(sleeper());
    harness.state.set_output_powered(first, false);
    harness.state.set_output_powered(last, false);
    let locker_pid = starting_pid(&harness.state);

    harness.state.set_output_powered(last, true);
    assert!(harness.state.lock_command.dark_wait.is_empty());
    assert!(harness.state.lock_command.dark_timer.is_none());
    lock_session(&mut harness);
    assert!(
        !harness.state.output_power.is_off(last),
        "a cancelled hold switches nothing off"
    );
    kill_child(&mut harness.state, locker_pid);
}

/// Already locked: the screens go dark at once and no locker runs.
#[test]
fn a_locked_session_goes_dark_at_once() {
    let mut harness: Harness<(), ()> = Harness::headless(Appearance::default(), 100);
    let (marker, command) = touch_command("dark-locked");
    configure(&mut harness, command, Duration::from_secs(3600));
    lock_session(&mut harness);
    let id = harness.state.outputs.primary_id().expect("an output");

    harness.state.set_output_powered(id, false);
    assert!(harness.state.output_power.is_off(id));
    assert_marker_never_appears(&marker);
}

#[test]
fn screens_going_dark_lock_nothing_with_idle_locking_off() {
    let mut harness: Harness<(), ()> = Harness::headless(Appearance::default(), 100);
    let (marker, command) = touch_command("dark-off");
    configure(&mut harness, command, Duration::ZERO);
    let id = harness.state.outputs.primary_id().expect("an output");

    harness.state.set_output_powered(id, false);
    assert!(harness.state.output_power.is_off(id));
    assert_marker_never_appears(&marker);
}

/// The held output is unplugged and another plugged in before the grace
/// ends: the release switches off nothing new and leaves no record of the
/// gone output as "off".
#[test]
fn an_output_unplugged_during_the_hold_is_skipped_at_release() {
    let (mut harness, first, last) = two_outputs(sleeper());
    harness.state.set_output_powered(first, false);
    harness.state.set_output_powered(last, false);
    let locker_pid = starting_pid(&harness.state);
    assert!(harness.state.lock_command.dark_wait.contains(&last));

    assert!(harness.state.remove_output(last), "the held output unplugs");
    headless::add_output(&mut harness.state, "headless-3", 100, 100).expect("a new output");
    let fresh = harness
        .state
        .outputs
        .iter_with_ids()
        .map(|(id, _)| id)
        .find(|&id| id != first)
        .expect("the new output");
    assert_ne!(fresh, last, "output ids are never reused");

    assert!(matches!(
        dark_wait_timeout(Instant::now(), &mut (), &mut harness.state),
        TimeoutAction::Drop
    ));
    assert!(
        !harness.state.output_power.is_off(fresh),
        "the new output was never asked to go dark"
    );
    assert!(
        !harness.state.output_power.off_ids().contains(&last),
        "no phantom off entry for the unplugged output"
    );
    kill_child(&mut harness.state, locker_pid);
}

/// Another child scoot started exits mid-hold: the locker is still up, so
/// the hold stands.
#[test]
fn an_unrelated_child_exiting_keeps_the_hold() {
    let (mut harness, first, last) = two_outputs(sleeper());
    harness.state.set_output_powered(first, false);
    harness.state.set_output_powered(last, false);
    let locker_pid = starting_pid(&harness.state);

    let other = harness
        .state
        .spawn_child(&["true".to_owned()])
        .expect("an unrelated child");
    let deadline = Instant::now() + PATIENCE;
    while harness.state.spawned_children.contains(&other) {
        assert!(Instant::now() < deadline, "the child was never reaped");
        harness.state.reap_children();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        !harness.state.output_power.is_off(last),
        "the locker is still starting, so the screen stays held"
    );
    assert!(harness.state.lock_command.dark_wait.contains(&last));
    kill_child(&mut harness.state, locker_pid);
}

/// Mid-hold, the other output comes back on and goes off again: with the
/// held one already waiting, it is the last lit output too, so it joins the
/// hold (no second locker) and both go dark when the lock lands.
#[test]
fn another_output_cycled_during_the_hold_joins_it() {
    let (mut harness, first, last) = two_outputs(sleeper());
    harness.state.set_output_powered(first, false);
    harness.state.set_output_powered(last, false);
    let locker_pid = starting_pid(&harness.state);

    harness.state.set_output_powered(first, true);
    assert!(!harness.state.output_power.is_off(first));
    harness.state.set_output_powered(first, false);
    assert!(
        !harness.state.output_power.is_off(first),
        "the other output joins the hold rather than going dark unlocked"
    );
    assert_eq!(harness.state.lock_command.dark_wait.len(), 2);
    assert_eq!(harness.state.spawned_children.len(), 1, "one locker");

    lock_session(&mut harness);
    assert!(harness.state.output_power.is_off(first));
    assert!(harness.state.output_power.is_off(last));
    kill_child(&mut harness.state, locker_pid);
}

/// An idle daemon re-asserting "off" on a screen already dark (after a
/// hold that ended unlocked) starts no locker and holds nothing.
#[test]
fn switching_a_dark_output_off_again_runs_nothing() {
    let mut harness: Harness<(), ()> = Harness::headless(Appearance::default(), 100);
    configure(
        &mut harness,
        vec!["true".to_owned()],
        Duration::from_secs(3600),
    );
    let id = harness.state.outputs.primary_id().expect("an output");
    harness.state.set_output_powered(id, false);
    let deadline = Instant::now() + PATIENCE;
    while !harness.state.output_power.is_off(id) {
        assert!(Instant::now() < deadline, "the hold never ended");
        harness.state.reap_children();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(harness.state.spawned_children.is_empty());

    harness.state.set_output_powered(id, false);
    assert!(
        harness.state.spawned_children.is_empty(),
        "no second locker for a screen already dark"
    );
    assert!(harness.state.lock_command.dark_wait.is_empty());
    assert!(harness.state.lock_command.dark_timer.is_none());
}
