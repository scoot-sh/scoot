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
    run_capped(responses, answers, 3)
}

fn run_capped(responses: &[&str], answers: &[u8], max_attempts: u32) -> Run {
    run_with(responses, answers, max_attempts)
}

/// Answers from a source that cannot tell ahead whether it has data (a
/// pipe whose writer is still open): no prefetch, the reads decide.
struct Blind<'a>(&'a [u8]);

impl Read for Blind<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf)
    }
}

impl crate::answers::Source for Blind<'_> {
    fn drained(&self) -> bool {
        false
    }
    fn has_data(&self) -> bool {
        false
    }
    fn wait_readable(&self) -> io::Result<()> {
        Ok(())
    }
}

fn run_with<R: crate::answers::Source>(responses: &[&str], answers: R, max_attempts: u32) -> Run {
    let mut conversation = Conversation::new(
        Login {
            username: "alice".into(),
            cmd: vec!["/usr/bin/scoot-session".into()],
            env: vec!["XDG_SESSION_TYPE=wayland".into()],
        },
        max_attempts,
    );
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
        &mut Say::new(&mut stderr),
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
        run.stderr.contains("login incorrect; waiting 1 s"),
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
fn an_empty_input_ends_before_greetd_is_asked_anything() {
    let run = run_canned(&[], b"");
    assert_eq!(
        run.result,
        Err(Failed {
            cancelled: true,
            status: SETUP
        })
    );
    assert!(run.sent.is_empty(), "no request at all");
    assert!(
        run.stderr
            .contains("no answers on input; nothing was sent to greetd")
    );
}

#[test]
fn an_unusable_first_answer_ends_before_greetd_is_asked_anything() {
    let run = run_canned(&[], b"pw\0junk\n");
    assert_eq!(
        run.result,
        Err(Failed {
            cancelled: true,
            status: SETUP
        })
    );
    assert!(run.sent.is_empty());
    assert!(
        run.stderr
            .contains("answer line 1 contains a NUL byte; nothing was sent")
    );
}

#[test]
fn running_out_of_answers_at_a_prompt_cancels_and_fails() {
    // A source that could not say ahead (an open pipe): the prompt finds
    // no answer, and the attempt is abandoned.
    let run = run_with(&[SUCCESS, PASSWORD, SUCCESS], Blind(b""), 3);
    assert_eq!(
        run.result,
        Err(Failed {
            cancelled: true,
            status: FAILED
        })
    );
    assert_eq!(
        types(&run.sent),
        ["cancel_session", "create_session", "cancel_session"]
    );
    assert!(run.stderr.contains("no answer left"));
}

#[test]
fn an_unusable_answer_found_ahead_of_a_retry_ends_after_the_wait() {
    let run = run_canned(&[SUCCESS, PASSWORD, REFUSED, WORKER_GONE], b"wrong\n\xff\n");
    assert_eq!(
        run.result,
        Err(Failed {
            cancelled: true,
            status: SETUP
        })
    );
    assert_eq!(creates(&run), 1, "no attempt opened for the unusable line");
    assert_eq!(
        run.slept,
        [Duration::from_secs(1)],
        "the uniform wait first"
    );
    assert!(run.stderr.contains("answer line 2 is not valid UTF-8"));
}

#[test]
fn clean_drops_marks_separators_and_zero_width_characters() {
    let text =
        "a\u{200e}\u{200f}\u{61c}b\u{2028}\u{2029}c\u{200b}\u{200c}\u{200d}\u{2060}\u{feff}d";
    assert_eq!(clean(text).to_string(), "abcd");
}

#[test]
fn refused_with_no_answers_left_fails_cancelled_and_never_starts() {
    let run = run_canned(
        &[
            SUCCESS, PASSWORD, REFUSED, SUCCESS, SUCCESS, PASSWORD, SUCCESS,
        ],
        b"wrong\n",
    );
    assert_eq!(
        run.result,
        Err(Failed {
            cancelled: true,
            status: FAILED
        })
    );
    assert!(!types(&run.sent).contains(&"start_session"));
    assert_eq!(types(&run.sent).last(), Some(&"cancel_session"));
}

#[test]
fn a_broken_connection_asks_for_cleanup() {
    // greetd hangs up after the create.
    let run = run_canned(&[SUCCESS], b"pw\n");
    assert_eq!(
        run.result,
        Err(Failed {
            cancelled: false,
            status: FAILED
        })
    );
    assert!(run.stderr.contains("closed the connection"));
}

#[test]
fn an_unreadable_answer_cancels_without_echoing_it() {
    let run = run_canned(&[SUCCESS, PASSWORD, SUCCESS], b"s3cret\xff\n");
    assert_eq!(
        run.result,
        Err(Failed {
            cancelled: true,
            status: SETUP
        })
    );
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

/// greetd's answer to a cancel after a refusal (the worker has exited).
const WORKER_GONE: &str = r#"{"type":"error","error_type":"error","description":"unable to send message: Connection refused (os error 111)"}"#;

fn creates(run: &Run) -> usize {
    types(&run.sent)
        .iter()
        .filter(|t| **t == "create_session")
        .count()
}

/// The scootgreet lines after the prompts: what a refusal looks like.
fn tail_lines(stderr: &str) -> Vec<&str> {
    stderr.lines().filter(|l| !l.contains("prompt:")).collect()
}

#[test]
fn a_refusal_without_a_prompt_waits_then_ends() {
    // pam_deny, pam_succeed_if requisite, a faillock preauth lockout:
    // create_session is refused before anything is asked.
    let run = run_canned(&[SUCCESS, REFUSED, WORKER_GONE], b"never-read\n");
    assert_eq!(
        run.result,
        Err(Failed {
            cancelled: true,
            status: FAILED
        })
    );
    assert_eq!(creates(&run), 1, "no second attempt");
    assert_eq!(
        run.slept,
        [Duration::from_secs(1)],
        "the uniform wait first"
    );
    assert_eq!(
        tail_lines(&run.stderr),
        [
            "scootgreet: login incorrect; waiting 1 s",
            "scootgreet: login failed; no further attempt"
        ]
    );
}

#[test]
fn the_last_refusal_looks_the_same_whatever_its_cause() {
    // A wrong answer with no answer left, against a refusal with no
    // prompt: the same lines after the prompt, the same wait, the same
    // status. (Whether PAM prompted at all is PAM's to hide.)
    let prompted = run_canned(&[SUCCESS, PASSWORD, REFUSED, WORKER_GONE], b"wrong\n");
    let unprompted = run_canned(&[SUCCESS, REFUSED, WORKER_GONE], b"wrong\n");
    assert_eq!(prompted.result, unprompted.result);
    assert_eq!(prompted.slept, unprompted.slept);
    assert_eq!(tail_lines(&prompted.stderr), tail_lines(&unprompted.stderr));
}

#[test]
fn no_new_attempt_once_the_answers_are_gone() {
    // One answer, refused: no second create_session for PAM to count as
    // a second failure.
    let run = run_canned(&[SUCCESS, PASSWORD, REFUSED, WORKER_GONE], b"wrong\n");
    assert_eq!(creates(&run), 1);
    assert_eq!(run.slept, [Duration::from_secs(1)]);
    assert!(
        run.stderr
            .ends_with("scootgreet: login failed; no further attempt\n")
    );
}

#[test]
fn the_attempt_cap_ends_the_run_after_its_wait() {
    let one = [SUCCESS, PASSWORD, REFUSED, WORKER_GONE];
    let script: Vec<&str> = one.iter().chain(&one).chain(&one).copied().collect();
    let run = run_capped(&script, b"a\nb\nc\nd\ne\n", 2);
    assert_eq!(creates(&run), 2, "the cap, though answers were left");
    assert_eq!(
        run.slept,
        [Duration::from_secs(1), Duration::from_secs(2)],
        "the last refusal waits too"
    );
    assert!(
        run.stderr
            .ends_with("scootgreet: login failed; no further attempt\n")
    );
}

#[test]
fn a_break_after_start_session_is_an_unknown_outcome() {
    // greetd hangs up after start_session was written.
    let run = run_canned(&[SUCCESS, PASSWORD, SUCCESS], b"pw\n");
    assert_eq!(
        run.result,
        Err(Failed {
            cancelled: false,
            status: UNKNOWN
        })
    );
    assert!(
        run.stderr
            .contains("greetd may or may not start the session")
    );
    assert!(!run.stderr.contains("Nothing was started"));
}

#[test]
fn a_nul_in_an_answer_is_a_setup_error_naming_the_line() {
    let run = run_canned(&[SUCCESS, PASSWORD, SUCCESS], b"pw\0junk\n");
    assert_eq!(
        run.result,
        Err(Failed {
            cancelled: true,
            status: SETUP
        })
    );
    assert!(run.stderr.contains("answer line 1 contains a NUL byte"));
    assert!(!run.stderr.contains("junk"));
    assert_eq!(
        types(&run.sent)
            .iter()
            .filter(|t| **t == "post_auth_message_response")
            .count(),
        0
    );
}

#[test]
fn each_line_is_one_write() {
    struct Writes(Vec<Vec<u8>>);
    impl Write for Writes {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.push(buf.to_vec());
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut out = Writes(Vec::new());
    let mut say = Say::new(&mut out);
    say.line(format_args!("secret prompt: {}", clean("Password: ")));
    say.line(format_args!("info: {}", "x"));
    assert_eq!(
        out.0,
        [
            b"scootgreet: secret prompt: Password:\n".to_vec(),
            b"scootgreet: info: x\n".to_vec()
        ]
    );
}

#[test]
fn clean_drops_bidi_controls() {
    let text =
        "a\u{202e}b\u{202a}\u{202b}\u{202c}\u{202d}c\u{2066}\u{2067}\u{2068}\u{2069}d\u{85}\u{9b}e";
    assert_eq!(clean(text).to_string(), "abcde");
    // Ordinary right-to-left text is kept.
    assert_eq!(clean("שלום").to_string(), "שלום");
}

#[test]
fn clean_drops_the_remaining_invisible_characters() {
    // Soft hyphen, combining grapheme joiner, the Mongolian free variation
    // selectors and vowel separator, the invisible math operators, the
    // variation selectors, the tag characters and the Hangul fillers.
    let text = "a\u{ad}\u{34f}\u{180b}\u{180e}\u{180f}b\u{2061}\u{2062}\u{2063}\u{2064}c\u{fe00}\u{fe0f}\u{e0100}\u{e01ef}d\
                \u{e0000}\u{e0001}\u{e0041}\u{e007f}e\u{115f}\u{1160}\u{3164}\u{ffa0}f";
    assert_eq!(clean(text).to_string(), "abcdef");
}

#[test]
fn clean_keeps_ordinary_text_beside_the_invisible_characters() {
    // Hangul syllables and jamo, a symbol that would take a variation
    // selector, and characters next to the dropped ranges.
    let text = "안녕 가 ✔ \u{ae}\u{34e}\u{180a}\u{fe10}\u{3165}\u{ffa1}";
    assert_eq!(clean(text).to_string(), text);
}

#[test]
fn clean_drops_the_deprecated_format_and_annotation_characters() {
    // Inhibit/activate swapping, shaping and digit shapes; the interlinear
    // annotation marks; the musical begin/end beam, tie, slur and phrase.
    let text = "a\u{206a}\u{206f}b\u{fff9}\u{fffa}\u{fffb}c\u{1d173}\u{1d17a}d";
    assert_eq!(clean(text).to_string(), "abcd");
}

#[test]
fn clean_trims_space_that_a_dropped_character_hid() {
    assert_eq!(clean("\u{ad} Password: \u{200b}").to_string(), "Password:");
    assert_eq!(clean("\u{feff}\u{202e}").to_string(), "");
}

/// greetd's side of one write: takes it, or takes it and then fails.
struct OneWrite {
    taken: Vec<u8>,
    fails: bool,
}

impl Read for OneWrite {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Ok(0)
    }
}

impl Write for OneWrite {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.taken.extend_from_slice(buf);
        if self.fails {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// PAM may check an answer for as long as it likes: neither buffer holds it
/// meanwhile, nor after a write that failed.
#[test]
fn both_buffers_are_wiped_as_soon_as_an_answer_is_written() {
    for fails in [false, true] {
        let mut client = Client::new(OneWrite {
            taken: Vec::new(),
            fails,
        });
        let mut answers = Answers::new(&b"hunter2\n"[..]);
        let mut frame = AnswerBuf::new();
        let result = answer(&mut client, &mut answers, &mut frame);
        assert_eq!(result.is_err(), fails);
        let taken = &client.stream_mut().taken;
        assert!(
            taken.windows(7).any(|bytes| bytes == b"hunter2"),
            "the answer went through both buffers"
        );
        assert!(answers.raw().iter().all(|&byte| byte == 0), "{fails}");
        assert!(frame.raw().iter().all(|&byte| byte == 0), "{fails}");
    }
}
