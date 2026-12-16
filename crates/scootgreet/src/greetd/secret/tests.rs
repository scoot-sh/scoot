use super::*;

fn decoded(frame: &[u8]) -> serde_json::Value {
    let len = frame::body_len(frame[..HEADER].try_into().expect("header")).expect("in bounds");
    assert_eq!(frame.len(), HEADER + len);
    serde_json::from_slice(&frame[HEADER..]).expect("valid JSON")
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
    // Any `&mut [u8]` works, a locked page included.
    let mut page = [0u8; 4096];
    let len = write_answer_frame(b"pw", &mut page[..]).expect("fits");
    assert_eq!(decoded(&page[..len])["response"], "pw");
}
