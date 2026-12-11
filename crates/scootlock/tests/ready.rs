//! scootlock's ready signal (`--ready-fd`) and its exit statuses, against
//! a headless scoot: the newline arrives only once the lock is confirmed
//! and drawn on every output (or the grace after `locked` ends), never
//! for a lock that did not happen, and each way out says whether the
//! session was left locked.
//!
//! The locker is this test binary re-executed into `common::child` (see
//! `lock.rs`'s module docs); the ready pipe's write end is left open
//! across that exec and named in `SCOOTLOCK_CHILD_READY_FD`.

use std::io::Read;
use std::os::fd::{AsRawFd, BorrowedFd};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use scootui::test_support::{PATIENCE, Reaper, Session, wait_exit};

mod common;

const REQUIRE: &str = "SCOOTLOCK_REQUIRE_SCOOT";

/// The re-executed locker (`common::child`). A no-op in a normal run.
#[test]
fn child() {
    common::child();
}

/// The built-in look's background: what a drawn lock screen's corner
/// shows (no scootbg picture in the harness).
const LOCK_BG: [u8; 3] = [0x14, 0x16, 0x15];

fn session(tag: &str, outputs: u32) -> Option<Session> {
    Session::scoot_requiring(
        Path::new(env!("CARGO_BIN_EXE_scootlock")),
        tag,
        outputs,
        "",
        REQUIRE,
    )
}

/// A started locker, the read end of its ready pipe, and its stderr file.
struct Locker {
    child: Reaper,
    ready: Option<std::io::PipeReader>,
    log: PathBuf,
}

/// How the ready pipe ended.
#[derive(Debug, PartialEq, Eq)]
enum Ready {
    /// Exactly one newline, after this long.
    Signalled(Duration),
    /// EOF with nothing written.
    Closed,
}

/// The locker's command, with stderr to a file of its own.
fn command(session: &Session, mode: &str, tag: &str) -> (Command, PathBuf) {
    let exe = std::env::current_exe().unwrap();
    let log = session.scratch.0.join(format!("locker-{tag}.log"));
    let mut command: Command = session.scratch.command(&exe);
    command
        .args(["child", "--exact", "--nocapture", "--test-threads=1"])
        .env("WAYLAND_DISPLAY", &session.wayland_display)
        .env("SCOOTLOCK_CHILD", mode)
        .env("SCOOTLOCK_CHILD_FONT", session.scratch.font())
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(&log).unwrap());
    (command, log)
}

/// Start a locker in `mode` with a ready pipe. With `keep_reader` false
/// the read end is closed before the locker starts.
fn locker_with_ready(session: &Session, mode: &str, tag: &str, keep_reader: bool) -> Locker {
    let (mut command, log) = command(session, mode, tag);
    let (reader, writer) = std::io::pipe().unwrap();
    let raw = writer.as_raw_fd();
    command.env("SCOOTLOCK_CHILD_READY_FD", raw.to_string());
    // The write end is close-on-exec in this process (so no other child
    // this test binary starts can inherit it); clear the flag in the
    // forked child only, right before exec.
    #[allow(unsafe_code)]
    // SAFETY: runs in the forked child before exec; `raw` is the pipe's
    // write end, open in the parent (and so in the child) until spawn
    // returns. `fcntl` is async-signal-safe and allocates nothing.
    unsafe {
        command.pre_exec(move || {
            let fd = BorrowedFd::borrow_raw(raw);
            rustix::io::fcntl_setfd(fd, rustix::io::FdFlags::empty()).map_err(std::io::Error::from)
        });
    }
    let child = command.spawn().unwrap();
    drop(writer);
    Locker {
        child: Reaper(child),
        ready: keep_reader.then_some(reader),
        log,
    }
}

/// Read the ready pipe to EOF (bounded by the harness's patience).
fn read_ready(reader: std::io::PipeReader, started: Instant) -> Ready {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut reader = reader;
        let mut first = [0u8; 1];
        let got = reader.read(&mut first).unwrap();
        let at = started.elapsed();
        if got == 0 {
            let _ = tx.send(Ready::Closed);
            return;
        }
        assert_eq!(first, *b"\n", "the ready byte");
        // Then EOF: the descriptor is closed after the one line.
        let mut rest = Vec::new();
        reader.read_to_end(&mut rest).unwrap();
        assert!(rest.is_empty(), "more after the ready line: {rest:?}");
        let _ = tx.send(Ready::Signalled(at));
    });
    rx.recv_timeout(PATIENCE)
        .expect("the ready pipe never ended")
}

