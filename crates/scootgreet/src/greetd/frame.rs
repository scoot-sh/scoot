//! The greetd wire format (`greetd-ipc(7)`): a 32-bit length in native byte
//! order, then that many bytes of UTF-8 JSON.
//!
//! Requests are encoded by hand into a caller-owned buffer, with the one
//! JSON string escaper ([`escape_into`]) shared with the answer frame in
//! `secret.rs`. Responses are decoded with `serde_json`. greetd's own codec
//! has no size limit; this side refuses a frame longer than [`MAX_FRAME`]
//! from the length header alone, before anything is allocated for it.
//!
//! What a response may hold, checked against greetd 0.10.3's
//! `greetd_ipc/src/lib.rs` (`#[serde(tag = "type", rename_all =
//! "snake_case")]`):
//!
//! - an unknown `type` is a malformed frame ([`DecodeError::Malformed`]):
//!   there is no way to know what it asks for;
//! - an unknown `error_type` decodes as [`ErrorType::Unknown`], which the
//!   conversation treats as a non-retryable error;
//! - an unknown `auth_message_type` decodes as [`MessageKind::Unknown`],
//!   which the conversation cancels rather than guess whether it wants a
//!   (possibly secret) answer;
//! - unknown extra fields are ignored, as greetd's own serde types do.
//!
//! This file is `std` + `serde` + `serde_json` only, so the fuzz target can
//! compile it by `#[path]`.

use std::fmt;

use serde::Deserialize;

#[cfg(test)]
mod tests;

/// The largest frame body either side of this client accepts, in bytes.
/// greetd's messages are a few hundred bytes (a PAM prompt, an error
/// description), so this is generous; it bounds what one hostile length
/// header can make the client allocate.
pub const MAX_FRAME: usize = 64 * 1024;

/// The length header's size.
pub const HEADER: usize = 4;

/// What greetd says to a request.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Response {
    Success,
    Error {
        error_type: ErrorType,
        description: String,
    },
    AuthMessage {
        auth_message_type: MessageKind,
        auth_message: String,
    },
}

/// `error_type`. `auth_error` is "not a fatal error, and is likely caused by
/// incorrect credentials" (`greetd-ipc(7)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorType {
    AuthError,
    Error,
    /// A type this client does not know: treated as `error`, never as a
    /// retryable `auth_error`.
    #[serde(other)]
    Unknown,
}

/// `auth_message_type`: how a PAM message wants to be shown and whether it
/// wants an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageKind {
    /// Wants an answer that may be echoed (a username, an OTP).
    Visible,
    /// Wants an answer that must not be echoed (a password).
    Secret,
    /// Informational; answered with no response.
    Info,
    /// An error message from PAM; answered with no response.
    Error,
    /// A kind this client does not know: cancelled, never answered.
    #[serde(other)]
    Unknown,
}

/// A request that carries no secret. The answer to a `visible` or `secret`
/// prompt never goes through here: it is `secret::AnswerFrame`'s.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request<'a> {
    CancelSession,
    CreateSession {
        username: &'a str,
    },
    /// `post_auth_message_response` with no response, the answer to an
    /// `info` or `error` message.
    Acknowledge,
    StartSession {
        cmd: &'a [String],
        env: &'a [String],
    },
}

/// Why a length header or a body was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodeError {
    /// The header announces more than [`MAX_FRAME`] bytes.
    TooLarge(u32),
    /// The body is not a response this client can read. The text is
    /// `serde_json`'s, which names a position and never echoes input.
    Malformed(String),
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge(len) => write!(
                f,
                "greetd sent a {len}-byte frame, over the {MAX_FRAME}-byte limit"
            ),
            Self::Malformed(why) => write!(f, "greetd sent a malformed frame: {why}"),
        }
    }
}

/// A request too large to send (a username or session command past
/// [`MAX_FRAME`] once encoded).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooLarge;

impl fmt::Display for TooLarge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "request over the {MAX_FRAME}-byte frame limit")
    }
}

/// The body length a header announces, refused past [`MAX_FRAME`] before
/// the caller allocates or reads anything for it.
pub fn body_len(header: [u8; HEADER]) -> Result<usize, DecodeError> {
    let len = u32::from_ne_bytes(header);
    match usize::try_from(len) {
        Ok(n) if n <= MAX_FRAME => Ok(n),
        _ => Err(DecodeError::TooLarge(len)),
    }
}

/// Decodes one response body (the bytes after the header).
pub fn decode_response(body: &[u8]) -> Result<Response, DecodeError> {
    if body.len() > MAX_FRAME {
        return Err(DecodeError::TooLarge(
            u32::try_from(body.len()).unwrap_or(u32::MAX),
        ));
    }
    serde_json::from_slice(body).map_err(|error| DecodeError::Malformed(describe(&error)))
}

