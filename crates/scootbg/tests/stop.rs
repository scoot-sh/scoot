//! A stop by signal, end to end: what a `set` said it did is on disk
//! afterwards, the way `scootbg kill` keeps it, and the stop is bounded
//! whatever the disk does.
//!
//! A slow disk is a file here (`SCOOTBG_DEBUG_HOLD_SAVES`, debug builds
//! only): the daemon writes no save while it exists, so each test decides
//! what happens before the save and what after.

mod common;

use std::io::{BufRead, BufReader, Read, Write};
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

/// Sends `request` on a connection of its own, not waiting for the answer.
fn send(session: &Session, request: &str) -> UnixStream {
    let mut client = UnixStream::connect(session.socket()).unwrap();
    writeln!(client, "{request}").unwrap();
    client
}

fn applying(profile: &str) -> String {
    format!(
        r#"{{"protocol":1,"type":"apply-config","profile":"{profile}","config":{{"color":"{RED}"}}}}"#
    )
}

/// The loop itself waits for a save when `apply-config` goes back to a
/// profile still being written. A signal that comes then has its stop's
/// limit running already, so every wait after it, in that turn of the loop
/// and on the way out, is within the one bound: each in full would end in
/// SIGALRM, with the socket left behind.
#[test]
fn a_signal_while_the_loop_waits_for_stuck_saves_still_ends_cleanly() {
    let Some(session) = Session::start("st-stall") else {
        return;
    };
    let profiles = ["one", "two", "three", "four"];
    for queued in [&profiles[1..1], &profiles[1..]] {
        let hold = Hold::new(&session);
        let mut daemon = hold.daemon(&session);
        for profile in profiles {
            apply(&session, profile);
        }
        let adopted = |count: usize| {
            let deadline = Instant::now() + PATIENCE;
            while log(&session)
                .matches("restoring and saving profile")
                .count()
                < count
            {
                assert!(Instant::now() < deadline, "{count}: {}", log(&session));
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        // The first waits alone. The queued ones come meanwhile, so one
        // turn of the loop then takes them all.
        let mut clients = vec![send(&session, &applying("one"))];
        adopted(5);
        clients.extend(
            queued
                .iter()
                .map(|profile| send(&session, &applying(profile))),
        );
        adopted(5 + queued.len().min(1));
        deliver(&daemon, Signal::TERM);
        let status = wait_exit(&mut daemon);
        let log = log(&session);
        assert_eq!(status.code(), Some(0), "{queued:?}, {status}: {log}");
        assert!(log.contains("stopping without waiting"), "{log}");
        assert!(!session.socket().exists(), "{queued:?}");
    }
}

/// A long turn of the loop before the stop is asked for takes nothing from
/// it: `kill` has no limit to keep to, and a signal's starts as it comes.
#[test]
fn waits_before_a_stop_is_asked_for_do_not_shorten_it() {
    let Some(session) = Session::start("st-turn") else {
        return;
    };
    let profiles = ["one", "two", "three"];
    for kill in [true, false] {
        let hold = Hold::new(&session);
        let mut daemon = hold.daemon(&session);
        for profile in profiles {
            apply(&session, profile);
        }
        let logged = |what: &str, count: usize| {
            let deadline = Instant::now() + PATIENCE;
            while log(&session).matches(what).count() < count {
                assert!(Instant::now() < deadline, "{what}: {}", log(&session));
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        // The first waits alone; the others, sent meanwhile, then share one
        // turn of the loop, and wait 2 s each.
        let mut clients = vec![send(&session, &applying("one"))];
        logged("restoring and saving profile", 4);
        clients.push(send(&session, &applying("two")));
        clients.push(send(&session, &applying("three")));
        if kill {
            clients.push(send(&session, r#"{"protocol":1,"type":"kill"}"#));
            logged("reading it as it is", 3);
        } else {
            logged("reading it as it is", 2);
            std::thread::sleep(Duration::from_millis(1500));
            deliver(&daemon, Signal::TERM);
            logged("reading it as it is", 3);
        }
        std::thread::sleep(Duration::from_millis(500));
        hold.release();
        let status = wait_exit(&mut daemon);
        let log = log(&session);
        assert_eq!(status.code(), Some(0), "kill {kill}, {status}: {log}");
        assert!(!log.contains("stopping without"), "kill {kill}: {log}");
        for profile in profiles {
            let state = read_state(&session, profile);
            assert!(state.contains(&format!("all color {RED}\n")), "{state:?}");
        }
        std::fs::remove_dir_all(session.state_home.join("scootbg")).unwrap();
    }
}

/// Only the time since the signal counts against the stop's bound: not what
/// the daemon did before it, such as going back to a profile and then
/// sleeping, in the same turn of the loop.
#[test]
fn a_profile_change_long_before_a_signal_does_not_shorten_the_stop() {
    let Some(session) = Session::start("st-slept") else {
        return;
    };
    let hold = Hold::new(&session);
    hold.release();
    let mut daemon = hold.daemon(&session);
    for profile in ["one", "two"] {
        apply(&session, profile);
        common::saved(&session, profile, &format!("all color {RED}"));
    }
    let hold = Hold::new(&session);
    // On one connection, so the second is taken as the first's answer goes
    // out, right before the loop sleeps. The missing picture has it answered
    // at once, with nothing to draw that would wake the loop again.
    let missing = session.scratch.0.join("missing.png");
    let client = send(
        &session,
        &format!(
            r#"{{"protocol":1,"type":"set","color":"{BLUE}"}}
{{"protocol":1,"type":"apply-config","profile":"one","config":{{"color":"{BLUE}","output":{{"none":{{"image":"{}"}}}}}}}}"#,
            missing.display()
        ),
    );
    client.set_read_timeout(Some(PATIENCE)).unwrap();
    let mut replies = BufReader::new(&client).lines();
    for _ in 0..2 {
        replies.next().unwrap().unwrap();
    }
    // Longer than a stop may wait in all.
    std::thread::sleep(Duration::from_millis(4500));
    deliver(&daemon, Signal::TERM);
    std::thread::sleep(Duration::from_millis(300));
    hold.release();
    let status = wait_exit(&mut daemon);
    assert_eq!(status.code(), Some(0), "{status}");
    assert!(
        !log(&session).contains("still being written"),
        "{}",
        log(&session)
    );
    for profile in ["one", "two"] {
        let state = read_state(&session, profile);
        assert!(
            state.contains(&format!("all color {BLUE}\n")),
            "{profile}: {state:?}"
        );
    }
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
