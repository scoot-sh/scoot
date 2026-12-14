//! One attempt's timing: the busy line's delay and stop, a refusal held
//! until the busy state has shown its minimum, the shake started where it
//! landed, and a whole attempt driven from a frame loop with the field's
//! clock that goes idle once it settles.

use super::attempt::{Answer, Attempt, Busy};
use super::field::{FieldPainter, MaskState, PasswordFieldState};
use super::field_motion::FieldClock;
use super::field_tests::{afterglow, view};
use crate::surface::auth::{BUSY_DELAY_MS, BUSY_MIN_MS, BUSY_STOP_MS, SHAKE};

#[test]
fn checking_shows_the_busy_line_after_its_delay_and_stops_at_ten_seconds() {
    let mut a = Attempt::new();
    assert!(a.submit(1000));
    let f = a.observe(1000);
    assert_eq!(f.state, Some(PasswordFieldState::Checking));
    assert_eq!((f.elapsed_ms, f.busy), (0, Some(Busy::Waiting)));
    assert_eq!(f.wake_ms, Some(BUSY_DELAY_MS));
    let f = a.observe(1000 + BUSY_DELAY_MS);
    assert_eq!(f.busy, Some(Busy::Spinning));
    assert_eq!(f.wake_ms, Some(BUSY_STOP_MS - BUSY_DELAY_MS));
    let f = a.observe(1000 + BUSY_STOP_MS);
    assert_eq!(f.busy, Some(Busy::Stalled));
    assert_eq!(f.wake_ms, None, "a hung PAM wakes nothing");
    // Stalled for good: a clock that wraps never restarts the spinner.
    let f = a.observe(999);
    assert_eq!(f.busy, Some(Busy::Stalled));
    assert!(f.elapsed_ms >= BUSY_STOP_MS);
}

#[test]
fn a_quick_refusal_fails_at_once() {
    let mut a = Attempt::new();
    a.submit(0);
    a.answer(120, Answer::Refused);
    let f = a.observe(120);
    assert_eq!(f.landed, Some(Answer::Refused));
    assert_eq!(f.state, Some(PasswordFieldState::Failed));
    assert_eq!(f.elapsed_ms, 0);
    assert_eq!(a.observe(121).landed, None, "reported once");
}

#[test]
fn a_refusal_after_the_spinner_shows_waits_for_its_minimum_then_shakes() {
    let mut a = Attempt::new();
    a.submit(0);
    a.answer(350, Answer::Refused);
    let due = BUSY_DELAY_MS + BUSY_MIN_MS;
    let f = a.observe(350);
    assert_eq!(f.state, Some(PasswordFieldState::Checking));
    assert_eq!(f.busy, Some(Busy::Spinning));
    assert_eq!(f.landed, None);
    assert_eq!(f.wake_ms, Some(due - 350));
    assert_eq!(a.observe(due - 1).wake_ms, Some(1));
    let f = a.observe(due);
    assert_eq!(f.landed, Some(Answer::Refused));
    assert_eq!(
        (f.state, f.elapsed_ms),
        (Some(PasswordFieldState::Failed), 0)
    );
    // A late frame: the shake started when the answer was due.
    let mut b = Attempt::new();
    b.submit(0);
    b.answer(350, Answer::Refused);
    let f = b.observe(due + 50);
    assert_eq!(
        (f.state, f.elapsed_ms),
        (Some(PasswordFieldState::Failed), 50)
    );
}

#[test]
fn an_acceptance_and_a_late_refusal_land_at_once() {
    let mut a = Attempt::new();
    a.submit(0);
    a.answer(350, Answer::Accepted);
    let f = a.observe(350);
    assert_eq!(f.landed, Some(Answer::Accepted));
    assert_eq!(f.state, None);
    let mut b = Attempt::new();
    b.submit(0);
    b.answer(BUSY_DELAY_MS + BUSY_MIN_MS, Answer::Refused);
    assert_eq!(
        b.observe(BUSY_DELAY_MS + BUSY_MIN_MS).landed,
        Some(Answer::Refused)
    );
    // A stalled attempt's answer lands at once too.
    let mut c = Attempt::new();
    c.submit(0);
    c.observe(BUSY_STOP_MS + 5);
    c.answer(BUSY_STOP_MS + 9, Answer::LockedOut);
    let f = c.observe(BUSY_STOP_MS + 9);
    assert_eq!(f.state, Some(PasswordFieldState::Lockout));
    assert_eq!(f.wake_ms, None);
}

