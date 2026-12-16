//! The log of why text logins happened: one dated line each, the last
//! [`KEEP`] of them. Best effort, and never in the way of the login: a
//! directory that is missing, read-only, full or not answering costs the
//! line, not the login.

use std::fs::File;
use std::io::{self, Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rustix::fs::{Mode, OFlags};
use scoot_rt::tz::tzif::civil_from_days;

#[cfg(test)]
mod tests;

const KEEP: usize = 64;
/// More of the file than [`KEEP`] lines ever take.
const TAIL: u64 = 64 * 1024;
/// The longest the login waits for the disk.
const PATIENCE: Duration = Duration::from_secs(2);

/// Adds `message`, giving up on the disk after [`PATIENCE`].
pub fn append(path: &Path, message: &str) {
    let line = format!("{} {message}\n", timestamp(SystemTime::now()));
    let path = path.to_owned();
    let (done, wait) = mpsc::channel();
    // In a thread: a write to a disk that does not answer cannot be
    // interrupted, only left behind.
    let writer = std::thread::Builder::new().spawn(move || {
        let _ = write(&path, &line);
        let _ = done.send(());
    });
    if writer.is_ok() {
        let _ = wait.recv_timeout(PATIENCE);
    }
}

fn write(path: &Path, line: &str) -> io::Result<()> {
    // Not through a symlink; read-write, which does not wait on a FIFO.
    let flags = OFlags::RDWR | OFlags::APPEND | OFlags::CREATE | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let mut file = File::from(rustix::fs::open(path, flags, Mode::from_raw_mode(0o644))?);
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("not a file"));
    }
    file.write_all(line.as_bytes())?;
    trim(path, &mut file)
}

/// Drops all but the last [`KEEP`] lines, through a second file so that a
/// full disk leaves the log as it was.
fn trim(path: &Path, file: &mut File) -> io::Result<()> {
    let start = file.metadata()?.len().saturating_sub(TAIL);
    file.seek(SeekFrom::Start(start))?;
    let mut tail = Vec::new();
    file.take(TAIL).read_to_end(&mut tail)?;
    let lines: Vec<&[u8]> = tail.split_inclusive(|&byte| byte == b'\n').collect();
    if start == 0 && lines.len() <= KEEP {
        return Ok(());
    }
    let kept = lines[lines.len().saturating_sub(KEEP)..].concat();
    let mut name = path.as_os_str().to_owned();
    name.push(".new");
    let new = PathBuf::from(name);
    let replaced = std::fs::write(&new, kept).and_then(|()| std::fs::rename(&new, path));
    if replaced.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    replaced
}

/// `2026-12-16T09:05:00Z`, as the wrapper script's `date -u` prints it.
fn timestamp(now: SystemTime) -> String {
    let seconds = now
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    let (year, month, day) = civil_from_days(i64::try_from(days).unwrap_or(0));
    let (hour, minute, second) = (rest / 3600, rest / 60 % 60, rest % 60);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}
