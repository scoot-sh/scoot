//! Super+Alt+S on the lock screen: the screen reader starts when one is
//! installed (on `PATH`), and nothing at all happens when none is.
//!
//! Each test locks a headless scoot with this test binary re-executed
//! into `common::child` (see `lock.rs`'s module docs), whose stage is the
//! built scootlock. The "screen reader" is a stand-in script named
//! `orca`, put on the locker's `PATH` or kept off it; it writes its pid
//! and arguments, then sleeps. Skips as `lock.rs` does; the tests with
//! a bus also skip without `dbus-daemon`.

use std::io::Read as _;
use std::os::fd::{AsRawFd as _, BorrowedFd};
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use scoot_dbus::proto::Writer;
use scoot_dbus::testdaemon::Daemon;
use scoot_dbus::testdaemon::a11y::{Client, Stack};
use scoot_dbus::testdaemon::service::{Answer, Service};
use scootui::test_support::{Reaper, Session, wait_exit};

mod common;

use common::wait;

const REQUIRE: &str = "SCOOTLOCK_REQUIRE_SCOOT";

/// The re-executed locker (`common::child`). A no-op in a normal run.
#[test]
fn child() {
    common::child();
}

const PASSWORD: &str = "correct-horse";

/// What the lock screen says when the reader could not start
/// (`src/lock/screen_reader.rs`).
const CANNOT_START: &str = "The screen reader could not start.";
const ALREADY_RUNNING: &str = "A screen reader is already running.";

/// The message row's node (`src/lock/a11y.rs`).
const STATUS: &str = "/org/a11y/atspi/accessible/7";

/// The longest a typed password may take to unlock with a screen reader
/// running: one that held the locker up would take far longer.
const PROMPT: Duration = Duration::from_millis(1200);

fn session(tag: &str) -> Option<Session> {
    Session::scoot_requiring(
        Path::new(env!("CARGO_BIN_EXE_scootlock")),
        tag,
        1,
        "",
        REQUIRE,
    )
}

/// A directory holding a stand-in screen reader called `orca`, and
/// another holding nothing: the two `PATH`s.
struct Readers {
    /// Holds `orca`.
    installed: PathBuf,
    /// Holds nothing.
    empty: PathBuf,
    /// Where the stand-in writes `said`.
    out: PathBuf,
}

impl Readers {
    fn new(session: &Session) -> Self {
        let root = session.scratch.0.join("readers");
        let installed = root.join("bin");
        let empty = root.join("empty");
        let out = root.join("out");
        for dir in [&installed, &empty, &out] {
            std::fs::create_dir_all(dir).unwrap();
        }
        // The script's own tools come from the test's PATH, not the
        // locker's narrowed one.
        let path = std::env::var("PATH").unwrap_or_default();
        scoot_rt::test_support::write_executable(
            installed.join("orca"),
            format!(
                "#!/bin/sh\nPATH='{path}'\n\
                 cat {out}/said > {out}/said.part 2>/dev/null\n\
                 echo \"$$ $(cut -d' ' -f6 /proc/$$/stat) ${{WAYLAND_DISPLAY:-none}} $*\" \
                 >> {out}/said.part\nmv {out}/said.part {out}/said\n{RUNS}\n",
                out = out.display()
            ),
        )
        .unwrap();
        Self {
            installed,
            empty,
            out,
        }
    }

    /// The stand-in, slow to stop as Orca is: half a second from SIGTERM
    /// to its exit.
    fn slow_to_stop(&self) {
        let script = self.installed.join("orca");
        let text = std::fs::read_to_string(&script).unwrap();
        let slow = text.replace(
            RUNS,
            "trap 'sleep 0.5; kill $!; exit 0' TERM\nsleep 600 &\nwait",
        );
        scoot_rt::test_support::write_executable(&script, slow).unwrap();
    }

    /// The stand-in, starting a child of its own (its pid in `kid`) and
    /// exiting at SIGTERM without ending it, as a careless reader may; or,
    /// `deaf`, with both ignoring SIGTERM (the child inherits that), so
    /// only the SIGKILL ends them.
    fn with_a_child(&self, deaf: bool) {
        let script = self.installed.join("orca");
        let text = std::fs::read_to_string(&script).unwrap();
        let kid = self.out.join("kid");
        let with = text.replace(
            RUNS,
            &format!(
                "{before}sleep 600 >/dev/null 2>&1 &\necho $! > {kid}.part\nmv {kid}.part {kid}\n\
                 {after}wait",
                kid = kid.display(),
                before = if deaf { "trap '' TERM\n" } else { "" },
                after = if deaf { "" } else { "trap 'exit 0' TERM\n" },
            ),
        );
        scoot_rt::test_support::write_executable(&script, with).unwrap();
    }

