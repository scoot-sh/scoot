//! How far a client may fall behind on the events scoot sends it before
//! it is disconnected.
//!
//! wayland-backend queues each client's outgoing events in a userspace
//! buffer and writes it to the client's socket when the loop flushes. When
//! the kernel's socket buffer is full (the client has not read for a while)
//! a new event has to fit in the userspace buffer, and when it cannot, the
//! backend disconnects the client (`DisconnectReason::ConnectionClosed`).
//! The buffer's default cap is 4 KiB, libwayland's historical size: a few
//! hundred pointer events. A client that is briefly slower than the input
//! stream (a debug build, a loaded box, its own logging, a burst of
//! injected input over the IPC) was disconnected mid-burst, and, if it then
//! sat quiet, kept a socket nobody read until another client's request ran
//! the backend's cleanup: a bar alive in `poll` and deaf to the pointer.
//!
//! The buffer grows on demand (doubling, from 4 KiB) up to
//! [`CLIENT_BUFFER_MAX`], the public knob wayland-server has for this
//! (`Display::set_default_max_buffer_size`, libwayland's
//! `wl_display_set_default_max_buffer_size`). Memory is only taken while
//! a client is behind, and the cap still bounds what one client that never
//! reads can make scoot hold.

use smithay::reexports::wayland_server::Display;

#[cfg(test)]
mod tests;

/// The most outgoing bytes scoot queues for one client that is not reading:
/// 1 MiB, about 37 000 pointer motions (a 20-byte `motion` plus an 8-byte
/// `frame` each), over half a minute of a 1000 Hz mouse over a client that
/// has stopped reading.
pub(crate) const CLIENT_BUFFER_MAX: usize = 1 << 20;

/// Applies scoot's client buffer cap to `display`: before any client is
/// accepted, since a client keeps the cap it was created with.
pub(crate) fn configure<D>(display: &Display<D>) {
    display
        .handle()
        .set_default_max_buffer_size(CLIENT_BUFFER_MAX);
}
