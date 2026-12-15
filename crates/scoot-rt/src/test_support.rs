//! For tests only (the `test-support` feature, enabled as a
//! dev-dependency): write a stand-in program that a test then runs.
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
//! a `/bin/sh` child writes it under a temporary name, and this process
//! renames it into place. No fork here can inherit a write descriptor on it.

use std::io::{self, Write as _};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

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
        .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(&temporary)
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
        (Ok(()), true) => std::fs::rename(&temporary, path),
        (fed, _) => Err(fed.err().unwrap_or_else(|| {
            io::Error::other(format!(
                "writing {}: {}",
                path.display(),
                String::from_utf8_lossy(&out.stderr).trim()
            ))
        })),
    };
    if written.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    written
}

#[cfg(test)]
mod tests;
