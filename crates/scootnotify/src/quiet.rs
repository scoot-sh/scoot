//! Do-not-disturb's clock: the [`Control`] that decides the mode, the
//! local zone quiet hours are read in, and the mode last applied.
//!
//! The daemon owns one: it asks [`Quiet::refresh`] each turn while quiet
//! hours or a lapsing manual choice exist (one `statx` of the zone file
//! and a few zone lookups, none at all otherwise), and arms a
//! `CLOCK_REALTIME` timer at [`Quiet::wake`] so a boundary lands on
//! time even across a suspend or a clock change.

use scoot_rt::tz::tzif::Tz;

use crate::model::dnd::{Control, Dnd, Source, Status};
use crate::model::schedule::Schedule;
use crate::view::clock::Zone;

/// The mode's deciders, its zone, and its last answer.
#[derive(Debug)]
pub struct Quiet {
    control: Control,
    /// Where the zone comes from (`None`: UTC, as the tests run).
    zone: Option<Zone>,
    tz: Tz,
    status: Status,
}

impl Quiet {
    /// Quiet hours `schedule` (if any) in UTC, with no zone file: what
    /// the tests and a headless server start with. The daemon calls
    /// [`Quiet::use_local_zone`].
    pub fn new(schedule: Option<Schedule>) -> Self {
        let mut quiet = Self {
            control: Control::new(schedule),
            zone: None,
            tz: Tz::utc(),
            status: Status {
                dnd: Dnd::Off,
                source: Source::Default,
                until: None,
            },
        };
        quiet.status = quiet.control.evaluate(&quiet.tz, 0);
        quiet
    }

    /// Reads quiet hours in the environment's zone (`TZ`, else
    /// `/etc/localtime`), re-read whenever its file changes. A problem
    /// is one line for the log; the zone falls back to UTC.
    pub fn use_local_zone(&mut self) -> Option<String> {
        let (zone, tz, problem) = Zone::from_env();
        self.zone = Some(zone);
        self.tz = tz;
        problem
    }

    /// Reads quiet hours in `tz` (the tests' zones).
    pub fn set_tz(&mut self, tz: Tz) {
        self.zone = None;
        self.tz = tz;
    }

    /// The zone quiet hours are read in.
    pub fn tz(&self) -> &Tz {
        &self.tz
    }

    /// The quiet hours in force.
    pub fn schedule(&self) -> Option<Schedule> {
        self.control.schedule()
    }

    /// A reload's quiet hours (see [`Control::set_schedule`]).
    pub fn set_schedule(&mut self, schedule: Option<Schedule>, now: i64) {
        self.refresh_zone();
        self.control.set_schedule(schedule, &self.tz, now);
    }

    /// The user chose `mode` at `now` (Unix seconds).
    pub fn choose(&mut self, mode: Dnd, now: i64) {
        self.refresh_zone();
        self.control.set_manual(mode, &self.tz, now);
    }

    /// The mode at `now`, re-read from the deciders (and the zone file,
    /// when it changed): what the store should hold.
    pub fn refresh(&mut self, now: i64) -> Status {
        if self.status.until.is_some() || self.control.schedule().is_some() {
            self.refresh_zone();
        }
        self.status = self.control.evaluate(&self.tz, now);
        self.status
    }

    /// The last answer [`Quiet::refresh`] gave.
    pub fn status(&self) -> Status {
        self.status
    }

    /// When the mode next changes by itself (Unix seconds): the daemon's
    /// realtime timer arms to this, and holds none without it.
    pub fn wake(&self) -> Option<i64> {
        self.status.until
    }

    fn refresh_zone(&mut self) {
        if let Some(tz) = self.zone.as_mut().and_then(Zone::changed) {
            self.tz = tz;
        }
    }
}

#[cfg(test)]
mod tests;
