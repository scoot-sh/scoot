//! The card's absolute time: when a notification arrived, in the local
//! zone, as `21:06` (or `9:06 PM` with `time_format = "12h"`), or as the
//! month and day (`Nov 27`) when it arrived on another local day. Fixed
//! at layout, so no timer ever ticks for it, and it never goes stale the
//! way a relative "2m" does.
//!
//! The zone is read the way the bar's clock reads it (`scoot_rt::tz`:
//! `TZ`, else `/etc/localtime`), once at start; each layout `statx`es
//! the zone file and reads it again when it changed (one system call per
//! content change, none at idle).

use scoot_rt::tz::tzif::{self, Tz};
use scoot_rt::tz::zone::{self, Spec, Stamp};

use crate::config::TimeFormat;

/// The zone and the format a card's time is written in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wall {
    tz: Tz,
    format: TimeFormat,
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

impl Wall {
    /// Times in `tz`, written in `format`.
    pub fn new(tz: Tz, format: TimeFormat) -> Self {
        Self { tz, format }
    }

    /// UTC, 24-hour: what the tests and the benches lay out with.
    pub fn utc() -> Self {
        Self::new(Tz::utc(), TimeFormat::H24)
    }

    /// The zone a reread found.
    pub fn set_tz(&mut self, tz: Tz) {
        self.tz = tz;
    }

    /// The format the config asks for.
    pub fn set_format(&mut self, format: TimeFormat) {
        self.format = format;
    }

    /// The label for a card that arrived at `at_ms`, seen at `now_ms`
    /// (both CLOCK_REALTIME ms): its local time on the same local day,
    /// else its month and day. Allocates the label: layout time only.
    pub fn label(&self, at_ms: u64, now_ms: u64) -> String {
        let (day, secs) = self.local(at_ms);
        let (today, _) = self.local(now_ms);
        if day != today {
            let (_, month, mday) = tzif::civil_from_days(day);
            let name = MONTHS
                .get(month.saturating_sub(1) as usize)
                .copied()
                .unwrap_or("?");
            return format!("{name} {mday}");
        }
        let (hour, minute) = (secs / 3600, secs % 3600 / 60);
        match self.format {
            TimeFormat::H24 => format!("{hour:02}:{minute:02}"),
            TimeFormat::H12 => {
                let half = if hour < 12 { "AM" } else { "PM" };
                let h12 = if hour % 12 == 0 { 12 } else { hour % 12 };
                format!("{h12}:{minute:02} {half}")
            }
        }
    }

    /// The local day number and second of the day at `ms`.
    fn local(&self, ms: u64) -> (i64, i64) {
        let t = tzif::clamp(i64::try_from(ms / 1000).unwrap_or(i64::MAX));
        let wall = t + i64::from(self.tz.at(t).offset);
        (wall.div_euclid(86_400), wall.rem_euclid(86_400))
    }
}

/// Where the zone comes from, and the zone file's stamp when last read.
#[derive(Debug)]
pub struct Zone {
    spec: Spec,
    stamp: Option<Stamp>,
}

impl Zone {
    /// Reads the environment's zone: the zone, and one line for stderr
    /// when it fell back to UTC.
    pub fn from_env() -> (Self, Tz, Option<String>) {
        let spec = Spec::from_env();
        let stamp = spec.path().and_then(zone::stamp);
        let loaded = zone::load(&spec);
        (Self { spec, stamp }, loaded.tz, loaded.problem)
    }

    /// The zone again when its file changed since the last read (device,
    /// inode, mtime or size), else `None`. A file that disappeared keeps
    /// the zone last read, as the bar's clock does.
    pub fn changed(&mut self) -> Option<Tz> {
        let path = self.spec.path()?;
        let stamp = zone::stamp(path)?;
        if self.stamp == Some(stamp) {
            return None;
        }
        self.stamp = Some(stamp);
        Some(zone::load(&self.spec).tz)
    }
}

#[cfg(test)]
mod tests;
