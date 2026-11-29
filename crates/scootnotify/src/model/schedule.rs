//! Quiet hours: `dnd_from` and `dnd_to` in the config, a daily window of
//! local wall-clock time during which do-not-disturb is on by itself.
//!
//! Pure over its inputs (a zone and an instant): no clock read, no file.
//! The window is a pair of daily **boundaries**: the first instant of each
//! local date whose wall clock reaches `from` (a start) or `to` (an
//! end). The mode at an instant is the kind of the latest boundary at or
//! before it, so a window that crosses midnight (22:00 to 07:00) needs no
//! special case, and the next change is the earliest boundary after it.
//!
//! Defining the boundaries as instants rather than testing the wall clock
//! against the window is what keeps daylight-saving changes sane:
//!
//! - **A boundary in a skipped hour** (02:30 on a spring-forward night)
//!   falls at the first instant past the gap, when the clock jumps over it
//!   (03:00), instead of never.
//! - **A boundary in a repeated hour** (01:30 on a fall-back night) falls
//!   once, at the first of the two 01:30s. A wall-clock test would flip the
//!   mode back when the clock repeats the hour.
//!
//! A zone change (a new `/etc/localtime`, `TZ`) moves every boundary; the
//! daemon re-reads the zone when its file changes and asks again.

use scoot_rt::tz::tzif::{self, Tz};

/// Seconds in a day.
const DAY: i64 = 86_400;
/// The widest UTC offset either way (UTC-12 to UTC+14, rounded up): the
/// instant a local wall time names lies within this of the wall time
/// read as UTC.
const MAX_OFFSET: i64 = 15 * 3600;

/// A daily window: on from `from` to `to`, minutes past local midnight.
/// Never empty: the two differ (the config refuses equal times).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Schedule {
    from: u16,
    to: u16,
}

/// Where the window stands at one instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Phase {
    /// Whether the window is on.
    pub on: bool,
    /// The next boundary (Unix seconds): when `on` next flips.
    pub next: i64,
}

impl Schedule {
    /// The window from `from` to `to` (`HH:MM`, 24-hour, `00:00` to
    /// `23:59`). Equal times are refused: a window that is never on, or
    /// always on, is a mistake the config should name.
    pub fn parse(from: &str, to: &str) -> Result<Self, String> {
        let from_min = parse_hhmm(from).ok_or_else(|| bad_time("dnd_from", from))?;
        let to_min = parse_hhmm(to).ok_or_else(|| bad_time("dnd_to", to))?;
        if from_min == to_min {
            return Err(format!(
                "dnd_from and dnd_to are both {from}: a quiet-hours window needs two different times"
            ));
        }
        Ok(Self {
            from: from_min,
            to: to_min,
        })
    }

    /// The window's start, minutes past local midnight.
    pub fn from_minutes(self) -> u16 {
        self.from
    }

    /// The window's end, minutes past local midnight.
    pub fn to_minutes(self) -> u16 {
        self.to
    }

    /// Where the window stands at `t` (Unix seconds) in `tz`.
    pub fn at(self, tz: &Tz, t: i64) -> Phase {
        let t = tzif::clamp(t);
        let today = (t + i64::from(tz.at(t).offset)).div_euclid(DAY);
        // Two days either side cover every case: the latest boundary at or
        // before `t` is at most a day and a skipped hour back, the next at
        // most a day and a skipped hour ahead.
        let mut latest: Option<(i64, bool)> = None;
        let mut next: Option<i64> = None;
        for day in today - 2..=today + 2 {
            for (minute, on) in [(self.from, true), (self.to, false)] {
                let at = first_reach(tz, day, minute);
                if at <= t {
                    if latest.is_none_or(|(when, _)| at >= when) {
                        latest = Some((at, on));
                    }
                } else if next.is_none_or(|when| at < when) {
                    next = Some(at);
                }
            }
        }
        Phase {
            on: latest.is_some_and(|(_, on)| on),
            // Unreachable fallback: two days ahead always holds a boundary.
            next: next.unwrap_or(t.saturating_add(DAY)),
        }
    }
}

/// Writes `minutes` past midnight as `HH:MM`, into `out`.
pub fn hhmm(minutes: u16) -> [u8; 5] {
    let (h, m) = (minutes / 60 % 24, minutes % 60);
    [
        b'0' + (h / 10) as u8,
        b'0' + (h % 10) as u8,
        b':',
        b'0' + (m / 10) as u8,
        b'0' + (m % 10) as u8,
    ]
}

/// `HH:MM` to minutes past midnight: two digits, a colon, two digits, at
/// most 23:59.
fn parse_hhmm(text: &str) -> Option<u16> {
    let bytes = text.as_bytes();
    let [h1, h2, b':', m1, m2] = *bytes else {
        return None;
    };
    let digit = |b: u8| b.is_ascii_digit().then(|| u16::from(b - b'0'));
    let hour = digit(h1)? * 10 + digit(h2)?;
    let minute = digit(m1)? * 10 + digit(m2)?;
    (hour < 24 && minute < 60).then_some(hour * 60 + minute)
}

fn bad_time(key: &str, value: &str) -> String {
    format!(
        "{key} is `{}`: it takes a 24-hour time, HH:MM (00:00 to 23:59)",
        value.escape_debug()
    )
}

/// The first instant (Unix seconds) at which the local wall clock in `tz`
/// reads `minute` past midnight on local date `day` (days since the
/// epoch), or later on that date when the clock skips over that time.
fn first_reach(tz: &Tz, day: i64, minute: u16) -> i64 {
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
