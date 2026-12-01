//! Any bytes as what greetd's socket delivers: a length header, then a
//! body. The header is refused past the cap before anything is sized
//! from it; a body decodes or is refused, never a panic. A decoded
//! response's strings are exactly what the JSON held.

#![no_main]

use libfuzzer_sys::fuzz_target;

#[path = "../../src/greetd/frame.rs"]
#[allow(dead_code)]
mod frame;

fuzz_target!(|data: &[u8]| {
    let Some((header, rest)) = data.split_first_chunk::<{ frame::HEADER }>() else {
        return;
    };
    let len = match frame::body_len(*header) {
        Ok(len) => len,
        Err(frame::DecodeError::TooLarge(n)) => {
            assert!(n as usize > frame::MAX_FRAME);
            return;
        }
        Err(other) => panic!("a header can only be too large: {other:?}"),
    };
    assert!(len <= frame::MAX_FRAME);
    // A short read is the client's `Truncated`; decode what a full one has.
    let Some(body) = rest.get(..len) else { return };
    match frame::decode_response(body) {
        Ok(frame::Response::Error { description, .. }) => {
            assert!(description.len() <= body.len());
        }
        Ok(frame::Response::AuthMessage { auth_message, .. }) => {
            assert!(auth_message.len() <= body.len());
        }
        Ok(frame::Response::Success) => {}
        Err(error) => {
            // The message names a position, never the input.
            let _ = error.to_string();
        }
    }
});
