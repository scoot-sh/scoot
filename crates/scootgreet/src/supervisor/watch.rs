//! When the login screen has failed, as a pure state: what the greeter said
//! and the time in, the verdict out.

use std::process::ExitStatus;
use std::time::{Duration, Instant};

#[cfg(test)]
mod tests;

/// The byte the greeter writes once greetd has accepted a session. Any
/// other byte only says it is alive.
pub const ACCEPTED: u8 = b'S';

/// The longest silence after the first frame. The greeter writes every
/// 30 s.
pub const HEARTBEAT: Duration = Duration::from_secs(90);

/// How long cage may take to close after a login. greetd itself starts
/// signalling the greeter 5 s after it accepts a session.
const CLOSING: Duration = Duration::from_secs(4);

pub struct Limits {
    /// From cage's start to the first byte.
    pub startup: Duration,
    /// Between bytes after that.
    pub heartbeat: Duration,
    /// From [`ACCEPTED`] to cage's exit.
    pub closing: Duration,
}

impl Limits {
    pub fn new(startup: Duration) -> Self {
        Self {
            startup,
            heartbeat: HEARTBEAT,
            closing: CLOSING,
        }
    }
}

/// How a login screen ended.
#[derive(Debug, PartialEq, Eq)]
pub enum End {
    /// greetd has a session to start.
    Accepted,
    NoFirstFrame,
    Quiet,
    /// cage went away with no session accepted, whatever its status.
    Exited(ExitStatus),
}

enum Phase {
    Starting,
    Running,
    /// A session is accepted: the rest can only be late, not wrong.
    Closing,
}

pub struct Watch {
    phase: Phase,
    deadline: Instant,
    heartbeat: Duration,
    closing: Duration,
}

impl Watch {
    pub fn new(limits: &Limits, now: Instant) -> Self {
        Self {
            phase: Phase::Starting,
            deadline: now + limits.startup,
            heartbeat: limits.heartbeat,
            closing: limits.closing,
        }
    }

    /// When [`Watch::overdue`] next has something to say.
    pub fn deadline(&self) -> Instant {
        self.deadline
    }

    /// The greeter wrote `bytes` (at least one).
    pub fn heard(&mut self, bytes: &[u8], now: Instant) {
        if matches!(self.phase, Phase::Closing) {
            return;
        }
        if bytes.contains(&ACCEPTED) {
            self.phase = Phase::Closing;
            self.deadline = now + self.closing;
        } else {
            self.phase = Phase::Running;
            self.deadline = now + self.heartbeat;
        }
    }

    /// cage exited with `status`.
    pub fn exited(&self, status: ExitStatus) -> End {
        match self.phase {
            Phase::Closing => End::Accepted,
            Phase::Starting | Phase::Running => End::Exited(status),
        }
    }

    /// The end, if cage is still there at `now` and should not be.
    pub fn overdue(&self, now: Instant) -> Option<End> {
        (now >= self.deadline).then_some(match self.phase {
            Phase::Starting => End::NoFirstFrame,
            Phase::Running => End::Quiet,
            Phase::Closing => End::Accepted,
        })
    }
}
