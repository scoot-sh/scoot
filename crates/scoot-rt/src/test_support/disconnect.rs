//! For tests only: closing a socket or a pipe so the other side knows now.
//!
//! Dropping a handle closes one file descriptor, not what it refers to.
//! While another test thread of the same process is starting a child, that
//! child holds a copy of every fd (close-on-exec ones included) from its fork
//! until its exec, so a dropped listener can still accept and a dropped peer
//! has not hung up yet. nextest runs one test per process and never sees it;
//! the one-process `cargo test` does.
//!
//! A socket can be shut down, which acts on the socket itself and so reaches
//! every copy ([`hang_up`], [`stale_socket`], [`HangUpOnDrop`]). A pipe, or
//! an end that only the code under test closes, can only be waited for
//! ([`wait_for_hang_up`]).

use std::os::fd::AsFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::Errno;
use rustix::net::{Shutdown, shutdown};

/// Shuts `socket` down, then drops it: a stream's peer sees the hang-up at
/// once, and a listener refuses every later dial (Linux).
///
/// # Panics
///
/// If `socket` cannot be shut down (it is not a socket).
#[track_caller]
pub fn hang_up(socket: impl AsFd) {
    shutdown(&socket, Shutdown::Both).expect("the socket shuts down");
}

/// Leaves a socket file at `path` that refuses every dial, as a killed
/// daemon's does.
///
/// # Panics
///
/// If the socket cannot be bound there.
#[track_caller]
pub fn stale_socket(path: impl AsRef<Path>) {
    hang_up(UnixListener::bind(path).expect("the stale socket binds"));
}

/// How long [`wait_for_hang_up`] gives a child to exec, far past what one
/// takes.
const HANG_UP_PATIENCE: Timespec = Timespec {
    tv_sec: 10,
    tv_nsec: 0,
};

/// Waits until the other side of `end`, a pipe end or a stream socket, is
/// closed by every holder of it.
///
/// # Panics
///
/// If it is still open after 10 seconds.
#[track_caller]
pub fn wait_for_hang_up(end: impl AsFd) {
    // `HUP` and `ERR` are reported whatever is asked for.
    let mut fds = [PollFd::new(&end, PollFlags::empty())];
    loop {
        match poll(&mut fds, Some(&HANG_UP_PATIENCE)) {
            Err(Errno::INTR) => {}
            Err(error) => panic!("polling for the hang-up: {error}"),
            Ok(_) => break,
        }
    }
    assert!(
        fds[0].revents().intersects(PollFlags::HUP | PollFlags::ERR),
        "the other side never closed"
    );
}

/// Hangs a socket up when dropped. Moved into a test client's thread, it
/// makes the thread's end a disconnect the server sees at once.
#[must_use = "the socket is hung up when this is dropped"]
pub struct HangUpOnDrop(UnixStream);

impl HangUpOnDrop {
    /// Holds a second handle on `socket`.
    ///
    /// # Panics
    ///
    /// If the handle cannot be made.
    #[track_caller]
    pub fn new(socket: &UnixStream) -> Self {
        Self(socket.try_clone().expect("a second handle on the socket"))
    }
}

impl Drop for HangUpOnDrop {
    fn drop(&mut self) {
        // The other side may have closed it already.
        let _ = shutdown(&self.0, Shutdown::Both);
    }
}

// Linux only: elsewhere a listener cannot be shut down.
#[cfg(all(test, target_os = "linux"))]
mod tests;
