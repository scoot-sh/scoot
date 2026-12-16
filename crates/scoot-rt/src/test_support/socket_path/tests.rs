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
    // real bind: `sun_path` is 108 bytes and one of them is the NUL.
    let dir = short_dir();
    let at_limit: PathBuf = dir.path().join(name_for(dir.path(), SOCKET_PATH_MAX));
    assert_eq!(at_limit.as_os_str().len(), 107);
    UnixListener::bind(&at_limit).expect("a 107-byte path binds");
    let past: PathBuf = dir.path().join(name_for(dir.path(), SOCKET_PATH_MAX + 1));
    assert!(
        UnixListener::bind(&past).is_err(),
        "a 108-byte path must not bind"
    );
}

#[test]
fn a_socket_path_of_exactly_107_bytes_is_handed_back() {
    let dir = short_dir();
    let name = name_for(dir.path(), 107);
    let path = socket_path(dir.path(), &name);
    assert_eq!(path, dir.path().join(&name));
    assert_eq!(path.as_os_str().len(), 107);
}

#[test]
fn a_socket_path_of_108_bytes_fails_at_once_naming_the_fix() {
    let message = panic_message(108).expect("a 108-byte socket path panics");
    assert!(message.contains("108 bytes"), "{message}");
    assert!(message.contains("107"), "{message}");
    assert!(message.contains("TMPDIR"), "{message}");
    assert!(message.contains("test name"), "{message}");
}

#[test]
fn the_failure_names_the_overlong_path() {
    let dir = short_dir();
    let name = name_for(dir.path(), 120);
    let caught = std::panic::catch_unwind(|| socket_path(dir.path(), &name))
        .expect_err("a 120-byte socket path panics");
    let message = caught.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(message.contains(&name), "{message}");
}
