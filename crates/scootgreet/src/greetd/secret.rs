//! The one frame that carries an answer to a `visible` or `secret` prompt:
//! `post_auth_message_response` with a `response` string.
//!
//! Built by hand, never through `serde_json::to_string`, which would leave
//! the answer in a growing `String` nobody clears. [`write_answer_frame`]
//! takes the answer as bytes and writes into a slice the caller owns, so
//! the caller decides where the secret lives: today a zeroize-on-drop
//! buffer ([`AnswerBuf`]), from `greet-greetd-client` a locked page. It
//! never allocates and never writes past the slice. There is no `Debug` or
//! `Display` on anything holding an answer.

use zeroize::{Zeroize as _, Zeroizing};

use super::frame::{self, HEADER, MAX_FRAME};

#[cfg(test)]
mod tests;

const PREFIX: &[u8] = br#"{"type":"post_auth_message_response","response":""#;
const SUFFIX: &[u8] = br#""}"#;

/// The longest answer, in bytes, before escaping. PAM's own limit
/// (`PAM_MAX_RESP_SIZE`) is 512; this leaves room for a longer passphrase
/// and matches the entry widget's password cap
/// (`https://linear.app/yackey-labs/document/the-rest-of-the-shell-scootnotify-scootlaunch-and-scootgreet-4c6255b32aff`, the text-entry widget).
pub const MAX_ANSWER: usize = 1024;

/// The room the longest answer's frame needs: every byte a six-byte
/// `\u00XX` escape, plus the header and the fixed JSON.
pub const MAX_ANSWER_FRAME: usize = HEADER + PREFIX.len() + 6 * MAX_ANSWER + SUFFIX.len();

const _: () = assert!(MAX_ANSWER_FRAME - HEADER <= MAX_FRAME);

/// Why an answer frame was not written. Carries no part of the answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameError {
    /// The answer is longer than [`MAX_ANSWER`].
    TooLong,
    /// The answer is not UTF-8 (a JSON string must be).
    NotUtf8,
    /// `out` is too short for this answer's frame. Nothing was written.
    NoRoom,
}

/// Writes the frame for `answer` (header included) into the start of
/// `out`; the frame's length. Refuses before writing anything when the
/// answer is too long, not UTF-8, or the frame would not fit.
pub fn write_answer_frame(answer: &[u8], out: &mut [u8]) -> Result<usize, FrameError> {
    if answer.len() > MAX_ANSWER {
        return Err(FrameError::TooLong);
    }
    if std::str::from_utf8(answer).is_err() {
        return Err(FrameError::NotUtf8);
    }
    let body = PREFIX.len() + frame::escaped_len(answer) + SUFFIX.len();
    let total = HEADER + body;
    if total > out.len() {
        return Err(FrameError::NoRoom);
    }
    let len = u32::try_from(body).map_err(|_| FrameError::TooLong)?;
    out[..HEADER].copy_from_slice(&len.to_ne_bytes());
    let mut at = HEADER;
    out[at..at + PREFIX.len()].copy_from_slice(PREFIX);
    at += PREFIX.len();
    at += frame::escape_into_slice(answer, &mut out[at..total - SUFFIX.len()])
        .ok_or(FrameError::NoRoom)?;
    out[at..at + SUFFIX.len()].copy_from_slice(SUFFIX);
    at += SUFFIX.len();
    debug_assert_eq!(at, total);
    Ok(total)
}

/// A zeroize-on-drop buffer for one answer frame at a time: allocated once
/// at its full size, never resized, wiped after every write.
pub struct AnswerBuf {
    bytes: Zeroizing<Vec<u8>>,
    len: usize,
}

impl AnswerBuf {
    pub fn new() -> Self {
        Self {
            bytes: Zeroizing::new(vec![0; MAX_ANSWER_FRAME]),
            len: 0,
        }
    }

    /// Encodes `answer`, replacing the previous frame; the frame's bytes.
    pub fn encode(&mut self, answer: &[u8]) -> Result<&[u8], FrameError> {
        self.wipe();
        self.len = write_answer_frame(answer, &mut self.bytes)?;
        Ok(&self.bytes[..self.len])
    }

    /// Overwrites the whole buffer with zeros through `zeroize`'s volatile
    /// writes, so the compiler cannot drop the stores. The caller does this
    /// the moment the frame is written; drop does it again.
    pub fn wipe(&mut self) {
        self.bytes.as_mut_slice().zeroize();
        self.len = 0;
    }

    /// The whole buffer, for the tests that read it back after a wipe.
    #[cfg(test)]
    fn raw(&self) -> &Vec<u8> {
        &self.bytes
    }
}
