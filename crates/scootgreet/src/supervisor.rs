//! `scootgreet session`: runs the login screen under cage and watches it, so
//! that a login screen that cannot draw, crashes or hangs ends in a text
//! login rather than a dead console.
//!
//! The chain greetd starts is `scootgreet-greeter` (a shell script) → this →
//! cage → the greeter. This draws nothing and reads no answer. It cancels
//! whatever login a dead greeter left in greetd, starts cage, and waits for
//! one of:
//!
//! - the greeter saying greetd accepted a session: exit 0, the only way to;
//! - cage exiting, or the greeter saying nothing for too long: kill the
//!   login screen, cancel again, say why on the console and in the log, and
//!   exit 1. The script then runs `scootgreet-fallback`, greetd's own
//!   text login.
//!
//! **What the greeter says**, on the descriptor `stage::ALIVE_FD` names: a
//! byte once its first frame is on screen and at least every
//! `watch::HEARTBEAT` after that, any value but [`watch::ACCEPTED`]; and
//! `ACCEPTED` once `start_session` has succeeded, after which it exits.
//!
//! cage's exit status is not enough to tell a login from a failure. cage
//! returns the greeter's status when the greeter goes away, but 0 when it
//! is stopped by SIGTERM or its display goes (`cage.c` 0.3.1,
//! `return_app_code`), and a crash while it shuts down after a good login is
//! non-zero with a session waiting in greetd.
//!
//! **Nothing outlives its parent.** greetd signals only the script's pid. The
//! kernel ends this process when the script dies and cage when this process
//! does (parent death signals), so cage never keeps the screen while a text
//! login waits behind it.
//!
//! cage notices the greeter's end by a descriptor that every process the
//! greeter starts inherits. A greeter that leaves one behind keeps cage up
//! until the heartbeat runs out.
//!
//! **Not caught:** a cage that stops drawing while the greeter still
//! answers, and this process stopped by a signal or stuck in the kernel.

use std::fmt;
use std::fs::File;
use std::io::{self, Read as _, Write};
use std::os::fd::OwnedFd;
use std::os::unix::process::ExitStatusExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, ExitStatus};
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::process::{Pid, PidfdFlags, Signal, getppid, kill_process_group, pidfd_open};

use crate::cli::SessionArgs;
use crate::greetd::client;
use crate::login::{Env, Say};
use crate::protect;
use crate::say;

mod config;
pub mod journal;
mod log;
pub mod stage;
pub mod watch;

#[cfg(test)]
mod tests;

use watch::{End, Limits, Watch};

/// Exit status: greetd accepted a session.
pub const ACCEPTED: i32 = 0;
/// Exit status: the login screen failed and is gone.
pub const FAILED: i32 = 1;

/// How long a killed login screen may take to go before the text login is
/// started anyway.
const REAP: Duration = Duration::from_secs(2);

/// Why there is no login screen. Names programs, times and statuses only.
#[derive(Debug)]
enum Failure {
    NotParent(i32),
    NoSocket,
    /// A program that cannot be run, found before anything was started.
    Program(PathBuf, io::Error),
    Start(io::Error),
    Watching(io::Error),
    NoFirstFrame(Duration),
    Quiet(Duration),
    Exited(ExitStatus),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotParent(pid) => write!(
                f,
                "process {pid}, named by --parent, is gone or did not start this directly"
            ),
            Self::NoSocket => write!(f, "GREETD_SOCK is not set"),
            Self::Program(path, error) => write!(f, "cannot run {}: {error}", path.display()),
            Self::Start(error) => write!(f, "the login screen did not start: {error}"),
            Self::Watching(error) => write!(f, "cannot watch the login screen: {error}"),
            Self::NoFirstFrame(limit) => write!(f, "no first frame within {} s", limit.as_secs()),
            Self::Quiet(limit) => write!(
                f,
                "the login screen gave no sign of life for {} s",
                limit.as_secs()
            ),
            Self::Exited(status) => match (status.code(), status.signal()) {
                (Some(0), _) => write!(f, "the login screen closed without a login"),
                // As a shell does, cage reports a greeter killed by signal N
                // as 128 + N.
                (Some(code @ 129..=192), _) => write!(
                    f,
                    "the login screen exited with status {code} (signal {})",
                    code - 128
                ),
                (Some(code), _) => write!(f, "the login screen exited with status {code}"),
                (None, Some(signal)) => write!(f, "cage was killed by signal {signal}"),
                (None, None) => write!(f, "the login screen ended"),
            },
        }
    }
}

