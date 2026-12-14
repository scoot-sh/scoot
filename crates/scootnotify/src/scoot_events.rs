//! The daemon's one subscription to scoot's events: `toast` (scoot's own
//! confirmations, drawn on the toast surface) and `accessibility` (reduced
//! transparency, handed to the popup's frost). One non-blocking connection
//! on the daemon's poll, no thread.
//!
//! One connection, not one each: the frost would otherwise dial its own
//! (`scootui::frost::Frost::new`), and the toasts used to ride a blocking
//! thread with a socketpair to wake the loop and a dup of the stream, five
//! fds and a thread for two rare, tiny messages. Both kinds are silent at
//! idle, so the connection costs no wakeups.
//!
//! **Degrading.** An older scoot that does not know `toast` refuses the
//! whole subscription; the link then asks again for `accessibility` alone,
//! once, and toasts are off. A refusal of that too, a line too long to be
//! an event, or scoot closing the connection ends the link for the
//! daemon's life: the setting reads as off, as it does without scoot. No
//! retry: scoot binds its socket before it exports `WAYLAND_DISPLAY`, so a
//! daemon that found the compositor found the socket, and a scoot that
//! goes away takes the Wayland connection (and so this daemon) with it.
//! On a compositor that is not scoot there is no socket and no link.
//!
//! The lines are decoded by [`wire`], not `scoot_ipc::Response`, whose
//! decoder for everything scoot can send would grow the binary by about a
//! fifth. A missed toast is accepted: it is a transient confirmation, not
//! state.

use std::io::{ErrorKind, Read, Write};
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

use rustix::net::{AddressFamily, SocketAddrUnix, SocketFlags, SocketType, connect, socket_with};
use scoot_ipc::Toast;

use wire::Message;

#[cfg(test)]
mod tests;
mod wire;

/// The longest line taken: a toast is one line of text and a few fields,
/// so anything past this is not an event and ends the link.
pub(crate) const MAX_LINE: usize = 16 * 1024;

/// The subscription, while scoot holds it.
pub struct Events {
    /// scoot's socket, for the one re-subscribe without `toast`.
    path: PathBuf,
    link: Option<Link>,
    /// Whether the link asked for toasts (false after an older scoot
    /// refused them).
    toasts: bool,
    /// The last reduced-transparency value scoot sent; off without scoot.
    reduce: bool,
}

struct Link {
    stream: UnixStream,
    /// Bytes of a line not yet complete.
    pending: Vec<u8>,
}

/// What one read found wrong with the link.
enum Lost {
    /// scoot answered the subscription with an error.
    Refused,
    /// scoot closed the connection, or sent what no event is.
    Gone,
}

impl Events {
    /// Subscribes on this session's scoot (`SCOOT_SOCKET`, else
    /// `$XDG_RUNTIME_DIR/scoot.sock`): `None` without a scoot listening.
    pub fn connect() -> Option<Self> {
        let path = scootui::frost::socket_path(
            std::env::var_os("SCOOT_SOCKET"),
            std::env::var_os("XDG_RUNTIME_DIR"),
        )?;
        Self::connect_at(&path)
    }

    /// [`Events::connect`] on an explicit socket path.
    pub fn connect_at(path: &Path) -> Option<Self> {
        let link = Link::open(path, true)?;
        Some(Self {
            path: path.to_path_buf(),
            link: Some(link),
            toasts: true,
            reduce: false,
        })
    }

