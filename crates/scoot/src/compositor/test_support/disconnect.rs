//! Why a test client was disconnected, when the pure-Rust `wayland-client`
//! can no longer say.
//!
//! The compositor posts a protocol error, flushes it, and only then closes
//! the client's socket, so the error is in the client's receive buffer
//! before any write of the client's can fail, unless that direction is
//! backed up (`post_error` ignores its flush's result: the client then
//! sees a plain `EPIPE`, never a wrong pass). The client still loses it
//! when a write fails first: its flush stores `EPIPE` as the connection's
//! error, and every read after that returns the stored error without
//! reading the socket. A write fails that way whenever the close lands
//! between two `sendmsg` calls of one flush (one carrying more than 28 fds,
//! or more bytes than the socket holds, takes several) or before a later
//! flush. [`why_disconnected`] then reads the error through a second handle
//! on the socket.

use std::io::Read;
use std::os::unix::net::UnixStream;

use wayland_client::Connection;
use wayland_client::backend::ObjectId;

/// What a kill test asserts on: the protocol error that ended `conn`,
/// worded `protocol error code {code} on {interface}@{id}: {message}`.
///
/// It is the client's own when the client read it. Otherwise it is the
/// `wl_display.error` still unread in `raw`, a `try_clone` of the socket
/// taken before `Connection::from_socket`, with the interface looked up
/// among `objects` (the client's own proxies; `wl_display` is always
/// known). Failing both, it is `error`, whatever surfaced first.
///
/// Call it only once the connection is dead: it consumes what `raw` has.
pub(crate) fn why_disconnected(
    conn: &Connection,
    raw: &UnixStream,
    error: impl std::fmt::Display,
    objects: &[ObjectId],
) -> String {
    if let Some(error) = conn.protocol_error() {
        return format!(
            "protocol error code {} on {}@{}: {}",
            error.code, error.object_interface, error.object_id, error.message
        );
    }
    match unread_display_error(raw) {
        Some(unread) => {
            let interface = if unread.object == 1 {
                "wl_display"
            } else {
                objects
                    .iter()
                    .find(|id| id.protocol_id() == unread.object)
                    .map_or("an object this client did not name", |id| {
                        id.interface().name
                    })
            };
            format!(
                "protocol error code {} on {interface}@{}: {}",
                unread.code, unread.object, unread.message
            )
        }
        None => error.to_string(),
    }
}

/// A `wl_display.error` as it arrives on the wire.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct DisplayError {
    pub(super) object: u32,
    pub(super) code: u32,
    pub(super) message: String,
}

/// The first `wl_display.error` in what `raw` holds, after any other
/// events ahead of it, reading only what has arrived. wayland-backend never
/// sets `O_NONBLOCK` (it passes `MSG_DONTWAIT` per call), so a `try_clone`
/// of its socket blocks: this makes it non-blocking first, or a write that
/// failed with the compositor still connected (`ETOOMANYREFS`, `ENOBUFS`)
/// would wait here for bytes that never come. The flag is the socket's, so
/// the connection's handle turns non-blocking too, which its own
/// `MSG_DONTWAIT` reads and writes don't notice.
pub(super) fn unread_display_error(mut raw: &UnixStream) -> Option<DisplayError> {
    raw.set_nonblocking(true).ok()?;
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 4096];
    while let Ok(read @ 1..) = raw.read(&mut chunk) {
        bytes.extend_from_slice(&chunk[..read]);
    }
    parse_display_error(&bytes)
}

/// The first `wl_display.error` in `bytes`, a run of whole events.
pub(super) fn parse_display_error(bytes: &[u8]) -> Option<DisplayError> {
    let word = |at: usize| -> Option<u32> {
        Some(u32::from_ne_bytes(
            bytes.get(at..at.checked_add(4)?)?.try_into().ok()?,
        ))
    };
    let mut at = 0usize;
    while let (Some(sender), Some(size_opcode)) = (word(at), word(at + 4)) {
        let size = (size_opcode >> 16) as usize;
        if size < 8 {
            return None;
        }
        // wl_display.error: object, code, then the message string (its
        // length counts the trailing NUL).
        if sender == 1 && size_opcode & 0xffff == 0 {
            let (object, code, len) = (word(at + 8)?, word(at + 12)?, word(at + 16)? as usize);
            let text = bytes.get(at + 20..(at + 20).checked_add(len.checked_sub(1)?)?)?;
            return Some(DisplayError {
                object,
                code,
                message: String::from_utf8_lossy(text).into_owned(),
            });
        }
        at = at.checked_add(size)?;
    }
    None
}

#[cfg(test)]
mod tests;
