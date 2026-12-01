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
fn refusals_write_nothing() {
    let mut out = [0xaau8; 64];
    assert_eq!(
        write_answer_frame(&[b'x'; MAX_ANSWER + 1], &mut out),
        Err(FrameError::TooLong)
    );
    assert_eq!(
        write_answer_frame(b"s3cret\xff", &mut out),
        Err(FrameError::NotUtf8)
    );
    // 50 bytes of fixed JSON plus 40 of answer do not fit in 64.
    assert_eq!(
        write_answer_frame(&[b'y'; 40], &mut out),
        Err(FrameError::NoRoom)
    );
    assert!(out.iter().all(|&b| b == 0xaa), "the slice is untouched");
}

#[test]
fn a_frame_that_exactly_fits_is_written() {
    let need = HEADER + PREFIX.len() + 2 + SUFFIX.len();
    let mut out = vec![0u8; need];
    assert_eq!(write_answer_frame(b"\"", &mut out), Ok(need));
    assert_eq!(decoded(&out)["response"], "\"");
    let mut short = vec![0u8; need - 1];
    assert_eq!(
        write_answer_frame(b"\"", &mut short),
        Err(FrameError::NoRoom)
    );
}

#[test]
fn a_caller_slice_can_hold_the_frame_anywhere() {
    // The next ticket writes into a locked page: any `&mut [u8]` works.
    let mut page = [0u8; 4096];
    let len = write_answer_frame(b"pw", &mut page[..]).expect("fits");
    assert_eq!(decoded(&page[..len])["response"], "pw");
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
