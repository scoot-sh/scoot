use std::io::Cursor;

use super::*;
use crate::greetd::frame::HEADER;

/// greetd's side, canned: the responses it will give, in order, and every
/// frame it was sent.
struct Canned {
    input: Cursor<Vec<u8>>,
    output: Vec<u8>,
}

impl Read for Canned {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.input.read(buf)
    }
}

impl Write for Canned {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.output.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Time that moves only when the driver sleeps.
struct FakeClock {
    now: Instant,
    slept: Vec<Duration>,
}

impl Clock for FakeClock {
    fn now(&self) -> Instant {
        self.now
    }
    fn sleep_until(&mut self, at: Instant) {
        if at > self.now {
            self.slept.push(at - self.now);
            self.now = at;
        }
    }
}

const SUCCESS: &str = r#"{"type":"success"}"#;
const PASSWORD: &str =
    r#"{"type":"auth_message","auth_message_type":"secret","auth_message":"Password: "}"#;
const OTP: &str = r#"{"type":"auth_message","auth_message_type":"visible","auth_message":"OTP: "}"#;
const INFO: &str =
    r#"{"type":"auth_message","auth_message_type":"info","auth_message":"\u001b[31mhi\u0007"}"#;
const REFUSED: &str =
    r#"{"type":"error","error_type":"auth_error","description":"Authentication failure"}"#;

fn frames(bodies: &[&str]) -> Vec<u8> {
    let mut out = Vec::new();
    for body in bodies {
        out.extend_from_slice(&(body.len() as u32).to_ne_bytes());
        out.extend_from_slice(body.as_bytes());
    }
    out
}

fn sent(output: &[u8]) -> Vec<serde_json::Value> {
    let mut rest = output;
    let mut out = Vec::new();
    while !rest.is_empty() {
        let len = u32::from_ne_bytes(rest[..HEADER].try_into().expect("header")) as usize;
        out.push(serde_json::from_slice(&rest[HEADER..HEADER + len]).expect("JSON"));
        rest = &rest[HEADER + len..];
    }
    out
}

struct Run {
    result: Result<(), Failed>,
    sent: Vec<serde_json::Value>,
    stderr: String,
    slept: Vec<Duration>,
}

fn run_canned(responses: &[&str], answers: &[u8]) -> Run {
    let mut conversation = Conversation::new(Login {
        username: "alice".into(),
        cmd: vec!["/usr/bin/scoot-session".into()],
        env: vec!["XDG_SESSION_TYPE=wayland".into()],
    });
    let mut client = Client::new(Canned {
        input: Cursor::new(frames(responses)),
        output: Vec::new(),
    });
    let mut answers = Answers::new(answers);
    let mut clock = FakeClock {
        now: Instant::now(),
        slept: Vec::new(),
    };
    let mut stderr = Vec::new();
    let result = drive(
        &mut conversation,
        &mut client,
        &mut answers,
        &mut clock,
        &mut stderr,
    );
    let output = std::mem::take(&mut client_stream(&mut client).output);
    Run {
        result,
        sent: sent(&output),
        stderr: String::from_utf8(stderr).expect("utf-8"),
        slept: clock.slept,
    }
}

fn client_stream(client: &mut Client<Canned>) -> &mut Canned {
    client.stream_mut()
}

fn types(sent: &[serde_json::Value]) -> Vec<&str> {
    sent.iter()
        .map(|v| v["type"].as_str().expect("type"))
        .collect()
}

#[test]
fn a_password_login() {
    let run = run_canned(&[SUCCESS, PASSWORD, SUCCESS, SUCCESS], b"hunter2\n");
    assert_eq!(run.result, Ok(()));
    assert_eq!(
        types(&run.sent),
        [
            "cancel_session",
            "create_session",
            "post_auth_message_response",
            "start_session"
        ]
    );
    assert_eq!(run.sent[1]["username"], "alice");
    assert_eq!(run.sent[2]["response"], "hunter2");
    assert_eq!(run.sent[3]["cmd"][0], "/usr/bin/scoot-session");
    assert!(!run.stderr.contains("hunter2"), "{}", run.stderr);
    assert!(
        run.stderr.contains("secret prompt: Password:"),
        "{}",
        run.stderr
    );
}

#[test]
fn wrong_then_right_waits_the_retry_delay_on_the_injected_clock() {
    let run = run_canned(
        &[
            SUCCESS, PASSWORD, REFUSED, SUCCESS, // first attempt, then its cancel
            SUCCESS, PASSWORD, SUCCESS, SUCCESS, // cancel, create, answer, start
        ],
        b"wrong\nright\n",
    );
    assert_eq!(run.result, Ok(()));
    assert_eq!(
        types(&run.sent),
        [
            "cancel_session",
            "create_session",
            "post_auth_message_response",
            "cancel_session",
            "cancel_session",
            "create_session",
            "post_auth_message_response",
            "start_session"
        ]
    );
    assert_eq!(run.sent[2]["response"], "wrong");
    assert_eq!(run.sent[6]["response"], "right");
    assert_eq!(run.slept, [Duration::from_secs(1)]);
    assert!(
        run.stderr.contains("login incorrect; next attempt in 1 s"),
        "{}",
        run.stderr
    );
    assert!(
        !run.stderr.contains("Authentication failure"),
        "never PAM's text"
    );
    assert!(!run.stderr.contains("wrong\n") && !run.stderr.contains("right"));
}

#[test]
fn an_otp_second_prompt_and_an_info_message() {
    let run = run_canned(
        &[SUCCESS, PASSWORD, INFO, OTP, SUCCESS, SUCCESS],
        b"pw\n123456\n",
    );
    assert_eq!(run.result, Ok(()));
    assert_eq!(run.sent[2]["response"], "pw");
    assert_eq!(
        run.sent[3]["response"],
        serde_json::Value::Null,
        "the info ack"
    );
    assert_eq!(run.sent[4]["response"], "123456");
    // The info text reaches stderr without its escape sequences.
    assert!(run.stderr.contains("info: [31mhi"), "{}", run.stderr);
    assert!(!run.stderr.contains('\u{1b}') && !run.stderr.contains('\u{7}'));
    assert!(!run.stderr.contains("123456"));
}

#[test]
fn running_out_of_answers_cancels_and_fails() {
    let run = run_canned(&[SUCCESS, PASSWORD, SUCCESS], b"");
    assert_eq!(run.result, Err(Failed { cancelled: true }));
    assert_eq!(
        types(&run.sent),
        ["cancel_session", "create_session", "cancel_session"]
    );
    assert!(run.stderr.contains("no answer left"));
}

#[test]
fn refused_with_no_answers_left_fails_cancelled_and_never_starts() {
    let run = run_canned(
        &[
            SUCCESS, PASSWORD, REFUSED, SUCCESS, SUCCESS, PASSWORD, SUCCESS,
        ],
        b"wrong\n",
    );
    assert_eq!(run.result, Err(Failed { cancelled: true }));
    assert!(!types(&run.sent).contains(&"start_session"));
    assert_eq!(types(&run.sent).last(), Some(&"cancel_session"));
}

#[test]
fn a_broken_connection_asks_for_cleanup() {
    // greetd hangs up after the create.
    let run = run_canned(&[SUCCESS], b"pw\n");
    assert_eq!(run.result, Err(Failed { cancelled: false }));
    assert!(run.stderr.contains("closed the connection"));
}

#[test]
fn an_unreadable_answer_cancels_without_echoing_it() {
    let run = run_canned(&[SUCCESS, PASSWORD, SUCCESS], b"s3cret\xff\n");
    assert_eq!(run.result, Err(Failed { cancelled: true }));
    assert!(!run.stderr.contains("s3cret"));
    assert!(run.stderr.contains("not valid UTF-8"));
}

#[test]
fn clean_drops_controls_and_bounds_length() {
    assert_eq!(clean("  a\u{1b}[0mb\n ").to_string(), "a[0mb");
    let long = "é".repeat(MAX_MESSAGE);
    let shown = clean(&long).to_string();
    assert!(shown.len() <= MAX_MESSAGE + "…".len());
    assert!(shown.ends_with('…'));
}
