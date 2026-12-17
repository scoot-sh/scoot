use std::os::unix::process::CommandExt as _;
use std::process::{Command, Stdio};

use super::*;

const MS: Duration = Duration::from_millis(1);

/// Supervises `sh -c script`, whose stdin is the pipe's write end, as
/// `stage::command` hands it over. Returns the outcome and how long it took.
fn run(script: &str, limits: &Limits) -> (Result<(), Failure>, Duration) {
    let (signs, writer) = io::pipe().expect("pipe");
    let signs = File::from(OwnedFd::from(signs));
    let flags = rustix::fs::fcntl_getfl(&signs).expect("getfl");
    rustix::fs::fcntl_setfl(&signs, flags | rustix::fs::OFlags::NONBLOCK).expect("setfl");
    let child = Command::new("/bin/sh")
        .args(["-c", script])
        .stdin(Stdio::from(OwnedFd::from(writer)))
        .process_group(0)
        .spawn()
        .expect("spawns");
    let group = Group(Pid::from_child(&child));
    let started = Instant::now();
    let got = supervise(child, signs, limits);
    let took = started.elapsed();
    group.wait_gone(script);
    (got, took)
}

/// The processes of one login screen, killed when the test is over, also by
/// a failed assertion. A script that could run for ever ends by itself when
/// the test is killed: nothing else would stop a group of its own.
struct Group(Pid);

impl Group {
    /// How many are alive. A zombie is not: it waits for whoever adopted it.
    fn left(&self) -> usize {
        let group = self.0.as_raw_nonzero().to_string();
        let entries = std::fs::read_dir("/proc").expect("/proc");
        entries
            .flatten()
            .filter_map(|entry| std::fs::read_to_string(entry.path().join("stat")).ok())
            .filter(|stat| {
                let mut fields = stat.rsplit(") ").next().unwrap_or_default().split(' ');
                let state = fields.next();
                !matches!(state, Some("Z" | "X")) && fields.nth(1) == Some(&group)
            })
            .count()
    }

    fn wait_gone(&self, script: &str) {
        let until = Instant::now() + Duration::from_secs(10);
        while self.left() > 0 {
            assert!(Instant::now() < until, "still running: {script}");
            std::thread::sleep(10 * MS);
        }
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        // The id is the group's for as long as one of it is left.
        if self.left() > 0 {
            let _ = kill_process_group(self.0, Signal::KILL);
        }
    }
}

/// Long enough that only the limit a test shortens can trip.
fn limits() -> Limits {
    Limits {
        startup: Duration::from_secs(30),
        heartbeat: Duration::from_secs(30),
        closing: Duration::from_secs(30),
    }
}

#[test]
fn an_accepted_session_is_a_login_whatever_cage_does_next() {
    let quick = Limits {
        closing: 300 * MS,
        ..limits()
    };
    for end in ["exit 0", "exit 1", "kill -SEGV $$", "sleep 60"] {
        let (got, took) = run(&format!("printf .S >&0; {end}"), &quick);
        assert!(got.is_ok(), "{end}: {got:?}");
        assert!(took < Duration::from_secs(20), "{end}: {took:?}");
    }
}

#[test]
fn cage_going_away_without_a_login_is_a_failure_even_with_status_0() {
    for (script, reason) in [
        ("exit 0", "the login screen closed without a login"),
        (
            "printf . >&0; exit 0",
            "the login screen closed without a login",
        ),
        ("exit 3", "the login screen exited with status 3"),
        (
            "exit 134",
            "the login screen exited with status 134 (signal 6)",
        ),
        ("kill -KILL $$", "cage was killed by signal 9"),
    ] {
        let (got, _) = run(script, &limits());
        let failure = got.expect_err(script);
        assert_eq!(failure.to_string(), reason, "{script}");
    }
}

#[test]
fn no_first_frame_in_time_ends_it() {
    let limits = Limits {
        startup: 300 * MS,
        ..limits()
    };
    // Also with the pipe closed, which polls as ready for ever.
    for script in ["sleep 60", "exec <&-; sleep 60"] {
        let before = cpu_time();
        let (got, took) = run(script, &limits);
        let busy = cpu_time() - before;
        assert!(busy < 100 * MS, "busy for {busy:?} of {took:?}");
        assert!(matches!(got, Err(Failure::NoFirstFrame(_))), "{got:?}");
        assert!(took >= 300 * MS, "{took:?}");
        assert!(took < Duration::from_secs(20), "{took:?}");
    }
}

/// What this thread has spent on a processor.
fn cpu_time() -> Duration {
    let stat = std::fs::read_to_string("/proc/thread-self/schedstat").expect("schedstat");
    let nanos = stat.split(' ').next().and_then(|field| field.parse().ok());
    Duration::from_nanos(nanos.expect("a number"))
}

#[test]
fn silence_after_the_first_frame_ends_it_and_signs_of_life_do_not() {
    let limits = Limits {
        heartbeat: 2000 * MS,
        ..limits()
    };
    // Alive for longer than one heartbeat, then silent.
    let (got, took) = run(
        "for i in 1 2 3 4 5 6; do printf . >&0; sleep 0.5; done; sleep 60",
        &limits,
    );
    assert!(matches!(got, Err(Failure::Quiet(_))), "{got:?}");
    assert!(took >= 4500 * MS, "{took:?}");
    assert!(took < Duration::from_secs(20), "{took:?}");
}

#[test]
fn a_greeter_that_never_stops_writing_does_not_hold_the_watch() {
    // By a descriptor of its own: a job in the background has no stdin. Its
    // first failed write ends it, which is when nobody reads any more.
    let dir = tempfile::tempdir().expect("tempdir");
    let wrote = dir.path().join("wrote");
    let script = format!(
        "exec 3>&0
(n=0; while printf .................... >&3; do n=$((n+1)); [ $n -ne 20000 ] || : >{0}; done) 2>/dev/null &
i=0; while [ ! -e {0} ] && kill -0 $! && [ $i -lt 200 ]; do sleep 0.1; i=$((i+1)); done; exit 7",
        wrote.display()
    );
    let (got, _) = run(&script, &limits());
    // Several times what a pipe holds, so the watch was reading all along.
    assert!(wrote.exists(), "the pipe was never flooded");
    assert_eq!(
        got.expect_err("no login").to_string(),
        "the login screen exited with status 7"
    );
}

#[test]
fn nothing_of_the_login_screen_is_left_running() {
    let dir = tempfile::tempdir().expect("tempdir");
    let pids = dir.path().join("pid");
    let quick = Limits {
        startup: 1000 * MS,
        ..limits()
    };
    // cage crashing over a live greeter, and a login screen that hangs.
    for end in ["exit 1", "wait"] {
        let script = format!("sleep 60 & echo $! >{}; {end}", pids.display());
        let (got, _) = run(&script, &quick);
        assert!(got.is_err());
        let pid = std::fs::read_to_string(&pids).expect("a pid");
        wait_gone(pid.trim());
    }
}

/// Waits for a killed process to be reaped by whoever adopted it. A zombie
/// counts as gone.
fn wait_gone(pid: &str) {
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
        let state = stat
            .rsplit(") ")
            .next()
            .and_then(|rest| rest.chars().next());
        if matches!(state, None | Some('Z' | 'X')) {
            return;
        }
        assert!(Instant::now() < until, "process {pid} is still there");
        std::thread::sleep(10 * MS);
    }
}
