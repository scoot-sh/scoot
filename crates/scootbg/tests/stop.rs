//! A stop by signal, end to end: what a `set` said it did is on disk
//! afterwards, the way `scootbg kill` keeps it, and the stop is bounded
//! whatever the disk does.
//!
//! A slow disk is a file here (`SCOOTBG_DEBUG_HOLD_SAVES`, debug builds
//! only): the daemon writes no save while it exists, so each test decides
//! what happens before the save and what after.

mod common;

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use common::{PATIENCE, Session, read_state, signal, state_file, wait_exit};
use rustix::process::Signal;

const RED: &str = "#ff0000";
const BLUE: &str = "#0000ff";

const STOPS: [Signal; 3] = [Signal::TERM, Signal::INT, Signal::HUP];

/// Keeps the daemon's saves from being written until released.
struct Hold(PathBuf);

impl Hold {
    fn new(session: &Session) -> Self {
        let file = session.scratch.0.join("hold-saves");
        std::fs::write(&file, b"").unwrap();
        Self(file)
    }

    fn daemon(&self, session: &Session) -> Child {
        session.daemon_logged(&[("SCOOTBG_DEBUG_HOLD_SAVES", self.0.to_str().unwrap())])
    }

    fn release(&self) {
        std::fs::remove_file(&self.0).unwrap();
    }
}

fn ok(session: &Session, args: &[&str]) {
    let out = session.run(args);
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn log(session: &Session) -> String {
    std::fs::read_to_string(session.daemon_log()).unwrap_or_default()
}

/// A line of the daemon's `/proc/PID/status`.
fn status(daemon: &Child, field: &str) -> String {
    std::fs::read_to_string(format!("/proc/{}/status", daemon.id()))
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix(field)?.strip_prefix(':'))
        .unwrap()
        .trim()
        .to_owned()
}

/// One of its signal sets, as bits (signal 1 is bit 0).
fn signal_set(daemon: &Child, field: &str) -> u64 {
    u64::from_str_radix(&status(daemon, field), 16).unwrap()
}