fn locked(session: &Session) -> bool {
    session.scoot_ipc(r#"{"type":"locked"}"#)["locked"] == true
}

fn ipc_ok(session: &Session, request: &str) {
    let reply = session.scoot_ipc(request);
    assert_eq!(reply["type"], "ok", "{request}: {reply}");
}

fn wait(what: &str, mut check: impl FnMut() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !check() {
        assert!(Instant::now() < deadline, "never {what}");
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// The locker's exit code, failing with its stderr if it never exits.
fn exit_code(locker: &mut Locker) -> Option<i32> {
    let deadline = Instant::now() + PATIENCE;
    loop {
        if let Some(status) = locker.child.0.try_wait().unwrap() {
            return status.code();
        }
        if Instant::now() >= deadline {
            let _ = locker.child.0.kill();
            panic!(
                "the locker did not exit within {PATIENCE:?}; it said:\n{}",
                std::fs::read_to_string(&locker.log).unwrap_or_default()
            );
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn unlock_with(session: &Session, locker: &mut Locker, password: &str) {
    ipc_ok(
        session,
        &format!(
            r#"{{"type":"type","text":{}}}"#,
            serde_json::to_string(password).unwrap()
        ),
    );
    ipc_ok(session, r#"{"type":"key","keys":"Return"}"#);
    assert_eq!(wait_exit(&mut locker.child.0).code(), Some(0));
    assert!(!locked(session));
}

#[test]
fn the_ready_signal_comes_after_the_lock_screen_is_on_every_output() {
    let Some(session) = session("ready", 2) else {
        return;
    };
    let started = Instant::now();
    let mut locker = locker_with_ready(&session, "password:hunter2", "ready", true);
    // When the compositor first answers `locked` (true at accept), for
    // the timing evidence; then the ready line.
    let mut accepted = None;
    let reader = locker.ready.take().unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(read_ready(reader, started));
    });
    let ready = loop {
        if accepted.is_none() && locked(&session) {
            accepted = Some(started.elapsed());
        }
        if let Ok(ready) = rx.try_recv() {
            break ready;
        }
        assert!(started.elapsed() < PATIENCE, "never ready");
        std::thread::sleep(Duration::from_millis(2));
    };
    // At the signal: confirmed, and the lock screen (not the compositor's
    // own backdrop, not the desktop) on both outputs.
    assert!(locked(&session), "ready before the session was locked");
    for id in 1..=2 {
        assert_eq!(
            session.scoot_screenshot(id).at(2, 2),
            LOCK_BG,
            "output {id} was not showing the lock screen at the ready signal"
        );
    }
    let Ready::Signalled(at) = ready else {
        panic!("the ready pipe closed without the signal");
    };
    let accepted = accepted.unwrap_or(at);
    eprintln!(
        "timing: `locked` query true at {} ms, ready signal at {} ms (after spawn)",
        accepted.as_millis(),
        at.as_millis()
    );
    assert!(at >= accepted);
    // Well before the grace: both outputs presented.
    assert!(
        !std::fs::read_to_string(&locker.log)
            .unwrap()
            .contains("before every output"),
        "the grace fired with every output on"
    );
    assert!(locker.child.0.try_wait().unwrap().is_none());
    unlock_with(&session, &mut locker, "hunter2");
}

#[test]
fn a_powered_off_output_delays_the_signal_to_the_grace_only() {
    let Some(session) = session("graceoff", 2) else {
        return;
    };
    // Output 2 off: it is blanked for the lock but never presents a frame.
    ipc_ok(
        &session,
        r#"{"type":"output_power","output":2,"powered":false}"#,
    );
    let started = Instant::now();
    let mut locker = locker_with_ready(&session, "password:x", "graceoff", true);
    let ready = read_ready(locker.ready.take().unwrap(), started);
    let Ready::Signalled(at) = ready else {
        panic!("no ready signal with an output off: {ready:?}");
    };
    eprintln!("timing: ready with output 2 off at {} ms", at.as_millis());
    assert!(locked(&session));
    assert!(
        at >= Duration::from_millis(1900),
        "ready at {at:?}, before the grace"
    );
    assert!(
        at < Duration::from_secs(8),
        "ready at {at:?}, long after the grace"
    );
    assert_eq!(session.scoot_screenshot(1).at(2, 2), LOCK_BG);
    let log = std::fs::read_to_string(&locker.log).unwrap();
    assert!(
        log.contains("before every output"),
        "no grace warning: {log}"
    );
    unlock_with(&session, &mut locker, "x");
}

#[test]
fn a_refused_lock_closes_the_ready_fd_without_signalling() {
    let Some(session) = session("readyrefused", 1) else {
        return;
    };
    let mut first = locker_with_ready(&session, "password:one", "first", true);
    let started = Instant::now();
    assert!(matches!(
        read_ready(first.ready.take().unwrap(), started),
        Ready::Signalled(_)
    ));
    let mut second = locker_with_ready(&session, "password:two", "second", true);
    assert_eq!(
        read_ready(second.ready.take().unwrap(), started),
        Ready::Closed
    );
    assert_eq!(wait_exit(&mut second.child.0).code(), Some(3));
    assert!(locked(&session));
    unlock_with(&session, &mut first, "one");
}

#[test]
fn no_compositor_means_not_locked_status_one_and_no_signal() {
    let Some(session) = session("nocomp", 1) else {
        return;
    };
    let (mut command, _log) = command(&session, "password:x", "nocomp");
    command.env("WAYLAND_DISPLAY", "no-such-display-0");
    let (reader, writer) = std::io::pipe().unwrap();
    let raw = writer.as_raw_fd();
    command.env("SCOOTLOCK_CHILD_READY_FD", raw.to_string());
    #[allow(unsafe_code)]
    // SAFETY: as in `locker_with_ready`.
    unsafe {
        command.pre_exec(move || {
            rustix::io::fcntl_setfd(BorrowedFd::borrow_raw(raw), rustix::io::FdFlags::empty())
                .map_err(std::io::Error::from)
        });
    }
    let mut child = Reaper(command.spawn().unwrap());
    drop(writer);
    assert_eq!(read_ready(reader, Instant::now()), Ready::Closed);
    assert_eq!(wait_exit(&mut child.0).code(), Some(1));
    assert!(!locked(&session));
}

#[test]
fn a_dead_auth_thread_leaves_the_session_locked_with_status_four() {
    let Some(session) = session("deadauth", 1) else {
        return;
    };
    let mut locker = locker_with_ready(&session, "panic", "deadauth", true);
    assert!(matches!(
        read_ready(locker.ready.take().unwrap(), Instant::now()),
        Ready::Signalled(_)
    ));
    ipc_ok(&session, r#"{"type":"type","text":"anything"}"#);
    ipc_ok(&session, r#"{"type":"key","keys":"Return"}"#);
    assert_eq!(exit_code(&mut locker), Some(4));
    assert!(locked(&session), "a dead auth thread unlocked the session");
}

#[test]
fn a_ready_fd_that_is_not_open_is_a_usage_error_before_locking() {
    let Some(session) = session("badfd", 1) else {
        return;
    };
    let (mut command, log) = command(&session, "password:x", "badfd");
    // Past any RLIMIT_NOFILE: never open.
    command.env("SCOOTLOCK_CHILD_READY_FD", (1 << 30).to_string());
    let mut child = Reaper(command.spawn().unwrap());
    assert_eq!(wait_exit(&mut child.0).code(), Some(2));
    assert!(!locked(&session), "a bad --ready-fd locked anyway");
    let log = std::fs::read_to_string(log).unwrap();
    assert!(log.contains("--ready-fd"), "no reason given: {log}");
}

#[test]
fn a_ready_reader_that_has_gone_does_not_stop_the_locker() {
    let Some(session) = session("noreader", 1) else {
        return;
    };
    let mut locker = locker_with_ready(&session, "password:still", "noreader", false);
    wait("locked", || locked(&session));
    wait("the lock screen", || {
        session.scoot_screenshot(1).at(2, 2) == LOCK_BG
    });
    // Past the grace, so the signal was certainly attempted.
    std::thread::sleep(Duration::from_millis(2500));
    assert!(
        locker.child.0.try_wait().unwrap().is_none(),
        "the locker exited when its ready reader was gone"
    );
    assert!(locked(&session));
    unlock_with(&session, &mut locker, "still");
}
