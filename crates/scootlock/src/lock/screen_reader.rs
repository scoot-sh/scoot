//! Super+Alt+S on the lock screen: starts the screen reader through the
//! stage (`crate::reader`), or stops the one this lock screen started.
//!
//! Nothing here waits. Starting is one `fork` and `exec` of this same
//! binary (the stage reads the settings and `PATH`, never the locker);
//! the child is watched through a pidfd in the poll loop, so a stage that
//! could not start the reader is heard the moment it exits; stopping is
//! one signal through that pidfd. A reader that hangs or crashes has no
//! way into the lock: it shares no descriptor with it but the log.

use std::os::fd::{AsFd as _, BorrowedFd, OwnedFd};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};

use rustix::process::{Pid, PidfdFlags, Signal, pidfd_open, pidfd_send_signal};
use scoot_rt::print::warn;

use crate::reader;

/// What the message row says when the reader could not start.
pub const CANNOT_START: &str = "The screen reader could not start.";
/// What a screen reader that already listens is told.
pub const ALREADY_RUNNING: &str = "A screen reader is already running.";

/// What a press did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pressed {
    /// The stage is on its way (it may still find nothing installed).
    Starting,
    /// The reader this lock screen started was asked to end.
    Stopped,
    /// A screen reader listens that this lock screen did not start:
    /// nothing started.
    AlreadyRunning,
    /// The stage itself could not be started.
    CannotStart,
}

/// The reader this lock screen started, if any.
pub struct ScreenReader {
    /// The binary the stage runs as: this one.
    exe: PathBuf,
    child: Option<Running>,
}

struct Running {
    child: Child,
    /// Readable once it exits; `None` on a kernel without pidfds.
    pidfd: Option<OwnedFd>,
}

impl ScreenReader {
    pub fn new(exe: PathBuf) -> Self {
        Self { exe, child: None }
    }

    /// Super+Alt+S (a held key's repeats never get here): stops the
    /// reader this lock screen started, else starts one unless a screen
    /// reader already listens (`someone_listens`).
    pub fn press(&mut self, someone_listens: bool) -> Pressed {
        if self.running() {
            self.stop();
            return Pressed::Stopped;
        }
        if someone_listens {
            return Pressed::AlreadyRunning;
        }
        self.start()
    }

    /// The descriptor the loop polls for the child's exit.
    pub fn exit_fd(&self) -> Option<BorrowedFd<'_>> {
        self.child.as_ref()?.pidfd.as_ref().map(|fd| fd.as_fd())
    }

    /// The child's pidfd was readable: reaps it if it has ended.
    /// `Some(true)` when it ended saying the reader could not start.
    pub fn exited(&mut self) -> Option<bool> {
        let running = self.child.as_mut()?;
        let status = match running.child.try_wait() {
            Ok(Some(status)) => status,
            Ok(None) => return None,
            Err(_) => {
                self.child = None;
                return None;
            }
        };
        self.child = None;
        Some(ended(status))
    }

    /// Whether the child is still going; reaps it if not.
    fn running(&mut self) -> bool {
        let Some(running) = self.child.as_mut() else {
            return false;
        };
        if matches!(running.child.try_wait(), Ok(None)) {
            return true;
        }
        self.child = None;
        false
    }

    fn start(&mut self) -> Pressed {
        let mut command = Command::new(&self.exe);
        command
            .arg(reader::STAGE)
            .current_dir("/")
            .stdin(Stdio::null());
        match command.spawn() {
            Ok(child) => {
                let pidfd = pidfd_open(Pid::from_child(&child), PidfdFlags::empty()).ok();
                self.child = Some(Running { child, pidfd });
                Pressed::Starting
            }
            Err(error) => {
                warn(format_args!(
                    "scootlock: screen reader: cannot start {}: {error}",
                    self.exe.display()
                ));
                Pressed::CannotStart
            }
        }
    }

    /// Asks it to end, never waiting: an unreaped child keeps its pid, so
    /// the signal cannot reach another process. It is reaped by init once
    /// the locker ends, if not before.
    fn stop(&mut self) {
        let Some(running) = self.child.take() else {
            return;
        };
        let sent = match &running.pidfd {
            Some(fd) => pidfd_send_signal(fd, Signal::TERM),
            None => rustix::process::kill_process(Pid::from_child(&running.child), Signal::TERM),
        };
        if let Err(why) = sent {
            warn(format_args!("scootlock: screen reader: stopping it: {why}"));
        }
    }
}

/// Whether `status` is the stage saying the reader could not start.
pub fn ended(status: ExitStatus) -> bool {
    matches!(status.code(), Some(reader::MISSING | reader::CANNOT_RUN))
}
