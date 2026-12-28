//! Wallpaper variants: which of a section's images shows now, and when
//! that changes.
//!
//! A look can ship variants of its wallpaper beside the base image: a
//! night one, a light-scheme one. Each names the conditions it is for (a
//! time of day, a scheme). **The rule**, shared with the design lab
//! (`lab/src/wallpaper/variants.ts`, the cases in
//! `lab/tests/fixtures/wallpaper-variants.json`): a variant matches
//! when every condition it names holds now; scheme weighs
//! 1, time 2, season 4, so a match that names more (or weightier)
//! conditions wins; with no match the base shows. A condition on
//! something unknown never holds: scootbg never knows a season, so a
//! season variant (the lab's alone) never shows here.
//!
//! **Times of day.** Dawn from 06:00, day from 08:00, dusk from 18:00,
//! night from 20:00, local time, unless `times` says otherwise. A time
//! falls at the first instant its date's wall clock reaches it
//! (`scoot_rt::tz::wall::first_reach`), so a daylight-saving change never
//! skips or repeats one. Pure: no clock read and no file here.

use scoot_rt::tz::tzif::{self, Tz};
use scoot_rt::tz::wall::{DAY, first_reach, parse_hhmm};

#[cfg(test)]
mod tests;

/// The most variants a section takes, as the look format does.
pub const MAX_VARIANTS: usize = 8;

/// A time of day, in the order they run through the day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeOfDay {
    Dawn,
    Day,
    Dusk,
    Night,
}

impl TimeOfDay {
    pub const ALL: [Self; 4] = [Self::Dawn, Self::Day, Self::Dusk, Self::Night];

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|time| time.as_str() == name)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dawn => "dawn",
            Self::Day => "day",
            Self::Dusk => "dusk",
            Self::Night => "night",
        }
    }
}

/// Which scheme a look is, or a variant is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scheme {
    Dark,
    Light,
}

impl Scheme {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }
}

/// Conditions, as names: what a variant is for, or what holds now (an
/// absent one is unknown, and a variant naming it never matches).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Conditions<'a> {
    pub scheme: Option<&'a str>,
    pub time: Option<&'a str>,
    pub season: Option<&'a str>,
}

impl Conditions<'_> {
    fn weight(&self) -> u8 {
        u8::from(self.scheme.is_some())
            + 2 * u8::from(self.time.is_some())
            + 4 * u8::from(self.season.is_some())
    }

    fn holds(&self, now: &Conditions<'_>) -> bool {
        let holds = |want: Option<&str>, now: Option<&str>| want.is_none_or(|w| now == Some(w));
        holds(self.scheme, now.scheme)
            && holds(self.time, now.time)
            && holds(self.season, now.season)
    }
}

/// The index of the variant that shows `now`, or `None` for the base: the
/// heaviest that matches, the first listed on a tie (a section refuses
/// two variants alike, so a tie never matches both).
pub fn select<'a>(
    variants: impl IntoIterator<Item = Conditions<'a>>,
    now: Conditions<'_>,
) -> Option<usize> {
    let mut best = None;
    let mut weight = 0;
    for (index, when) in variants.into_iter().enumerate() {
        let w = when.weight();
        if w > weight && when.holds(&now) {
            best = Some(index);
            weight = w;
        }
    }
    best
}

/// When each time of day starts, minutes past local midnight: dawn, day,
/// dusk, night, strictly in that order through one day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Times([u16; 4]);

impl Default for Times {
    fn default() -> Self {
        Self([6 * 60, 8 * 60, 18 * 60, 20 * 60])
    }
}

/// Why `times` was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimesError {
    /// Not `HH:MM`, 00:00 to 23:59.
    Malformed { key: &'static str, text: String },
    /// Not a time of day.
    Unknown(String),
    /// Not dawn, day, dusk, night in order through the day.
    Order,
}

impl std::fmt::Display for TimesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Malformed { key, text } => write!(
                f,
                "`times.{key}` {text:?} is not a time as HH:MM, 00:00 to 23:59"
            ),
            Self::Unknown(key) => write!(
                f,
                "`times.{key}` is not a time of day: dawn, day, dusk or night"
            ),
            Self::Order => {
                f.write_str("`times` must run dawn, day, dusk, night in that order through one day")
            }
        }
    }
}

impl Times {
    /// `pairs` over the defaults: each a time of day and `HH:MM`.
    pub fn parse(pairs: &[(&str, &str)]) -> Result<Self, TimesError> {
        let mut minutes = Self::default().0;
        for &(key, text) in pairs {
            let Some(time) = TimeOfDay::from_name(key) else {
                return Err(TimesError::Unknown(key.to_owned()));
            };
            minutes[time as usize] = parse_hhmm(text).ok_or_else(|| TimesError::Malformed {
                key: time.as_str(),
                text: text.to_owned(),
            })?;
        }
        if minutes.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(TimesError::Order);
        }
        Ok(Self(minutes))
    }

    /// The time of day at `t` (Unix seconds) in `tz`, and the instant the
    /// next one starts.
    pub fn at(&self, tz: &Tz, t: i64) -> (TimeOfDay, i64) {
        let t = tzif::clamp(t);
        let today = (t + i64::from(tz.at(t).offset)).div_euclid(DAY);
        // A day either side covers every case: the latest start at or
        // before `t` is at most a day and a skipped hour back, the next at
        // most a day and a skipped hour ahead. On a tie (two starts that a
        // skipped hour lands on one instant) the later of the day wins.
        let mut latest: Option<(i64, TimeOfDay)> = None;
        let mut next: Option<i64> = None;
        for day in today - 1..=today + 1 {
            for time in TimeOfDay::ALL {
                let at = first_reach(tz, day, self.0[time as usize]);
                if at <= t {
                    if latest.is_none_or(|(when, _)| at >= when) {
                        latest = Some((at, time));
                    }
                } else if next.is_none_or(|when| at < when) {
                    next = Some(at);
                }
            }
        }
        (
            // Unreachable fallbacks: yesterday's night always started, and
            // tomorrow's dawn always lies ahead.
            latest.map_or(TimeOfDay::Night, |(_, time)| time),
            next.unwrap_or(t.saturating_add(DAY)),
        )
    }
}
