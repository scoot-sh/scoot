//! Any bytes as an answer: the hand-built `post_auth_message_response`
//! frame is refused (too long, not UTF-8) or is a frame whose header names
//! its body exactly, whose JSON is greetd's request shape, and whose
//! `response` is the answer, byte for byte. A slice one byte short is
//! refused with nothing written. The non-secret escaper agrees.

#![no_main]

use libfuzzer_sys::fuzz_target;

// Both at the root: `secret.rs` reaches the codec as `super::frame`.
#[path = "../../src/greetd/frame.rs"]
#[allow(dead_code)]
mod frame;
#[path = "../../src/greetd/secret.rs"]
#[allow(dead_code)]
mod secret;

fuzz_target!(|data: &[u8]| {
    let mut out = vec![0u8; secret::MAX_ANSWER_FRAME];
    let len = match secret::write_answer_frame(data, &mut out) {
        Ok(len) => len,
        Err(secret::FrameError::TooLong) => {
            assert!(data.len() > secret::MAX_ANSWER);
            return;
        }
        Err(secret::FrameError::NotUtf8) => {
            assert!(std::str::from_utf8(data).is_err());
            return;
        }
        Err(secret::FrameError::NoRoom) => panic!("the full-size buffer always fits"),
    };
    let header: [u8; frame::HEADER] = out[..frame::HEADER].try_into().unwrap();
    assert_eq!(frame::body_len(header), Ok(len - frame::HEADER));
    let value: serde_json::Value = serde_json::from_slice(&out[frame::HEADER..len]).unwrap();
    assert_eq!(value["type"], "post_auth_message_response");
    let text = std::str::from_utf8(data).unwrap();
    assert_eq!(value["response"].as_str(), Some(text));
    assert_eq!(value.as_object().map(|o| o.len()), Some(2));

    let mut plain = Vec::new();
    frame::escape_into(text, &mut plain);
    assert_eq!(plain.len(), frame::escaped_len(data));

    let mut short = vec![0u8; len - 1];
    assert_eq!(
        secret::write_answer_frame(data, &mut short),
        Err(secret::FrameError::NoRoom)
    );
    assert!(short.iter().all(|&b| b == 0));
});
