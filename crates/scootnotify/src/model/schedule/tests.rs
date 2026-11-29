//! Quiet hours' boundaries: same-day and midnight-crossing windows, and
//! daylight-saving changes (a boundary in a skipped hour, in a repeated
//! hour), a half-hour zone, and the zone changing under the same instant.

use scoot_rt::tz::tzif::{Tz, days_from_civil};

use super::{Schedule, hhmm};

/// Unix seconds for a UTC civil time.
fn utc(year: i64, month: u32, day: u32, hour: i64, minute: i64) -> i64 {
    days_from_civil(year, month, day) * 86_400 + hour * 3600 + minute * 60
}

fn eastern() -> Tz {
    Tz::posix(b"EST5EDT,M3.2.0,M11.1.0").expect("a POSIX zone")
}

#[test]
fn times_parse_as_24_hour_hh_mm_and_equal_times_are_refused() {
    let s = Schedule::parse("22:00", "07:00").expect("a window");
    assert_eq!((s.from_minutes(), s.to_minutes()), (22 * 60, 7 * 60));
    assert!(Schedule::parse("00:00", "23:59").is_ok());
    for bad in [
        "24:00",
        "7:00",
        "07:60",
        "07-00",
        "",
        "07:00:00",
        " 7:00",
        "٠٧:٠٠",
    ] {
        assert!(Schedule::parse(bad, "08:00").is_err(), "{bad}");
        assert!(Schedule::parse("08:00", bad).is_err(), "{bad}");
    }
    let refusal = Schedule::parse("09:00", "09:00").unwrap_err();
    assert!(refusal.contains("two different times"), "{refusal}");
    assert_eq!(&hhmm(7 * 60 + 5), b"07:05");
    assert_eq!(&hhmm(23 * 60 + 59), b"23:59");
}

#[test]
fn a_same_day_window_is_on_between_its_times() {
    let s = Schedule::parse("13:00", "14:30").unwrap();
    let tz = Tz::utc();
    let at = |h, m| s.at(&tz, utc(2026, 6, 1, h, m));
    assert!(!at(12, 59).on);
    assert_eq!(at(12, 59).next, utc(2026, 6, 1, 13, 0));
    assert!(at(13, 0).on, "the start itself is on");
    assert!(at(14, 29).on);
    assert_eq!(at(14, 29).next, utc(2026, 6, 1, 14, 30));
    assert!(!at(14, 30).on, "the end itself is off");
    assert_eq!(at(14, 30).next, utc(2026, 6, 2, 13, 0));
}

#[test]
fn a_window_across_midnight_wraps() {
    let s = Schedule::parse("22:00", "07:00").unwrap();
    let tz = Tz::utc();
    let at = |d, h, m| s.at(&tz, utc(2026, 6, d, h, m));
    assert!(!at(1, 21, 59).on);
    assert!(at(1, 22, 0).on);
    assert!(at(1, 23, 59).on);
    assert!(at(2, 0, 0).on, "midnight is inside");
    assert!(at(2, 6, 59).on);
    assert_eq!(at(2, 6, 59).next, utc(2026, 6, 2, 7, 0));
    assert!(!at(2, 7, 0).on);
    assert_eq!(at(1, 23, 0).next, utc(2026, 6, 2, 7, 0));
}

#[test]
fn a_boundary_in_the_skipped_hour_falls_when_the_clock_jumps() {
    // 2026-03-08 in US Eastern: 02:00 EST jumps to 03:00 EDT (07:00 UTC).
    let s = Schedule::parse("02:30", "06:00").unwrap();
    let tz = eastern();
    let before = s.at(&tz, utc(2026, 3, 8, 6, 59));
    assert!(!before.on);
    assert_eq!(
        before.next,
        utc(2026, 3, 8, 7, 0),
        "02:30 never exists: on at 03:00"
    );
    assert!(s.at(&tz, utc(2026, 3, 8, 7, 0)).on);
    // 06:00 EDT is 10:00 UTC.
    assert_eq!(
        s.at(&tz, utc(2026, 3, 8, 7, 0)).next,
        utc(2026, 3, 8, 10, 0)
    );
}

#[test]
fn a_boundary_in_the_repeated_hour_falls_once_and_never_flaps() {
    // 2026-11-01 in US Eastern: 02:00 EDT falls back to 01:00 EST (06:00
    // UTC), so 01:30 happens at 05:30 and again at 06:30 UTC.
    let s = Schedule::parse("01:30", "07:00").unwrap();
    let tz = eastern();
    let first = s.at(&tz, utc(2026, 11, 1, 5, 29));
    assert!(!first.on);
    assert_eq!(first.next, utc(2026, 11, 1, 5, 30), "the first 01:30");
    // The repeated hour: 01:00 to 01:30 EST again, still on.
    for minute in [0, 15, 29, 30, 59] {
        assert!(s.at(&tz, utc(2026, 11, 1, 6, minute)).on, "06:{minute} UTC");
    }
    // 07:00 EST is 12:00 UTC.
    assert_eq!(
        s.at(&tz, utc(2026, 11, 1, 6, 15)).next,
        utc(2026, 11, 1, 12, 0)
    );
    assert!(!s.at(&tz, utc(2026, 11, 1, 12, 0)).on);
}

#[test]
fn an_end_in_the_repeated_hour_ends_once() {
    let s = Schedule::parse("22:00", "01:30").unwrap();
    let tz = eastern();
    // Off from the first 01:30 (05:30 UTC); the repeated 01:00 to 01:30
    // stays off rather than turning back on.
    assert!(!s.at(&tz, utc(2026, 11, 1, 5, 30)).on);
    assert!(!s.at(&tz, utc(2026, 11, 1, 6, 10)).on);
    assert_eq!(
        s.at(&tz, utc(2026, 11, 1, 6, 10)).next,
        utc(2026, 11, 2, 3, 0)
    );
}

#[test]
fn a_half_hour_daylight_change_moves_the_boundary_by_half_an_hour() {
    // Lord Howe: +10:30, +11:00 in summer (from October's first Sunday).
    let tz = Tz::posix(b"<+1030>-10:30<+11>-11,M10.1.0,M4.1.0").expect("a POSIX zone");
    let s = Schedule::parse("09:00", "17:00").unwrap();
    // A winter day: 09:00 at +10:30 is 22:30 UTC the day before.
    assert_eq!(
        s.at(&tz, utc(2026, 6, 30, 20, 0)).next,
        utc(2026, 6, 30, 22, 30)
    );
    // A summer day: 09:00 at +11 is 22:00 UTC the day before.
    assert_eq!(
        s.at(&tz, utc(2026, 12, 30, 20, 0)).next,
        utc(2026, 12, 30, 22, 0)
    );
}

#[test]
fn a_zone_change_moves_every_boundary() {
    let s = Schedule::parse("22:00", "07:00").unwrap();
    let t = utc(2026, 6, 1, 23, 0);
    assert!(s.at(&Tz::utc(), t).on, "23:00 in UTC is inside");
    let tokyo = Tz::posix(b"JST-9").expect("a POSIX zone");
    // 23:00 UTC is 08:00 in Tokyo: outside, next on at 22:00 JST.
    let phase = s.at(&tokyo, t);
    assert!(!phase.on);
    assert_eq!(phase.next, utc(2026, 6, 2, 13, 0));
}

#[test]
fn far_instants_answer_without_panicking() {
    let s = Schedule::parse("22:00", "07:00").unwrap();
    for t in [i64::MIN, -1, 0, i64::MAX] {
        let phase = s.at(&eastern(), t);
        let _ = phase.on;
    }
}
