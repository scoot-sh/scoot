use std::time::{Duration, Instant};

use super::{FIELD_FRAME, FieldDrive};

#[test]
fn a_turn_that_painted_no_card_keeps_the_deadline_it_had() {
    let now = Instant::now();
    let before = Some(now + Duration::from_millis(5));
    let mut drive = FieldDrive::default();
    drive.begin(10);
    assert_eq!(drive.wake(now, before), before);
    assert_eq!(drive.wake(now, None), None);
}

#[test]
fn a_moving_field_draws_again_next_frame_and_a_spinner_at_its_step() {
    let now = Instant::now();
    let mut drive = FieldDrive::default();
    drive.begin(10);
    drive.painted(Some(0));
    assert_eq!(drive.wake(now, None), Some(now + FIELD_FRAME));
    drive.painted(Some(33));
    assert_eq!(
        drive.wake(now, Some(now)),
        Some(now + Duration::from_millis(33))
    );
    // Never a busy loop: a wake under a frame waits a frame.
    drive.painted(Some(1));
    assert_eq!(drive.wake(now, None), Some(now + FIELD_FRAME));
}

#[test]
fn a_field_at_rest_drops_its_deadline_and_a_new_turn_forgets_the_last() {
    let now = Instant::now();
    let mut drive = FieldDrive::default();
    drive.begin(10);
    drive.painted(None);
    assert_eq!(drive.wake(now, Some(now)), None);
    drive.begin(26);
    assert_eq!(drive.now_ms, 26);
    assert_eq!(drive.wake(now, Some(now)), Some(now), "nothing painted yet");
}

#[test]
fn the_longest_wake_does_not_overflow() {
    let now = Instant::now();
    let mut drive = FieldDrive::default();
    drive.begin(0);
    drive.painted(Some(u32::MAX));
    assert_eq!(
        drive.wake(now, None),
        now.checked_add(Duration::from_millis(u64::from(u32::MAX)))
    );
}
