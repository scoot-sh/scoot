use super::*;

fn decoded(frame: &AnswerFrame) -> serde_json::Value {
    let bytes = frame.as_bytes();
    let len = frame::body_len(bytes[..HEADER].try_into().expect("header")).expect("in bounds");
    assert_eq!(bytes.len(), HEADER + len);
    serde_json::from_slice(&bytes[HEADER..]).expect("valid JSON")
}

#[test]
fn the_frame_is_greetds_post_auth_message_response() {
    let frame = AnswerFrame::build("hunter2").expect("builds");
    assert_eq!(
        decoded(&frame),
        serde_json::json!({"type": "post_auth_message_response", "response": "hunter2"})
    );
}

#[test]
fn every_hard_answer_round_trips() {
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
        let frame = AnswerFrame::build(answer).expect("builds");
        assert_eq!(decoded(&frame)["response"], answer, "{answer:?}");
    }
}

#[test]
fn the_buffer_is_sized_exactly_and_never_grows() {
    for answer in ["", "x", "\"\\", "\u{1}\u{1}\u{1}", "ü"] {
        let frame = AnswerFrame::build(answer).expect("builds");
        assert_eq!(frame.capacity(), frame.as_bytes().len(), "{answer:?}");
    }
    // The worst case: every byte a six-byte escape, at the cap.
    let worst = "\u{1}".repeat(MAX_ANSWER);
    let frame = AnswerFrame::build(&worst).expect("builds at the cap");
    assert_eq!(frame.capacity(), frame.as_bytes().len());
    assert_eq!(decoded(&frame)["response"], worst.as_str());
}

#[test]
fn an_answer_past_the_cap_is_refused() {
    let at = "x".repeat(MAX_ANSWER);
    assert!(AnswerFrame::build(&at).is_ok());
    let over = "x".repeat(MAX_ANSWER + 1);
    assert!(matches!(AnswerFrame::build(&over), Err(AnswerTooLong)));
}

#[test]
fn wipe_leaves_only_zeros_in_the_buffer() {
    let mut frame = AnswerFrame::build("correct horse battery staple").expect("builds");
    let len = frame.as_bytes().len();
    frame.wipe();
    let after = frame.as_bytes();
    assert_eq!(after.len(), len, "the same bytes, read back after the wipe");
    assert!(after.iter().all(|&byte| byte == 0), "{after:?}");
}
