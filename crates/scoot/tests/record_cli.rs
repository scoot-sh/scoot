#![cfg(target_os = "linux")]
//! `scoot record` against a real `--headless` session: it writes a constant
//! 60 fps PPM stream of the output's size, stops cleanly on SIGINT or when
//! its reader goes, says what it wrote on stderr, and refuses an output or
//! a display that is not there.
//!
//! The session runs the real `scoot` binary with a scratch
//! `XDG_RUNTIME_DIR`, `XDG_CONFIG_HOME` and `HOME`; its `--` child reports
//! the `WAYLAND_DISPLAY` the recorder connects to. Nothing moves on this
//! empty desktop, so these pin the stream's timing and framing, not motion:
//! a still screen must still fill every slot with a repeat.

use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(20);
const WIDTH: usize = 320;
const HEIGHT: usize = 200;

fn scoot() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_scoot"))
}

struct Session {
    dir: PathBuf,
    child: Child,
    runtime: PathBuf,
    display: String,
}

impl Session {
    fn start(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "scoot-record-{}-{tag}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .subsec_nanos()
        ));
        let runtime = dir.join("runtime");
        let config_home = dir.join("config");
        let home = dir.join("home");
        for sub in [&runtime, &config_home, &home] {
            std::fs::create_dir_all(sub).expect("a scratch dir");
        }
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&runtime, std::fs::Permissions::from_mode(0o700))
                .expect("owner-only runtime dir");
        }
        let report = dir.join("display");
        let log = std::fs::File::create(dir.join("scoot.log")).expect("a log file");
        let child = Command::new(scoot())
            .args(["--headless", "--width", &WIDTH.to_string()])
            .args(["--height", &HEIGHT.to_string(), "--socket"])
            .arg(runtime.join("scoot.sock"))
            .args(["--", "sh", "-c"])
            .arg(format!(
                "echo \"$WAYLAND_DISPLAY\" > \"{}\"; sleep 60",
                report.display()
            ))
            .env("XDG_RUNTIME_DIR", &runtime)
            .env("XDG_CONFIG_HOME", &config_home)
            .env("XDG_STATE_HOME", dir.join("state"))
            .env("HOME", &home)
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("SCOOT_SOCKET")
            .stdout(Stdio::null())
            .stderr(log)
            .spawn()
            .expect("a headless scoot");
        let deadline = Instant::now() + PATIENCE;
        let display = loop {
            if let Ok(text) = std::fs::read_to_string(&report)
                && !text.trim().is_empty()
            {
                break text.trim().to_owned();
            }
            assert!(Instant::now() < deadline, "the session never came up");
            std::thread::sleep(Duration::from_millis(50));
        };
        Self {
            dir,
            child,
            runtime,
            display,
        }
    }

    fn record(&self, args: &[&str]) -> Command {
        let mut command = Command::new(scoot());
        command
            .arg("record")
            .args(args)
            .env("XDG_RUNTIME_DIR", &self.runtime)
            .env("WAYLAND_DISPLAY", &self.display);
        command
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.child.kill().ok();
        self.child.wait().ok();
        std::fs::remove_dir_all(&self.dir).ok();
    }
}

/// The PPM header `scoot record` writes for every frame of this session.
fn header() -> Vec<u8> {
    format!("P6\n{WIDTH} {HEIGHT}\n255\n").into_bytes()
}

fn interrupt(child: &Child) {
    // Safety: a plain kill(2) on our own child's pid.
    let result = unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGINT) };
    assert_eq!(result, 0, "SIGINT delivered");
}

#[test]
fn a_still_screen_records_as_a_constant_sixty_frames_a_second_of_its_size() {
    let session = Session::start("still");
    let started = Instant::now();
    let mut recorder = session
        .record(&[])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("scoot record runs");
    let mut stdout = recorder.stdout.take().expect("piped stdout");
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout.read_to_end(&mut bytes).expect("readable stream");
        bytes
    });
    std::thread::sleep(Duration::from_millis(1500));
    let elapsed = started.elapsed();
    interrupt(&recorder);
    let status = recorder.wait().expect("the recorder exits");
    let bytes = reader.join().expect("the reader thread");
    let mut stderr = String::new();
    recorder
        .stderr
        .take()
        .expect("piped stderr")
        .read_to_string(&mut stderr)
        .expect("readable stderr");
    assert!(
        status.success(),
        "SIGINT is a clean stop: {status:?}, {stderr}"
    );

    let header = header();
    let frame_len = header.len() + WIDTH * HEIGHT * 3;
    assert!(!bytes.is_empty(), "no frames at all; stderr: {stderr}");
    assert_eq!(bytes.len() % frame_len, 0, "whole frames only");
    let frames = bytes.len() / frame_len;
    for (index, frame) in bytes.chunks(frame_len).enumerate() {
        assert!(frame.starts_with(&header), "frame {index} has a bad header");
    }
    // Timed by the clock, not by the screen: a still screen still fills
    // every 1/60 s. Startup (connect, first frame) eats a little of the
    // window, never adds to it.
    let most = (elapsed.as_secs_f64() * 60.0).ceil() as usize + 2;
    let least = ((elapsed.as_secs_f64() - 0.75) * 60.0) as usize;
    assert!(
        (least..=most).contains(&frames),
        "{frames} frames in {elapsed:?} (want {least}..={most}); stderr: {stderr}"
    );
    let summary = format!(
        "scoot record: wrote {frames} frames of {WIDTH}x{HEIGHT} at 60 fps: 1 fresh, {} repeated, 0 hitches",
        frames - 1
    );
    assert!(
        stderr.contains(&summary),
        "stderr: {stderr}\nwant: {summary}"
    );
}