    /// The pid `with_a_child`'s child wrote, once it has.
    #[track_caller]
    fn wait_kid(&self) -> i32 {
        let mut kid = None;
        wait("the stand-in's child", || {
            kid = std::fs::read_to_string(self.out.join("kid"))
                .ok()
                .and_then(|text| text.trim().parse().ok());
            kid.is_some()
        });
        kid.unwrap()
    }

    /// The stand-in, writing to its stdout as a reader may: `!` first,
    /// the byte the stage reports a failure with.
    fn noisy(&self) {
        let script = self.installed.join("orca");
        let text = std::fs::read_to_string(&script).unwrap();
        let noisy = text.replace(RUNS, "printf '!'\nprintf '!started\\n'\nexec sleep 600");
        scoot_rt::test_support::write_executable(&script, noisy).unwrap();
    }

    /// Every start so far: (pid, session id, display, arguments).
    fn said(&self) -> Vec<(i32, i32, String, String)> {
        std::fs::read_to_string(self.out.join("said"))
            .unwrap_or_default()
            .lines()
            .map(|line| {
                let mut words = line.split_whitespace();
                let pid = words.next().unwrap().parse().unwrap();
                let sid = words.next().unwrap().parse().unwrap();
                let display = words.next().unwrap().to_owned();
                (pid, sid, display, words.collect::<Vec<_>>().join(" "))
            })
            .collect()
    }

    #[track_caller]
    fn wait_said(&self, count: usize) -> Vec<(i32, i32, String, String)> {
        let mut said = Vec::new();
        wait(&format!("{count} screen reader starts"), || {
            said = self.said();
            said.len() >= count
        });
        said
    }
}

impl Drop for Readers {
    fn drop(&mut self) {
        // Readers outlive the locker by design: end what the test started,
        // each with what it started (the stage made it a session, and so a
        // process group, leader).
        for (pid, sid, ..) in self.said() {
            let target = if sid == pid { -pid } else { pid };
            let _ = std::process::Command::new("kill")
                .args(["-KILL", "--", &target.to_string()])
                .status();
        }
    }
}

/// What the stand-in reader does once it has said it started.
const RUNS: &str = "exec sleep 600";

struct Locker {
    child: Reaper,
    log: PathBuf,
}

impl Locker {
    /// Locks `session` with a locker whose `PATH` is `path`, whose
    /// session bus is `bus`, and whose `lock.toml` is `config` (none when
    /// `None`); waits until the session is locked.
    fn start(session: &Session, tag: &str, path: &Path, bus: &str, config: Option<&str>) -> Self {
        Self::start_mode(
            session,
            tag,
            &format!("password:{PASSWORD}"),
            path,
            bus,
            config,
        )
    }

    /// As [`Locker::start`], with the child's authenticator `mode`
    /// (`common::child`).
    fn start_mode(
        session: &Session,
        tag: &str,
        mode: &str,
        path: &Path,
        bus: &str,
        config: Option<&str>,
    ) -> Self {
        let file = session
            .scratch
            .config_home()
            .join("scoot")
            .join("lock.toml");
        match config {
            Some(text) => {
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                std::fs::write(&file, text).unwrap();
            }
            None => {
                let _ = std::fs::remove_file(&file);
            }
        }
        let exe = std::env::current_exe().unwrap();
        let log = session.scratch.0.join(format!("locker-{tag}.log"));
        let mut command = session.scratch.command(&exe);
        command
            .args(["child", "--exact", "--nocapture", "--test-threads=1"])
            .env("WAYLAND_DISPLAY", &session.wayland_display)
            .env("SCOOTLOCK_CHILD", mode)
            .env("SCOOTLOCK_CHILD_FONT", session.scratch.font())
            .env("DBUS_SESSION_BUS_ADDRESS", bus)
            .env("PATH", path)
            .stdout(Stdio::null())
            .stderr(std::fs::File::create(&log).unwrap());
        // The ready line: the lock screen is up on every output, so the
        // keys that follow reach it.
        let (mut reader, writer) = std::io::pipe().unwrap();
        let raw = writer.as_raw_fd();
        command.env("SCOOTLOCK_CHILD_READY_FD", raw.to_string());
        #[allow(unsafe_code)]
        // SAFETY: runs in the forked child before exec; `raw` is the
        // pipe's write end, open in the parent (and so in the child) until
        // spawn returns. `fcntl` is async-signal-safe and allocates
        // nothing. (As `screen_reader.rs` does.)
        unsafe {
            command.pre_exec(move || {
                let fd = BorrowedFd::borrow_raw(raw);
                rustix::io::fcntl_setfd(fd, rustix::io::FdFlags::empty())
                    .map_err(std::io::Error::from)
            });
        }
        let locker = Self {
            child: Reaper(command.spawn().unwrap()),
            log,
        };
        drop(writer);
        let mut byte = [0u8; 1];
        let got = reader.read(&mut byte).unwrap_or(0);
        assert_eq!(got, 1, "no ready line; the locker said:\n{}", locker.log());
        assert!(locked(session));
        locker
    }

