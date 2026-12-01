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
fn locales_pick_the_hour_cycle() {
    assert_eq!(HourCycle::for_locale("en_US.UTF-8"), HourCycle::H12);
    assert_eq!(HourCycle::for_locale("en_AU"), HourCycle::H12);
    assert_eq!(HourCycle::for_locale("en_GB.UTF-8"), HourCycle::H24);
    assert_eq!(HourCycle::for_locale("de_DE.UTF-8@euro"), HourCycle::H24);
    assert_eq!(HourCycle::for_locale("C"), HourCycle::H24);
    assert_eq!(HourCycle::for_locale(""), HourCycle::H24);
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
