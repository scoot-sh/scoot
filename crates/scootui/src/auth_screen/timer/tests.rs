use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use scoot_rt::tz::tzif::Tz;

use super::*;

fn wall_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64)
}

/// Whether the timer expires within `within`, read without blocking.
fn fires_within(timer: &ClockTimer, within: Duration) -> bool {
    let until = Instant::now() + within;
    let mut count = [0u8; 8];
    loop {
        if rustix::io::read(timer.as_fd(), &mut count).is_ok() {
            return true;
        }
        if Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// A text written for a minute already gone (the wall clock turned between
/// writing it and arming): the timer wakes at once, not at the next
/// boundary, which would leave that minute on screen.
#[test]
fn a_text_for_a_minute_gone_wakes_its_timer_at_once() {
    let mut text = ClockText::default();
    text.update(wall_seconds() - 61, &Tz::utc());
    let mut timer = ClockTimer::new().unwrap();
    timer.arm_for(&text);
    assert!(
        fires_within(&timer, Duration::from_millis(50)),
        "armed past the minute the text shows"
    );
}

/// A text for a minute still to come: no wake before it ends.
#[test]
fn a_text_for_a_minute_to_come_does_not_wake_its_timer_yet() {
    let mut text = ClockText::default();
    text.update(wall_seconds() + 120, &Tz::utc());
    let mut timer = ClockTimer::new().unwrap();
    timer.arm_for(&text);
    assert!(!fires_within(&timer, Duration::from_millis(50)));
}