    /// The fd to poll for readability, while the link lives.
    pub fn fd(&self) -> Option<BorrowedFd<'_>> {
        self.link.as_ref().map(|link| link.stream.as_fd())
    }

    /// Whether toasts are subscribed (false after an older scoot refused
    /// them, or once the link is gone).
    pub fn toasts_on(&self) -> bool {
        self.toasts && self.link.is_some()
    }

    /// The reduced-transparency setting as scoot last sent it.
    pub fn reduce_transparency(&self) -> bool {
        self.reduce
    }

    /// Takes what is waiting, without blocking: pushes each toast onto
    /// `toasts` (the caller's buffer, reused across turns) and returns the
    /// reduced-transparency setting when it changed.
    pub fn service(&mut self, toasts: &mut Vec<Toast>) -> Option<bool> {
        let link = self.link.as_mut()?;
        let was = self.reduce;
        match link.read(toasts, &mut self.reduce) {
            Ok(()) => {}
            Err(Lost::Refused) if self.toasts => {
                // An older scoot that does not know `toast`: keep the
                // setting, give up the toasts.
                scoot_rt::print::warn(format_args!(
                    "scootnotify: scoot refused the toast subscription; no scoot toasts"
                ));
                self.toasts = false;
                self.link = Link::open(&self.path, false);
                if self.link.is_none() {
                    self.reduce = false;
                }
            }
            Err(lost) => {
                // Said once: scoot drops a subscriber that stops reading,
                // and a daemon started against a stale socket loses it.
                scoot_rt::print::warn(format_args!(
                    "scootnotify: scoot's event subscription {}; \
                     toasts and reduced transparency are off until a restart",
                    match lost {
                        Lost::Refused => "was refused",
                        Lost::Gone => "is gone",
                    }
                ));
                self.link = None;
                self.reduce = false;
            }
        }
        (self.reduce != was).then_some(self.reduce)
    }
}

/// The line a refused connect to scoot's socket is worth, if any. Only a
/// full backlog (`EAGAIN`: scoot is there but busy) says one, since nothing
/// retries it; a missing or refusing socket is no scoot, which is quiet.
fn connect_warning(error: rustix::io::Errno) -> Option<&'static str> {
    (error == rustix::io::Errno::AGAIN).then_some(
        "scootnotify: scoot's socket is busy; toasts and reduced transparency are off until a restart",
    )
}

impl Link {
    /// Connects without blocking and subscribes: `None` without a scoot
    /// listening.
    fn open(path: &Path, toasts: bool) -> Option<Self> {
        let address = SocketAddrUnix::new(path).ok()?;
        let fd: OwnedFd = socket_with(
            AddressFamily::UNIX,
            SocketType::STREAM,
            SocketFlags::CLOEXEC | SocketFlags::NONBLOCK,
            None,
        )
        .ok()?;
        if let Err(error) = connect(&fd, &address) {
            if let Some(line) = connect_warning(error) {
                scoot_rt::print::warn(format_args!("{line}"));
            }
            return None;
        }
        let stream = UnixStream::from(fd);
        let line = if toasts {
            wire::SUBSCRIBE
        } else {
            wire::SUBSCRIBE_SETTING
        };
        // A few dozen bytes on a fresh socket: the buffer takes them whole.
        (&stream).write_all(line).ok()?;
        Some(Self {
            stream,
            pending: Vec::with_capacity(256),
        })
    }

    /// Reads what is waiting and handles every complete line: toasts onto
    /// `toasts`, the setting into `reduce`.
    fn read(&mut self, toasts: &mut Vec<Toast>, reduce: &mut bool) -> Result<(), Lost> {
        let mut chunk = [0_u8; 1024];
        let mut closed = false;
        loop {
            match (&self.stream).read(&mut chunk) {
                Ok(0) => {
                    closed = true;
                    break;
                }
                Ok(read) => self.pending.extend_from_slice(&chunk[..read]),
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(_) => return Err(Lost::Gone),
            }
            // Lines are handled as they complete, so only an unterminated
            // one can grow this past a line.
            self.take_lines(toasts, reduce)?;
            if self.pending.len() > MAX_LINE {
                return Err(Lost::Gone);
            }
        }
        self.take_lines(toasts, reduce)?;
        if closed {
            return Err(Lost::Gone);
        }
        Ok(())
    }

    /// Handles each complete line in `pending`, keeping the partial tail.
    fn take_lines(&mut self, toasts: &mut Vec<Toast>, reduce: &mut bool) -> Result<(), Lost> {
        let mut start = 0;
        while let Some(end) = self.pending[start..].iter().position(|&b| b == b'\n') {
            let line = &self.pending[start..start + end];
            start += end + 1;
            match wire::decode(line) {
                Some(Message::Error {}) => return Err(Lost::Refused),
                Some(Message::Accessibility {
                    reduce_transparency,
                }) => *reduce = reduce_transparency,
                Some(Message::Toast(toast)) => toasts.push(toast),
                // The subscribed reply, a kind this build does not act on,
                // or a line that is no message: skipped.
                Some(Message::Subscribed {} | Message::Other) | None => {}
            }
        }
        self.pending.drain(..start);
        Ok(())
    }
}
