use std::os::fd::AsFd as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};

use super::screen_reader::{Pressed, ScreenReader, ended};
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
    /// then runs `then`.
    fn stage(&self, then: &str) -> PathBuf {
        let exe = self.0.join("stage");
        scoot_rt::test_support::write_executable(
            &exe,
            format!(
                "#!/bin/sh\necho \"$$ $*\" >> {}/ran\n{then}\n",
                self.0.display()
            ),
        )
        .unwrap();
        exe
    }

    fn runs(&self) -> Vec<(i32, String)> {
        std::fs::read_to_string(self.0.join("ran"))
            .unwrap_or_default()
            .lines()
            .map(|line| {
                let (pid, args) = line.split_once(' ').unwrap_or((line, ""));
                (pid.parse().unwrap(), args.to_owned())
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
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Whether the process is still running (a zombie has ended).
fn alive(pid: i32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|stat| {
        stat.rsplit(')')
            .next()
            .is_some_and(|rest| !rest.trim_start().starts_with('Z'))
    })
}

/// Waits for the exit descriptor, as the loop does, then reaps.
#[track_caller]
fn wait_exited(reader: &mut ScreenReader) -> Option<bool> {
    let fd = reader.exit_fd().expect("a pidfd while it runs");
    let mut fds = [PollFd::new(&fd, PollFlags::IN)];
    let timeout = Timespec {
        tv_sec: 10,
        tv_nsec: 0,
    };
    let ready = poll(&mut fds, Some(&timeout)).unwrap();
    assert_eq!(ready, 1, "the child never exited");
    let _ = fd.as_fd();
    reader.exited()
}

#[test]
fn a_press_starts_the_stage_once_with_its_hidden_word() {
    let scratch = Scratch::new();
    let mut reader = ScreenReader::new(scratch.stage("exec sleep 600"));
    assert_eq!(reader.press(false), Pressed::Starting);
    let runs = scratch.wait_runs(1);
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].1, reader::STAGE);
    assert!(alive(runs[0].0));
    assert!(reader.exit_fd().is_some());
    assert_eq!(reader.exited(), None, "still running");
    // The second press stops it: never a second one.
    assert_eq!(reader.press(false), Pressed::Stopped);
    let deadline = Instant::now() + Duration::from_secs(10);
    while alive(runs[0].0) {
        assert!(Instant::now() < deadline, "SIGTERM did not end it");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(scratch.runs().len(), 1);
    assert!(reader.exit_fd().is_none());
}

/// The guard's whole matrix: (this lock screen's reader running, a screen
/// reader listening).
#[test]
fn a_press_for_every_running_and_listening_pair() {
    for (running, listens, want) in [
        (false, false, Pressed::Starting),
        (false, true, Pressed::AlreadyRunning),
        (true, false, Pressed::Stopped),
        (true, true, Pressed::Stopped),
    ] {
        let scratch = Scratch::new();
        let mut reader = ScreenReader::new(scratch.stage("exec sleep 600"));
        if running {
            assert_eq!(reader.press(false), Pressed::Starting);
            scratch.wait_runs(1);
        }
        assert_eq!(
            reader.press(listens),
            want,
            "running {running}, listening {listens}"
        );
        let started = usize::from(running) + usize::from(want == Pressed::Starting);
        if want == Pressed::Starting {
            scratch.wait_runs(started);
        }
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(
            scratch.runs().len(),
            started,
            "running {running}, listening {listens}"
        );
        // Leave nothing behind.
        if want == Pressed::Starting {
            assert_eq!(reader.press(false), Pressed::Stopped);
        }
    }
}

#[test]
fn a_stage_that_could_not_start_the_reader_is_heard() {
    for (code, says) in [
        (reader::MISSING, true),
        (reader::CANNOT_RUN, true),
        (reader::QUIET, false),
        (1, false),
    ] {
        let scratch = Scratch::new();
        let mut reader = ScreenReader::new(scratch.stage(&format!("exit {code}")));
        assert_eq!(reader.press(false), Pressed::Starting);
        assert_eq!(wait_exited(&mut reader), Some(says), "exit {code}");
        assert!(reader.exit_fd().is_none(), "reaped");
        // Nothing runs, so the next press starts again.
        assert_eq!(reader.press(false), Pressed::Starting);
        assert_eq!(wait_exited(&mut reader), Some(says));
    }
}

#[test]
fn a_reader_ended_by_a_signal_is_not_a_failure_to_start() {
    use std::os::unix::process::ExitStatusExt as _;
    assert!(!ended(std::process::ExitStatus::from_raw(15)));
    assert!(ended(std::process::ExitStatus::from_raw(127 << 8)));
    assert!(!ended(std::process::ExitStatus::from_raw(0)));
}

#[test]
fn a_stage_binary_that_is_not_there_cannot_start() {
    let scratch = Scratch::new();
    let mut reader = ScreenReader::new(scratch.0.join("no-such-stage"));
    assert_eq!(reader.press(false), Pressed::CannotStart);
    assert!(reader.exit_fd().is_none());
    assert_eq!(reader.exited(), None);
}

#[test]
fn a_reader_that_ended_by_itself_is_started_again_not_stopped() {
    let scratch = Scratch::new();
    let mut reader = ScreenReader::new(scratch.stage("exit 0"));
    assert_eq!(reader.press(false), Pressed::Starting);
    let runs = scratch.wait_runs(1);
    let deadline = Instant::now() + Duration::from_secs(10);
    while alive(runs[0].0) {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
    // Its exit was never polled: the press finds it gone.
    assert_eq!(reader.press(false), Pressed::Starting);
    scratch.wait_runs(2);
}
