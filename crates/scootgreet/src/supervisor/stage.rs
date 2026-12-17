//! The step between the supervisor and cage, in a process of its own:
//! `scootgreet run-cage PARENT CAGE GREETER CONFIG`. It asks the kernel to kill it
//! when the supervisor dies and then becomes cage, which keeps both that and
//! the process id. Doing this here, after the fork and before cage, needs no
//! `unsafe`, which a `pre_exec` hook would.

use std::ffi::OsString;
use std::fs::File;
use std::io;
use std::os::fd::{AsRawFd as _, OwnedFd};
use std::os::unix::process::CommandExt as _;
use std::path::Path;
use std::process::{Command, Stdio};

use rustix::process::{Signal, set_parent_process_death_signal};
use scoot_rt::print::warn;

use crate::cli::{CAGE_STAGE, GREET, StageArgs};

/// The variable that tells the greeter which descriptor to write its signs
/// of life to (the module docs of `supervisor`).
pub const ALIVE_FD: &str = "SCOOTGREET_ALIVE_FD";

/// The child to start: this same program, the leader of a process group of
/// its own, with the pipe as its stdin (the one descriptor a `Command`
/// hands on without leaving it open to every other child).
pub fn command(cage: &Path, greeter: &Path, config: &Path, signs: OwnedFd) -> Command {
    // The running program itself, even if its file was replaced since.
    let mut command = Command::new("/proc/self/exe");
    command
        .arg(CAGE_STAGE)
        .arg(std::process::id().to_string())
        .arg(cage)
        .arg(greeter)
        .arg(config)
        .stdin(Stdio::from(signs))
        .process_group(0);
    command
}

/// Becomes cage. Returns only when that failed: the exit status.
pub fn run(args: &StageArgs) -> i32 {
    let error = match become_cage(args) {
        Ok(never) => match never {},
        Err(error) => error,
    };
    warn(format_args!(
        "scootgreet: starting {}: {error}",
        args.cage.display()
    ));
    // As a shell does for a program it cannot start.
    127
}

fn become_cage(args: &StageArgs) -> io::Result<std::convert::Infallible> {
    set_parent_process_death_signal(Some(Signal::KILL))?;
    // Died before the line above: nobody would send the signal.
    if !super::is_parent(args.parent) {
        return Err(io::Error::other("the supervisor is gone"));
    }
    // The pipe moves off stdin to a descriptor that cage and the greeter
    // inherit.
    let signs = rustix::io::dup(io::stdin())?;
    rustix::stdio::dup2_stdin(File::open("/dev/null")?)?;
    Err(Command::new(&args.cage)
        .args(arguments(&args.greeter, &args.config))
        .env(ALIVE_FD, signs.as_raw_fd().to_string())
        .exec())
}

/// VT switching allowed, no decorations, one output (cage otherwise spans
/// them all with one window); then the greeter's own command line.
fn arguments(greeter: &Path, config: &Path) -> Vec<OsString> {
    let mut arguments: Vec<OsString> = ["-s", "-d", "-m", "last", "--"].map(Into::into).into();
    arguments.push(greeter.into());
    arguments.extend([GREET.into(), "--config".into(), config.into()]);
    arguments
}
