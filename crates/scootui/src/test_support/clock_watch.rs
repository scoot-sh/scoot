//! Notices the wall clock being set under a test that counts a process's
//! wakeups. The shell apps' clock timers are `CLOCK_REALTIME` with
//! `TFD_TIMER_CANCEL_ON_SET`, so each wakes when the clock is set (NTP
//! stepping it, `date -s`, a VM syncing to its host), as it should: a
//! window a set fell in says nothing about what else wakes the process.

use std::os::fd::OwnedFd;

use rustix::io::Errno;
use rustix::time::{
    Itimerspec, TimerfdClockId, TimerfdFlags, TimerfdTimerFlags, Timespec, timerfd_create,
    timerfd_settime,
};

/// A timer the kernel cancels on the same event as the apps' clock timers.
#[derive(Debug)]
pub struct ClockWatch(OwnedFd);

impl ClockWatch {
    /// Watches from now on.
    pub fn start() -> Self {
        let fd = timerfd_create(
            TimerfdClockId::Realtime,
            TimerfdFlags::CLOEXEC | TimerfdFlags::NONBLOCK,
        )
        .unwrap();
        // Due far past any run, so only a set makes it readable.
        let never = Itimerspec {
            it_interval: Timespec {
                tv_sec: 0,
                tv_nsec: 0,
            },
            it_value: Timespec {
                tv_sec: 1 << 40,
                tv_nsec: 0,
            },
        };
        let flags = TimerfdTimerFlags::ABSTIME | TimerfdTimerFlags::CANCEL_ON_SET;
        timerfd_settime(&fd, flags, &never).unwrap();
        Self(fd)
    }

    /// Whether the clock was set since [`Self::start`].
    pub fn was_set(self) -> bool {
        match rustix::io::read(&self.0, &mut [0u8; 8]) {
            Err(Errno::AGAIN) => false,
            Err(Errno::CANCELED) => true,
            other => panic!("the clock watch read {other:?}"),
        }
    }
}
