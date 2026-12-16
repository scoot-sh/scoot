//! The one key the supervisor reads from `greet.toml`: `startup-timeout`.
//! The rest of the file is the login screen's and is not looked at. Nothing
//! here can fail: a file that cannot be used means the default, and a line
//! saying why.

use std::fs::File;
use std::io::Read as _;
use std::path::Path;
use std::time::Duration;

use rustix::fs::{Mode, OFlags};

#[cfg(test)]
mod tests;

/// cage with a GTK greeter drew its first frame in 0.3 to 1.4 s with no GPU;
/// an emulated machine is many times slower.
pub const DEFAULT: Duration = Duration::from_secs(15);
const RANGE: std::ops::RangeInclusive<i64> = 1..=600;
const KEY: &str = "startup-timeout";
const MAX_FILE: u64 = 64 * 1024;

/// The startup time, and what is wrong with `path` if anything is. A
/// missing file is nothing wrong.
pub fn startup_timeout(path: &Path) -> (Duration, Option<String>) {
    match read(path) {
        Ok(seconds) => (seconds.unwrap_or(DEFAULT), None),
        Err(why) => (DEFAULT, Some(why)),
    }
}

fn read(path: &Path) -> Result<Option<Duration>, String> {
    // Without waiting: a FIFO here must not hold the login up.
    let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK;
    let file = match rustix::fs::open(path, flags, Mode::empty()) {
        Ok(fd) => File::from(fd),
        Err(rustix::io::Errno::NOENT) => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    if !file.metadata().is_ok_and(|meta| meta.is_file()) {
        return Err("not a file".to_owned());
    }
    let mut text = String::new();
    file.take(MAX_FILE + 1)
        .read_to_string(&mut text)
        .map_err(|error| error.to_string())?;
    if text.len() as u64 > MAX_FILE {
        return Err("larger than 64 KiB".to_owned());
    }
    parse(&text)
}

fn parse(text: &str) -> Result<Option<Duration>, String> {
    let table: toml::Table = text
        .parse()
        .map_err(|error: toml::de::Error| format!("not TOML: {}", error.message()))?;
    match table.get(KEY) {
        None => Ok(None),
        Some(toml::Value::Integer(seconds)) if RANGE.contains(seconds) => {
            Ok(Some(Duration::from_secs(seconds.unsigned_abs())))
        }
        Some(_) => Err(format!(
            "{KEY} must be a whole number of seconds from {} to {}",
            RANGE.start(),
            RANGE.end()
        )),
    }
}
