//! Super+Alt+S on the lock screen: starts the screen reader through the
//! stage (`crate::reader`), or stops the one this lock screen started.
//!
//! Nothing here waits. Starting is one `fork` and `exec` of this same
//! binary (the stage reads the settings and `PATH`, never the locker).
//! The poll loop watches three descriptors: the running child's pidfd
//! (it ended), its report pipe (a byte: the reader could not start;
//! end of file: it was `exec`ed, or there was nothing to start), and
//! the pidfd of one asked to stop. Stopping is one SIGTERM to the
//! reader's process group, then SIGKILL after [`KILL_AFTER`] if it is
//! still going (see [`signal`]); every
//! child is reaped once it ends. A press while one is stopping queues a
//! start for when it has ended, so its listener, still on the
//! accessibility bus as it exits, is never taken for another reader.
//! A reader that hangs or crashes has no way into the lock: it shares no
//! descriptor with it but the log and the report pipe's far end.
//!
//! Stopping reaches the process the stage `exec`ed and what it started,
//! while it runs: a reader wrapper that forks the real reader and exits
//! (rather than `exec`ing it) has ended before any press, and leaves that
//! reader running, out of the lock screen's reach; so does a child that
//! starts a session of its own. The scope holds them all, but stopping a
//! unit is a D-Bus call and a wait, and the signal is neither.

use std::io::Read as _;
use std::os::fd::{AsFd as _, BorrowedFd, OwnedFd};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use rustix::process::{
    Pid, PidfdFlags, Signal, getpgid, kill_process, kill_process_group, pidfd_open,
    pidfd_send_signal,
};
use scoot_rt::print::warn;

use crate::reader;

/// What the message row says when the reader could not start.
pub const CANNOT_START: &str = "The screen reader could not start.";
/// What a screen reader that already listens is told.
pub const ALREADY_RUNNING: &str = "A screen reader is already running.";
/// How long a reader asked to stop has before it is killed.
pub const KILL_AFTER: Duration = Duration::from_secs(2);
/// How long after this lock screen's reader ended its listener may still
/// be on the bus, and is not taken for another reader's.
pub const LINGER: Duration = Duration::from_secs(2);
/// The descriptors the loop polls ([`ScreenReader::fds`]).
pub const FDS: usize = 3;

/// What a press did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pressed {
    /// The stage is on its way (it may still find nothing installed).
    Starting,
    /// One is still ending: a new one starts once it has.
    Queued,
    /// The reader this lock screen started was asked to end (or a start
    /// queued behind one ending was called off).
    Stopped,
    /// A screen reader listens that this lock screen did not start:
    /// nothing started.
    AlreadyRunning,
    /// The stage itself could not be started.
    CannotStart,
}

/// What a ready descriptor said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heard {
    Nothing,
    /// The reader could not start.
    CannotStart,
}

/// The reader this lock screen started, if any.
pub struct ScreenReader {
    /// The binary the stage runs as: this one.
    exe: PathBuf,
    child: Option<Running>,
    stopping: Option<Stopping>,
    /// A press came while one was stopping.
    start_queued: bool,
    /// When this lock screen's reader last ended.
    ended_at: Option<Instant>,
}

struct Running {
    child: Child,
    /// Readable once it exits; `None` on a kernel without pidfds.
    pidfd: Option<OwnedFd>,
    /// The report pipe's read end, until it has said its piece.
    report: Option<std::io::PipeReader>,
}

struct Stopping {
    child: Child,
    pidfd: OwnedFd,
    /// When to SIGKILL it, until it has been.
    kill_at: Option<Instant>,
}

impl ScreenReader {
    pub fn new(exe: PathBuf) -> Self {
        Self {
            exe,
            child: None,
            stopping: None,
            start_queued: false,
            ended_at: None,
        }
    }

    /// Super+Alt+S (a held key's repeats never get here): stops the
    /// reader this lock screen started, else starts one unless a screen
    /// reader already listens (`someone_listens`).
    pub fn press(&mut self, now: Instant, someone_listens: bool) -> Pressed {
        if self.running(now) {
            self.stop(now);
            return Pressed::Stopped;
        }
        if self.stopping.is_some() {
            self.start_queued = !self.start_queued;
            return if self.start_queued {
                Pressed::Queued
            } else {
                Pressed::Stopped
            };
        }
        let ours_lingers = self
            .ended_at
            .is_some_and(|at| now.saturating_duration_since(at) < LINGER);
        if someone_listens && !ours_lingers {
            return Pressed::AlreadyRunning;
        }
        self.start()
    }

    /// The descriptors the loop polls for readability, each in its slot.
    pub fn fds(&self) -> [Option<BorrowedFd<'_>>; FDS] {
        let child = self.child.as_ref();
        [
            child.and_then(|c| c.pidfd.as_ref()).map(|fd| fd.as_fd()),
            child.and_then(|c| c.report.as_ref()).map(|fd| fd.as_fd()),
            self.stopping.as_ref().map(|s| s.pidfd.as_fd()),
        ]
    }

    /// When [`Self::tick`] is due: a stopping reader's kill.
    pub fn deadline(&self) -> Option<Instant> {
        self.stopping.as_ref().and_then(|s| s.kill_at)
    }