#[test]
fn the_recorder_stops_cleanly_when_its_reader_goes() {
    let session = Session::start("reader-gone");
    let mut recorder = session
        .record(&[])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("scoot record runs");
    let mut stdout = recorder.stdout.take().expect("piped stdout");
    let mut first = vec![0; header().len()];
    stdout.read_exact(&mut first).expect("a first frame");
    assert_eq!(first, header());
    drop(stdout);
    let deadline = Instant::now() + PATIENCE;
    let status = loop {
        if let Some(status) = recorder.try_wait().expect("waitable") {
            break status;
        }
        assert!(
            Instant::now() < deadline,
            "the recorder kept running with no reader"
        );
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(
        status.success(),
        "a closed pipe is a clean stop: {status:?}"
    );
}

#[test]
fn a_stop_ends_the_recording_even_when_its_reader_has_stalled() {
    // A reader that stops draining (a wedged encoder) leaves the recorder
    // blocked in a write: a frame is three times the pipe's buffer. SIGINT
    // must still end it, after at most the grace for the frame in flight.
    let session = Session::start("reader-stalled");
    let mut recorder = session
        .record(&[])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("scoot record runs");
    let mut stdout = recorder.stdout.take().expect("piped stdout");
    let mut first = vec![0; header().len()];
    stdout.read_exact(&mut first).expect("a first frame");
    assert_eq!(first, header());
    // Stop reading; the pipe fills and the recorder blocks.
    std::thread::sleep(Duration::from_millis(500));
    interrupt(&recorder);
    let stopped = Instant::now();
    let status = loop {
        if let Some(status) = recorder.try_wait().expect("waitable") {
            break status;
        }
        if stopped.elapsed() > Duration::from_secs(5) {
            recorder.kill().ok();
            recorder.wait().ok();
            panic!("the recorder ignored SIGINT with its reader stalled");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    // Everything the recorder wrote is still in the pipe: the summary counts
    // the whole frames among it, not the slots that were due.
    let mut rest = Vec::new();
    stdout
        .read_to_end(&mut rest)
        .expect("the rest of the stream");
    let frame_len = header().len() + WIDTH * HEIGHT * 3;
    let whole = (first.len() + rest.len()) / frame_len;
    let mut stderr = String::new();
    recorder
        .stderr
        .take()
        .expect("piped stderr")
        .read_to_string(&mut stderr)
        .expect("readable stderr");
    assert!(
        status.success(),
        "a stop is a clean stop: {status:?}, {stderr}"
    );
    assert!(
        stderr.contains(&format!("scoot record: wrote {whole} frames of")),
        "want {whole} whole frames ({} bytes reached the reader); stderr: {stderr}",
        first.len() + rest.len()
    );
}

#[test]
fn a_compositor_that_goes_away_is_reported_once_after_the_summary() {
    let mut session = Session::start("compositor-gone");
    let mut recorder = session
        .record(&[])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("scoot record runs");
    let mut stdout = recorder.stdout.take().expect("piped stdout");
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout.read_to_end(&mut bytes).ok();
    });
    std::thread::sleep(Duration::from_millis(500));
    session.child.kill().expect("the compositor killed");
    session.child.wait().ok();
    let deadline = Instant::now() + PATIENCE;
    let status = loop {
        if let Some(status) = recorder.try_wait().expect("waitable") {
            break status;
        }
        assert!(
            Instant::now() < deadline,
            "the recorder outlived its compositor"
        );
        std::thread::sleep(Duration::from_millis(20));
    };
    reader.join().expect("the reader thread");
    let mut stderr = String::new();
    recorder
        .stderr
        .take()
        .expect("piped stderr")
        .read_to_string(&mut stderr)
        .expect("readable stderr");
    assert_eq!(status.code(), Some(1), "stderr: {stderr}");
    let lines: Vec<&str> = stderr.lines().collect();
    assert_eq!(
        lines.len(),
        2,
        "the summary, then the error, once: {stderr}"
    );
    assert!(lines[0].starts_with("scoot record: wrote"), "{stderr}");
    assert!(lines[1].contains("the compositor went away"), "{stderr}");
}

#[test]
fn an_unknown_output_is_refused_naming_the_ones_there_are() {
    let session = Session::start("unknown-output");
    let output = session
        .record(&["--output", "nope"])
        .stdout(Stdio::null())
        .output()
        .expect("scoot record runs");
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("no output named 'nope' (outputs: headless)"),
        "stderr: {stderr}"
    );
}

#[test]
fn with_no_compositor_to_record_it_fails_saying_so() {
    let dir = std::env::temp_dir().join(format!("scoot-record-none-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a scratch dir");
    let output = Command::new(scoot())
        .arg("record")
        .env("XDG_RUNTIME_DIR", &dir)
        .env("WAYLAND_DISPLAY", "wayland-not-there")
        .stdout(Stdio::null())
        .output()
        .expect("scoot record runs");
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("could not connect to the Wayland display"),
        "stderr: {stderr}"
    );
}