/// Runs `scootgreet session`; the process exit status.
pub fn run(args: &SessionArgs, env: &Env, err: &mut impl Write) -> i32 {
    let mut tee = journal::Tee {
        console: err,
        socket: &args.journal,
    };
    let mut say = Say::new(&mut tee);
    // This process holds no secret, so going on without is right; what
    // matters is the core limit cage and the greeter inherit.
    if let Err(why) = protect::refuse_dumps() {
        say.line(format_args!("{why}; going on"));
    }
    // The script greetd knows by pid: when greetd stops it, this goes too.
    let _ = rustix::process::set_parent_process_death_signal(Some(Signal::TERM));
    // Gone before the line above: nobody would send the signal, and greetd
    // may already be starting the next one.
    if let Some(pid) = args.parent.filter(|&pid| !is_parent(pid)) {
        let failure = Failure::NotParent(pid);
        say.line(format_args!("{failure}"));
        log::append(&args.log, &format!("scootgreet session: {failure}"));
        return FAILED;
    }
    let (startup, complaint) = config::startup_timeout(&args.config);
    if let Some(why) = complaint {
        say.line(format_args!(
            "{}: {why}; using {} s for startup-timeout",
            args.config.display(),
            startup.as_secs()
        ));
    }
    let sock = env
        .greetd_sock
        .as_deref()
        .filter(|sock| !sock.is_empty())
        .map(Path::new);
    // Whether the login screen's own lines went to the journal: the
    // console's line then says where to read them.
    let mut journaled = false;
    let failure = match sock {
        None => Failure::NoSocket,
        Some(sock) => {
            // A login the last greeter left half done would block the next.
            // Not fatal: the greeter cancels for itself too.
            if let Err(error) = client::cancel_pending(sock) {
                say.line(format_args!("cancelling a stale login: {error}"));
            }
            let stream = journal::stream(&args.journal);
            journaled = stream.is_some();
            match login_screen(args, stream, &Limits::new(startup)) {
                Ok(()) => return ACCEPTED,
                Err(failure) => {
                    let _ = client::cancel_pending(sock);
                    failure
                }
            }
        }
    };
    let more = if journaled {
        " (the login screen's own messages: journalctl -b -t scootgreet)"
    } else {
        ""
    };
    say.line(format_args!("{failure}; text login follows{more}"));
    log::append(&args.log, &format!("scootgreet session: {failure}"));
    FAILED
}

/// Whether `pid` is this process's parent: false once it has died, as this
/// process then has another.
fn is_parent(pid: i32) -> bool {
    getppid().map(|parent| parent.as_raw_nonzero().get()) == Some(pid)
}

/// Runs cage and the greeter until a session is accepted or the login
/// screen has failed. Nothing of it is left running either way.
fn login_screen(
    args: &SessionArgs,
    stream: Option<OwnedFd>,
    limits: &Limits,
) -> Result<(), Failure> {
    let greeter = match &args.greeter {
        Some(path) => path.clone(),
        None => std::env::current_exe().map_err(Failure::Start)?,
    };
    for program in [&args.cage, &greeter] {
        runnable(program).map_err(|error| Failure::Program(program.clone(), error))?;
    }
    let (signs, writer) = io::pipe().map_err(Failure::Start)?;
    let signs = File::from(OwnedFd::from(signs));
    let flags = rustix::fs::fcntl_getfl(&signs).map_err(|e| Failure::Start(e.into()))?;
    rustix::fs::fcntl_setfl(&signs, flags | rustix::fs::OFlags::NONBLOCK)
        .map_err(|e| Failure::Start(e.into()))?;
    let mut command = stage::command(&args.cage, &greeter, &args.config, OwnedFd::from(writer));
    // cage's stderr, and the greeter's through it: the journal when it
    // answers, named in JOURNAL_STREAM as systemd names a service's, so the
    // greeter marks its lines' levels; else the console greetd gave.
    match stream {
        Some(stream) => {
            if let Ok(stat) = rustix::fs::fstat(&stream) {
                command.env(say::JOURNAL_STREAM, say::stream_value(&stat));
            }
            command.stderr(stream);
        }
        None => {
            command.env_remove(say::JOURNAL_STREAM);
        }
    }
    let child = command.spawn().map_err(Failure::Start)?;
    // The stream is cage's now: this process keeps no copy.
    drop(command);
    supervise(child, signs, limits)
}

