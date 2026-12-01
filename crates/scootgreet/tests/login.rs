//! `scootgreet login`, the real binary, against the fake greetd
//! (`support/fake_greetd.rs`), which models greetd 0.10.3's retained
//! session state. The same flows ran against a real greetd 0.10.3 for the
//! PR that added this; the fake's semantics were checked against it.

mod support;

use std::io::Write as _;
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
    assert!(
        err.contains("login incorrect; next attempt in 1 s"),
        "{err}"
    );
    assert!(!err.contains(AUTH_ERR), "never PAM's return code: {err}");
    assert!(!err.contains("wrong\n") && !err.contains("right"), "{err}");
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

    let output = login(&greetd, data.path(), "alice", b"");
    assert_eq!(
        output.status.code(),
        Some(1),
        "an empty input is a failed login"
    );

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
