//! `scootgreet login`, the real binary, against the fake greetd
//! (`support/fake_greetd.rs`), which models greetd 0.10.3's retained
//! session state. The same flows ran against a real greetd 0.10.3 for the
//! PR that added this; the fake's semantics were checked against it.

#[allow(dead_code)] // The login screen's tests use the rest.
mod support;

use std::io::Write as _;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use support::fake_greetd::{AUTH_ERR, FakeGreetd, Pam, WORKER_GONE, read_frame, write_frame};

const BIN: &str = env!("CARGO_BIN_EXE_scootgreet");

/// A data dir holding `wayland-sessions/test.desktop`.
fn sessions() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir_all(dir.path().join("wayland-sessions")).expect("mkdir");
    std::fs::write(
        dir.path().join("wayland-sessions/test.desktop"),
        "[Desktop Entry]\nName=test\nExec=/run/test-session --flag\nDesktopNames=test\n",
    )
    .expect("write");
    dir
}

fn command(greetd: &FakeGreetd, data: &Path, user: &str) -> Command {
    let mut command = Command::new(BIN);
    command
        .args(["login", "--user", user, "--session", "test"])
        .env("GREETD_SOCK", greetd.path())
        .env("XDG_DATA_DIRS", data)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

fn login(greetd: &FakeGreetd, data: &Path, user: &str, answers: &[u8]) -> Output {
    let mut child = command(greetd, data, user).spawn().expect("spawns");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(answers)
        .expect("answers written");
    child.wait_with_output().expect("exits")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn a_password_login_schedules_the_session() {
    let greetd = FakeGreetd::start(&[("alice", vec![Pam::Secret("Password: ", "hunter2")])]);
    let data = sessions();
    let output = login(&greetd, data.path(), "alice", b"hunter2\n");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        greetd.request_types(),
        [
            "cancel_session",
            "create_session",
            "post_auth_message_response",
            "start_session"
        ]
    );
    let scheduled = greetd.scheduled().expect("scheduled");
    assert_eq!(scheduled.user, "alice");
    assert_eq!(scheduled.cmd, ["/run/test-session --flag"]);
    assert_eq!(
        scheduled.env,
        [
            "XDG_SESSION_TYPE=wayland",
            "XDG_SESSION_DESKTOP=test",
            "XDG_CURRENT_DESKTOP=test"
        ]
    );
    assert!(!stderr(&output).contains("hunter2"));
    assert!(output.stdout.is_empty(), "nothing on stdout");
}

#[test]
fn a_password_with_every_hard_character_arrives_intact() {
    const HARD: &str = "p\"ä\\s\ts 密 🔑 \u{1}\u{7f}";
    let greetd = FakeGreetd::start(&[("alice", vec![Pam::Secret("Password: ", HARD)])]);
    let data = sessions();
    let output = login(
        &greetd,
        data.path(),
        "alice",
        format!("{HARD}\n").as_bytes(),
    );
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(greetd.scheduled().is_some());
}

#[test]
fn a_wrong_answer_then_the_right_one_in_the_same_run() {
    let greetd = FakeGreetd::start(&[("alice", vec![Pam::Secret("Password: ", "right")])]);
    let data = sessions();
    let started = Instant::now();
    let output = login(&greetd, data.path(), "alice", b"wrong\nright\n");
    let took = started.elapsed();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        greetd.request_types(),
        [
            "cancel_session",
            "create_session",
            "post_auth_message_response",
            "cancel_session",
            "cancel_session",
            "create_session",
            "post_auth_message_response",
            "start_session",
        ]
    );
    let requests = greetd.requests();
    assert_eq!(requests[2]["response"], "wrong");
    // The cancel after the refusal met greetd's dead worker and was
    // answered with an error; the run went on, as it must.
    assert_eq!(greetd.responses()[3]["description"], WORKER_GONE);
    assert_eq!(requests[6]["response"], "right");
    assert!(took >= Duration::from_secs(1), "the retry waited: {took:?}");
    let err = stderr(&output);
    assert!(err.contains("login incorrect; waiting 1 s"), "{err}");
    assert!(!err.contains(AUTH_ERR), "never PAM's return code: {err}");
    assert!(!err.contains("wrong\n") && !err.contains("right"), "{err}");
}

