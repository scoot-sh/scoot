//! The one frame that carries an answer to a `visible` or `secret` prompt:
//! `post_auth_message_response` with a `response` string.
//!
//! Built by hand, never through `serde_json::to_string`, which would leave
//! the answer in a growing `String` nobody clears. The buffer is sized
//! exactly before the first byte is written, so it never reallocates (a
//! reallocation would leave a copy in freed heap), and it is zeroized on
//! drop. There is no `Debug` or `Display`: nothing can print it.
//!
//! The locked, unswappable page the graphical greeter keeps this in comes
//! with `greet-greetd-client` (`dev/design/scootgreet.md`, Security model).

use zeroize::Zeroizing;

use super::frame::{self, HEADER, MAX_FRAME};

#[cfg(test)]
mod tests;

const PREFIX: &[u8] = br#"{"type":"post_auth_message_response","response":""#;
const SUFFIX: &[u8] = br#""}"#;

/// The longest answer, in bytes, before escaping. PAM's own limit
/// (`PAM_MAX_RESP_SIZE`) is 512; this leaves room for a longer passphrase
/// and matches the entry widget's password cap
/// (`dev/design/shell-apps.md`, the text-entry widget).
pub const MAX_ANSWER: usize = 1024;

/// An encoded answer frame, header included. Zeroized on drop.
pub struct AnswerFrame {
    bytes: Zeroizing<Vec<u8>>,
}

/// An answer longer than [`MAX_ANSWER`]. Carries no part of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnswerTooLong;

impl AnswerFrame {
    /// Encodes `answer` into a fresh, exactly sized buffer.
    pub fn build(answer: &str) -> Result<Self, AnswerTooLong> {
        if answer.len() > MAX_ANSWER {
            return Err(AnswerTooLong);
        }
        // At most 6 bytes per input byte: 6 KiB plus the fixed parts, far
        // inside the frame cap, so `seal` below cannot refuse it.
        let total = HEADER + PREFIX.len() + frame::escaped_len(answer) + SUFFIX.len();
        debug_assert!(total - HEADER <= MAX_FRAME);
        let mut bytes = Zeroizing::new(Vec::with_capacity(total));
        bytes.extend_from_slice(&[0; HEADER]);
        bytes.extend_from_slice(PREFIX);
        frame::escape_into(answer, &mut bytes);
        bytes.extend_from_slice(SUFFIX);
        debug_assert_eq!(bytes.len(), total);
        debug_assert_eq!(bytes.capacity(), total, "the buffer never grew");
        frame::seal(&mut bytes).map_err(|frame::TooLarge| AnswerTooLong)?;
        Ok(Self { bytes })
    }

    /// The frame to write to greetd's socket.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Overwrites every byte with zero, in place and through `zeroize`'s
    /// volatile writes, so the compiler cannot drop the stores. The caller
    /// does this the moment the frame is written; drop does it again.
    pub fn wipe(&mut self) {
        use zeroize::Zeroize as _;
        self.bytes.as_mut_slice().zeroize();
    }

    /// The allocation's capacity, for the tests that pin "never grew".
    #[cfg(test)]
    fn capacity(&self) -> usize {
        self.bytes.capacity()
    }
}