/// Whether `path` is a program this user may run. Only for a clear reason in
/// the log: the exec that follows finds out for itself.
fn runnable(path: &Path) -> io::Result<()> {
    if !std::fs::metadata(path)?.is_file() {
        return Err(io::Error::other("not a file"));
    }
    Ok(rustix::fs::access(path, rustix::fs::Access::EXEC_OK)?)
}

/// Watches `child` (the leader of its own process group) to its end. The
/// whole group is dead when this returns.
fn supervise(mut child: Child, signs: File, limits: &Limits) -> Result<(), Failure> {
    let end = watch(&mut child, signs, limits);
    if end.is_err() {
        kill_group(&child);
    }
    reap(&mut child);
    match end {
        Ok(End::Accepted) => Ok(()),
        Ok(End::NoFirstFrame) => Err(Failure::NoFirstFrame(limits.startup)),
        Ok(End::Quiet) => Err(Failure::Quiet(limits.heartbeat)),
        Ok(End::Exited(status)) => Err(Failure::Exited(status)),
        Err(error) => Err(Failure::Watching(error)),
    }
}

fn watch(child: &mut Child, mut signs: File, limits: &Limits) -> io::Result<End> {
    let pidfd = pidfd_open(Pid::from_child(child), PidfdFlags::empty())?;
    let mut open = true;
    // Both deadlines are `Instant`s and `poll` timeouts, which are
    // CLOCK_MONOTONIC on Linux: it stands still while the machine is
    // suspended, so a laptop that sleeps at the login screen trips neither.
    let mut watch = Watch::new(limits, Instant::now());
    loop {
        let left = watch.deadline().saturating_duration_since(Instant::now());
        let timeout = Timespec::try_from(left).ok();
        let mut fds = [
            PollFd::new(&pidfd, PollFlags::IN),
            PollFd::new(&signs, PollFlags::IN),
        ];
        // A closed pipe polls as ready for ever: it is left out.
        let wanted = if open { 2 } else { 1 };
        match poll(&mut fds[..wanted], timeout.as_ref()) {
            Ok(_) | Err(rustix::io::Errno::INTR) => {}
            Err(error) => return Err(error.into()),
        }
        // The exit before the pipe: what the greeter wrote before it went
        // is then already there to read.
        let exited = !fds[0].revents().is_empty();
        if open {
            open = hear(&mut signs, &mut watch);
        }
        if exited {
            // What cage left running.
            kill_group(child);
            return Ok(watch.exited(child.wait()?));
        }
        if let Some(end) = watch.overdue(Instant::now()) {
            kill_group(child);
            return Ok(end);
        }
    }
}

/// Reads what is in the pipe, at most one pipe's worth so that a greeter
/// writing without pause cannot hold the watch up; false once it is closed.
fn hear(signs: &mut File, watch: &mut Watch) -> bool {
    let mut bytes = [0; 4096];
    for _ in 0..16 {
        match signs.read(&mut bytes) {
            Ok(0) => return false,
            Ok(n) => watch.heard(&bytes[..n], Instant::now()),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => return true,
            Err(_) => return false,
        }
    }
    true
}

/// Kills cage and the greeter. Only before cage is reaped: after that its id
/// may be another process's.
fn kill_group(child: &Child) {
    let _ = kill_process_group(Pid::from_child(child), Signal::KILL);
}

/// Waits for a killed cage to go, but not for ever: a process stuck in a
/// driver cannot be killed, and the text login must not wait for it.
fn reap(child: &mut Child) {
    let until = Instant::now() + REAP;
    while matches!(child.try_wait(), Ok(None)) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
}
