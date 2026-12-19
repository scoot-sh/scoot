//! The login screen's lines on stderr, at a level the journal can read.
//!
//! When stderr is journald's stream (the supervisor connects it and names it
//! in `JOURNAL_STREAM`, as systemd does for a service), each line starts
//! with its syslog level, `<3>` an error, `<4>` a warning, `<6>` news, which
//! the stream's header tells journald to read. Anywhere else (a console, a
//! test reading stderr) the line is plain text.

use std::ffi::OsStr;
use std::fmt;
use std::sync::OnceLock;

use scoot_rt::print::warn;

#[cfg(test)]
mod tests;

/// The variable that names journald's stream as `DEVICE:INODE` of the
/// socket, in decimal.
pub const JOURNAL_STREAM: &str = "JOURNAL_STREAM";

/// A syslog level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// The screen cannot go on.
    Error = 3,
    /// Something was not used or did not work; the screen goes on.
    Warning = 4,
    /// What happened, for whoever follows along (the power confirm).
    Info = 6,
}

pub fn error(message: fmt::Arguments<'_>) {
    say(Level::Error, message);
}

pub fn warning(message: fmt::Arguments<'_>) {
    say(Level::Warning, message);
}

pub fn info(message: fmt::Arguments<'_>) {
    say(Level::Info, message);
}

fn say(level: Level, message: fmt::Arguments<'_>) {
    if to_journal() {
        warn(format_args!("<{}>{message}", level as u8));
    } else {
        warn(message);
    }
}

/// Whether stderr is the stream `JOURNAL_STREAM` names: asked once.
fn to_journal() -> bool {
    static TO_JOURNAL: OnceLock<bool> = OnceLock::new();
    *TO_JOURNAL.get_or_init(|| {
        let Ok(stat) = rustix::fs::fstat(std::io::stderr()) else {
            return false;
        };
        is_stream(
            std::env::var_os(JOURNAL_STREAM).as_deref(),
            stat.st_dev,
            stat.st_ino,
        )
    })
}

/// Whether `named` (`JOURNAL_STREAM`'s value) is the file `dev`/`ino`.
pub fn is_stream(named: Option<&OsStr>, dev: u64, ino: u64) -> bool {
    named
        .and_then(OsStr::to_str)
        .and_then(|value| value.split_once(':'))
        .and_then(|(d, i)| Some((d.parse::<u64>().ok()?, i.parse::<u64>().ok()?)))
        == Some((dev, ino))
}

/// `JOURNAL_STREAM`'s value for `stat`, an open stream.
pub fn stream_value(stat: &rustix::fs::Stat) -> String {
    format!("{}:{}", stat.st_dev, stat.st_ino)
}