#[test]
fn one_attempt_at_a_time_and_none_during_a_lockout() {
    let mut a = Attempt::new();
    assert!(a.submit(0));
    assert!(!a.submit(10), "already checking");
    a.answer(20, Answer::LockedOut);
    a.observe(20);
    assert!(!a.submit(30), "locked out");
    // An answer with nothing in flight is ignored.
    a.answer(40, Answer::Accepted);
    assert_eq!(a.observe(40).state, Some(PasswordFieldState::Lockout));
    a.clear();
    assert_eq!(a.observe(50).state, None);
    assert!(a.submit(60));
    a.answer(70, Answer::Refused);
    a.observe(70);
    // Retrying from a failure is allowed.
    assert!(a.submit(2000));
}

#[test]
fn a_failure_settles_and_never_shakes_again() {
    // Near the top of the clock, so the stamps themselves wrap.
    let since = u32::MAX - 100;
    let mut a = Attempt::new();
    a.submit(since.wrapping_sub(10));
    a.answer(since, Answer::Refused);
    assert_eq!(a.observe(since).elapsed_ms, 0);
    let f = a.observe(since.wrapping_add(SHAKE.ms));
    assert!(f.elapsed_ms >= SHAKE.ms);
    assert_eq!(f.wake_ms, None);
    // 2^32 ms later the clock reads 50 ms past the failure again: still
    // past the shake.
    let f = a.observe(since.wrapping_add(50));
    assert!(f.elapsed_ms >= SHAKE.ms, "shook again: {}", f.elapsed_ms);
}

#[test]
fn a_stalled_attempt_stays_stalled_when_the_clock_wraps() {
    let since = u32::MAX - 100;
    let mut a = Attempt::new();
    a.submit(since);
    assert_eq!(
        a.observe(since.wrapping_add(BUSY_STOP_MS)).busy,
        Some(Busy::Stalled)
    );
    // 2^32 ms later the clock reads 50 ms past Enter again.
    let f = a.observe(since.wrapping_add(50));
    assert_eq!(f.busy, Some(Busy::Stalled), "the spinner restarted");
    assert_eq!(f.wake_ms, None);
    assert!(f.elapsed_ms >= BUSY_STOP_MS);
}

/// An answer after a stall lands at once, even when the clock has come
/// round to read inside the busy minimum again: the stall has shown the
/// busy state far longer than its minimum.
#[test]
fn an_answer_after_a_stall_lands_at_once_when_the_clock_wraps() {
    for answer in [Answer::Refused, Answer::LockedOut] {
        let since = u32::MAX - 100;
        let mut a = Attempt::new();
        a.submit(since);
        assert_eq!(
            a.observe(since.wrapping_add(BUSY_STOP_MS)).busy,
            Some(Busy::Stalled)
        );
        // 2^32 ms later the clock reads just past the busy line's start,
        // where a fresh attempt would hold a refusal.
        let now = since.wrapping_add(BUSY_DELAY_MS + 10);
        a.answer(now, answer);
        let f = a.observe(now);
        assert_eq!(f.landed, Some(answer), "held after a stall");
        assert_ne!(f.state, Some(PasswordFieldState::Checking));
        assert_eq!(f.elapsed_ms, 0, "the failure starts when it landed");
    }
}

#[test]
fn a_refusal_at_the_delay_is_held_and_one_at_the_minimum_lands() {
    // Exactly at the delay the spinner is showing: hold the refusal.
    let mut a = Attempt::new();
    a.submit(1000);
    a.answer(1000 + BUSY_DELAY_MS, Answer::Refused);
    let f = a.observe(1000 + BUSY_DELAY_MS);
    assert_eq!(f.landed, None);
    assert_eq!(f.busy, Some(Busy::Spinning));
    assert_eq!(f.wake_ms, Some(BUSY_MIN_MS));
    // A millisecond sooner it lands at once.
    let mut b = Attempt::new();
    b.submit(1000);
    b.answer(1000 + BUSY_DELAY_MS - 1, Answer::Refused);
    assert_eq!(
        b.observe(1000 + BUSY_DELAY_MS - 1).landed,
        Some(Answer::Refused)
    );
    // Exactly when the spinner has had its minimum the refusal lands at
    // once, before any frame: a retry is open straight away.
    let mut c = Attempt::new();
    c.submit(1000);
    let due = 1000 + BUSY_DELAY_MS + BUSY_MIN_MS;
    c.answer(due, Answer::Refused);
    assert!(c.submit(due), "the refusal is still held");
}

