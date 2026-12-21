use super::*;

#[test]
fn the_time_and_date_in_utc_24_hour() {
    let mut clock = ClockText::default();
    // 2026-12-01 14:07:30 UTC, a Tuesday.
    let t = 1_796_134_050;
    assert!(clock.update(t, &Tz::utc()));
    assert_eq!(clock.time(), "14:07");
    assert_eq!(clock.date(), "Tuesday, December 1");
    // Same minute: nothing changes.
    assert!(!clock.update(t + 20, &Tz::utc()));
    assert!(clock.update(t + 30, &Tz::utc()));
    assert_eq!(clock.time(), "14:08");
}

#[test]
fn twelve_hour_locales_drop_the_padding_and_wrap_at_noon() {
    let mut clock = ClockText::default();
    clock.set_cycle(HourCycle::H12);
    clock.update(1_796_134_050, &Tz::utc());
    assert_eq!(clock.time(), "2:07");
    clock.update(1_796_083_200, &Tz::utc()); // 00:00 UTC
    assert_eq!(clock.time(), "12:00");
    clock.set_cycle(HourCycle::H24);
    clock.update(1_796_083_200, &Tz::utc());
    assert_eq!(clock.time(), "0:00");
}

#[test]
fn extreme_times_do_not_panic() {
    let mut clock = ClockText::default();
    for t in [i64::MIN, -1, 0, i64::MAX] {
        clock.update(t, &Tz::utc());
        assert!(clock.time().len() <= 8);
    }
    assert_eq!(
        {
            let mut c = ClockText::default();
            c.update(0, &Tz::utc());
            c.date().to_owned()
        },
        "Thursday, January 1"
    );
}

#[test]
fn the_timer_is_armed_for_the_next_minute_boundary() {
    assert_eq!(next_minute(0), 60);
    assert_eq!(next_minute(59), 60);
    assert_eq!(next_minute(60), 120);
    assert_eq!(next_minute(-1), 0);
    assert_eq!(next_minute(i64::MAX), i64::MAX);
}

/// The text knows when it goes stale: a minute that turns after the text
/// was written and before the timer is armed leaves the timer armed for a
/// boundary already past, which fires at once, never for the next one.
#[test]
fn the_text_ends_at_the_boundary_after_the_time_it_shows() {
    assert!(
        ClockText::default().ends() < 1,
        "never written: due at once"
    );
    let mut clock = ClockText::default();
    let late = 1_796_134_079; // 14:07:59 UTC
    clock.update(late, &Tz::utc());
    assert_eq!(clock.time(), "14:07");
    assert_eq!(clock.ends(), 1_796_134_080);
    // The same minute again: the boundary stays.
    assert!(!clock.update(late - 30, &Tz::utc()));
    assert_eq!(clock.ends(), 1_796_134_080);
    // Armed a second later, the boundary is behind the wall clock, where
    // `next_minute` of that second would be a minute ahead.
    let armed_at = late + 1;
    assert!(clock.ends() <= armed_at);
    assert_eq!(next_minute(armed_at), 1_796_134_140);
    assert!(clock.update(armed_at, &Tz::utc()));
    assert_eq!(clock.time(), "14:08");
    assert_eq!(clock.ends(), 1_796_134_140);
    // In a zone ahead of UTC (a whole number of minutes), the same instant.
    let mut tokyo = ClockText::default();
    tokyo.update(late, &Tz::posix(b"JST-9").unwrap());
    assert_eq!(tokyo.time(), "23:07");
    assert_eq!(tokyo.ends(), 1_796_134_080);
    // A changed cycle makes the text due now.
    clock.set_cycle(HourCycle::H12);
    assert!(clock.ends() < 1);
}

/// Summer time ends: 01:59 EDT, a suspend, and 01:59 EST an hour later.
/// The minute shown is the same, but the boundary the timer is armed for
/// moves past the wake, or the timer would fire again at once until the
/// minute turned.
#[test]
fn a_repeated_hour_moves_the_boundary_past_the_wake() {
    let new_york = Tz::posix(b"EST5EDT,M3.2.0,M11.1.0").unwrap();
    let mut clock = ClockText::default();
    let before = 1_793_512_770; // 2026-11-01 05:59:30 UTC, 01:59:30 EDT
    assert!(clock.update(before, &new_york));
    assert_eq!(clock.time(), "1:59");
    assert_eq!(clock.ends(), before + 30);
    let resumed = before + 3600; // 06:59:30 UTC, 01:59:30 EST
    assert!(!clock.update(resumed, &new_york), "the same minute shown");
    assert_eq!(clock.time(), "1:59");
    assert!(
        clock.ends() > resumed,
        "a boundary in the past: a busy loop"
    );
    assert_eq!(clock.ends(), resumed + 30);
}

/// A resume or an NTP step moves the wall clock by more than a minute,
/// either way: the next update (the cancelled timer's wake) shows the new
/// time at once.
#[test]
fn a_clock_jump_is_shown_at_the_next_update() {
    let mut clock = ClockText::default();
    let t = 1_796_134_050; // 14:07:30
    clock.update(t, &Tz::utc());
    assert_eq!(clock.time(), "14:07");
    assert!(
        clock.update(t + 3 * 3600 + 20 * 60, &Tz::utc()),
        "a forward jump"
    );
    assert_eq!(clock.time(), "17:27");
    assert!(clock.update(t - 2 * 86_400, &Tz::utc()), "a backward jump");
    assert_eq!(clock.time(), "14:07");
    assert_eq!(clock.date(), "Sunday, November 29");
}
