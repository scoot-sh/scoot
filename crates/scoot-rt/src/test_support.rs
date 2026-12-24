//! For tests only (the `test-support` feature, enabled as a
//! dev-dependency): socket paths checked against the Unix limit, sockets and
//! pipes closed for real beside tests that spawn children (`disconnect`),
//! and, below, a stand-in program that a test then runs.
//!
//! Writing a script in the test process and running it right after races
//! every other test thread in that process. A thread that starts a child
//! forks while the script's write descriptor is still open, and the child
//! holds a copy of it until it execs (close-on-exec closes it only then).
//! While any copy is open, Linux refuses to run the file: "Text file busy"
//! (`ETXTBSY`). nextest runs one test per process and never sees it; the
//! one-process `cargo test` does.
//!
//! [`write_executable`] never opens the file for writing in this process:
//! a `/bin/sh` child (`cat`) writes it under a temporary name, and this
//! process chmods it and renames it into place (neither opens it). No fork
//! here can inherit a write descriptor on it.

use std::ffi::OsString;
use std::io::{self, Write as _};
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

mod disconnect;
pub use disconnect::{HangUpOnDrop, hang_up, stale_socket, wait_for_hang_up};
mod socket_path;
pub use socket_path::{SOCKET_PATH_MAX, socket_path};

/// Writes `contents` to `path` as an executable (mode 0755) file,
/// replacing any file already there, without this process ever holding a
/// write descriptor on it. Fails, writing nothing at `path`, if the
/// directory does not exist or the write fails.
pub fn write_executable(path: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let path = path.as_ref();
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(format!(
        ".writing-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut writer = Command::new("/bin/sh")
        .args(["-c", "cat > \"$1\"", "sh"])
        .arg(&temporary)
        .env("PATH", child_path())
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    let fed = writer
        .stdin
        .take()
        .expect("a piped stdin")
        .write_all(contents.as_ref());
    let out = writer.wait_with_output()?;
    let written = match (fed, out.status.success()) {
        (Ok(()), true) => {
            std::fs::set_permissions(&temporary, std::fs::Permissions::from_mode(0o755))
                .and_then(|()| std::fs::rename(&temporary, path))
        }
        // The child's own words say more than the broken pipe its early
        // exit leaves the feed with.
        _ => Err(io::Error::other(format!(
            "writing {}: {}",
            path.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        ))),
    };
    if written.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    written
}

/// Where the writer finds `cat`: the caller's `PATH`, then the one this
/// process started with (Linux; a test may have narrowed or emptied its
/// own `PATH` to hide a tool), then the usual system directories.
fn child_path() -> OsString {
    let initial = std::fs::read("/proc/self/environ").unwrap_or_default();
    child_path_from(std::env::var_os("PATH").unwrap_or_default(), &initial)
}

/// [`child_path`]'s search order, from the caller's `PATH` and the
/// environment block the process started with. Joined with no empty
/// entry: an empty `PATH` entry means the current directory.
fn child_path_from(mut path: OsString, initial: &[u8]) -> OsString {
    let started = initial
        .split(|byte| *byte == 0)
        .find_map(|entry| entry.strip_prefix(b"PATH="));
    for dirs in [started.unwrap_or_default(), b"/usr/bin:/bin".as_slice()] {
        if !dirs.is_empty() {
            if !path.is_empty() {
                path.push(":");
            }
            path.push(std::ffi::OsStr::from_bytes(dirs));
        }
    }
    path
}

#[cfg(test)]
mod tests;