#[test]
fn a_nonblocking_stdin_waits_for_a_late_answer() {
    // An event-loop parent leaves the pipe it hands over `O_NONBLOCK`; the
    // answer arrives a second after the attempt was opened. A read giving up
    // at `EAGAIN` would abandon that attempt, a PAM failure.
    use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};
    let greetd = FakeGreetd::start(&[("alice", vec![Pam::Secret("Password: ", "right")])]);
    let data = sessions();
    let (reader, mut writer) = std::io::pipe().expect("pipe");
    let flags = fcntl_getfl(&reader).expect("getfl");
    fcntl_setfl(&reader, flags | OFlags::NONBLOCK).expect("setfl");
    let child = command(&greetd, data.path(), "alice")
        .stdin(Stdio::from(OwnedFd::from(reader)))
        .spawn()
        .expect("spawns");
    std::thread::sleep(Duration::from_secs(1));
    writer.write_all(b"right\n").expect("answer written");
    drop(writer);
    let output = child.wait_with_output().expect("exits");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(
        greetd.request_types(),
        [
            "cancel_session",
            "create_session",
            "post_auth_message_response",
            "start_session"
        ]
    );
    assert_eq!(greetd.creates(), 1, "one attempt, not abandoned");
}

#[test]
fn an_otp_second_prompt_after_an_info_message() {
    let greetd = FakeGreetd::start(&[(
        "alice",
        vec![
            Pam::Secret("Password: ", "pw"),
            Pam::Info("Enter the code from your app"),
            Pam::Error("Clock skew detected"),
            Pam::Visible("Verification code: ", "123456"),
        ],
    )]);
    let data = sessions();
    let output = login(&greetd, data.path(), "alice", b"pw\n123456\n");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let requests = greetd.requests();
    assert_eq!(
        requests[3]["response"],
        serde_json::Value::Null,
        "info acked"
    );
    assert_eq!(
        requests[4]["response"],
        serde_json::Value::Null,
        "error acked"
    );
    assert_eq!(requests[5]["response"], "123456");
    let err = stderr(&output);
    assert!(err.contains("info: Enter the code from your app"), "{err}");
    assert!(err.contains("error: Clock skew detected"), "{err}");
    assert!(err.contains("visible prompt: Verification code:"), "{err}");
    assert!(
        !err.contains("123456"),
        "a visible answer is not logged: {err}"
    );
}

#[test]
fn refused_with_no_answers_left_exits_1_and_leaves_nothing_configured() {
    let greetd = FakeGreetd::start(&[("alice", vec![Pam::Secret("Password: ", "right")])]);
    let data = sessions();
    let output = login(&greetd, data.path(), "alice", b"wrong\n");
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert_eq!(greetd.scheduled(), None);
    assert!(!greetd.configuring(), "the last request cancelled it");
    assert_eq!(
        greetd.request_types().last().map(String::as_str),
        Some("cancel_session")
    );
}

#[test]
fn an_unknown_user_is_refused_like_a_wrong_password() {
    let greetd = FakeGreetd::start(&[]);
    let data = sessions();
    let output = login(&greetd, data.path(), "nobody-here", b"guess\n");
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert_eq!(greetd.scheduled(), None);
}

/// The crash case: the greeter dies with a prompt pending. greetd keeps
/// the configuring session (no cancel on EOF) and starts nothing; the next
/// login works only because it cancels first.
#[test]
fn killed_mid_conversation_no_session_starts_and_the_next_login_works() {
    let greetd = FakeGreetd::start(&[("alice", vec![Pam::Secret("Password: ", "pw")])]);
    let data = sessions();
    let mut child: Child = command(&greetd, data.path(), "alice")
        .spawn()
        .expect("spawns");
    // Hold stdin open with no answer: the client blocks on the prompt.
    greetd.wait_for("create_session", |g| {
        g.request_types().iter().any(|t| t == "create_session")
    });
    // Killed only once it has read the prompt off the socket. Killed with
    // the prompt still unread there, its socket closes with data pending,
    // so greetd's read fails with a reset instead of an EOF, and greetd
    // 0.10.3 cancels on a failed read (as the fake does): another case.
    // Read on a thread, so a changed wording fails in 30 s instead of
    // blocking the run; the reader comes back so the pipe stays open (a
    // closed one would fail the greeter's next write to stderr).
    let mut said = std::io::BufReader::new(child.stderr.take().expect("stderr"));
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut lines = String::new();
        let prompted = loop {
            if lines.contains("secret prompt: Password:") {
                break true;
            }
            match std::io::BufRead::read_line(&mut said, &mut lines) {
                Ok(0) | Err(_) => break false,
                Ok(_) => {}
            }
        };
        let _ = tx.send((prompted, lines, said));
    });
    let _said = match rx.recv_timeout(std::time::Duration::from_secs(30)) {
        Ok((true, _, said)) => said,
        Ok((false, lines, _)) => panic!("the greeter ended before the prompt: {lines}"),
        Err(_) => panic!(
            "the greeter never logged \"secret prompt: Password:\" in 30 s: \
             has its wording changed?"
        ),
    };
    child.kill().expect("SIGKILL");
    let status = child.wait().expect("reaped");
    assert_eq!(status.code(), None, "killed by a signal");
    drop(child.stdin.take());

    assert_eq!(greetd.scheduled(), None, "no session from a dead greeter");
    assert!(
        greetd.configuring(),
        "greetd 0.10.3 keeps the session at EOF"
    );

    // A client that does not cancel first is stranded, as on the real one.
    let mut raw = std::os::unix::net::UnixStream::connect(greetd.path()).expect("connects");
    write_frame(
        &mut raw,
        &serde_json::json!({"type": "create_session", "username": "alice"}),
    )
    .expect("sends");
    let reply = read_frame(&mut raw).expect("reads").expect("a frame");
    assert_eq!(
        reply["description"],
        "a session is already being configured"
    );
    drop(raw);

    let output = login(&greetd, data.path(), "alice", b"pw\n");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(greetd.scheduled().map(|s| s.user).as_deref(), Some("alice"));
}

