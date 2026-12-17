use super::super::frame::{self, HEADER};
use super::super::secret::MAX_ANSWER;
use super::*;

fn decoded(frame: &[u8]) -> serde_json::Value {
    let len = frame::body_len(frame[..HEADER].try_into().expect("header")).expect("in bounds");
    assert_eq!(frame.len(), HEADER + len);
    serde_json::from_slice(&frame[HEADER..]).expect("valid JSON")
}

#[test]
fn the_frame_is_greetds_post_auth_message_response() {
    let mut buf = AnswerBuf::new();
    let frame = buf.encode(b"hunter2").expect("builds");
    assert_eq!(
        decoded(frame),
        serde_json::json!({"type": "post_auth_message_response", "response": "hunter2"})
    );
}

#[test]
fn every_hard_answer_round_trips() {
    let mut buf = AnswerBuf::new();
    for answer in [
        "",
        "\"",
        "\\",
        "a\"b\\c",
        "\u{0}\u{1}\u{1f}\n\r\t\u{8}\u{c}",
        "\u{7f}",
        "pässwörd 密码 🔑",
        "ends with backslash\\",
        " spaces  ",
    ] {
        let frame = buf.encode(answer.as_bytes()).expect("builds");
        assert_eq!(decoded(frame)["response"], answer, "{answer:?}");
    }
}

#[test]
fn the_worst_case_fits_the_fixed_buffer() {
    let worst = "\u{1}".repeat(MAX_ANSWER);
    let mut buf = AnswerBuf::new();
    let pointer = buf.raw().as_ptr();
    let frame = buf.encode(worst.as_bytes()).expect("builds at the cap");
    assert_eq!(frame.len(), MAX_ANSWER_FRAME);
    assert_eq!(decoded(frame)["response"], worst.as_str());
    assert_eq!(buf.raw().as_ptr(), pointer, "never reallocated");
    assert_eq!(buf.raw().len(), MAX_ANSWER_FRAME, "never resized");
}

#[test]
fn wipe_leaves_only_zeros_in_the_buffer() {
    let mut buf = AnswerBuf::new();
    buf.encode(b"correct horse battery staple").expect("builds");
    buf.wipe();
    assert_eq!(buf.raw().len(), MAX_ANSWER_FRAME);
    assert!(buf.raw().iter().all(|&byte| byte == 0));
}

#[test]
fn a_shorter_answer_leaves_nothing_of_a_longer_one() {
    let mut buf = AnswerBuf::new();
    buf.encode(b"a-much-longer-first-answer").expect("builds");
    let len = buf.encode(b"pw").expect("builds").len();
    assert!(buf.raw()[len..].iter().all(|&byte| byte == 0));
}

#[test]
fn the_frame_lives_in_locked_undumped_pages() {
    let buf = AnswerBuf::new();
    let protection = buf.protection();
    assert_eq!(protection.storage, scootui::entry::SecretStorage::Region);
    assert!(protection.dont_dump, "{protection:?}");
    assert!(protection.wipe_on_fork, "{protection:?}");
    // A machine whose RLIMIT_MEMLOCK is spent refuses the lock; the buffer
    // works without it (`tests/login.rs` runs a login that way).
    let page = scootui::entry::SecretBuf::locked(1);
    assert_eq!(protection.locked, page.is_locked(), "{protection:?}");
}
