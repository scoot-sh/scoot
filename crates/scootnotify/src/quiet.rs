//! Do-not-disturb's clock: the [`Control`] that decides the mode, the
//! local zone quiet hours are read in, and the mode last applied.
//!
//! The daemon owns one: it asks [`Quiet::refresh`] each turn. The answer
//! is kept for as long as it holds (from when it was worked out until its
//! `until`), so a turn costs a comparison plus, while quiet hours or a
//! lapsing manual choice exist, one `statx` of the zone file; the zone
//! lookups run only past a boundary, after a change of zone, clock
//! (backwards) or choice. It also arms a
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
    /// The Unix seconds `[from, until)` over which `status` holds: from
    /// when it was worked out (a clock set back before it works it out
    /// again) to its `until` (`i64::MAX` with none). `None` after
    /// anything that may change the answer (a choice, a schedule, a zone).
    valid: Option<(i64, i64)>,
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
            valid: None,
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
        self.valid = None;
        problem
    }

    /// Reads quiet hours in `tz` (the tests' zones).
    pub fn set_tz(&mut self, tz: Tz) {
        self.zone = None;
        self.tz = tz;
        self.valid = None;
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
        self.valid = None;
    }

    /// The user chose `mode` at `now` (Unix seconds).
    pub fn choose(&mut self, mode: Dnd, now: i64) {
        self.refresh_zone();
        self.control.set_manual(mode, &self.tz, now);
        self.valid = None;
    }

    /// The mode at `now`, re-read from the deciders (and the zone file,
    /// when it changed): what the store should hold.
    pub fn refresh(&mut self, now: i64) -> Status {
        let lapses = self.status.until.is_some() || self.control.schedule().is_some();
        if lapses && self.refresh_zone() {
            self.valid = None;
        }
        if self
            .valid
            .is_some_and(|(from, until)| from <= now && now < until)
        {
            return self.status;
        }
        self.status = self.control.evaluate(&self.tz, now);
        // Kept until the mode or its source next changes: the status's
        // `until`, or a manual choice's lapse when quiet hours carry its
        // mode on past it (the choice is gone there, the schedule rules).
        let until = match (self.status.until, self.control.manual_lapse()) {
            (Some(until), Some(lapse)) => until.min(lapse),
            (until, lapse) => until.or(lapse).unwrap_or(i64::MAX),
        };
        self.valid = Some((now, until));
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

    /// Re-reads the zone when its file changed; whether it did.
    fn refresh_zone(&mut self) -> bool {
        match self.zone.as_mut().and_then(Zone::changed) {
            Some(tz) => {
                self.tz = tz;
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests;
