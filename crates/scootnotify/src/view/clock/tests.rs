//! The card time: local, fixed at layout, the date once the day turned.

use super::*;

const NEW_YORK: &[u8] =
    include_bytes!("../../../../scoot-rt/src/tz/fixtures/America_New_York.slim.tzif");

/// 2026-11-29 02:06:00 UTC, in ms: 21:06 on the 28th in New York (EST).
const T: u64 = 1_795_917_960_000;

#[test]
fn utc_writes_twenty_four_hour_time() {
    let wall = Wall::utc();
    assert_eq!(wall.label(T, T), "02:06");
    assert_eq!(wall.label(T, T + 3_600_000), "02:06");
}

#[test]
fn a_zone_moves_the_time_and_the_day() {
    let wall = Wall::new(Tz::parse(NEW_YORK).unwrap(), TimeFormat::H24);
    assert_eq!(wall.label(T, T), "21:06");
    // Seen after local midnight: the date instead of a time that reads as
    // today's.
    assert_eq!(wall.label(T, T + 3 * 3_600_000), "Nov 28");
}

#[test]
fn twelve_hour_time_has_no_zero_hour() {
    let wall = Wall::new(Tz::utc(), TimeFormat::H12);
    let midnight = 1_795_910_400_000; // 2026-11-29 00:00 UTC
    assert_eq!(wall.label(midnight, midnight), "12:00 AM");
    assert_eq!(
        wall.label(midnight + 12 * 3_600_000, midnight + 12 * 3_600_000),
        "12:00 PM"
    );
    assert_eq!(wall.label(T, T), "2:06 AM");
    let evening = midnight + (21 * 60 + 6) * 60_000;
    assert_eq!(wall.label(evening, evening), "9:06 PM");
}

#[test]
fn extreme_instants_clamp_instead_of_overflowing() {
    let wall = Wall::new(Tz::parse(NEW_YORK).unwrap(), TimeFormat::H24);
    for (at, now) in [(0, 0), (u64::MAX, u64::MAX), (0, u64::MAX), (u64::MAX, 0)] {
        let label = wall.label(at, now);
        assert!(!label.is_empty() && label.len() <= 8, "{label:?}");
    }
}
