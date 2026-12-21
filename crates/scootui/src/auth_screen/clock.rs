//! The clock's text, written into fixed buffers (no allocation per tick),
//! and when it next changes.
//!
//! Local time comes from `scoot_rt::tz` (the zone `TZ` names, else
//! `/etc/localtime`, read once at start, as the bar reads it). The time
//! follows `LC_TIME` ([`HourCycle::from_env`]): `14:07` in 24-hour
//! locales, `2:07` in 12-hour ones (no AM/PM in the clock, per the spec);
//! the date is `Weekday, Month D`, without the year.

use std::io::Write as _;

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

/// 12- or 24-hour time, from `LC_TIME`: scootui's, which its auth kit
/// clock shares.
pub use crate::entry::HourCycle;

/// The clock's two lines for one minute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockText {
    time: [u8; 8],
    time_len: usize,
    date: [u8; 40],
    date_len: usize,
    /// The local minute this was written for (Unix minutes plus offset).
    minute: i64,
    /// The Unix second that minute ends: when the text is next wrong.
    ends: i64,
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
            ends: i64::MIN,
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
            self.ends = i64::MIN;
        }
    }

    pub fn time(&self) -> &str {
        std::str::from_utf8(self.time.get(..self.time_len).unwrap_or(&[])).unwrap_or("")
    }

    pub fn date(&self) -> &str {
        std::str::from_utf8(self.date.get(..self.date_len).unwrap_or(&[])).unwrap_or("")
    }

    /// The Unix second the minute shown ends: what the clock's realtime
    /// timer is armed for ([`ClockTimer::arm_for`]). Taken from the text,
    /// not from the wall clock at arming time, so a minute that turns
    /// between [`Self::update`] and the arming leaves a boundary already
    /// past, and the timer fires at once instead of a minute late. Every
    /// update moves it past `now`, the minute changed or not. Before the
    /// first update, a long-past one.
    ///
    /// [`ClockTimer::arm_for`]: super::timer::ClockTimer::arm_for
    pub fn ends(&self) -> i64 {
        self.ends
    }

    /// Rewrite for Unix time `now` (seconds) in `tz`. True when the text
    /// changed (a new minute).
    pub fn update(&mut self, now: i64, tz: &Tz) -> bool {
        let local = now.saturating_add(i64::from(tz.at(now).offset));
        let minute = local.div_euclid(60);
        // Before the early return: an hour that repeats (summer time ending
        // across a suspend) shows the same local minute an hour later, and
        // a boundary left behind would wake the timer again at once, over
        // and over, until the minute turns.
        self.ends = next_minute(now);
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

/// The Unix second of the next minute boundary after `now` (seconds):
/// where the text written at `now` [ends](ClockText::ends). Offsets are
/// whole minutes in every zone in use, so a UTC boundary is a local one.
pub fn next_minute(now: i64) -> i64 {
    now.div_euclid(60).saturating_add(1).saturating_mul(60)
}
