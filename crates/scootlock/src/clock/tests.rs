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
fn the_next_minute_is_never_zero() {
    assert_eq!(until_next_minute(0), Duration::from_secs(60));
    assert_eq!(until_next_minute(59_999), Duration::from_millis(1));
    assert_eq!(until_next_minute(60_500), Duration::from_millis(59_500));
}
