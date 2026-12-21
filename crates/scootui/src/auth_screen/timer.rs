//! The one timerfd behind the clock tick, the progress line and the
//! lockout countdown: armed for the earliest deadline, re-armed only when
//! that deadline changes, so an idle locker makes no timer syscalls
//! between ticks.

use std::io;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::time::{Duration, Instant};

use rustix::time::{
    Itimerspec, TimerfdClockId, TimerfdFlags, TimerfdTimerFlags, Timespec, timerfd_create,
    timerfd_settime,
};

use super::clock::ClockText;

#[cfg(test)]
mod tests;

/// How close two deadlines are to count as the same.
pub const SLACK: Duration = Duration::from_millis(5);

/// A monotonic timerfd and the deadline it is armed for.
#[derive(Debug)]
pub struct Timer {
    fd: OwnedFd,
    armed: Option<Instant>,
}

impl Timer {
    pub fn new() -> io::Result<Self> {
        let fd = timerfd_create(
            TimerfdClockId::Monotonic,
            TimerfdFlags::CLOEXEC | TimerfdFlags::NONBLOCK,
        )?;
        Ok(Self { fd, armed: None })
    }

    /// Fire at `deadline` (now if it has passed), or never for `None`.
    /// A no-op when already armed within [`SLACK`] of that (the clock's
    /// deadline is recomputed from the wall clock on every turn, and must
    /// not cost a syscall per keystroke).
    pub fn arm(&mut self, deadline: Option<Instant>, now: Instant) {
        let same = match (deadline, self.armed) {
            (None, None) => true,
            (Some(a), Some(b)) => a.max(b).duration_since(a.min(b)) <= SLACK,
            _ => false,
        };
        if same {
            return;
        }
        let value = match deadline {
            // At least a nanosecond: an all-zero value disarms.
            Some(at) => at
                .saturating_duration_since(now)
                .max(Duration::from_nanos(1)),
            None => Duration::ZERO,
        };
        let spec = Itimerspec {
            it_interval: Timespec {
                tv_sec: 0,
                tv_nsec: 0,
            },
            it_value: Timespec {
                tv_sec: i64::try_from(value.as_secs()).unwrap_or(i64::MAX),
                tv_nsec: i64::from(value.subsec_nanos()),
            },
        };
        if timerfd_settime(&self.fd, TimerfdTimerFlags::empty(), &spec).is_ok() {
            self.armed = deadline;
        }
    }

    /// Read the expirations off (the poll said readable): it is disarmed
    /// now, until the next `arm`.
    pub fn drain(&mut self) {
        let mut count = [0u8; 8];
        let _ = rustix::io::read(&self.fd, &mut count);
        self.armed = None;
    }
}

impl AsFd for Timer {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.fd.as_fd()
    }
}

/// The clock's timer: `CLOCK_REALTIME`, armed for an absolute minute
/// boundary with `TFD_TIMER_CANCEL_ON_SET`, so a resume from suspend, an
/// NTP step or a manual clock change wakes it at once (the read fails
/// with `ECANCELED`) instead of leaving the clock wrong until a relative
/// timer runs out. Every wake, cancelled or not, recomputes the text and
/// re-arms.
#[derive(Debug)]
pub struct ClockTimer {
    fd: OwnedFd,
    /// The Unix second it is armed for.
    armed: Option<i64>,
}

impl ClockTimer {
    pub fn new() -> io::Result<Self> {
        let fd = timerfd_create(
            TimerfdClockId::Realtime,
            TimerfdFlags::CLOEXEC | TimerfdFlags::NONBLOCK,
        )?;
        Ok(Self { fd, armed: None })
    }

    /// Fire when the minute `text` shows ends ([`ClockText::ends`]): at
    /// once if that has passed, as it has when a minute turned after the
    /// text was written. Never from the wall clock now, which would skip
    /// the minute the text missed.
    pub fn arm_for(&mut self, text: &ClockText) {
        self.arm(text.ends());
    }

    /// Fire at Unix second `at` (a minute boundary). A no-op when already
    /// armed for it.
    fn arm(&mut self, at: i64) {
        if self.armed == Some(at) {
            return;
        }
        let spec = Itimerspec {
            it_interval: Timespec {
                tv_sec: 0,
                tv_nsec: 0,
            },
            it_value: Timespec {
                tv_sec: at.max(1),
                tv_nsec: 0,
            },
        };
        let flags = TimerfdTimerFlags::ABSTIME | TimerfdTimerFlags::CANCEL_ON_SET;
        if timerfd_settime(&self.fd, flags, &spec).is_ok() {
            self.armed = Some(at);
        }
    }

    /// Read the wake off (an expiry, or `ECANCELED` after a clock jump):
    /// either way the caller recomputes and re-arms.
    pub fn drain(&mut self) {
        let mut count = [0u8; 8];
        let _ = rustix::io::read(&self.fd, &mut count);
        self.armed = None;
    }
}

impl AsFd for ClockTimer {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.fd.as_fd()
    }
}
