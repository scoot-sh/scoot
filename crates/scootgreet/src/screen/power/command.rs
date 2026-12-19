//! A configured command for a power action (`settings`): run as its argv,
//! never through a shell, from `/`, with nothing to read, the login
//! screen's output, and its environment less what is the greeter's own
//! (greetd's socket, the Wayland display, the supervisor's descriptor).
//! Waited for on a pidfd in the screen's `poll`, so it is reaped the moment
//! it ends and the screen never blocks on it. One that has not ended after
//! [`COMMAND_TTL`] is killed (SIGKILL) and reaped, and its button is free
//! again.

use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// How long a command may run before it is killed.
#[cfg(not(test))]
pub const COMMAND_TTL: Duration = Duration::from_secs(60);
#[cfg(test)]
pub const COMMAND_TTL: Duration = Duration::from_millis(400);

/// What the greeter has in its environment that is no business of a
/// power command's.
const GREETER_ONLY: [&str; 5] = [
    "GREETD_SOCK",
    "WAYLAND_DISPLAY",
    "WAYLAND_SOCKET",
    "SCOOTGREET_ALIVE_FD",
    "SCOOTGREET_TEST_HANG",
];

/// How a command ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    Done,
    /// It failed: its status, or why it could not be waited for.
    Failed(String),
    /// It ran past [`COMMAND_TTL`] and was killed.
    Killed,
}

/// A command started and not yet reaped.
pub struct Running {
    child: Child,
    /// Readable once it has ended. `None` on a kernel without pidfds: it
    /// is then checked whenever the screen wakes for anything else.
    exited: Option<OwnedFd>,
    started: Instant,
}

impl Running {
    /// Starts `argv` at `now`.
    pub fn spawn(argv: &[String], now: Instant) -> Result<Self, String> {
        let (program, args) = argv.split_first().ok_or("an empty command")?;
        let mut command = Command::new(program);
        command.args(args).current_dir("/").stdin(Stdio::null());
        for name in GREETER_ONLY {
            command.env_remove(name);
        }
        let child = command
            .spawn()
            .map_err(|error| format!("{program}: {error}"))?;
        let pid = rustix::process::Pid::from_child(&child);
        let exited = rustix::process::pidfd_open(pid, rustix::process::PidfdFlags::empty()).ok();
        Ok(Self {
            child,
            exited,
            started: now,
        })
    }

    /// What to poll for its end, when there is one.
    pub fn fd(&self) -> Option<BorrowedFd<'_>> {
        self.exited.as_ref().map(AsFd::as_fd)
    }

    /// When it is killed if it has not ended.
    pub fn deadline(&self) -> Instant {
        self.started + COMMAND_TTL
    }

    /// How it ended, once it has, or once it is past its deadline at `now`
    /// (then killed and reaped here).
    pub fn reap(&mut self, now: Instant) -> Option<Ended> {
        match self.child.try_wait() {
            Ok(Some(status)) if status.success() => Some(Ended::Done),
            Ok(Some(status)) => Some(Ended::Failed(status.to_string())),
            Err(error) => Some(Ended::Failed(error.to_string())),
            Ok(None) if now >= self.deadline() => {
                let _ = self.child.kill();
                // SIGKILL cannot be caught: this returns at once.
                let _ = self.child.wait();
                Some(Ended::Killed)
            }
            Ok(None) => None,
        }
    }
}
