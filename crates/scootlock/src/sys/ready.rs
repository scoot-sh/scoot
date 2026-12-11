//! The ready descriptor (`--ready-fd FD`): an inherited file descriptor
//! the locker writes one newline to, then closes, once the lock is up
//! (see `lock/ready.rs` for when). The caller (the Nix `scoot-locker`
//! wrapper, an s6-style supervisor) reads a line or EOF: a line means
//! locked and shown, EOF without one means the locker stopped first.
//!
//! Taken at startup, before the process opens anything of its own, so the
//! number names what the caller passed and nothing scootlock made. It is
//! made close-on-exec at once: a PAM module that runs a helper
//! (`unix_chkpwd`) never inherits the caller's pipe.

// The one `unsafe` here: turning the inherited number into a descriptor
// (`BorrowedFd::borrow_raw`, `OwnedFd::from_raw_fd`). See `take`.
#![allow(unsafe_code)]

use std::fmt;
use std::os::fd::{BorrowedFd, FromRawFd, OwnedFd, RawFd};

use rustix::fs::OFlags;
use rustix::io::{Errno, FdFlags};

/// The ready descriptor, owned: closed when dropped.
#[derive(Debug)]
pub struct ReadyFd(OwnedFd);

/// Why `--ready-fd` cannot be used.
#[derive(Debug)]
pub enum TakeError {
    /// 0, 1, 2 (or negative): the locker's own stdio.
    Stdio(RawFd),
    /// Nothing is open at that number.
    NotOpen(RawFd, Errno),
    /// Open, but not for writing.
    NotWritable(RawFd),
}

impl fmt::Display for TakeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stdio(fd) => write!(f, "--ready-fd {fd}: must be 3 or more"),
            Self::NotOpen(fd, errno) => write!(f, "--ready-fd {fd} is not open ({errno})"),
            Self::NotWritable(fd) => write!(f, "--ready-fd {fd} is not open for writing"),
        }
    }
}

impl ReadyFd {
    /// Take ownership of the inherited descriptor `raw`: check it is open
    /// and writable, and make it close-on-exec. A refused descriptor that
    /// was open is closed.
    pub fn take(raw: RawFd) -> Result<Self, TakeError> {
        if raw < 3 {
            return Err(TakeError::Stdio(raw));
        }
        // SAFETY: borrowed for one `fcntl(F_GETFD)` and dropped at once.
        // On a number with nothing open the kernel answers EBADF and
        // touches nothing; no Rust object owns this number (it is an
        // inherited descriptor named on the command line, taken before the
        // process opens anything).
        let flags = rustix::io::fcntl_getfd(unsafe { BorrowedFd::borrow_raw(raw) })
            .map_err(|errno| TakeError::NotOpen(raw, errno))?;
        // SAFETY: open (just checked) and owned by nothing else in this
        // process (as above); from here this `OwnedFd` is its only owner.
        let fd = unsafe { OwnedFd::from_raw_fd(raw) };
        let access = rustix::fs::fcntl_getfl(&fd)
            .map_err(|errno| TakeError::NotOpen(raw, errno))?
            & OFlags::RWMODE;
        if access != OFlags::WRONLY && access != OFlags::RDWR {
            return Err(TakeError::NotWritable(raw));
        }
        rustix::io::fcntl_setfd(&fd, flags | FdFlags::CLOEXEC)
            .map_err(|errno| TakeError::NotOpen(raw, errno))?;
        Ok(Self(fd))
    }

    /// Write the ready line and close the descriptor. Never fails the
    /// locker: a reader that has gone (EPIPE; Rust ignores SIGPIPE) or a
    /// full pipe is the caller's business, and the lock goes on.
    pub fn signal(self) {
        loop {
            match rustix::io::write(&self.0, b"\n") {
                Err(Errno::INTR) => continue,
                _ => return,
            }
        }
    }

    #[cfg(test)]
    pub fn is_close_on_exec(&self) -> bool {
        rustix::io::fcntl_getfd(&self.0).is_ok_and(|flags| flags.contains(FdFlags::CLOEXEC))
    }
}