    /// Kills a reader that has not ended [`KILL_AFTER`] after it was asked to.
    pub fn tick(&mut self, now: Instant) {
        let Some(stopping) = self.stopping.as_mut() else {
            return;
        };
        if stopping.kill_at.is_some_and(|at| at <= now) {
            stopping.kill_at = None;
            warn(format_args!(
                "scootlock: screen reader: still running {} s after it was asked to stop; killing it",
                KILL_AFTER.as_secs()
            ));
            let _ = signal(&stopping.child, Some(&stopping.pidfd), Signal::KILL);
        }
    }

    /// Descriptor `slot` of [`Self::fds`] was ready.
    pub fn ready(&mut self, slot: usize, now: Instant) -> Heard {
        match slot {
            0 => {
                if let Some(running) = self.child.as_mut()
                    && !matches!(running.child.try_wait(), Ok(None))
                {
                    // Its report, if any, is in the pipe already.
                    let heard = running.report.take().map_or(Heard::Nothing, read_report);
                    self.child = None;
                    self.ended_at = Some(now);
                    return heard;
                }
                Heard::Nothing
            }
            1 => self
                .child
                .as_mut()
                .and_then(|running| running.report.take())
                .map_or(Heard::Nothing, read_report),
            2 => {
                let Some(stopping) = self.stopping.as_mut() else {
                    return Heard::Nothing;
                };
                if matches!(stopping.child.try_wait(), Ok(None)) {
                    return Heard::Nothing;
                }
                self.stopping = None;
                self.ended_at = Some(now);
                if std::mem::take(&mut self.start_queued) && self.start() == Pressed::CannotStart {
                    return Heard::CannotStart;
                }
                Heard::Nothing
            }
            _ => Heard::Nothing,
        }
    }

    /// Whether the child is still going; reaps it if not, and notes when
    /// it was found ended, so its listener is not taken for another
    /// reader's.
    fn running(&mut self, now: Instant) -> bool {
        let Some(running) = self.child.as_mut() else {
            return false;
        };
        if matches!(running.child.try_wait(), Ok(None)) {
            return true;
        }
        self.child = None;
        self.ended_at = Some(now);
        false
    }

    fn start(&mut self) -> Pressed {
        let pipe = match std::io::pipe() {
            Ok(pipe) => pipe,
            Err(error) => {
                warn(format_args!(
                    "scootlock: screen reader: no report pipe: {error}"
                ));
                return Pressed::CannotStart;
            }
        };
        let (report, writer) = pipe;
        let mut command = Command::new(&self.exe);
        command
            .arg(reader::STAGE)
            .current_dir("/")
            .stdin(Stdio::null())
            .stdout(writer);
        // The write end goes with `command`, so only the child holds it.
        let spawned = command.spawn();
        drop(command);
        match spawned {
            Ok(child) => {
                let pidfd = pidfd_open(Pid::from_child(&child), PidfdFlags::empty()).ok();
                self.child = Some(Running {
                    child,
                    pidfd,
                    report: Some(report),
                });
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
    /// no signal can reach another process. It is watched until it has
    /// ended ([`Self::ready`]), and killed if it takes too long.
    fn stop(&mut self, now: Instant) {
        let Some(running) = self.child.take() else {
            return;
        };
        let Running {
            mut child, pidfd, ..
        } = running;
        if let Err(why) = signal(&child, pidfd.as_ref(), Signal::TERM) {
            warn(format_args!("scootlock: screen reader: stopping it: {why}"));
        }
        match pidfd {
            Some(pidfd) => {
                if let Some(old) = self.stopping.replace(Stopping {
                    child,
                    pidfd,
                    kill_at: Some(now + KILL_AFTER),
                }) {
                    // Never two at once (a start waits for the last to end).
                    let _ = signal(&old.child, Some(&old.pidfd), Signal::KILL);
                }
            }
            // No pidfd to watch it with: reaped if it has ended, else by
            // init once the locker exits.
            None => {
                let _ = child.try_wait();
                self.ended_at = Some(now);
            }
        }
    }
}

/// Sends `signal` to the reader and the processes it started. The stage
/// calls setsid before it execs the reader, so a process group led by the
/// reader's pid is the reader's own: the whole group is signalled, its
/// children too. Before that (a stop just after the press) the stage is
/// still in the locker's group, and only its pid is. `child` is unreaped,
/// so its pid, and the group it leads, can be no one else's.
fn signal(child: &Child, pidfd: Option<&OwnedFd>, signal: Signal) -> rustix::io::Result<()> {
    let pid = Pid::from_child(child);
    if getpgid(Some(pid)).is_ok_and(|group| group == pid) {
        return kill_process_group(pid, signal);
    }
    match pidfd {
        Some(fd) => pidfd_send_signal(fd, signal),
        None => kill_process(pid, signal),
    }
}

/// One read of the report pipe: [`reader::FAILED`], or the end of the
/// file (the reader was `exec`ed, or there was nothing to start).
fn read_report(mut pipe: std::io::PipeReader) -> Heard {
    let mut byte = [0u8; 1];
    match pipe.read(&mut byte) {
        Ok(1) if byte[0] == reader::FAILED => Heard::CannotStart,
        _ => Heard::Nothing,
    }
}
