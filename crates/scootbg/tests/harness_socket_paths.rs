//! The shared harness's socket paths against the Unix limit, on both
//! sides of it: an overlong scratch directory fails where the path is
//! built, naming the fix, not later as a bind error in a child.

mod common;

use common::Scratch;
use scoot_rt::test_support::SOCKET_PATH_MAX;

/// A tag that puts `scratch/name` at exactly `len` bytes, or `None` when
/// this run's `TMPDIR` alone leaves no room for that.
fn tag_for(len: usize, name: &str) -> Option<String> {
    let untagged = Scratch::new("").0.as_os_str().len();
    let room = len.checked_sub(untagged + 1 + name.len())?;
    Some("t".repeat(room))
}

#[test]
fn a_socket_path_at_the_limit_is_handed_back() {
    let Some(tag) = tag_for(SOCKET_PATH_MAX, "scoot.sock") else {
        eprintln!("skipped -- TMPDIR is too long to build a 107-byte path in");
        return;
    };
    let scratch = Scratch::new(&tag);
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
    let Some(tag) = tag_for(SOCKET_PATH_MAX + 1, "scoot.sock") else {
        eprintln!("skipped -- TMPDIR is too long to build a 108-byte path in");
        return;
    };
    let scratch = Scratch::new(&tag);
    assert!(std::panic::catch_unwind(|| scratch.socket("scoot.sock")).is_err());
}