/// A frame stamped a little before the event it follows (two clocks read
/// out of order) is "not started yet", never a huge elapsed time.
#[test]
fn a_frame_stamped_before_enter_is_not_a_stall() {
    let mut a = Attempt::new();
    a.submit(1000);
    let f = a.observe(999);
    assert_eq!((f.busy, f.elapsed_ms), (Some(Busy::Waiting), 0));
    assert_eq!(f.wake_ms, Some(BUSY_DELAY_MS));
    assert_eq!(a.observe(1000 + BUSY_DELAY_MS).busy, Some(Busy::Spinning));
    // A held answer and a failure read the same way.
    a.answer(1000 + BUSY_DELAY_MS + 10, Answer::Refused);
    let f = a.observe(1000 + BUSY_DELAY_MS + 9);
    assert_eq!(f.landed, None);
    let due = 1000 + BUSY_DELAY_MS + BUSY_MIN_MS;
    assert_eq!(a.observe(due).landed, Some(Answer::Refused));
    let f = a.observe(due - 1);
    assert_eq!(
        (f.state, f.elapsed_ms),
        (Some(PasswordFieldState::Failed), 0)
    );
}

/// A whole attempt from a frame loop: frames only while something moves
/// (the spinner, the held answer, the shake), and none once the failure
/// has settled, with or without reduced motion.
#[test]
fn a_frame_loop_runs_the_spinner_then_the_shake_then_goes_idle() {
    for reduced in [false, true] {
        let painter = FieldPainter::new(afterglow(), 1.0);
        let mut clock = FieldClock::new();
        let mut attempt = Attempt::new();
        let mask = MaskState::new(8, 8, false);
        let mut v = view(PasswordFieldState::Typing);
        v.reduced_motion = reduced;
        clock.observe(&painter, 0, &v, mask, (20, 20));
        attempt.submit(100);
        // PAM answers at 450 ms, inside the spinner's minimum.
        let mut now = 100u32;
        let mut frames = 0;
        let mut shake_frames = 0;
        let mut busy_seen = false;
        let mut landed_at = None;
        let mut answered = false;
        loop {
            if now >= 450 && !answered {
                attempt.answer(450, Answer::Refused);
                answered = true;
            }
            let a = attempt.observe(now);
            if a.landed.is_some() {
                landed_at = Some(now);
            }
            busy_seen |= a.busy == Some(Busy::Spinning);
            v.state = a.state.unwrap_or(PasswordFieldState::Typing);
            v.elapsed_ms = a.elapsed_ms;
            let f = clock.observe(&painter, now, &v, mask, (20, 20));
            frames += 1;
            if v.state == PasswordFieldState::Failed && f.damage.width > 0 {
                shake_frames += 1;
            }
            let wake = [a.wake_ms, f.wake_ms].into_iter().flatten().min();
            let Some(wake) = wake else { break };
            // A frame every 16 ms while something moves, sooner when a
            // wake asks; PAM's answer is an event at 450 ms.
            let mut step = if wake == 0 { 16 } else { wake.min(16) };
            if !answered && now + step > 450 {
                step = 450 - now;
            }
            now += step;
            assert!(frames < 2000, "the loop goes idle");
        }
        assert!(busy_seen, "the busy line showed");
        assert_eq!(landed_at, Some(BUSY_DELAY_MS + BUSY_MIN_MS + 100));
        assert_eq!(v.state, PasswordFieldState::Failed);
        if reduced {
            assert!(
                shake_frames <= 2,
                "no shake under reduced motion: {shake_frames}"
            );
        } else {
            // 360 ms of shake at 16 ms a frame.
            assert!(
                (18..=26).contains(&shake_frames),
                "{shake_frames} shake frames"
            );
        }
        assert!(now < 100 + BUSY_DELAY_MS + BUSY_MIN_MS + SHAKE.ms + 200);
    }
}

/// Weeks without a frame (the outputs asleep) end the shake, stall a
/// hung check and keep a lockout: the next frame sees them settled, and
/// nothing asks for another.
#[test]
fn weeks_without_a_frame_settle_every_phase() {
    const DAYS_25: u32 = 25 * 86_400_000;
    let mut failed = Attempt::new();
    failed.submit(1000);
    failed.answer(1010, Answer::Refused);
    let f = failed.observe(1010 + DAYS_25);
    assert_eq!(f.state, Some(PasswordFieldState::Failed));
    assert!(f.elapsed_ms >= SHAKE.ms, "shaking 25 days on");
    assert_eq!(f.wake_ms, None);

    let mut hung = Attempt::new();
    hung.submit(1000);
    let f = hung.observe(1000 + DAYS_25);
    assert_eq!((f.busy, f.wake_ms), (Some(Busy::Stalled), None));

    let mut locked = Attempt::new();
    locked.submit(1000);
    locked.answer(1010, Answer::LockedOut);
    let f = locked.observe(1010 + DAYS_25);
    assert_eq!(f.state, Some(PasswordFieldState::Lockout));
    assert_eq!(f.elapsed_ms, DAYS_25);
}
