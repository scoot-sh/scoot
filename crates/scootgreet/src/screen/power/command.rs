//! A configured command for a power action (`settings`): run as its argv,
//! never through a shell, with nothing to read and the login screen's
//! output. Waited for on a pidfd in the screen's `poll`, so it is reaped
//! the moment it ends and the screen never blocks on it.

use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::process::{Child, Command, Stdio};

/// A command started and not yet reaped.
pub struct Running {
    child: Child,
    /// Readable once it has ended. `None` on a kernel without pidfds: it
    /// is then checked whenever the screen wakes for anything else.
    exited: Option<OwnedFd>,
}

impl Running {
    /// Starts `argv`.
    pub fn spawn(argv: &[String]) -> Result<Self, String> {
        let (program, args) = argv.split_first().ok_or("an empty command")?;
        let child = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .spawn()
            .map_err(|error| format!("{program}: {error}"))?;
        let pid = rustix::process::Pid::from_child(&child);
        let exited = rustix::process::pidfd_open(pid, rustix::process::PidfdFlags::empty()).ok();
        Ok(Self { child, exited })
    }

    /// What to poll for its end, when there is one.
    pub fn fd(&self) -> Option<BorrowedFd<'_>> {
        self.exited.as_ref().map(AsFd::as_fd)
    }

    /// How it ended, once it has: `Err` names a failure.
    pub fn reap(&mut self) -> Option<Result<(), String>> {
        match self.child.try_wait() {
            Ok(None) => None,
            Ok(Some(status)) if status.success() => Some(Ok(())),
            Ok(Some(status)) => Some(Err(status.to_string())),
            Err(error) => Some(Err(error.to_string())),
        }
    }
}
