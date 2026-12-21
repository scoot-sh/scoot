use super::{SOCKET_PATH_MAX, socket_path};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};

/// A directory under `/tmp`, short whatever `TMPDIR` is, so both sides of
/// the limit can be built from it.
fn short_dir() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("sp")
        .tempdir_in("/tmp")
        .expect("a scratch dir under /tmp")
}

/// A socket name that makes `dir/name` exactly `len` bytes long.
fn name_for(dir: &Path, len: usize) -> String {
    "s".repeat(len - dir.as_os_str().len() - 1)
}

fn panic_message(path_len: usize) -> Option<String> {
    let dir = short_dir();
    let name = name_for(dir.path(), path_len);
    let caught = std::panic::catch_unwind(|| socket_path(dir.path(), &name));
    caught.err().map(|payload| {
        payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_owned()))
            .unwrap_or_default()
    })
}

#[test]
fn the_limit_is_the_longest_path_a_unix_socket_binds_at() {
    // The constant is a claim about the platform, so check it against a
    // real bind: one byte past it must not bind.
    let dir = short_dir();
    let at_limit: PathBuf = dir.path().join(name_for(dir.path(), SOCKET_PATH_MAX));
    assert_eq!(at_limit.as_os_str().len(), SOCKET_PATH_MAX);
    UnixListener::bind(&at_limit).expect("a path at the limit binds");
    let past: PathBuf = dir.path().join(name_for(dir.path(), SOCKET_PATH_MAX + 1));
    assert!(
        UnixListener::bind(&past).is_err(),
        "a path one byte past the limit must not bind"
    );
}

/// What libc's `sockaddr_un` gives on the platforms scoot builds for: CI's
/// limit stays Linux's 107.
#[test]
fn the_limit_is_sun_path_less_its_nul() {
    #[cfg(target_os = "linux")]
    assert_eq!(SOCKET_PATH_MAX, 107);
    #[cfg(target_os = "macos")]
    assert_eq!(SOCKET_PATH_MAX, 103);
}

#[test]
fn a_socket_path_at_the_limit_is_handed_back() {
    let dir = short_dir();
    let name = name_for(dir.path(), SOCKET_PATH_MAX);
    let path = socket_path(dir.path(), &name);
    assert_eq!(path, dir.path().join(&name));
    assert_eq!(path.as_os_str().len(), SOCKET_PATH_MAX);
}

#[test]
fn a_socket_path_one_past_the_limit_fails_at_once_naming_the_fix() {
    let past = SOCKET_PATH_MAX + 1;
    let message = panic_message(past).expect("a socket path past the limit panics");
    assert!(message.contains(&format!("{past} bytes")), "{message}");
    assert!(
        message.contains(&format!("at most {SOCKET_PATH_MAX}")),
        "{message}"
    );
    assert!(message.contains("TMPDIR"), "{message}");
    assert!(message.contains("test name"), "{message}");
}

#[test]
fn the_failure_names_the_overlong_path() {
    let dir = short_dir();
    let name = name_for(dir.path(), SOCKET_PATH_MAX + 13);
    let caught = std::panic::catch_unwind(|| socket_path(dir.path(), &name))
        .expect_err("a socket path well past the limit panics");
    let message = caught.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(message.contains(&name), "{message}");
}