#[test]
fn no_answer_appears_in_proc_cmdline() {
    let greetd = FakeGreetd::start(&[(
        "alice",
        vec![
            Pam::Secret("Password: ", "s3cret-pw"),
            Pam::Visible("OTP: ", "424242"),
        ],
    )]);
    let data = sessions();
    let mut child = command(&greetd, data.path(), "alice")
        .spawn()
        .expect("spawns");
    let mut stdin = child.stdin.take().expect("stdin");
    stdin.write_all(b"s3cret-pw\n").expect("first answer");
    // The client now waits for the second answer, holding the first.
    greetd.wait_for("the OTP prompt", |g| {
        g.request_types()
            .iter()
            .filter(|t| *t == "post_auth_message_response")
            .count()
            == 1
    });
    let cmdline = std::fs::read(format!("/proc/{}/cmdline", child.id())).expect("cmdline");
    let environ = std::fs::read(format!("/proc/{}/environ", child.id()));
    stdin.write_all(b"424242\n").expect("second answer");
    drop(stdin);
    let output = child.wait_with_output().expect("exits");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));

    let argv: Vec<&[u8]> = cmdline.split(|&b| b == 0).collect();
    assert!(
        argv.contains(&&b"login"[..]),
        "read the real argv: {argv:?}"
    );
    for answer in [&b"s3cret-pw"[..], b"424242"] {
        assert!(
            !cmdline.windows(answer.len()).any(|w| w == answer),
            "an answer in argv"
        );
        // The process is non-dumpable, so its environ is root's to read;
        // if it was readable, it holds no answer either.
        if let Ok(environ) = &environ {
            assert!(!environ.windows(answer.len()).any(|w| w == answer));
        }
    }
}

#[test]
fn a_process_holding_an_answer_has_a_core_size_limit_of_zero() {
    let greetd = FakeGreetd::start(&[(
        "alice",
        vec![
            Pam::Secret("Password: ", "s3cret-pw"),
            Pam::Visible("OTP: ", "424242"),
        ],
    )]);
    let data = sessions();
    let mut child = command(&greetd, data.path(), "alice")
        .spawn()
        .expect("spawns");
    let mut stdin = child.stdin.take().expect("stdin");
    stdin.write_all(b"s3cret-pw\n").expect("first answer");
    greetd.wait_for("the OTP prompt", |g| {
        g.request_types()
            .iter()
            .filter(|t| *t == "post_auth_message_response")
            .count()
            == 1
    });
    // `limits` is world-readable even for a non-dumpable process.
    let limits = std::fs::read_to_string(format!("/proc/{}/limits", child.id())).expect("limits");
    stdin.write_all(b"424242\n").expect("second answer");
    drop(stdin);
    let output = child.wait_with_output().expect("exits");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));

    let core = limits
        .lines()
        .find(|l| l.starts_with("Max core file size"))
        .expect("a core line");
    let values: Vec<&str> = core["Max core file size".len()..]
        .split_whitespace()
        .collect();
    assert_eq!(values.get(..2), Some(&["0", "0"][..]), "{core}");
}

#[test]
fn a_stale_session_from_a_dead_greeter_is_cancelled_first() {
    let greetd = FakeGreetd::start(&[("alice", vec![Pam::Secret("Password: ", "pw")])]);
    let data = sessions();
    // A previous greeter created a session and vanished.
    let mut raw = std::os::unix::net::UnixStream::connect(greetd.path()).expect("connects");
    write_frame(
        &mut raw,
        &serde_json::json!({"type": "create_session", "username": "alice"}),
    )
    .expect("sends");
    read_frame(&mut raw).expect("reads");
    drop(raw);
    greetd.wait_for("the stale session", FakeGreetd::configuring);

    let output = login(&greetd, data.path(), "alice", b"pw\n");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
}

