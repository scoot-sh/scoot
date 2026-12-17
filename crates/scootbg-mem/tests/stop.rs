//! The signal handlers of [`scootbg_mem::stop`], in a child process (this
//! test binary again): they are process-wide, and one test ends it.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::os::unix::process::ExitStatusExt;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rustix::process::{Pid, Signal, kill_process};

const CHILD: &str = "SCOOTBG_MEM_STOP_CHILD";

/// Only bounds a hang.
const PATIENCE: Duration = Duration::from_secs(60);

/// This test binary running only `test`, as its child, once it is ready.
/// `setup` is shell run before it, in the same process.
fn child(test: &str, setup: &str) -> Child {
    let mut child = Command::new("sh")
        .args(["-c", &format!("{setup}\nexec \"$0\" \"$@\"")])
        .arg(std::env::current_exe().unwrap())
        .args([test, "--exact", "--nocapture"])
        .env(CHILD, "1")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let out = BufReader::new(child.stdout.as_mut().unwrap());
    assert!(
        out.lines().any(|line| line.unwrap().ends_with("ready")),
        "the child ended before it was ready"
    );
    child
}

fn in_child() -> bool {
    std::env::var_os(CHILD).is_some()
}

fn ready() {
    println!("ready");
    std::io::stdout().flush().unwrap();
}

/// A process whose loop never looks at the request is ended all the same,
/// by the first signal's clock: one signal after another does not put it
/// off, and neither does a SIGALRM its parent ignored.
#[test]
fn a_stop_nobody_acts_on_ends_by_itself_however_often_it_is_asked() {
    if in_child() {
        let (wake, _peer) = UnixStream::pair().unwrap();
        wake.set_nonblocking(true).unwrap();
        scootbg_mem::stop::install(Arc::new(OwnedFd::from(wake)), 1);
        ready();
        loop {
            std::thread::sleep(Duration::from_secs(1));
        }
    }
    for setup in ["", "trap '' ALRM"] {
        ends_by_itself(child(
            "a_stop_nobody_acts_on_ends_by_itself_however_often_it_is_asked",
            setup,
        ));
    }
}

/// Signals `child` until it ends, which has to be by SIGALRM.
fn ends_by_itself(mut child: Child) {
    let pid = Pid::from_child(&child);
    let deadline = Instant::now() + PATIENCE;
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("the process outlived its limit");
        }
        for signal in [Signal::TERM, Signal::INT, Signal::HUP] {
            let _ = kill_process(pid, signal);
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    assert_eq!(status.signal(), Some(Signal::ALARM.as_raw()), "{status}");
}

/// A signal sets the flag, starts the clock and writes one `eventfd`
/// increment, and the process carries on to end as it likes.
#[test]
fn a_signal_wakes_the_loop_and_sets_the_flag() {
    if in_child() {
        let (wake, mut peer) = UnixStream::pair().unwrap();
        wake.set_nonblocking(true).unwrap();
        scootbg_mem::stop::install(Arc::new(OwnedFd::from(wake)), 60);
        assert!(!scootbg_mem::stop::requested());
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(scootbg_mem::stop::elapsed(), Duration::ZERO);
        let before = Instant::now();
        ready();
        let mut counter = [0; 8];
        peer.read_exact(&mut counter).unwrap();
        assert_eq!(u64::from_ne_bytes(counter), 1);
        assert!(scootbg_mem::stop::requested());
        // Counted from the first signal, however many follow.
        let first = Instant::now();
        std::thread::sleep(Duration::from_millis(100));
        kill_process(rustix::process::getpid(), Signal::TERM).unwrap();
        peer.read_exact(&mut counter).unwrap();
        let least = first.elapsed();
        let elapsed = scootbg_mem::stop::elapsed();
        assert!(elapsed >= least, "{elapsed:?}");
        assert!(elapsed <= before.elapsed(), "{elapsed:?}");
        std::process::exit(7);
    }
    for signal in [Signal::TERM, Signal::INT, Signal::HUP] {
        let mut child = child("a_signal_wakes_the_loop_and_sets_the_flag", "");
        kill_process(Pid::from_child(&child), signal).unwrap();
        let status = child.wait().unwrap();
        assert_eq!(status.code(), Some(7), "{signal:?}: {status}");
    }
}
