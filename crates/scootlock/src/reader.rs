//! The screen reader Super+Alt+S starts from the lock screen: whether one
//! is installed, what to run, and the stage that runs it.
//!
//! With no setting at all the key starts `orca` when `orca` is on `PATH`,
//! and does nothing when it is not: a system without a screen reader
//! never sees one tried. `lock.toml` can turn the key off or name another
//! command:
//!
//! ```toml
//! [screen-reader]
//! key = false            # default: on when `command` is installed
//! command = ["orca"]     # what to run (default)
//! ```
//!
//! The locker never reads that file or `PATH` itself: a slow home
//! directory or a hung `PATH` entry must not stall the lock screen. It
//! starts itself again as [`STAGE`] (`scootlock run-screen-reader`),
//! which reads both, leaves the locker's session (`setsid`), moves itself
//! into a systemd scope of its own (`app-scootlock-screenreader-PID.scope`,
//! at most [`SCOPE_TIMEOUT`]), and becomes the screen reader. The reader is
//! the session's own from then on: it is never tied to the locker, nor to
//! the service that started the locker, and keeps running after the
//! unlock.
//!
//! The stage's stdout is the locker's report pipe. The stage keeps a
//! close-on-exec copy of it, points its stdout at its stderr (the log),
//! and writes [`FAILED`] to the copy only when the reader cannot start:
//! a successful `exec` closes the copy with nothing written, and so does
//! a stage with nothing to start. Whatever the reader later exits with
//! is never mistaken for a failure to start.

use std::os::fd::OwnedFd;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use rustix::fs::Access;
use scoot_rt::print::warn;
use serde::Deserialize;

#[cfg(test)]
mod site_copy_tests;
#[cfg(test)]
mod tests;

/// The hidden first argument the locker starts the stage with.
pub const STAGE: &str = "run-screen-reader";

/// The default command: Orca, found on `PATH`.
pub const DEFAULT_COMMAND: &str = "orca";

/// A file past this is refused, not read: it is hand-edited text.
pub const MAX_CONFIG_BYTES: u64 = 64 * 1024;

/// What the stage writes to its report pipe when the reader cannot
/// start: `key = true` and the command is not installed, or its `exec`
/// failed.
pub const FAILED: u8 = b'!';

/// How long the stage may take to move into its own scope: past it the
/// reader starts where it is.
pub const SCOPE_TIMEOUT: Duration = Duration::from_millis(500);

/// The scope the reader runs in.
pub fn scope_name(pid: u32) -> String {
    format!("app-scootlock-screenreader-{pid}.scope")
}

/// `lock.toml`: every key optional, unknown keys refused.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Config {
    #[serde(rename = "screen-reader")]
    pub screen_reader: Settings,
}

/// `[screen-reader]`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Settings {
    /// Whether Super+Alt+S starts and stops the reader: `None` follows
    /// whether `command` is installed.
    pub key: Option<bool>,
    /// The program, then its arguments.
    pub command: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            key: None,
            command: vec![DEFAULT_COMMAND.to_owned()],
        }
    }
}

/// `$XDG_CONFIG_HOME/scoot/lock.toml`, or `~/.config/scoot/lock.toml`
/// without `XDG_CONFIG_HOME`; `None` with neither.
pub fn config_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|home| home.is_absolute())
                .map(|home| home.join(".config"))
        })?;
    Some(base.join("scoot").join("lock.toml"))
}

/// The settings in `text` (a whole `lock.toml`), or why they cannot be
/// used. A command must name a program.
pub fn parse(text: &str) -> Result<Settings, String> {
    let config: Config = toml::from_str(text).map_err(|e| e.message().to_owned())?;
    let settings = config.screen_reader;
    if settings.command.first().is_none_or(String::is_empty) {
        return Err(
            "`screen-reader.command` must name a program first, like [\"orca\"]".to_owned(),
        );
    }
    Ok(settings)
}

/// The settings at `path`: the defaults when there is no file, and (with
/// a warning) when it cannot be read or used.
pub fn load(path: Option<&Path>) -> Settings {
    let Some(path) = path else {
        return Settings::default();
    };
    let read = std::fs::File::open(path).and_then(|file| {
        use std::io::Read as _;
        let mut text = String::new();
        file.take(MAX_CONFIG_BYTES + 1).read_to_string(&mut text)?;
        Ok(text)
    });
    let text = match read {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Settings::default();
        }
        Err(error) => {
            warn(format_args!(
                "scootlock: {}: {error}; using the defaults",
                path.display()
            ));
            return Settings::default();
        }
    };
    if text.len() as u64 > MAX_CONFIG_BYTES {
        warn(format_args!(
            "scootlock: {}: over {MAX_CONFIG_BYTES} bytes, not read; using the defaults",
            path.display()
        ));
        return Settings::default();
    }
    parse(&text).unwrap_or_else(|why| {
        warn(format_args!(
            "scootlock: {}: {why}; using the defaults",
            path.display()
        ));
        Settings::default()
    })
}

