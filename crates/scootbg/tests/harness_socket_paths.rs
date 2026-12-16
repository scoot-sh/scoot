//! The shared harness's socket paths against the Unix limit, on both
//! sides of it: an overlong scratch directory fails where the path is
//! built, naming the fix, not later as a bind error in a child.

mod common;

use common::{Scratch, Session};
use scoot_rt::test_support::SOCKET_PATH_MAX;

/// A scratch that puts `name` at exactly `len` bytes, whatever `TMPDIR`
/// is, so no test here has to skip. Only its length matters: nothing is
/// created, and nothing can exist under `/dev/null` for its drop to remove.
fn scratch_for(len: usize, name: &str) -> Scratch {
    const BASE: &str = "/dev/null/";
    let room = len - BASE.len() - 1 - name.len();
    Scratch(format!("{BASE}{}", "t".repeat(room)).into())
}

#[test]
fn a_socket_path_at_the_limit_is_handed_back() {
    let scratch = scratch_for(SOCKET_PATH_MAX, "scoot.sock");
    let path = scratch.socket("scoot.sock");
    assert_eq!(path, scratch.0.join("scoot.sock"));
    assert_eq!(path.as_os_str().len(), SOCKET_PATH_MAX);
}

#[test]
fn a_socket_path_past_the_limit_fails_at_once_naming_the_fix() {
    // Long enough to be past the limit whatever TMPDIR is.
    let scratch = Scratch::new(&"t".repeat(SOCKET_PATH_MAX));
    let caught = std::panic::catch_unwind(|| scratch.socket("scoot.sock"))
        .expect_err("a socket path past 107 bytes panics");
    let message = caught.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(message.contains("TMPDIR"), "{message}");
    assert!(message.contains("test name"), "{message}");
    assert!(message.contains("scoot.sock"), "{message}");
}

#[test]
fn a_socket_path_one_byte_past_the_limit_fails() {
    let scratch = scratch_for(SOCKET_PATH_MAX + 1, "scoot.sock");
    assert_eq!(scratch.0.join("scoot.sock").as_os_str().len(), 108);
    assert!(std::panic::catch_unwind(|| scratch.socket("scoot.sock")).is_err());
}

/// A screenshot of a sway session checks the Wayland socket's path too,
/// instead of failing as a connect error that names no fix.
#[test]
fn a_screencopy_past_the_limit_fails_naming_the_fix() {
    let scratch = scratch_for(SOCKET_PATH_MAX + 1, "wayland-1");
    let session = Session::without_compositor(scratch, "wayland-1");
    let shot = std::panic::AssertUnwindSafe(|| drop(session.screencopy("HEADLESS-1")));
    let caught = std::panic::catch_unwind(shot).expect_err("nothing listens there");
    let message = caught.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(message.contains("TMPDIR"), "{message}");
    assert!(message.contains("wayland-1"), "{message}");
}
