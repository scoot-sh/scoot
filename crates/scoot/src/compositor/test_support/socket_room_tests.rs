//! The harness's check that `$XDG_RUNTIME_DIR` has room for the Wayland
//! socket the compositor binds there, on both sides of the Unix limit.

use std::ffi::OsStr;
use std::panic::catch_unwind;

use scoot_rt::test_support::SOCKET_PATH_MAX;

use super::{LONGEST_WAYLAND_SOCKET, assert_room_for_the_wayland_socket};

/// An absolute runtime directory that puts its longest Wayland socket at
/// exactly `len` bytes. Only its length matters: nothing is created.
fn runtime_dir_for(len: usize) -> String {
    let dir_len = len - 1 - LONGEST_WAYLAND_SOCKET.len();
    format!("/{}", "r".repeat(dir_len - 1))
}

#[test]
fn a_runtime_dir_whose_longest_wayland_socket_is_107_bytes_passes() {
    let dir = runtime_dir_for(SOCKET_PATH_MAX);
    assert_eq!(dir.len() + 1 + LONGEST_WAYLAND_SOCKET.len(), 107);
    assert_room_for_the_wayland_socket(Some(OsStr::new(&dir)));
}

#[test]
fn a_runtime_dir_one_byte_longer_fails_at_once_naming_the_fix() {
    let dir = runtime_dir_for(SOCKET_PATH_MAX + 1);
    let caught = catch_unwind(|| assert_room_for_the_wayland_socket(Some(OsStr::new(&dir))))
        .expect_err("a 108-byte wayland socket path panics");
    let message = caught.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(message.contains("XDG_RUNTIME_DIR"), "{message}");
    assert!(message.contains(LONGEST_WAYLAND_SOCKET), "{message}");
}

#[test]
fn an_unset_or_empty_runtime_dir_is_left_to_the_compositor() {
    assert_room_for_the_wayland_socket(None);
    assert_room_for_the_wayland_socket(Some(OsStr::new("")));
}
