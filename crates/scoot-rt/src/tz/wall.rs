//! Local wall-clock times as instants: when a zone's clock first reads a
//! time of day on a date, safe across daylight-saving changes. Moved from
//! scootnotify's quiet hours so scootbg's times of day (wallpaper
//! variants) share one copy.
//!
//! Defining a daily time as the **first instant** its date's wall clock
//! reaches it keeps daylight-saving changes sane: a time in a skipped hour
//! (02:30 on a spring-forward night) falls when the clock jumps over it,
//! instead of never; a time in a repeated hour (01:30 on a fall-back night)
//! falls once, at the first of the two. Pure: no clock read, no file.

use super::tzif::Tz;

/// Seconds in a day.
pub const DAY: i64 = 86_400;
/// The widest UTC offset either way (UTC-12 to UTC+14, rounded up): the
/// instant a local wall time names lies within this of the wall time
/// read as UTC.
pub const MAX_OFFSET: i64 = 15 * 3600;

/// `HH:MM` to minutes past midnight: two digits, a colon, two digits, at
/// most 23:59.
pub fn parse_hhmm(text: &str) -> Option<u16> {
    let bytes = text.as_bytes();
    let [h1, h2, b':', m1, m2] = *bytes else {
        return None;
    };
    let digit = |b: u8| b.is_ascii_digit().then(|| u16::from(b - b'0'));
    let hour = digit(h1)? * 10 + digit(h2)?;
    let minute = digit(m1)? * 10 + digit(m2)?;
    (hour < 24 && minute < 60).then_some(hour * 60 + minute)
}

/// The first instant (Unix seconds) at which the local wall clock in `tz`
/// reads `minute` past midnight on local date `day` (days since the
/// epoch), or later on that date when the clock skips over that time.
pub fn first_reach(tz: &Tz, day: i64, minute: u16) -> i64 {
    let wall = day * DAY + i64::from(minute) * 60;
    let local = |u: i64| u + i64::from(tz.at(u).offset);
    // Every instant whose wall clock reads `wall` is `wall - offset` for
    // an offset in force around then: try the offsets in force across the
    // widest span, and keep the earliest that reads true (the first of a
    // repeated hour).
    let mut best: Option<i64> = None;
    let mut probe = wall - MAX_OFFSET;
    let mut offsets = [0i32; 8];
    let mut count = 0;
    while probe <= wall + MAX_OFFSET && count < offsets.len() {
        let offset = tz.at(probe).offset;
        if !offsets[..count].contains(&offset) {
            offsets[count] = offset;
            count += 1;
        }
        probe += 3600;
    }
    for &offset in &offsets[..count] {
        let u = wall - i64::from(offset);
        if local(u) == wall && best.is_none_or(|b| u < b) {
            best = Some(u);
        }
    }
    if let Some(u) = best {
        return u;
    }
    // A skipped time: the clock jumps over `wall`. The boundary is the
    // first instant whose wall clock is past it, found by bisection over
    // the span the jump lies in (the wall clock only grows across a gap).
    let (mut lo, mut hi) = (wall - MAX_OFFSET, wall + MAX_OFFSET);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if local(mid) >= wall {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    lo
}

#[cfg(test)]
mod tests;