/// greetd cancels a session whose reply it could not write (its client
/// handler's `write_to` error, `server.rs:92` and `:288-289`), so the
/// fake does too: a greeter gone before the reply leaves nothing
/// configured.
#[test]
fn a_greeter_gone_before_the_reply_leaves_no_session() {
    let greetd = FakeGreetd::start(&[(
        "alice",
        vec![
            Pam::Pause(Duration::from_millis(300)),
            Pam::Secret("Password: ", "pw"),
        ],
    )]);
    let mut raw = std::os::unix::net::UnixStream::connect(greetd.path()).expect("connects");
    write_frame(
        &mut raw,
        &serde_json::json!({"type": "create_session", "username": "alice"}),
    )
    .expect("sends");
    greetd.wait_for("create_session", |g| g.creates() == 1);
    drop(raw);
    greetd.wait_for("the session cancelled", |g| !g.configuring());
}

/// greetd's codec reads EOF inside a frame's 4-byte header as EOF
/// (`greetd_ipc/src/codec/tokio.rs:44-49`), so it returns without
/// cancelling, as at EOF between frames: the session stays configured.
#[test]
fn a_greeter_gone_mid_header_keeps_the_session_as_greetd_does() {
    let greetd = FakeGreetd::start(&[("alice", vec![Pam::Secret("Password: ", "pw")])]);
    let mut raw = std::os::unix::net::UnixStream::connect(greetd.path()).expect("connects");
    write_frame(
        &mut raw,
        &serde_json::json!({"type": "create_session", "username": "alice"}),
    )
    .expect("sends");
    read_frame(&mut raw).expect("reads");
    std::io::Write::write_all(&mut raw, &[1, 0]).expect("half a header");
    drop(raw);
    // Nothing should happen, so this waits a fixed while: a cancel would
    // come within milliseconds of the EOF.
    std::thread::sleep(Duration::from_millis(500));
    assert!(greetd.configuring(), "greetd keeps the session at EOF");
}

#[test]
fn an_oversized_frame_ends_the_run_and_a_new_connection_cancels() {
    let greetd = FakeGreetd::start_hostile(
        &[("alice", vec![Pam::Secret("Password: ", "pw")])],
        "create_session",
    );
    let data = sessions();
    let output = login(&greetd, data.path(), "alice", b"pw\n");
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("over the 65536-byte limit"),
        "{}",
        stderr(&output)
    );
    assert_eq!(greetd.connections(), 2, "the clean-up reconnects");
    assert_eq!(
        greetd.request_types(),
        ["cancel_session", "create_session", "cancel_session"]
    );
    assert!(!greetd.configuring(), "nothing left configured");
    assert_eq!(greetd.scheduled(), None);
}

#[test]
fn answers_come_from_a_numbered_descriptor_too() {
    let greetd = FakeGreetd::start(&[("alice", vec![Pam::Secret("Password: ", "fd-pw")])]);
    let data = sessions();
    let answers = data.path().join("answers");
    std::fs::write(&answers, "fd-pw\n").expect("write");
    let output = Command::new("/bin/sh")
        .arg("-c")
        .arg(format!(
            "exec \"$0\" login --user alice --session test --answers-fd 3 3<'{}'",
            answers.display()
        ))
        .arg(BIN)
        .env("GREETD_SOCK", greetd.path())
        .env("XDG_DATA_DIRS", data.path())
        .stdin(Stdio::null())
        .output()
        .expect("runs");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(greetd.scheduled().is_some());
}

#[test]
fn setup_errors_exit_2_before_greetd_is_touched() {
    let greetd = FakeGreetd::start(&[]);
    let data = sessions();

    let output = Command::new(BIN)
        .args(["login", "--user", "alice", "--session", "test"])
        .env_remove("GREETD_SOCK")
        .env("XDG_DATA_DIRS", data.path())
        .stdin(Stdio::null())
        .output()
        .expect("runs");
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("GREETD_SOCK is not set"));

    // An empty input (a file, so the check is not a race with a writer):
    // exit 2, and greetd is never asked to open an attempt.
    let output = via_sh(
        &greetd,
        data.path(),
        ": >\"$TMPDIR/empty\"",
        "< \"$TMPDIR/empty\"",
    )
    .env("TMPDIR", data.path())
    .stdin(Stdio::null())
    .output()
    .expect("runs");
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert_eq!(greetd.creates(), 0);

    let output = Command::new(BIN)
        .args(["login", "--user", "alice", "--session", "nope"])
        .env("GREETD_SOCK", greetd.path())
        .env("XDG_DATA_DIRS", data.path())
        .stdin(Stdio::null())
        .output()
        .expect("runs");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("no such session"),
        "{}",
        stderr(&output)
    );

    let output = Command::new(BIN)
        .args(["login", "--user", "alice", "--password", "hunter2"])
        .output()
        .expect("runs");
    assert_eq!(output.status.code(), Some(2));
    assert!(!stderr(&output).contains("hunter2"));

    // The empty-input run connected (and left at once); the fake counts
    // that on its own thread, which may not have run yet.
    greetd.wait_for("the empty-input run's connection", |g| g.connections() == 1);
    let before = greetd.connections();
    let output = Command::new(BIN)
        .args([
            "login",
            "--user",
            "alice",
            "--session",
            "test",
            "--answers-fd",
            "9",
        ])
        .env("GREETD_SOCK", greetd.path())
        .env("XDG_DATA_DIRS", data.path())
        .output()
        .expect("runs");
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("--answers-fd 9"),
        "{}",
        stderr(&output)
    );
    assert_eq!(greetd.connections(), before, "never connected");
}