/// Sends `number` and waits until the daemon has taken it: its handler has
/// run, or it has been killed by it. Only then may a test let the save go,
/// or a daemon that dies of the signal could still win the race to disk.
fn deliver(daemon: &Child, number: Signal) {
    signal(daemon, number);
    let bit = 1 << (number.as_raw() - 1);
    let deadline = Instant::now() + PATIENCE;
    // A process killed by a signal (a zombie here) still lists it.
    while signal_set(daemon, "ShdPnd") & bit != 0 && !status(daemon, "State").starts_with('Z') {
        assert!(Instant::now() < deadline, "{number:?} was never taken");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_set_still_being_saved_survives_each_signal() {
    let Some(session) = Session::start("st-save") else {
        return;
    };
    for (number, color) in STOPS.into_iter().zip(["#aa0000", "#00aa00", "#0000aa"]) {
        let hold = Hold::new(&session);
        let mut daemon = hold.daemon(&session);
        ok(&session, &["set", color]);
        let line = format!("all color {color}\n");
        assert!(!read_state(&session, "default").contains(&line));

        deliver(&daemon, number);
        hold.release();
        let status = wait_exit(&mut daemon);
        let state = read_state(&session, "default");
        assert!(state.contains(&line), "{number:?}, {status}: {state:?}");
        assert_eq!(status.code(), Some(0), "{number:?}: {status}");
        assert!(!session.socket().exists(), "{number:?}");
        assert_eq!(log(&session), "", "{number:?}");
    }
}

/// A service manager may send SIGHUP straight after SIGTERM, and a person
/// may press Ctrl-C twice: the save is still waited for.
#[test]
fn more_signals_do_not_cut_the_save_short() {
    let Some(session) = Session::start("st-again") else {
        return;
    };
    let hold = Hold::new(&session);
    let mut daemon = hold.daemon(&session);
    ok(&session, &["set", RED]);
    for number in STOPS.into_iter().chain(STOPS) {
        deliver(&daemon, number);
    }
    hold.release();
    let status = wait_exit(&mut daemon);
    let state = read_state(&session, "default");
    assert!(
        state.contains(&format!("all color {RED}\n")),
        "{status}: {state:?}"
    );
    assert_eq!(status.code(), Some(0), "{status}");
}

/// Makes the daemon save a color in `profile`'s file from now on.
fn apply(session: &Session, profile: &str) {
    let section = format!(r#"{{"color":"{RED}"}}"#);
    ok(session, &["apply-config", "--profile", profile, &section]);
}

/// Saves that never finish: the stop gives up on them and says so, by a
/// signal as by `kill`. One is given 2 s (the profile left behind has
/// nothing to save, so it adds nothing), several 4 s together. Waiting 2 s
/// for each of three would run into the limit on the whole stop, which ends
/// the process by SIGALRM instead.
#[test]
fn a_stuck_disk_does_not_hold_the_stop() {
    let Some(session) = Session::start("st-stuck") else {
        return;
    };
    let several = &["one", "two", "three"][..];
    for (by, profiles, secs) in [
        ("kill", &several[..1], 2),
        ("SIGTERM", &several[..1], 2),
        ("kill", several, 4),
        ("SIGTERM", several, 4),
    ] {
        let case = format!("{by}, {profiles:?}");
        let hold = Hold::new(&session);
        let mut daemon = hold.daemon(&session);
        for profile in profiles {
            apply(&session, profile);
        }
        if by == "kill" {
            ok(&session, &["kill"]);
        } else {
            deliver(&daemon, Signal::TERM);
        }
        let status = wait_exit(&mut daemon);
        assert_eq!(status.code(), Some(0), "{case}: {status}");
        let log = log(&session);
        let said = format!("still being written after {secs} s");
        assert!(log.contains(&said), "{case}: {log}");
        for profile in profiles {
            assert!(!state_file(&session, profile).exists(), "{case}");
        }
        assert!(!session.socket().exists(), "{case}");
    }
}

/// On a disk too slow for one save's 2 s, the saves of two profiles are both
/// waited for: the current one's and the one `apply-config` left.
#[test]
fn the_saves_of_two_profiles_survive_a_slow_disk() {
    let Some(session) = Session::start("st-slow") else {
        return;
    };
    let hold = Hold::new(&session);
    let mut daemon = hold.daemon(&session);
    apply(&session, "one");
    apply(&session, "two");
    deliver(&daemon, Signal::TERM);
    // The disk: past one save's wait, well inside that of two.
    std::thread::sleep(Duration::from_millis(2500));
    hold.release();
    let status = wait_exit(&mut daemon);
    assert_eq!(status.code(), Some(0), "{status}");
    for profile in ["one", "two"] {
        let state = read_state(&session, profile);
        assert!(
            state.contains(&format!("all color {RED}\n")),
            "{profile}: {state:?}"
        );
    }
    assert!(!log(&session).contains("still being written"));
}

/// The loop itself waits for a save when `apply-config` goes back to a
/// profile still being written. A signal that comes then has its stop's
/// limit running already, so the wait on the way out is the shorter for it:
/// both in full would end in SIGALRM, with the socket left behind.
#[test]
fn a_signal_while_the_loop_waits_for_a_stuck_save_still_ends_cleanly() {
    let Some(session) = Session::start("st-stall") else {
        return;
    };
    let hold = Hold::new(&session);
    let mut daemon = hold.daemon(&session);
    apply(&session, "one");
    apply(&session, "two");
    let mut back = session
        .scootbg()
        .args([
            "apply-config",
            "--profile",
            "one",
            r##"{"color":"#0000ff"}"##,
        ])
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + PATIENCE;
    while log(&session).matches("saving profile \"one\"").count() < 2 {
        assert!(Instant::now() < deadline, "never back: {}", log(&session));
        std::thread::sleep(Duration::from_millis(5));
    }
    deliver(&daemon, Signal::TERM);
    let status = wait_exit(&mut daemon);
    let _ = back.wait();
    let log = log(&session);
    assert_eq!(status.code(), Some(0), "{status}: {log}");
    assert!(log.contains("stopping without waiting"), "{log}");
    assert!(!session.socket().exists());
}

/// A save that fails ends the wait: nothing more will come of it.
#[test]
fn a_save_that_fails_is_said_and_ends_the_stop() {
    let Some(session) = Session::start("st-fail") else {
        return;
    };
    let hold = Hold::new(&session);
    let mut daemon = hold.daemon(&session);
    // A file where the state directory should be made: only now, as one
    // there at start turns saving off.
    std::fs::create_dir_all(&session.state_home).unwrap();
    std::fs::write(session.state_home.join("scootbg"), b"").unwrap();
    ok(&session, &["set", RED]);
    deliver(&daemon, Signal::TERM);
    hold.release();
    let status = wait_exit(&mut daemon);
    assert_eq!(status.code(), Some(0), "{status}");
    let log = log(&session);
    assert!(log.contains("cannot save the wallpaper"), "{log}");
    assert!(!log.contains("still being written"), "{log}");
}

/// A `set` that comes while the daemon is stopping is not answered, so its
/// client reports an error, and it does not replace the one being saved.
#[test]
fn a_set_during_the_stop_is_refused_and_changes_nothing() {
    let Some(session) = Session::start("st-late") else {
        return;
    };
    let hold = Hold::new(&session);
    let mut daemon = hold.daemon(&session);
    ok(&session, &["set", RED]);
    deliver(&daemon, Signal::TERM);
    let mut late = UnixStream::connect(session.socket()).unwrap();
    late.set_read_timeout(Some(PATIENCE)).unwrap();
    writeln!(late, r#"{{"protocol":1,"type":"set","color":"{BLUE}"}}"#).unwrap();
    hold.release();
    assert_eq!(wait_exit(&mut daemon).code(), Some(0));
    let mut reply = String::new();
    // Closed, or reset with the request unread: never an answer.
    let _ = late.read_to_string(&mut reply);
    assert_eq!(reply, "");
    let state = read_state(&session, "default");
    assert!(state.contains(&format!("all color {RED}\n")), "{state}");
}

/// `nohup scootbg daemon` outlives its terminal: a SIGHUP ignored when the
/// daemon starts stays ignored, and the other signals still stop it.
#[test]
fn a_signal_ignored_at_start_stays_ignored() {
    let Some(session) = Session::start("st-nohup") else {
        return;
    };
    let scootbg = session.scootbg();
    let mut command = Command::new("sh");
    command
        .args(["-c", "trap '' HUP; exec \"$0\" daemon"])
        .arg(scootbg.get_program())
        .stdin(Stdio::null());
    for (name, value) in scootbg.get_envs() {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
    let mut daemon = command.spawn().unwrap();
    let deadline = Instant::now() + PATIENCE;
    while !common::answers(&session.socket()) {
        assert!(Instant::now() < deadline, "the daemon never answered");
        std::thread::sleep(Duration::from_millis(10));
    }
    let bit = |number: Signal| 1_u64 << (number.as_raw() - 1);
    let caught = signal_set(&daemon, "SigCgt");
    assert_ne!(signal_set(&daemon, "SigIgn") & bit(Signal::HUP), 0);
    assert_eq!(caught & bit(Signal::HUP), 0);
    assert_ne!(caught & bit(Signal::TERM), 0);
    signal(&daemon, Signal::HUP);
    ok(&session, &["query"]);
    signal(&daemon, Signal::TERM);
    assert_eq!(wait_exit(&mut daemon).code(), Some(0));
}
