//! Keeping one client from holding the compositor: a client that writes
//! requests without pause must not stop scoot from serving every other
//! client, its input and its timers.
//!
//! wayland-backend's `dispatch_all_clients` (what Smithay's
//! `Display::dispatch_clients` calls) reads a client's socket until it is
//! empty and then polls again until no client is ready, so it did not
//! return while one client kept writing. scoot calls the forked backend's
//! `dispatch_all_clients_bounded` instead (`dev/forks.md`): one poll, each
//! ready client's socket read at most once, every complete request read
//! dispatched. What a busy client has not had read stays in its socket and
//! keeps the backend's poll fd readable, so the display source, registered
//! level-triggered, runs again on the next loop iteration, after the other
//! sources that are ready.
//!
//! - **A well-behaved client** is served as before: its requests are never
//!   dropped, reordered or held back while it has something to send.
//! - **A client that writes without pause** is slowed down, never
//!   disconnected: it gets one socket read (at most 4 KiB of requests, the
//!   backend's input buffer) per wakeup, in order, and the kernel blocks its
//!   writes once its socket is full. A flood of replies it never reads is
//!   still bounded by the client buffer cap (`client_buffer.rs`) and waited
//!   on by `client_flush.rs`, as before.
//! - **Idle**, nothing changes: the poll fd is readable only while some
//!   client has unread data, so the source wakes no more often than before.
//! - **XWayland** is a client of the same display and goes through the same
//!   dispatch.

use smithay::reexports::wayland_server::Display;

use super::state::State;

#[cfg(test)]
mod tests;

/// Dispatches the clients that are ready now, reading each one's socket at
/// most once. Call it whenever the display's poll fd is readable.
pub(crate) fn dispatch_clients(
    display: &mut Display<State>,
    state: &mut State,
) -> std::io::Result<usize> {
    display.backend().dispatch_all_clients_bounded(state)
}
