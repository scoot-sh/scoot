use std::os::fd::AsFd as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};

use super::screen_reader::{FDS, Heard, KILL_AFTER, Pressed, ScreenReader};
use crate::reader;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "scootlock-sr-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    /// A stand-in for the stage: records its pid and arguments in `ran`,
    /// then runs `then` (its stdout is the report pipe). Nothing `then`
    /// starts may outlive it for long: the stand-in is no group leader, and
    /// is killed alone.
    fn stage(&self, then: &str) -> PathBuf {
        let exe = self.0.join("stage");
        scoot_rt::test_support::write_executable(
            &exe,
            format!(
                "#!/bin/sh\necho \"$$ $*\" >> {}/ran\n{}\n",
                self.0.display(),
                then.replace("SLOW", SLOW)
            ),
        )
        .unwrap();
        exe
    }

    fn runs(&self) -> Vec<(i32, String)> {
        let text = std::fs::read_to_string(self.0.join("ran")).unwrap_or_default();
        // Whole lines only: one may be half written.
        let whole = text.rfind('\n').map_or("", |end| &text[..end]);
        whole
            .lines()
            .filter_map(|line| {
                let (pid, args) = line.split_once(' ')?;
                Some((pid.parse().ok()?, args.to_owned()))
            })
            .collect()
    }

    #[track_caller]
    fn wait_runs(&self, count: usize) -> Vec<(i32, String)> {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let runs = self.runs();
            if runs.len() >= count {
                return runs;
            }
            assert!(
                Instant::now() < deadline,
                "the stage never ran {count} times"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // The stand-ins start nothing that outlives them by more than one
        // short `sleep` (see [`SLOW`]), so killing each one ends all.
        for (pid, _) in self.runs() {
            let _ = rustix::process::kill_process(
                rustix::process::Pid::from_raw(pid).unwrap(),
                rustix::process::Signal::KILL,
            );
        }
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The process's state letter, `None` once it is gone (reaped).
fn state(pid: i32) -> Option<char> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    stat.rsplit(')').next()?.trim_start().chars().next()
}

/// Runs the loop's share for `reader` (poll its descriptors, hand each
/// ready one over, tick its deadline) until `done` holds or 10 s pass;
/// what it heard.
#[track_caller]
fn drive(
    reader: &mut ScreenReader,
    mut done: impl FnMut(&ScreenReader, &[Heard]) -> bool,
) -> Vec<Heard> {
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut heard = Vec::new();
    while !done(reader, &heard) {
        assert!(Instant::now() < deadline, "never done; heard {heard:?}");
        let ready = {
            let fds = reader.fds();
            let placeholder = std::io::stdin();
            let mut polled: Vec<PollFd<'_>> = fds
                .iter()
                .map(|fd| match fd {
                    Some(fd) => PollFd::new(fd, PollFlags::IN),
                    None => PollFd::new(&placeholder, PollFlags::empty()),
                })
                .collect();
            let timeout = Timespec {
                tv_sec: 0,
                tv_nsec: 20_000_000,
            };
            poll(&mut polled, Some(&timeout)).unwrap();
            let ready: [bool; FDS] =
                std::array::from_fn(|at| fds[at].is_some() && !polled[at].revents().is_empty());
            let _ = placeholder.as_fd();
            ready
        };
        let now = Instant::now();
        for (slot, ready) in ready.into_iter().enumerate() {
            if ready {
                heard.push(reader.ready(slot, now));
            }
        }
        if reader.deadline().is_some_and(|at| at <= now) {
            reader.tick(now);
        }
    }
    heard
}

fn idle(reader: &ScreenReader) -> bool {
    reader.fds().iter().all(Option::is_none)
}

const RUNS: &str = "exec sleep 600 >/dev/null 2>&1";

/// Running until stopped, its own SIGTERM handling first, in short sleeps:
/// a shell runs a trap only between commands, and a long `sleep` would
/// outlive the stand-in once it is killed.
const SLOW: &str = "while :; do sleep 0.05; done";

#[test]
fn a_press_starts_the_stage_once_and_the_next_stops_and_reaps_it() {
    let scratch = Scratch::new();
    let mut reader = ScreenReader::new(scratch.stage(RUNS));
    assert_eq!(reader.press(Instant::now(), false), Pressed::Starting);
    let runs = scratch.wait_runs(1);
    assert_eq!(runs[0].1, reader::STAGE);
    assert!(reader.fds()[0].is_some(), "its pidfd is watched");
    assert_eq!(reader.press(Instant::now(), false), Pressed::Stopped);
    assert!(reader.fds()[2].is_some(), "the stopping one is watched");
    drive(&mut reader, |reader, _| idle(reader));
    assert_eq!(state(runs[0].0), None, "reaped, not a zombie");
    assert_eq!(scratch.runs().len(), 1);
}

/// The guard's whole matrix: (this lock screen's reader running, one
/// stopping, a screen reader listening).
#[test]
fn a_press_for_every_running_stopping_and_listening_case() {
    for (setup, listens, want) in [
        ("none", false, Pressed::Starting),
        ("none", true, Pressed::AlreadyRunning),
        ("running", false, Pressed::Stopped),
        ("running", true, Pressed::Stopped),
        ("stopping", false, Pressed::Queued),
        ("stopping", true, Pressed::Queued),
    ] {
        let scratch = Scratch::new();
        // Slow to stop, so it is still stopping when pressed.
        let mut reader = ScreenReader::new(
            scratch.stage("exec >/dev/null 2>&1; trap 'sleep 0.5; exit 0' TERM; SLOW"),
        );
        let now = Instant::now();
        if setup != "none" {
            assert_eq!(reader.press(now, false), Pressed::Starting);
            scratch.wait_runs(1);
            std::thread::sleep(Duration::from_millis(50));
        }
        if setup == "stopping" {
            assert_eq!(reader.press(now, false), Pressed::Stopped);
        }
        assert_eq!(
            reader.press(now, listens),
            want,
            "{setup}, listening {listens}"
        );
    }
}

#[test]
fn stop_then_start_at_once_starts_the_new_one_once_the_old_has_ended() {
    let scratch = Scratch::new();
    let mut reader = ScreenReader::new(
        scratch.stage("exec >/dev/null 2>&1; trap 'sleep 0.3; exit 0' TERM; SLOW"),
    );
    let now = Instant::now();
    assert_eq!(reader.press(now, false), Pressed::Starting);
    let first = scratch.wait_runs(1)[0].0;
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(reader.press(now, true), Pressed::Stopped);
    // Its own listener is still on the bus as it ends: not another reader.
    assert_eq!(reader.press(Instant::now(), true), Pressed::Queued);
    assert_eq!(scratch.runs().len(), 1, "never two at once");
    drive(&mut reader, |_, _| scratch.runs().len() == 2);
    assert_eq!(state(first), None, "the old one reaped");
    assert!(reader.fds()[0].is_some(), "the new one is the running one");
    assert!(reader.fds()[2].is_none());
}

#[test]
fn a_reader_that_ignores_sigterm_is_killed_and_the_queued_start_follows() {
    let scratch = Scratch::new();
    let mut reader = ScreenReader::new(scratch.stage("exec >/dev/null 2>&1; trap '' TERM; SLOW"));
    assert_eq!(reader.press(Instant::now(), false), Pressed::Starting);
    let first = scratch.wait_runs(1)[0].0;
    std::thread::sleep(Duration::from_millis(50));
    let stopped = Instant::now();
    assert_eq!(reader.press(stopped, false), Pressed::Stopped);
    assert_eq!(reader.press(Instant::now(), false), Pressed::Queued);
    assert_eq!(reader.deadline(), Some(stopped + KILL_AFTER));
    drive(&mut reader, |_, _| scratch.runs().len() == 2);
    assert!(stopped.elapsed() >= KILL_AFTER, "killed early");
    assert_eq!(state(first), None);
}

#[test]
fn a_second_press_while_stopping_calls_the_start_off() {
    let scratch = Scratch::new();
    let mut reader = ScreenReader::new(
        scratch.stage("exec >/dev/null 2>&1; trap 'sleep 0.3; exit 0' TERM; SLOW"),
    );
    assert_eq!(reader.press(Instant::now(), false), Pressed::Starting);
    scratch.wait_runs(1);
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(reader.press(Instant::now(), false), Pressed::Stopped);
    assert_eq!(reader.press(Instant::now(), false), Pressed::Queued);
    assert_eq!(reader.press(Instant::now(), false), Pressed::Stopped);
    drive(&mut reader, |reader, _| idle(reader));
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(scratch.runs().len(), 1);
}

#[test]
fn only_the_report_byte_says_the_reader_could_not_start() {
    for (then, says) in [
        // The stage's failure report, then its exit.
        ("printf '!'; exit 1", true),
        // A stage with nothing to start: no byte.
        ("exit 0", false),
        // A stage that died without a word.
        ("exit 1", false),
        // A reader that ran, then exited 127 or 126: not a failure to start.
        ("exec >/dev/null; sleep 0.1; exit 127", false),
        ("exec >/dev/null; sleep 0.1; exit 126", false),
    ] {
        let scratch = Scratch::new();
        let mut reader = ScreenReader::new(scratch.stage(then));
        assert_eq!(reader.press(Instant::now(), false), Pressed::Starting);
        let heard = drive(&mut reader, |reader, _| idle(reader));
        assert_eq!(
            heard.contains(&Heard::CannotStart),
            says,
            "{then}: {heard:?}"
        );
        assert_eq!(state(scratch.runs()[0].0), None, "{then}: reaped");
        // Nothing runs, so the next press starts again.
        assert_eq!(
            reader.press(Instant::now(), false),
            Pressed::Starting,
            "{then}"
        );
        drive(&mut reader, |reader, _| idle(reader));
    }
}

#[test]
fn a_reader_that_ended_by_itself_is_started_again_even_while_its_listener_lingers() {
    let scratch = Scratch::new();
    let mut reader = ScreenReader::new(scratch.stage("exit 0"));
    assert_eq!(reader.press(Instant::now(), false), Pressed::Starting);
    drive(&mut reader, |reader, _| idle(reader));
    assert_eq!(reader.press(Instant::now(), true), Pressed::Starting);
    scratch.wait_runs(2);
}

#[test]
fn a_reader_that_ended_unwatched_is_found_gone_by_the_next_press() {
    let scratch = Scratch::new();
    let mut reader = ScreenReader::new(scratch.stage("exit 0"));
    assert_eq!(reader.press(Instant::now(), false), Pressed::Starting);
    let first = scratch.wait_runs(1)[0].0;
    let deadline = Instant::now() + Duration::from_secs(10);
    while state(first) != Some('Z') {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
    // Its exit was never polled: the press reaps it and starts again.
    assert_eq!(reader.press(Instant::now(), false), Pressed::Starting);
    scratch.wait_runs(2);
    assert_eq!(state(first), None);
}

#[test]
fn a_stage_binary_that_is_not_there_cannot_start() {
    let scratch = Scratch::new();
    let mut reader = ScreenReader::new(scratch.0.join("no-such-stage"));
    assert_eq!(reader.press(Instant::now(), false), Pressed::CannotStart);
    assert!(idle(&reader));
}

#[test]
fn a_reader_found_ended_by_a_press_is_not_taken_for_another_listening_reader() {
    let scratch = Scratch::new();
    let mut reader = ScreenReader::new(scratch.stage("exit 0"));
    assert_eq!(reader.press(Instant::now(), false), Pressed::Starting);
    let first = scratch.wait_runs(1)[0].0;
    let deadline = Instant::now() + Duration::from_secs(10);
    while state(first) != Some('Z') {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
    // Its end was never polled, and its listener is still on the bus.
    assert_eq!(reader.press(Instant::now(), true), Pressed::Starting);
    scratch.wait_runs(2);
}
