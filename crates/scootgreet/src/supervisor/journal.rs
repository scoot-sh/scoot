//! The journal, for what the login screen says on stderr.
//!
//! greetd gives its greeter the VT as stderr, and cage covers the VT: a
//! warning written there (no font, a setting not used, a power command that
//! failed) is seen by nobody. So the supervisor connects cage's stderr, and
//! through it the greeter's, to journald's stream socket, as systemd does
//! for a service's (`systemd-cat` speaks the same protocol): each line is
//! a journal entry tagged [`IDENTIFIER`]. With no socket (no systemd, a
//! test), stderr stays what greetd gave.
//!
//! The supervisor's own lines go to both: the VT, where the text login that
//! follows shows them, and the journal, each over a connection of its own.
//!
//! **Never in the way of the login.** Connecting cannot wait: the socket
//! is made non-blocking, so a journald with a full queue is no journal. The
//! supervisor's lines stay non-blocking and are dropped rather than waited
//! for. The login screen's stream is blocking, as a service's is (a
//! program may abort on a write that fails for want of room, Rust's
//! `eprintln!` does); a journald that stops reading stalls the screen at its
//! next line, and the supervisor's heartbeat then ends it in a text login.

use std::io::{self, Write};
use std::os::fd::OwnedFd;
use std::path::Path;

use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};
use rustix::net::{AddressFamily, Shutdown, SocketAddrUnix, SocketFlags, SocketType};

#[cfg(test)]
mod tests;

/// journald's stream socket.
pub const SOCKET: &str = "/run/systemd/journal/stdout";
/// The tag every line carries: `journalctl -t scootgreet`.
pub const IDENTIFIER: &str = "scootgreet";
/// The level of a line with no `<N>` prefix (cage's, the supervisor's own):
/// warning, since what they say on stderr is what went wrong.
const PRIORITY: u8 = 4;

/// A connected stream for the login screen's stderr, blocking; `None` when
/// `socket` does not answer at once.
pub fn stream(socket: &Path) -> Option<OwnedFd> {
    let fd = connect(socket)?;
    let flags = fcntl_getfl(&fd).ok()?;
    fcntl_setfl(&fd, flags - OFlags::NONBLOCK).ok()?;
    Some(fd)
}

/// Sends `line` (one or more whole lines) on a connection of its own,
/// without waiting: lost, never late, when journald is not ready for it.
pub fn send(socket: &Path, line: &[u8]) {
    if let Some(fd) = connect(socket) {
        let _ = rustix::io::write(&fd, line);
    }
}

/// Connects without waiting and sends the stream's header; non-blocking.
fn connect(socket: &Path) -> Option<OwnedFd> {
    let address = SocketAddrUnix::new(socket).ok()?;
    let fd = rustix::net::socket_with(
        AddressFamily::UNIX,
        SocketType::STREAM,
        SocketFlags::CLOEXEC | SocketFlags::NONBLOCK,
        None,
    )
    .ok()?;
    // A full queue is EAGAIN at once on a non-blocking Unix socket.
    rustix::net::connect(&fd, &address).ok()?;
    // Nothing is ever read back.
    let _ = rustix::net::shutdown(&fd, Shutdown::Read);
    let header = header();
    // A fresh socket's buffer takes the header whole, or it is no journal.
    match rustix::io::write(&fd, header.as_bytes()) {
        Ok(n) if n == header.len() => Some(fd),
        _ => None,
    }
}

/// The stream's header: identifier, unit (none), the level of a line with
/// no prefix, that a line may start with its own `<N>` level (the login
/// screen's do, `crate::say`; cage's do not), and whether to forward to
/// syslog, the kernel log and the console (no).
fn header() -> String {
    format!("{IDENTIFIER}\n\n{PRIORITY}\n1\n0\n0\n0\n")
}

/// Writes to `console` and sends the same bytes to the journal at
/// `socket`: the supervisor's own lines. Each `write` is one line, as
/// `login::Say` writes them.
pub struct Tee<'a, W: Write> {
    pub console: &'a mut W,
    pub socket: &'a Path,
}

impl<W: Write> Write for Tee<'_, W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        // The console first: it is what a person at the machine reads.
        let written = self.console.write_all(bytes);
        send(self.socket, bytes);
        written.map(|()| bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.console.flush()
    }
}