#[test]
fn help_and_version() {
    let output = Command::new(BIN).arg("--help").output().expect("runs");
    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).contains("scootgreet login --user USER"));
    let output = Command::new(BIN).arg("--version").output().expect("runs");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!("scootgreet {}\n", env!("CARGO_PKG_VERSION"))
    );
}

/// `path` opened `O_PATH`: a descriptor that names the file and cannot
/// read it.
fn o_path(path: &Path) -> OwnedFd {
    rustix::fs::open(
        path,
        rustix::fs::OFlags::PATH | rustix::fs::OFlags::CLOEXEC,
        rustix::fs::Mode::empty(),
    )
    .expect("an O_PATH open")
}

/// `scootgreet login` run through `sh`, so a test can hand it a numbered
/// descriptor with a redirection: `setup` runs first, then `exec`s it.
fn via_sh(greetd: &FakeGreetd, data: &Path, setup: &str, extra: &str) -> Command {
    let mut command = Command::new("/bin/sh");
    command
        .arg("-c")
        .arg(format!(
            "{setup}; exec \"$0\" login --user alice --session test {extra}"
        ))
        .arg(BIN)
        .env("GREETD_SOCK", greetd.path())
        .env("XDG_DATA_DIRS", data)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

#[test]
fn pam_refusing_without_a_prompt_ends_the_run() {
    // `auth requisite pam_deny.so`: a refusal with no prompt must end the
    // run, not loop.
    let greetd = FakeGreetd::start(&[("alice", vec![Pam::Deny])]);
    let data = sessions();
    let started = Instant::now();
    let output = login(&greetd, data.path(), "alice", b"a\nb\nc\n");
    let took = started.elapsed();
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert_eq!(greetd.creates(), 1);
    assert!(
        took >= Duration::from_secs(1),
        "the uniform wait first: {took:?}"
    );
    let err = stderr(&output);
    assert!(err.ends_with("scootgreet: login incorrect; waiting 1 s\nscootgreet: login failed; no further attempt\n"), "{err}");
    assert!(!greetd.configuring());
}

#[test]
fn the_attempt_cap_is_reached_with_answers_left() {
    let greetd = FakeGreetd::start(&[("alice", vec![Pam::Secret("Password: ", "right")])]);
    let data = sessions();
    let mut child = command(&greetd, data.path(), "alice");
    child.args(["--max-attempts", "2"]);
    let mut child = child.spawn().expect("spawns");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(b"w1\nw2\nright\n")
        .expect("answers");
    let output = child.wait_with_output().expect("exits");
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert_eq!(
        greetd.creates(),
        2,
        "the cap, though the right answer was next"
    );
    assert_eq!(greetd.scheduled(), None);
}

#[test]
fn attempts_equal_the_attempts_that_had_answers() {
    // Three wrong answers in a closed pipe, cap 5: three attempts, never a
    // fourth that PAM would count as one more failure.
    let greetd = FakeGreetd::start(&[("alice", vec![Pam::Secret("Password: ", "right")])]);
    let data = sessions();
    let mut command = command(&greetd, data.path(), "alice");
    command.args(["--max-attempts", "5"]);
    let mut child = command.spawn().expect("spawns");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(b"w1\nw2\nw3\n")
        .expect("answers");
    let output = child.wait_with_output().expect("exits");
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert_eq!(greetd.creates(), 3);
}

#[test]
fn answers_fd_takes_a_socket() {
    let greetd = FakeGreetd::start(&[("alice", vec![Pam::Secret("Password: ", "sock-pw")])]);
    let data = sessions();
    let (mut ours, theirs) = UnixStream::pair().expect("socketpair");
    ours.write_all(b"sock-pw\n").expect("writes");
    ours.shutdown(std::net::Shutdown::Write).expect("shutdown");
    let output = via_sh(
        &greetd,
        data.path(),
        "exec 3<&0 0</dev/null",
        "--answers-fd 3",
    )
    .stdin(Stdio::from(OwnedFd::from(theirs)))
    .output()
    .expect("runs");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(greetd.scheduled().is_some());
}

#[test]
fn answers_fd_takes_a_pipe() {
    let greetd = FakeGreetd::start(&[("alice", vec![Pam::Secret("Password: ", "pipe-pw")])]);
    let data = sessions();
    let (reader, mut writer) = std::io::pipe().expect("pipe");
    writer.write_all(b"pipe-pw\n").expect("writes");
    drop(writer);
    let output = via_sh(
        &greetd,
        data.path(),
        "exec 3<&0 0</dev/null",
        "--answers-fd 3",
    )
    .stdin(Stdio::from(OwnedFd::from(reader)))
    .output()
    .expect("runs");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
}

#[test]
fn answers_fd_resumes_a_file_at_its_offset() {
    let greetd = FakeGreetd::start(&[("alice", vec![Pam::Secret("Password: ", "second")])]);
    let data = sessions();
    let file = data.path().join("answers");
    std::fs::write(&file, "first-line-already-read\nsecond\n").expect("write");
    // The parent reads line 1 from descriptor 3, then hands it over.
    let setup = format!("exec 3<'{}'; read -r skipped <&3", file.display());
    let output = via_sh(&greetd, data.path(), &setup, "--answers-fd 3")
        .stdin(Stdio::null())
        .output()
        .expect("runs");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(greetd.requests()[2]["response"], "second");
}

#[test]
fn answers_fd_reads_a_file_the_greeter_could_not_open() {
    // A privileged parent opens a root-only 0600 file and hands the
    // descriptor to an unprivileged scootgreet: the safest handoff, and
    // the one a reopen of /proc/self/fd/N refuses with EACCES.
    let root = std::fs::read_to_string("/proc/self/status").is_ok_and(|s| {
        s.lines()
            .any(|l| l.starts_with("Uid:") && l.split_whitespace().nth(1) == Some("0"))
    });
    let setpriv = Path::new("/usr/bin/setpriv").exists() || Path::new("/bin/setpriv").exists();
    if !root || !setpriv {
        eprintln!("skipped: needs root and setpriv to run scootgreet as another uid");
        return;
    }
    use std::os::unix::fs::PermissionsExt as _;
    let greetd = FakeGreetd::start(&[("alice", vec![Pam::Secret("Password: ", "root-only")])]);
    let data = sessions();
    let open = |p: &Path, mode| {
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).expect("chmod")
    };
    open(data.path(), 0o755);
    open(greetd.path().parent().expect("dir"), 0o755);
    open(greetd.path(), 0o777);
    let secret_dir = tempfile::tempdir().expect("tempdir");
    let file = secret_dir.path().join("answers");
    std::fs::write(&file, "root-only\n").expect("write");
    open(&file, 0o600);
    let drop_to = "setpriv --reuid=65534 --regid=65534 --clear-groups";
    // The premise: as uid 65534 the file cannot be opened by path.
    let premise = Command::new("/bin/sh")
        .arg("-c")
        .arg(format!("{drop_to} cat '{}'", file.display()))
        .output()
        .expect("runs");
    assert!(
        !premise.status.success(),
        "the file must be unreadable as 65534"
    );
    let output = Command::new("/bin/sh")
        .arg("-c")
        .arg(format!(
            "exec 3<'{}'; exec {drop_to} \"$0\" login --user alice --session test --answers-fd 3",
            file.display()
        ))
        .arg(BIN)
        .env("GREETD_SOCK", greetd.path())
        .env("XDG_DATA_DIRS", data.path())
        .stdin(Stdio::null())
        .output()
        .expect("runs");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(greetd.scheduled().is_some());
}