/// `serde_json`'s error category and position, without its message: a
/// message can quote a fragment of the input (`unknown variant
/// `...``), and a frame's text is not this client's to print.
fn describe(error: &serde_json::Error) -> String {
    let what = match error.classify() {
        serde_json::error::Category::Io => "read error",
        serde_json::error::Category::Syntax => "invalid JSON",
        serde_json::error::Category::Data => "not a greetd response",
        serde_json::error::Category::Eof => "truncated JSON",
    };
    format!("{what} at line {} column {}", error.line(), error.column())
}

/// Encodes `request` as one frame (header and body) into `out`, replacing
/// what it held. `out` keeps its allocation between calls.
pub fn encode_request(request: Request<'_>, out: &mut Vec<u8>) -> Result<(), TooLarge> {
    out.clear();
    out.extend_from_slice(&[0; HEADER]);
    match request {
        Request::CancelSession => out.extend_from_slice(br#"{"type":"cancel_session"}"#),
        Request::CreateSession { username } => {
            out.extend_from_slice(br#"{"type":"create_session","username":""#);
            escape_into(username, out);
            out.extend_from_slice(br#""}"#);
        }
        Request::Acknowledge => {
            out.extend_from_slice(br#"{"type":"post_auth_message_response","response":null}"#);
        }
        Request::StartSession { cmd, env } => {
            out.extend_from_slice(br#"{"type":"start_session","cmd":"#);
            string_array_into(cmd, out);
            out.extend_from_slice(br#","env":"#);
            string_array_into(env, out);
            out.push(b'}');
        }
    }
    seal(out)
}

/// Writes the body length into the header `out` starts with.
pub fn seal(out: &mut [u8]) -> Result<(), TooLarge> {
    let body = out.len().checked_sub(HEADER).ok_or(TooLarge)?;
    if body > MAX_FRAME {
        return Err(TooLarge);
    }
    let len = u32::try_from(body).map_err(|_| TooLarge)?;
    out[..HEADER].copy_from_slice(&len.to_ne_bytes());
    Ok(())
}

fn string_array_into(items: &[String], out: &mut Vec<u8>) {
    out.push(b'[');
    for (index, item) in items.iter().enumerate() {
        if index > 0 {
            out.push(b',');
        }
        out.push(b'"');
        escape_into(item, out);
        out.push(b'"');
    }
    out.push(b']');
}

/// How many bytes [`escape_into`] or [`escape_into_slice`] write for
/// `text`, so a caller can check the room before writing anything.
pub fn escaped_len(text: &[u8]) -> usize {
    text.iter().copied().map(escaped_byte_len).sum()
}

const HEX: &[u8; 16] = b"0123456789abcdef";

/// Appends `text` as the inside of a JSON string: `"` and `\` escaped,
/// every control character below U+0020 escaped, and everything else
/// (multibyte UTF-8 included) copied as is (RFC 8259 §7). Only ASCII bytes
/// are ever escaped, so working byte by byte never splits a character.
pub fn escape_into(text: &str, out: &mut Vec<u8>) {
    for byte in text.bytes() {
        match short_escape(byte) {
            Some(letter) => out.extend_from_slice(&[b'\\', letter]),
            None if byte < 0x20 => out.extend_from_slice(&[
                b'\\',
                b'u',
                b'0',
                b'0',
                HEX[usize::from(byte >> 4)],
                HEX[usize::from(byte & 0xf)],
            ]),
            None => out.push(byte),
        }
    }
}

/// [`escape_into`] into a fixed slice, for the answer frame: the count
/// written, or `None` (with nothing written) when `out` is too short. The
/// caller has checked `text` is UTF-8.
pub fn escape_into_slice(text: &[u8], out: &mut [u8]) -> Option<usize> {
    if escaped_len(text) > out.len() {
        return None;
    }
    let mut at = 0;
    for &byte in text {
        let n = escaped_byte_len(byte);
        let slot = out.get_mut(at..at + n)?;
        match short_escape(byte) {
            Some(letter) => slot.copy_from_slice(&[b'\\', letter]),
            None if byte < 0x20 => {
                slot[0] = b'\\';
                slot[1] = b'u';
                slot[2] = b'0';
                slot[3] = b'0';
                slot[4] = HEX[usize::from(byte >> 4)];
                slot[5] = HEX[usize::from(byte & 0xf)];
            }
            None => slot[0] = byte,
        }
        at += n;
    }
    Some(at)
}

fn escaped_byte_len(byte: u8) -> usize {
    match short_escape(byte) {
        Some(_) => 2,
        None if byte < 0x20 => 6,
        None => 1,
    }
}

/// The letter after `\` for the characters JSON gives a two-byte escape.
fn short_escape(byte: u8) -> Option<u8> {
    match byte {
        b'"' => Some(b'"'),
        b'\\' => Some(b'\\'),
        b'\n' => Some(b'n'),
        b'\r' => Some(b'r'),
        b'\t' => Some(b't'),
        0x08 => Some(b'b'),
        0x0c => Some(b'f'),
        _ => None,
    }
}
