use std::time::{Duration, Instant};

use super::*;

/// The reviewer's case: a tooltip fails as the pointer rests on a module,
/// and within the second a click on a binding whose program is missing
/// fails too. Both are said, and neither's count holds the other's.
#[cfg(feature = "popup")]
#[test]
fn a_tooltip_failure_then_an_action_failure_within_a_second_are_both_said() {
    let mut warned = Warned::default();
    let start = Instant::now();
    assert_eq!(warned.allow(Failure::Tooltip, start), Some(Held(0)));
    let click = start + Duration::from_millis(200);
    assert_eq!(warned.allow(Failure::Action, click), Some(Held(0)));
    assert_eq!(warned.allow(Failure::Action, click), None);
    let later = start + Duration::from_secs(2);
    assert_eq!(warned.allow(Failure::Tooltip, later), Some(Held(0)));
    assert_eq!(warned.allow(Failure::Action, later), Some(Held(1)));
}

/// No kind's line waits on another's: each says its first failure at once.
#[cfg(feature = "popup")]
#[test]
fn every_kind_says_its_first_failure_whatever_the_others_said() {
    let mut warned = Warned::default();
    let now = Instant::now();
    for kind in [
        Failure::Action,
        Failure::Popup,
        Failure::Draw,
        Failure::Hook,
        Failure::Activation,
        Failure::Tooltip,
    ] {
        assert_eq!(warned.allow(kind, now), Some(Held(0)), "{kind:?}");
    }
}

#[test]
fn one_kind_says_a_line_a_second_and_counts_the_rest() {
    let mut warned = Warned::default();
    let start = Instant::now();
    assert_eq!(warned.allow(Failure::Action, start), Some(Held(0)));
    for ms in [1, 300, 999] {
        let now = start + Duration::from_millis(ms);
        assert_eq!(warned.allow(Failure::Action, now), None, "{ms} ms");
    }
    let next = start + Duration::from_secs(1);
    assert_eq!(warned.allow(Failure::Action, next), Some(Held(3)));
    assert_eq!(warned.allow(Failure::Hook, next), Some(Held(0)));
}

#[test]
fn the_count_is_said_only_when_some_were_held() {
    assert_eq!(Held(0).to_string(), "");
    assert_eq!(Held(3).to_string(), " (3 more since)");
}

/// A clock that went backwards (an `Instant` from before the last line)
/// is too soon, never a panic.
#[test]
fn a_failure_dated_before_the_last_line_is_held() {
    let mut warned = Warned::default();
    let start = Instant::now() + Duration::from_secs(5);
    assert_eq!(warned.allow(Failure::Hook, start), Some(Held(0)));
    assert_eq!(
        warned.allow(Failure::Hook, start - Duration::from_secs(3)),
        None
    );
}