    fn log(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap_or_default()
    }

    #[track_caller]
    fn wait_log(&self, what: &str) {
        wait(
            &format!("the locker logging {what:?}: {}", self.log()),
            || self.log().contains(what),
        );
    }
}

fn ipc_ok(session: &Session, request: &str) {
    let reply = session.scoot_ipc(request);
    assert_eq!(reply["type"], "ok", "{request}: {reply}");
}

fn key(session: &Session, keys: &str) {
    ipc_ok(session, &format!(r#"{{"type":"key","keys":"{keys}"}}"#));
}

fn locked(session: &Session) -> bool {
    session.scoot_ipc(r#"{"type":"locked"}"#)["locked"] == true
}

/// Types the password and Enter; how long until the locker exited 0.
#[track_caller]
fn unlock(session: &Session, locker: &mut Locker) -> Duration {
    let started = Instant::now();
    ipc_ok(
        session,
        &format!(r#"{{"type":"type","text":"{PASSWORD}"}}"#),
    );
    key(session, "Return");
    let code = wait_exit(&mut locker.child.0).code();
    let took = started.elapsed();
    assert_eq!(code, Some(0), "the locker said:\n{}", locker.log());
    assert!(!locked(session));
    took
}

/// Whether the process is still running (a zombie has ended).
fn alive(pid: i32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|stat| {
        stat.rsplit(')')
            .next()
            .is_some_and(|rest| !rest.trim_start().starts_with('Z'))
    })
}

#[track_caller]
fn wait_gone(pid: i32, what: &str) {
    wait(what, || !alive(pid));
}

/// The session id of `pid`.
fn session_id(pid: u32) -> i32 {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
    let rest = stat.rsplit(')').next().unwrap();
    // After the name: state, ppid, pgrp, session.
    rest.split_whitespace().nth(3).unwrap().parse().unwrap()
}

/// A bus address with nothing at it: no screen reader listens.
fn no_bus(session: &Session) -> String {
    common::no_session_bus(&session.scratch.0)
}

#[test]
fn with_no_screen_reader_installed_the_key_starts_nothing_and_says_nothing() {
    let Some((session, daemon, stack)) = with_bus("sr-key-none") else {
        return;
    };
    let readers = Readers::new(&session);
    let bus = format!("unix:path={}", daemon.path().display());
    let mut locker = Locker::start(&session, "none", &readers.empty, &bus, None);
    let app = stack.wait_embedded();
    let mut client = Client::connect_unregistered(&daemon.path());
    let before = client.string(&app, STATUS, "Name");
    key(&session, "super+alt+s");
    locker.wait_log("`orca` is not installed");
    key(&session, "super+alt+s");
    wait("the second press's stage", || {
        locker.log().matches("is not installed").count() == 2
    });
    // The stages have exited; the loop has heard them.
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        client.string(&app, STATUS, "Name"),
        before,
        "the message row changed"
    );
    assert!(readers.said().is_empty(), "a reader off PATH was run");
    let log = locker.log();
    assert!(!log.contains("could not start"), "{log}");
    unlock(&session, &mut locker);
}

#[test]
fn with_orca_installed_the_key_starts_it_stops_it_and_it_outlives_the_unlock() {
    let Some(session) = session("sr-key-orca") else {
        return;
    };
    let readers = Readers::new(&session);
    let bus = no_bus(&session);
    // No lock.toml: the defaults are what a new install has.
    let mut locker = Locker::start(&session, "orca", &readers.installed, &bus, None);
    key(&session, "super+alt+s");
    let said = readers.wait_said(1);
    let (pid, sid, display, args) = said[0].clone();
    assert!(alive(pid));
    assert_eq!(args, "", "the default command is plain `orca`");
    assert_eq!(display, session.wayland_display, "it reads this session");
    assert_ne!(
        sid,
        session_id(locker.child.0.id()),
        "it is in a session of its own, not the locker's"
    );
    // The second press stops it, the third starts a new one: one at a time.
    key(&session, "super+alt+s");
    wait_gone(pid, "Super+Alt+S again stops it");
    key(&session, "super+alt+s");
    let said = readers.wait_said(2);
    let again = said[1].0;
    assert!(alive(again));
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(readers.said().len(), 2, "one press, one reader");
    // A running reader never holds the unlock up, and stays the session's.
    let took = unlock(&session, &mut locker);
    assert!(took < PROMPT, "the unlock took {took:?}");
    std::thread::sleep(Duration::from_millis(200));
    assert!(alive(again), "the reader ended with the lock screen");
}

#[test]
fn the_setting_turns_the_key_off_even_with_orca_installed() {
    let Some(session) = session("sr-key-off") else {
        return;
    };
    let readers = Readers::new(&session);
    let bus = no_bus(&session);
    let mut locker = Locker::start(
        &session,
        "off",
        &readers.installed,
        &bus,
        Some("[screen-reader]\nkey = false\n"),
    );
    key(&session, "super+alt+s");
    locker.wait_log("Super+Alt+S is turned off");
    assert!(readers.said().is_empty(), "the key was off");
    unlock(&session, &mut locker);
}

#[test]
fn the_setting_names_another_command_with_its_arguments() {
    let Some(session) = session("sr-key-cmd") else {
        return;
    };
    let readers = Readers::new(&session);
    let bus = no_bus(&session);
    let command = readers.installed.join("orca");
    let mut locker = Locker::start(
        &session,
        "cmd",
        &readers.empty,
        &bus,
        Some(&format!(
            "[screen-reader]\ncommand = [\"{}\", \"--from-lock\"]\n",
            command.display()
        )),
    );
    key(&session, "super+alt+s");
    let said = readers.wait_said(1);
    assert_eq!(said[0].3, "--from-lock");
    unlock(&session, &mut locker);
}

/// A locked session with a screen reader's stack on its bus but nobody
/// registered to listen, so the key starts the reader; the client reads
/// the tree all the same.
fn with_bus(tag: &str) -> Option<(Session, Daemon, Stack)> {
    let daemon = Daemon::spawn()?;
    let session = session(tag)?;
    let stack = Stack::start(&daemon);
    Some((session, daemon, stack))
}

/// What the message row's node is named, once it is `want`.
#[track_caller]
fn wait_row(client: &mut Client, app: &str, want: &str) {
    let mut last = String::new();
    let deadline = Instant::now() + common::HANG;
    while Instant::now() < deadline {
        last = client.string(app, STATUS, "Name");
        if last == want {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("the message row never said {want:?}; it says {last:?}");
}

#[test]
fn a_reader_that_cannot_start_is_said_on_the_message_row() {
    // Turned on, but not installed; installed, but it will not run.
    for (tag, path_installed, config, broken) in [
        (
            "sr-key-missing",
            false,
            "[screen-reader]\nkey = true\n",
            false,
        ),
        ("sr-key-broken", true, "", true),
    ] {
        let Some((session, daemon, stack)) = with_bus(tag) else {
            return;
        };
        let readers = Readers::new(&session);
        if broken {
            // Runnable, but its interpreter does not exist: exec fails.
            scoot_rt::test_support::write_executable(
                readers.installed.join("orca"),
                "#!/nonexistent/interpreter\n",
            )
            .unwrap();
        }
        let path = if path_installed {
            &readers.installed
        } else {
            &readers.empty
        };
        let bus = format!("unix:path={}", daemon.path().display());
        let mut locker = Locker::start(&session, tag, path, &bus, Some(config));
        let app = stack.wait_embedded();
        let mut client = Client::connect_unregistered(&daemon.path());
        key(&session, "super+alt+s");
        wait_row(&mut client, &app, CANNOT_START);
        assert!(readers.said().is_empty());
        unlock(&session, &mut locker);
    }
}

#[test]
fn a_screen_reader_already_listening_is_told_so_and_nothing_starts() {
    let Some((session, daemon, stack)) = with_bus("sr-key-heard") else {
        return;
    };
    let readers = Readers::new(&session);
    let bus = format!("unix:path={}", daemon.path().display());
    let mut client = Client::connect(&daemon.path());
    let mut locker = Locker::start(&session, "heard", &readers.installed, &bus, None);
    stack.wait_embedded();
    client.wait_for("the lock screen told", |heard| !heard.is_empty());
    client.clear();
    key(&session, "super+alt+s");
    client.wait_for("the press answered", |heard| {
        heard
            .iter()
            .any(|h| h.member == "Announcement" && h.text.as_deref() == Some(ALREADY_RUNNING))
    });
    std::thread::sleep(Duration::from_millis(200));
    assert!(readers.said().is_empty(), "a second screen reader started");
    unlock(&session, &mut locker);
}

#[test]
fn stop_then_start_at_once_starts_a_new_reader_once_the_old_has_ended() {
    let Some((session, daemon, stack)) = with_bus("sr-key-again") else {
        return;
    };
    let readers = Readers::new(&session);
    readers.slow_to_stop();
    let bus = format!("unix:path={}", daemon.path().display());
    let mut locker = Locker::start(&session, "again", &readers.installed, &bus, None);
    stack.wait_embedded();
    key(&session, "super+alt+s");
    let first = readers.wait_said(1)[0].0;
    // The reader listens on the bus, as Orca does once it is up.
    let mut client = Client::connect_unregistered(&daemon.path());
    client.register();
    wait("its listener counted", || !stack.listeners().is_empty());
    key(&session, "super+alt+s");
    key(&session, "super+alt+s");
    locker.wait_log("starting once the last one has ended");
    let said = readers.wait_said(2);
    assert!(!alive(first), "two readers at once");
    assert!(alive(said[1].0));
    let log = locker.log();
    assert!(!log.contains("already running"), "{log}");
    unlock(&session, &mut locker);
}

#[test]
fn stopping_the_reader_ends_the_processes_it_started_too() {
    let Some(session) = session("sr-key-kids") else {
        return;
    };
    let readers = Readers::new(&session);
    readers.with_a_child(false);
    let bus = no_bus(&session);
    let mut locker = Locker::start(&session, "kids", &readers.installed, &bus, None);
    key(&session, "super+alt+s");
    let pid = readers.wait_said(1)[0].0;
    let kid = readers.wait_kid();
    assert!(alive(kid));
    key(&session, "super+alt+s");
    wait_gone(pid, "Super+Alt+S again stops it");
    wait_gone(kid, "the reader's own child ending with it");
    unlock(&session, &mut locker);
}

#[test]
fn the_kill_after_two_seconds_ends_the_processes_the_reader_started_too() {
    let Some(session) = session("sr-key-deaf") else {
        return;
    };
    let readers = Readers::new(&session);
    readers.with_a_child(true);
    let bus = no_bus(&session);
    let mut locker = Locker::start(&session, "deaf", &readers.installed, &bus, None);
    key(&session, "super+alt+s");
    let pid = readers.wait_said(1)[0].0;
    let kid = readers.wait_kid();
    key(&session, "super+alt+s");
    let stopped = Instant::now();
    locker.wait_log("asked to stop; killing it");
    wait_gone(pid, "the reader killed");
    // Killed with it: well before the wait's own limit runs out.
    let deadline = Instant::now() + Duration::from_millis(500);
    while alive(kid) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!alive(kid), "the reader's child outlived the kill");
    assert!(
        stopped.elapsed() >= Duration::from_millis(1900),
        "ended before the kill: SIGTERM is ignored"
    );
    unlock(&session, &mut locker);
}

#[test]
fn the_reader_asks_the_user_manager_for_a_scope_of_its_own() {
    let Some((session, daemon, stack)) = with_bus("sr-key-scope") else {
        return;
    };
    let systemd = Service::start(&daemon.path(), "org.freedesktop.systemd1", |call| {
        if call.member == "StartTransientUnit" {
            let mut body = Writer::new();
            // An object path marshals as a string does.
            body.str("/org/freedesktop/systemd1/job/1");
            Answer::Return("o".to_owned(), body.take_body().unwrap_or_default())
        } else {
            Answer::Error("org.freedesktop.DBus.Error.UnknownMethod".to_owned())
        }
    });
    let readers = Readers::new(&session);
    let bus = format!("unix:path={}", daemon.path().display());
    let mut locker = Locker::start(&session, "scope", &readers.installed, &bus, None);
    stack.wait_embedded();
    key(&session, "super+alt+s");
    let pid = readers.wait_said(1)[0].0;
    let calls = systemd.calls();
    let call = calls
        .iter()
        .find(|call| call.member == "StartTransientUnit")
        .unwrap_or_else(|| panic!("no scope asked for: {calls:?}"));
    assert_eq!(call.path, "/org/freedesktop/systemd1");
    assert_eq!(call.interface, "org.freedesktop.systemd1.Manager");
    let scope = format!("app-scootlock-screenreader-{pid}.scope");
    let has = |needle: &[u8]| call.body.windows(needle.len()).any(|w| w == needle);
    assert!(has(scope.as_bytes()), "the scope is named for the reader");
    assert!(has(b"app.slice"));
    assert!(
        has(&u32::try_from(pid).unwrap().to_le_bytes()),
        "the reader's own pid moves"
    );
    let log = locker.log();
    assert!(!log.contains("not moved into a scope"), "{log}");
    unlock(&session, &mut locker);
}

#[test]
fn with_no_user_manager_the_reader_starts_where_it_is_and_says_so() {
    let Some((session, daemon, stack)) = with_bus("sr-key-noscope") else {
        return;
    };
    let readers = Readers::new(&session);
    let bus = format!("unix:path={}", daemon.path().display());
    let mut locker = Locker::start(&session, "noscope", &readers.installed, &bus, None);
    stack.wait_embedded();
    key(&session, "super+alt+s");
    readers.wait_said(1);
    locker.wait_log("not moved into a scope of its own");
    assert_eq!(locker.log().matches("not moved into a scope").count(), 1);
    unlock(&session, &mut locker);
}

#[test]
fn a_reader_writing_to_its_stdout_is_never_a_failure_to_start() {
    let Some((session, daemon, stack)) = with_bus("sr-key-noisy") else {
        return;
    };
    let readers = Readers::new(&session);
    readers.noisy();
    let bus = format!("unix:path={}", daemon.path().display());
    let mut locker = Locker::start(&session, "noisy", &readers.installed, &bus, None);
    let app = stack.wait_embedded();
    let mut client = Client::connect_unregistered(&daemon.path());
    key(&session, "super+alt+s");
    let pid = readers.wait_said(1)[0].0;
    // Long enough for the loop to hear a report, if there were one.
    std::thread::sleep(Duration::from_millis(500));
    let log = locker.log();
    assert!(!log.contains("could not start"), "{log}");
    assert_ne!(client.string(&app, STATUS, "Name"), CANNOT_START);
    assert!(alive(pid), "the reader ended");
    // What it printed went to the log, never the report pipe.
    locker.wait_log("!started");
    unlock(&session, &mut locker);
}

#[test]
fn a_failure_to_start_during_a_check_leaves_the_check_s_words_on_the_row() {
    let Some((session, daemon, stack)) = with_bus("sr-key-busy") else {
        return;
    };
    let readers = Readers::new(&session);
    let bus = format!("unix:path={}", daemon.path().display());
    let marker = session.scratch.0.join("checking");
    let mut locker = Locker::start_mode(
        &session,
        "busy",
        &format!("block:{}", marker.display()),
        &readers.empty,
        &bus,
        Some("[screen-reader]\nkey = true\n"),
    );
    let app = stack.wait_embedded();
    let mut client = Client::connect_unregistered(&daemon.path());
    ipc_ok(&session, r#"{"type":"type","text":"anything"}"#);
    key(&session, "Return");
    wait("the check started", || marker.exists());
    // The check's own line, once it has one.
    std::thread::sleep(Duration::from_millis(500));
    let checking = client.string(&app, STATUS, "Name");
    key(&session, "super+alt+s");
    locker.wait_log("could not start");
    std::thread::sleep(Duration::from_millis(300));
    let row = client.string(&app, STATUS, "Name");
    assert_ne!(row, CANNOT_START, "the check's line was replaced");
    assert_eq!(row, checking);
    let _ = locker.child.0.kill();
    let _ = locker.child.0.wait();
}