/// Where `program` is: itself when it holds a `/`, else the first
/// executable file of that name in a directory of `path` (a `PATH`
/// value; empty and relative entries are skipped).
pub fn find(program: &str, path: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
    if program.is_empty() {
        return None;
    }
    if program.contains('/') {
        let candidate = PathBuf::from(program);
        return runnable(&candidate).then_some(candidate);
    }
    std::env::split_paths(path?)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(program))
        .find(|candidate| runnable(candidate))
}

/// A file this user may execute.
fn runnable(path: &Path) -> bool {
    path.metadata().is_ok_and(|meta| meta.is_file())
        && rustix::fs::access(path, Access::EXEC_OK).is_ok()
}

/// What the stage does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plan {
    /// Nothing: the key is off, or the command is not installed and the
    /// key was left to follow that. Exit 0, nothing reported.
    Quiet(Quiet),
    /// The key was turned on but the command is not installed: exit 1,
    /// after [`FAILED`] on the report pipe.
    Missing,
    /// Run this file with the command's arguments.
    Run(PathBuf),
}

/// Why the stage starts nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quiet {
    TurnedOff,
    NotInstalled,
}

/// What `settings` call for, with `find` looking a program up.
pub fn plan(settings: &Settings, find: impl FnOnce(&str) -> Option<PathBuf>) -> Plan {
    if settings.key == Some(false) {
        return Plan::Quiet(Quiet::TurnedOff);
    }
    let program = settings.command.first().map_or("", String::as_str);
    match (find(program), settings.key) {
        (Some(found), _) => Plan::Run(found),
        (None, Some(true)) => Plan::Missing,
        (None, _) => Plan::Quiet(Quiet::NotInstalled),
    }
}

/// The stage: reads the settings, leaves the locker's session and
/// cgroup and becomes the screen reader. Returns only when it does not:
/// the exit status.
pub fn stage() -> i32 {
    // The report pipe is our stdout: keep a close-on-exec copy, and give
    // the reader the log as its stdout.
    let report = rustix::io::fcntl_dupfd_cloexec(std::io::stdout(), 3).ok();
    if let Err(why) = rustix::stdio::dup2_stdout(std::io::stderr()) {
        warn(format_args!(
            "scootlock: screen reader: its output cannot go to the log ({why})"
        ));
    }
    let settings = load(config_path().as_deref());
    let path = std::env::var_os("PATH");
    let found = plan(&settings, |program| find(program, path.as_deref()));
    let program = settings.command.first().map_or("", String::as_str);
    let file = match found {
        Plan::Quiet(Quiet::TurnedOff) => {
            warn(format_args!(
                "scootlock: screen reader: Super+Alt+S is turned off (screen-reader.key = false)"
            ));
            return 0;
        }
        Plan::Quiet(Quiet::NotInstalled) => {
            warn(format_args!(
                "scootlock: screen reader: `{}` is not installed; Super+Alt+S does nothing",
                program.escape_debug()
            ));
            return 0;
        }
        Plan::Missing => {
            warn(format_args!(
                "scootlock: screen reader: `{}` is not installed (not on PATH)",
                program.escape_debug()
            ));
            tell_failed(report.as_ref());
            return 1;
        }
        Plan::Run(file) => file,
    };
    // Its own session: never signalled with the locker's group.
    if let Err(why) = rustix::process::setsid() {
        warn(format_args!(
            "scootlock: screen reader: could not leave the locker's session ({why})"
        ));
    }
    own_scope();
    let error = Command::new(&file)
        .arg0(program)
        .args(settings.command.iter().skip(1))
        .exec();
    warn(format_args!(
        "scootlock: screen reader: starting {}: {error}",
        file.display()
    ));
    tell_failed(report.as_ref());
    1
}

/// Says on the report pipe that the reader cannot start.
fn tell_failed(report: Option<&OwnedFd>) {
    if let Some(fd) = report {
        let _ = rustix::io::write(fd, &[FAILED]);
    }
}

/// Moves this process into a scope of its own on the user's systemd, so
/// the reader outlives whatever started the locker (an idle daemon's
/// service, the bar's). Bounded by [`SCOPE_TIMEOUT`]; without a bus or a
/// user manager it says so once and the reader starts where it is.
fn own_scope() {
    let pid = std::process::id();
    let deadline = Instant::now() + SCOPE_TIMEOUT;
    let moved = scoot_dbus::conn::bus_addr()
        .map_err(|()| "no session bus".to_owned())
        .and_then(|addr| {
            scoot_dbus::scope::start_transient_unit_at(
                &addr,
                &scope_name(pid),
                pid,
                "scootlock screen reader",
                scoot_dbus::scope::APP_SLICE,
                deadline,
            )
        });
    if let Err(why) = moved {
        warn(format_args!(
            "scootlock: screen reader: not moved into a scope of its own ({why}); \
             it ends with whatever started the lock screen"
        ));
    }
}
