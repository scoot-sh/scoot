//! The compositor going away under a lock: the locker exits
//! `LEFT_LOCKED` (4), never 0. Exit 0 means "unlocked: PAM accepted the
//! password", and a script that chains on it (`scootlock && ...`) would
//! carry on as if the session were open.
//!
//! The locker is this test binary re-executed into `common::child`, as in
//! `lock.rs`. Without a `scoot` binary beside the locker the test skips;
//! `SCOOTLOCK_REQUIRE_SCOOT=1` makes that a failure.

use std::path::Path;
use std::process::Stdio;

use scootui::test_support::{Reaper, Session, wait_exit};

mod common;

use common::wait;

/// The re-executed locker (`common::child`). A no-op in a normal run.
#[test]
fn child() {
    common::child();
}

#[test]
fn losing_the_compositor_under_a_lock_exits_left_locked() {
    let Some(mut session) = Session::scoot_requiring(
        Path::new(env!("CARGO_BIN_EXE_scootlock")),
        "lost",
        1,
        "",
        "SCOOTLOCK_REQUIRE_SCOOT",
    ) else {
        return;
    };
    let log = session.scratch.0.join("locker.log");
    let exe = std::env::current_exe().unwrap();
    let mut command = session.scratch.command(&exe);
    command
        .args(["child", "--exact", "--nocapture", "--test-threads=1"])
        .env("WAYLAND_DISPLAY", &session.wayland_display)
        .env("SCOOTLOCK_CHILD", "password:hunter2")
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            common::no_session_bus(&session.scratch.0),
        )
        .env("SCOOTLOCK_CHILD_FONT", session.scratch.font())
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(&log).unwrap());
    let mut child = Reaper(command.spawn().unwrap());
    wait("locked", || {
        session.scoot_ipc(r#"{"type":"locked"}"#)["locked"] == true
    });

    session.kill_compositor();
    let status = wait_exit(&mut child.0);
    let log = std::fs::read_to_string(&log).unwrap();
    assert_eq!(
        status.code(),
        Some(4),
        "a locker that lost its compositor must exit left-locked: {status:?}; log:\n{log}"
    );
    assert!(
        log.contains("lost the compositor connection"),
        "and say why:\n{log}"
    );
}