#[test]
fn a_nul_in_an_answer_exits_2_and_never_sends_it() {
    let greetd = FakeGreetd::start(&[("alice", vec![Pam::Secret("Password: ", "pw")])]);
    let data = sessions();
    let file = data.path().join("answers");
    std::fs::write(&file, b"pw\0junk\n").expect("write");
    let output = via_sh(
        &greetd,
        data.path(),
        ":",
        &format!("< '{}'", file.display()),
    )
    .stdin(Stdio::null())
    .output()
    .expect("runs");
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(stderr(&output).contains("answer line 1 contains a NUL byte"));
    assert_eq!(greetd.creates(), 0, "found before any attempt was opened");
}

#[test]
fn no_attempt_is_opened_without_a_usable_answer_source() {
    let greetd = FakeGreetd::start(&[("alice", vec![Pam::Secret("Password: ", "pw")])]);
    let data = sessions();
    let d = data.path().display().to_string();
    std::fs::write(data.path().join("empty"), b"").expect("write");
    std::fs::write(data.path().join("one"), b"only-line\n").expect("write");
    let cases: [(&str, String, String); 4] = [
        (
            "an empty file",
            ":".into(),
            format!("--answers-fd 3 3<'{d}/empty'"),
        ),
        (
            "a file already at its end",
            format!("exec 3<'{d}/one'; cat <&3 >/dev/null"),
            "--answers-fd 3".into(),
        ),
        ("a directory", ":".into(), format!("--answers-fd 3 3<'{d}'")),
        ("an empty stdin file", ":".into(), format!("< '{d}/empty'")),
    ];
    for (name, setup, extra) in cases {
        let output = via_sh(&greetd, data.path(), &setup, &extra)
            .stdin(Stdio::null())
            .output()
            .expect("runs");
        assert_eq!(output.status.code(), Some(2), "{name}: {}", stderr(&output));
        assert_eq!(greetd.creates(), 0, "{name}: no create_session");
    }

    // Stdin on /dev/null: what greetd hands a greeter under `vt = "none"`.
    let output = command(&greetd, data.path(), "alice")
        .stdin(Stdio::null())
        .output()
        .expect("runs");
    assert_eq!(
        output.status.code(),
        Some(2),
        "/dev/null: {}",
        stderr(&output)
    );
    assert_eq!(greetd.creates(), 0, "/dev/null: no create_session");
    let output = via_sh(&greetd, data.path(), ":", "--answers-fd 3 3</dev/null")
        .stdin(Stdio::null())
        .output()
        .expect("runs");
    assert_eq!(
        output.status.code(),
        Some(2),
        "fd /dev/null: {}",
        stderr(&output)
    );
    assert_eq!(greetd.creates(), 0, "fd /dev/null: no create_session");

    // The same refusal on stdin: a directory.
    let output = via_sh(&greetd, data.path(), ":", &format!("< '{d}'"))
        .stdin(Stdio::null())
        .output()
        .expect("runs");
    assert_eq!(
        output.status.code(),
        Some(2),
        "stdin a directory: {}",
        stderr(&output)
    );
    assert_eq!(greetd.creates(), 0, "stdin a directory: no create_session");

    // A write-only descriptor, on --answers-fd and on stdin. Appending, so
    // the file keeps its line: on an empty file the refusal could be the
    // empty source's, not the write-only one's.
    for (name, redirect) in [
        ("write-only fd", format!("--answers-fd 3 3>>'{d}/one'")),
        ("stdin write-only", format!("0>> '{d}/one'")),
    ] {
        let output = via_sh(&greetd, data.path(), ":", &redirect)
            .stdin(Stdio::null())
            .output()
            .expect("runs");
        assert_eq!(output.status.code(), Some(2), "{name}: {}", stderr(&output));
        assert!(
            stderr(&output).contains("open for writing only"),
            "{name}: {}",
            stderr(&output)
        );
        assert_eq!(greetd.creates(), 0, "{name}: no create_session");
    }

    let (reader, writer) = std::io::pipe().expect("pipe");
    drop(writer);
    let output = command(&greetd, data.path(), "alice")
        .stdin(Stdio::from(OwnedFd::from(reader)))
        .output()
        .expect("runs");
    assert_eq!(
        output.status.code(),
        Some(2),
        "closed pipe: {}",
        stderr(&output)
    );
    assert_eq!(greetd.creates(), 0, "closed pipe: no create_session");

    // An O_PATH descriptor, on a file that holds an answer: opened here (sh
    // cannot open one, but can duplicate one) and handed to sh as its stdin,
    // which moves it to fd 3.
    let output = via_sh(&greetd, data.path(), ":", "--answers-fd 3 3<&0 </dev/null")
        .stdin(Stdio::from(o_path(&data.path().join("one"))))
        .output()
        .expect("runs");
    assert_eq!(output.status.code(), Some(2), "O_PATH: {}", stderr(&output));
    assert!(stderr(&output).contains("O_PATH"), "{}", stderr(&output));
    assert_eq!(greetd.creates(), 0, "O_PATH: no create_session");

    // An O_PATH descriptor on stdin.
    let output = command(&greetd, data.path(), "alice")
        .stdin(Stdio::from(o_path(&data.path().join("one"))))
        .output()
        .expect("runs");
    assert_eq!(
        output.status.code(),
        Some(2),
        "stdin O_PATH: {}",
        stderr(&output)
    );
    assert!(
        stderr(&output).contains("stdin is an O_PATH"),
        "{}",
        stderr(&output)
    );
    assert_eq!(greetd.creates(), 0, "stdin O_PATH: no create_session");
}

