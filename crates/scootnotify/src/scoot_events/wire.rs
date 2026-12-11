//! The messages the scoot subscription reads off scoot's socket, and the
//! two lines it may write.
//!
//! Not `scoot_ipc::Response`: decoding into that enum links a
//! deserializer for every reply and event scoot sends (window, output,
//! workspace and look snapshots), about a fifth of this binary, to read
//! four of them. The wire is the same: `tests.rs` pins each against
//! `scoot_ipc`'s own encoding, so a renamed tag or field fails a test.

use scoot_ipc::Toast;
use serde::Deserialize;

/// `Request::Subscribe { events: [Accessibility, Toast] }`, encoded once.
pub(crate) const SUBSCRIBE: &[u8] =
    b"{\"type\":\"subscribe\",\"events\":[\"accessibility\",\"toast\"]}\n";

/// `Request::Subscribe { events: [Accessibility] }`: the one retry, for an
/// older scoot that refused [`SUBSCRIBE`] because it does not know `toast`.
pub(crate) const SUBSCRIBE_SETTING: &[u8] =
    b"{\"type\":\"subscribe\",\"events\":[\"accessibility\"]}\n";

/// A message on the subscribed connection, by its `type` tag.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum Message {
    /// The reply to a subscribe; its `events` list is not read.
    Subscribed {},
    /// The session's accessibility snapshot; only this field is read.
    Accessibility {
        #[serde(default)]
        reduce_transparency: bool,
    },
    Toast(Toast),
    /// scoot refused the subscribe; its message is not read.
    Error {},
    /// Any other tag: an event or reply this build does not act on.
    #[serde(other)]
    Other,
}

/// Decodes one line (without its newline). `None` for a line that is not
/// a message: skipped, as an unknown tag is, never fatal to the link.
pub(crate) fn decode(line: &[u8]) -> Option<Message> {
    serde_json::from_slice(line).ok()
}

#[cfg(test)]
mod tests;
