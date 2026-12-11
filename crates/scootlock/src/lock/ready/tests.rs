use std::time::{Duration, Instant};

use super::{READY_GRACE, Verdict, verdict};

#[test]
fn nothing_is_ready_before_the_compositor_confirms_the_lock() {
    let now = Instant::now();
    assert_eq!(verdict(None, true, now), Verdict::Wait(None));
    assert_eq!(verdict(None, false, now), Verdict::Wait(None));
}

#[test]
fn a_frame_shown_on_every_output_after_the_lock_is_ready_at_once() {
    let at = Instant::now();
    assert_eq!(verdict(Some(at), true, at), Verdict::Shown);
}

#[test]
fn an_output_not_yet_shown_waits_until_the_grace_ends() {
    let at = Instant::now();
    let soon = at + Duration::from_millis(500);
    assert_eq!(
        verdict(Some(at), false, soon),
        Verdict::Wait(Some(at + READY_GRACE))
    );
}

#[test]
fn an_output_that_never_shows_is_ready_anyway_at_the_grace() {
    let at = Instant::now();
    assert_eq!(verdict(Some(at), false, at + READY_GRACE), Verdict::Grace);
    assert_eq!(
        verdict(Some(at), false, at + READY_GRACE + Duration::from_secs(60)),
        Verdict::Grace
    );
}

#[test]
fn the_grace_is_short_enough_for_the_wrappers_bound() {
    // The Nix wrapper gives up after 5 s; the compositor may take up to
    // 1 s to confirm the lock. The grace must fit well inside both.
    assert!(READY_GRACE <= Duration::from_secs(2));
}
