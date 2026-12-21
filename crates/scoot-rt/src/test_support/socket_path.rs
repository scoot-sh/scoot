//! Socket paths for test harnesses, checked against the Unix limit.
//!
//! A path past the limit does not fail where it is built: it fails later,
//! as a bind or connect error in whichever process uses it (often a
//! child, whose log the test never shows), or as a daemon that never
//! answers. Checking where the harness builds the path turns that into
//! one failure that names the path and the fix.

use std::path::{Path, PathBuf};

/// The longest path a Unix socket can be bound or connected at on this
/// platform: `sockaddr_un.sun_path`'s length less its terminating NUL --
/// 107 bytes on Linux, 103 on macOS. Read off libc's `sockaddr_un`, so it
/// is never written down by hand.
pub const SOCKET_PATH_MAX: usize = array_len(|addr: &libc::sockaddr_un| &addr.sun_path) - 1;

/// The length of the array a field accessor reaches: the type's `N`, with
/// no value of the struct needed.
const fn array_len<T, const N: usize>(_: fn(&T) -> &[libc::c_char; N]) -> usize {
    N
}

/// `dir/name`, for a socket a test harness binds, connects to or has a
/// child create.
///
/// # Panics
///
/// If the path is longer than [`SOCKET_PATH_MAX`] bytes. The message
/// names the path and says to shorten `TMPDIR` (or `XDG_RUNTIME_DIR`) or
/// the test name the directory is built from.
#[track_caller]
pub fn socket_path(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    let len = path.as_os_str().len();
    assert!(
        len <= SOCKET_PATH_MAX,
        "socket path is {len} bytes, but a Unix socket path can be at most \
         {SOCKET_PATH_MAX}: {}. Shorten TMPDIR (or XDG_RUNTIME_DIR) or the \
         test name it is built from.",
        path.display(),
    );
    path
}

#[cfg(test)]
mod tests;
