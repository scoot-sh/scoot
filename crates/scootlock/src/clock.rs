//! The clock's text, written into fixed buffers (no allocation per tick),
//! and when it next changes.
//!
//! Local time comes from `scoot_rt::tz` (the zone `TZ` names, else
//! `/etc/localtime`, read once at start, as the bar reads it). The time
//! follows `LC_TIME` ([`HourCycle::from_env`]): `14:07` in 24-hour
//! locales, `2:07` in 12-hour ones (no AM/PM in the clock, per the spec);
//! the date is `Weekday, Month D`, without the year.

use std::io::Write as _;
use std::time::Duration;

use scoot_rt::tz::tzif::{Tz, civil_from_days, weekday};

#[cfg(test)]
mod tests;

/// Indexed by `scoot_rt`'s `weekday` (0 is Sunday).
const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// 12- or 24-hour time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HourCycle {
    #[default]
    H24,
    H12,
}

/// The territories whose English locales write a 12-hour clock.
const TWELVE_HOUR: &[&str] = &["en_US", "en_CA", "en_AU", "en_NZ", "en_PH", "en_IN"];

impl HourCycle {
    /// From a locale name (`en_US.UTF-8`): 12-hour for the English
    /// locales of the territories that write one, else 24-hour (`C`,
    /// `POSIX` and anything unknown included).
    pub fn for_locale(locale: &str) -> Self {
        let base = locale.split(['.', '@']).next().unwrap_or("");
        if TWELVE_HOUR.contains(&base) {
            Self::H12
        } else {
            Self::H24
        }
    }

    /// `LC_ALL`, else `LC_TIME`, else `LANG`.
    pub fn from_env() -> Self {
        ["LC_ALL", "LC_TIME", "LANG"]
            .iter()
            .filter_map(|name| std::env::var(name).ok())
            .find(|value| !value.is_empty())
            .map_or(Self::H24, |locale| Self::for_locale(&locale))
    }
}

/// The clock's two lines for one minute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockText {
    time: [u8; 8],
    time_len: usize,
    date: [u8; 40],
    date_len: usize,
    /// The local minute this was written for (Unix minutes plus offset).
    minute: i64,
    cycle: HourCycle,
}

impl Default for ClockText {
    fn default() -> Self {
        Self {
            time: [0; 8],
            time_len: 0,
            date: [0; 40],
            date_len: 0,
            minute: i64::MIN,
            cycle: HourCycle::H24,
        }
    }
}

impl ClockText {
    /// Write the time in `cycle` from the next update on.
    pub fn set_cycle(&mut self, cycle: HourCycle) {
        if cycle != self.cycle {
            self.cycle = cycle;
            self.minute = i64::MIN;
        }
    }

    pub fn time(&self) -> &str {
        std::str::from_utf8(self.time.get(..self.time_len).unwrap_or(&[])).unwrap_or("")
    }

    pub fn date(&self) -> &str {
        std::str::from_utf8(self.date.get(..self.date_len).unwrap_or(&[])).unwrap_or("")
    }

    /// Rewrite for Unix time `now` (seconds) in `tz`. True when the text
    /// changed (a new minute).
    pub fn update(&mut self, now: i64, tz: &Tz) -> bool {
        let local = now.saturating_add(i64::from(tz.at(now).offset));
        let minute = local.div_euclid(60);
        if minute == self.minute {
            return false;
        }
        self.minute = minute;
        let days = local.div_euclid(86_400);
        let secs = local.rem_euclid(86_400);
        let (hour, min) = (secs / 3600, (secs % 3600) / 60);
        let mut time = &mut self.time[..];
        let room = time.len();
        let hour = match self.cycle {
            HourCycle::H24 => hour,
            HourCycle::H12 => match hour % 12 {
                0 => 12,
                h => h,
            },
        };
        let _ = write!(time, "{hour}:{min:02}");
        self.time_len = room - time.len();
        let (_, month, day) = civil_from_days(days);
        let weekday_name = WEEKDAYS.get(weekday(days) as usize).copied().unwrap_or("");
        let month_name = MONTHS
            .get((month as usize).wrapping_sub(1))
            .copied()
            .unwrap_or("");
        let mut date = &mut self.date[..];
        let room = date.len();
        let _ = write!(date, "{weekday_name}, {month_name} {day}");
        self.date_len = room - date.len();
        true
    }
}

/// How long from Unix time `now_ms` (milliseconds) to the next minute
/// boundary, at least one millisecond. Offsets are whole minutes in every
/// zone in use, so a UTC minute boundary is a local one.
pub fn until_next_minute(now_ms: u64) -> Duration {
    let into = now_ms % 60_000;
    Duration::from_millis((60_000 - into).max(1))
}
