//! Do-not-disturb: a mode, not a filter list.
//!
//! While on, new notifications skip the screen and go straight to
//! history and the unread count — except critical ones, which still
//! show when the config allows (`dnd-allows-critical`, the default),
//! and cards a rule lets through (`dnd-bypass`). Expiry for cards that
//! skipped the screen never starts, so they stay unread until seen.
//! Turning DND off shows nothing retroactively; `restore` does.
//!
//! **Who sets it** ([`Control`]): the user (`msg dnd`, the bar, the
//! notification center's switch) and, when the config sets `dnd_from` and
//! `dnd_to`, quiet hours ([`super::schedule`]). A manual choice holds
//! until quiet hours' next boundary, then the schedule takes over again:
//! turning DND off at 23:00 inside a 22:00–07:00 window keeps it off until
//! 07:00, and turning it on at 18:00 keeps it on until 22:00, from where
//! the window carries it to 07:00. Without quiet hours a manual choice
//! holds until the next one.
//!
//! The mode survives a reload (a config re-read never touches a manual
//! choice) but never a restart: it starts off, or where quiet hours say,
//! every time.

use scoot_rt::tz::tzif::Tz;

use super::schedule::Schedule;

/// Whether new cards show or hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Dnd {
    /// New cards show (critical or not).
    #[default]
    Off,
    /// New cards hold in history, except criticals and bypasses.
    On,
}

impl Dnd {
    /// The `msg dnd` word for this mode.
    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::On => "on",
        }
    }

    /// Whether the mode holds `critical`: the opposite of showing it.
    pub fn holds(self) -> bool {
        matches!(self, Self::On)
    }

    /// The other mode: what a toggle sets.
    pub fn flipped(self) -> Self {
        match self {
            Self::Off => Self::On,
            Self::On => Self::Off,
        }
    }

    fn of(on: bool) -> Self {
        if on { Self::On } else { Self::Off }
    }
}

/// What set the mode in force.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// No choice and no quiet hours: off.
    Default,
    /// The user (`msg dnd`, the bar, the center's switch).
    Manual,
    /// Quiet hours.
    Schedule,
}

impl Source {
    /// The wire word for this source.
    pub fn name(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Manual => "manual",
            Self::Schedule => "schedule",
        }
    }
}

/// The mode in force, why, and when it next changes by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Status {
    pub dnd: Dnd,
    pub source: Source,
    /// Unix seconds at which the mode next changes without anyone asking
    /// (quiet hours' next boundary), `None` when nothing will change it.
    pub until: Option<i64>,
}

/// Who decides the mode: a manual choice, quiet hours, or neither. Pure:
/// the caller passes the zone and the instant.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Control {
    schedule: Option<Schedule>,
    /// The user's choice and when it lapses (the schedule's boundary after
    /// it was made; `None` holds until the next choice).
    manual: Option<(Dnd, Option<i64>)>,
}

impl Control {
    /// No choice yet, under `schedule` (if any).
    pub fn new(schedule: Option<Schedule>) -> Self {
        Self {
            schedule,
            manual: None,
        }
    }

    /// The quiet hours in force.
    pub fn schedule(&self) -> Option<Schedule> {
        self.schedule
    }

    /// A reload's quiet hours. A manual choice survives (a reload never
    /// overrides the user), lapsing at the new schedule's next boundary,
    /// or never without one.
    pub fn set_schedule(&mut self, schedule: Option<Schedule>, tz: &Tz, now: i64) {
        if self.schedule == schedule {
            return;
        }
        self.schedule = schedule;
        // A choice already lapsed is gone, even if no evaluation has
        // happened since (an idle daemon takes no turn at a lapse that
        // changes nothing): re-lapsing it would bring it back.
        if self.manual_lapse().is_some_and(|at| at <= now) {
            self.manual = None;
        }
        if let Some((mode, _)) = self.manual {
            self.manual = Some((mode, schedule.map(|s| s.at(tz, now).next)));
        }
    }

    /// When the manual choice in force lapses, if one does. The status's
    /// `until` can lie past it (quiet hours carry the same mode on), but
    /// the source changes there, so an answer kept by a caller must end
    /// at it too.
    pub fn manual_lapse(&self) -> Option<i64> {
        self.manual.and_then(|(_, lapse)| lapse)
    }

    /// The user chose `mode` at `now`: it holds until quiet hours' next
    /// boundary (or the next choice, without quiet hours).
    pub fn set_manual(&mut self, mode: Dnd, tz: &Tz, now: i64) {
        let lapse = self.schedule.map(|s| s.at(tz, now).next);
        self.manual = Some((mode, lapse));
    }

    /// The mode at `now`: a manual choice that has not lapsed, else quiet
    /// hours, else off. A lapsed choice is forgotten here.
    pub fn evaluate(&mut self, tz: &Tz, now: i64) -> Status {
        if let Some((mode, lapse)) = self.manual {
            if lapse.is_none_or(|at| now < at) {
                // The mode changes at the lapse only when quiet hours then
                // say otherwise; a choice that quiet hours carry on (on at
                // 18:00 under a 22:00 start) changes at their next boundary.
                let until = match (lapse, self.schedule) {
                    (Some(at), Some(schedule)) => {
                        let then = schedule.at(tz, at);
                        Some(if Dnd::of(then.on) == mode {
                            then.next
                        } else {
                            at
                        })
                    }
                    (lapse, _) => lapse,
                };
                return Status {
                    dnd: mode,
                    source: Source::Manual,
                    until,
                };
            }
            self.manual = None;
        }
        match self.schedule {
            Some(schedule) => {
                let phase = schedule.at(tz, now);
                Status {
                    dnd: Dnd::of(phase.on),
                    source: Source::Schedule,
                    until: Some(phase.next),
                }
            }
            None => Status {
                dnd: Dnd::Off,
                source: Source::Default,
                until: None,
            },
        }
    }
}

#[cfg(test)]
mod tests;
