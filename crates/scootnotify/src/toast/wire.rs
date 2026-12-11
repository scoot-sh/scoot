//! The two messages the toast subscription reads off scoot's socket, and
//! the one line it writes.
//!
//! Not `scoot_ipc::Response`: decoding into that enum links a
//! deserializer for every reply and event scoot sends (window, output,
//! workspace and look snapshots), about a fifth of this binary, to read
//! two of them. The wire is the same: `tests.rs` pins each against
//! `scoot_ipc`'s own encoding, so a renamed tag or field fails a test.

use std::io::{self, BufRead};

use scoot_ipc::Toast;
use serde::Deserialize;

/// `Request::Subscribe { events: [Toast] }`, encoded once.
pub(crate) const SUBSCRIBE: &[u8] = b"{\"type\":\"subscribe\",\"events\":[\"toast\"]}\n";

/// A message on the subscribed connection, by its `type` tag.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum Message {
    /// The reply to [`SUBSCRIBE`]; its `events` list is not read.
    Subscribed {},
    Toast(Toast),
    /// Any other tag: an event or reply this build does not act on.
    #[serde(other)]
    Other,
}

/// Reads one line into `line` (cleared first) and decodes it. `Ok(None)`
/// at a clean end of stream; a line that is not a message is
/// `InvalidData`.
pub(crate) fn read<R: BufRead>(reader: &mut R, line: &mut String) -> io::Result<Option<Message>> {
    scoot_ipc::read_message_buffered(reader, line)
}

#[cfg(test)]
mod tests;
