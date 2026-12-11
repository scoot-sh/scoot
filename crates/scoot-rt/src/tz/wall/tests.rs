//! When a local time of day falls: an ordinary day, a time in the skipped
//! hour and one in the repeated hour, and the `HH:MM` reading.

use super::*;
use crate::tz::tzif::days_from_civil;

fn utc(year: i64, month: u32, day: u32, hour: i64, minute: i64) -> i64 {
    days_from_civil(year, month, day) * DAY + hour * 3600 + minute * 60
}

fn eastern() -> Tz {
    Tz::posix(b"EST5EDT,M3.2.0,M11.1.0").expect("a POSIX zone")
}

#[test]
fn an_ordinary_time_falls_at_its_wall_clock() {
    // 20:00 EST on 2026-01-15 is 01:00 UTC the next day.
    let day = days_from_civil(2026, 1, 15);
    assert_eq!(
        first_reach(&eastern(), day, 20 * 60),
        utc(2026, 1, 16, 1, 0)
    );
    assert_eq!(first_reach(&Tz::utc(), day, 6 * 60), utc(2026, 1, 15, 6, 0));
}

#[test]
fn a_time_in_the_skipped_hour_falls_when_the_clock_jumps() {
    // 2026-03-08: 02:00 EST jumps to 03:00 EDT at 07:00 UTC.
    let day = days_from_civil(2026, 3, 8);
    assert_eq!(
        first_reach(&eastern(), day, 2 * 60 + 30),
        utc(2026, 3, 8, 7, 0)
    );
}

#[test]
fn a_time_in_the_repeated_hour_falls_at_the_first_of_the_two() {
    // 2026-11-01: 02:00 EDT falls back to 01:00 EST; 01:30 is first at 05:30 UTC.
    let day = days_from_civil(2026, 11, 1);
    assert_eq!(first_reach(&eastern(), day, 90), utc(2026, 11, 1, 5, 30));
}

#[test]
fn hh_mm_reads_a_24_hour_time() {
    assert_eq!(parse_hhmm("00:00"), Some(0));
    assert_eq!(parse_hhmm("23:59"), Some(23 * 60 + 59));
    for bad in ["24:00", "7:00", "07:60", "07-00", "", "07:00 "] {
        assert_eq!(parse_hhmm(bad), None, "{bad}");
    }
}