#[test]
fn a_non_utf8_argument_is_a_usage_error_not_a_panic() {
    use std::os::unix::ffi::OsStrExt as _;
    let output = Command::new(BIN)
        .arg("login")
        .arg("--user")
        .arg(std::ffi::OsStr::from_bytes(b"al\xffice"))
        .output()
        .expect("runs");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("not valid UTF-8"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn answers_fd_refuses_the_standard_streams() {
    let greetd = FakeGreetd::start(&[]);
    let data = sessions();
    for fd in ["0", "1", "2"] {
        let output = Command::new(BIN)
            .args([
                "login",
                "--user",
                "alice",
                "--session",
                "test",
                "--answers-fd",
                fd,
            ])
            .env("GREETD_SOCK", greetd.path())
            .env("XDG_DATA_DIRS", data.path())
            .stdin(Stdio::null())
            .output()
            .expect("runs");
        assert_eq!(output.status.code(), Some(2), "{fd}");
        assert!(
            stderr(&output).contains("standard streams"),
            "{}",
            stderr(&output)
        );
    }
    assert_eq!(greetd.connections(), 0);
}

#[test]
fn one_wrong_answer_over_a_closed_socket_is_one_attempt() {
    // The socket's peer closes after the answer: poll reports IN|HUP, and
    // only the unread count shows nothing is left. No second attempt.
    for close in ["drop", "shutdown"] {
        let greetd = FakeGreetd::start(&[("alice", vec![Pam::Secret("Password: ", "right")])]);
        let data = sessions();
        let (mut ours, theirs) = UnixStream::pair().expect("socketpair");
        ours.write_all(b"wrong\n").expect("writes");
        let mut kept = None;
        if close == "drop" {
            drop(ours);
        } else {
            ours.shutdown(std::net::Shutdown::Write).expect("shutdown");
            kept = Some(ours);
        }
        let output = via_sh(
            &greetd,
            data.path(),
            "exec 3<&0 0</dev/null",
            "--answers-fd 3 --max-attempts 5",
        )
        .stdin(Stdio::from(OwnedFd::from(theirs)))
        .output()
        .expect("runs");
        drop(kept);
        assert_eq!(
            output.status.code(),
            Some(1),
            "{close}: {}",
            stderr(&output)
        );
        assert_eq!(greetd.creates(), 1, "{close}: exactly one PAM attempt");
    }
}

/// Starts a login that has its first answer and waits at the second prompt.
fn at_the_second_prompt(greetd: &FakeGreetd, data: &Path, shell: &str) -> Child {
    let mut child = Command::new("/bin/sh")
        .args(["-c", &format!("{shell} exec {BIN} \"$@\""), "sh"])
        .args(["login", "--user", "alice", "--session", "test"])
        .env("GREETD_SOCK", greetd.path())
        .env("XDG_DATA_DIRS", data)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawns");
    child
        .stdin
        .as_mut()
        .expect("stdin")
        .write_all(b"hunter2\n")
        .expect("writes");
    greetd.wait_for("the first answer", |greetd| {
        greetd
            .request_types()
            .iter()
            .any(|kind| kind == "post_auth_message_response")
    });
    child
}

fn two_prompts() -> FakeGreetd {
    FakeGreetd::start(&[(
        "alice",
        vec![
            Pam::Secret("Password: ", "hunter2"),
            Pam::Visible("Code: ", "123456"),
        ],
    )])
}

fn finish(mut child: Child) -> Output {
    let mut stdin = child.stdin.take().expect("stdin");
    stdin.write_all(b"123456\n").expect("writes");
    drop(stdin);
    child.wait_with_output().expect("exits")
}

#[test]
fn answers_are_kept_in_locked_memory() {
    let greetd = two_prompts();
    let data = sessions();
    let child = at_the_second_prompt(&greetd, data.path(), "");
    let status = std::fs::read_to_string(format!("/proc/{}/status", child.id())).expect("status");
    let locked: u64 = status
        .lines()
        .find_map(|line| line.strip_prefix("VmLck:"))
        .and_then(|rest| rest.trim().strip_suffix(" kB")?.parse().ok())
        .expect("VmLck");
    let output = finish(child);
    let err = stderr(&output);
    assert_eq!(output.status.code(), Some(0), "{err}");
    // Unless this machine has no locked memory to give, which is then said.
    if !err.contains("not fully protected") {
        // An answer's page and a frame's two.
        assert!(locked >= 12, "VmLck is {locked} kB");
    }
}

#[test]
fn without_locked_memory_the_login_goes_on_and_says_so_once() {
    let greetd = two_prompts();
    let data = sessions();
    let output = finish(at_the_second_prompt(&greetd, data.path(), "ulimit -l 0;"));
    let err = stderr(&output);
    assert_eq!(output.status.code(), Some(0), "{err}");
    // CAP_IPC_LOCK (root) is not bound by the limit.
    let said = err.matches("not fully protected in memory").count();
    let root = std::fs::read_to_string("/proc/self/status")
        .expect("status")
        .lines()
        .any(|line| line.starts_with("Uid:\t0\t"));
    assert!(said == 1 || (root && said == 0), "{err}");
    assert!(!err.contains("hunter2") && !err.contains("123456"), "{err}");
}
