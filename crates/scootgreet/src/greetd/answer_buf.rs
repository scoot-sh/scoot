//! The buffer an answer frame is built in: locked pages that are never
//! swapped, never in a core dump and wiped after every frame
//! (`scootui::entry::SecretBuf`).

use scootui::entry::{SecretBuf, SecretProtection};

use super::secret::{FrameError, MAX_ANSWER_FRAME, write_answer_frame};

#[cfg(test)]
mod tests;

/// One answer frame at a time: mapped once at its full size, never
/// resized, wiped after every write and on drop.
pub struct AnswerBuf {
    bytes: SecretBuf,
    len: usize,
}

// `SecretBuf` clamps a larger capacity silently, which would make a long
// answer fail with `NoRoom`.
const _: () = assert!(MAX_ANSWER_FRAME <= scootui::entry::MAX_SECRET_BYTES);

impl AnswerBuf {
    pub fn new() -> Self {
        Self {
            bytes: SecretBuf::locked(MAX_ANSWER_FRAME),
            len: 0,
        }
    }

    /// Encodes `answer`, replacing the previous frame; the frame's bytes.
    pub fn encode(&mut self, answer: &[u8]) -> Result<&[u8], FrameError> {
        self.wipe();
        self.len = write_answer_frame(answer, self.bytes.as_mut_bytes())?;
        Ok(&self.bytes.as_bytes()[..self.len])
    }

    /// Overwrites the whole buffer with zeros through volatile writes, so
    /// the compiler cannot drop the stores. The caller does this the moment
    /// the frame is written; drop does it again.
    pub fn wipe(&mut self) {
        self.bytes.clear();
        self.len = 0;
    }

    /// What the kernel granted these pages. Not a secret.
    pub fn protection(&self) -> SecretProtection {
        self.bytes.protection()
    }

    /// The whole buffer, for the tests that read it back after a wipe.
    #[cfg(test)]
    pub fn raw(&self) -> &[u8] {
        self.bytes.as_bytes()
    }
}
