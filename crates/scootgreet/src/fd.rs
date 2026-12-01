//! Adopting the descriptor `--answers-fd N` names, the one `unsafe` in this
//! crate.
//!
//! Reopening `/proc/self/fd/N` instead (the safe route) is wrong three
//! ways: a socket cannot be reopened (`ENXIO`), a regular file restarts at
//! offset 0 instead of where the parent left it, and the open rechecks
//! permissions as the greeter's uid, so a root-owned 0600 file a privileged
//! parent opened for it fails with `EACCES`. That last one is the safest
//! way to hand over answers, so the descriptor is adopted as is.
//!
//! The crate denies `unsafe_code`; [`adopt_raw`] carries its one allowance,
//! and a CI gate holds the count at one.

use std::fs::File;
use std::io;
use std::os::fd::{BorrowedFd, FromRawFd as _, OwnedFd, RawFd};
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(test)]
mod tests;

/// Set by the first adoption: a descriptor is taken over once per process.
static ADOPTED: AtomicBool = AtomicBool::new(false);

/// Why a descriptor was not adopted.
#[derive(Debug)]
pub enum Error {
    /// 0, 1 or 2: the standard streams are `std`'s.
    Stdio,
    /// Not a descriptor number at all.
    Range,
    /// A second adoption in one process.
    Again,
    /// Not open (`EBADF`), or `fcntl` failed.
    NotOpen(io::Error),
}

/// Takes ownership of inherited descriptor `fd` as a [`File`], marked
/// close-on-exec. Call it before this process opens any descriptor of its
/// own, so `fd` cannot be one of them: `login::run` does so first.
pub fn adopt(fd: u32) -> Result<File, Error> {
    let raw = RawFd::try_from(fd).map_err(|_| Error::Range)?;
    if raw <= 2 {
        return Err(Error::Stdio);
    }
    if ADOPTED.swap(true, Ordering::SeqCst) {
        return Err(Error::Again);
    }
    let owned = adopt_raw(raw).map_err(Error::NotOpen)?;
    rustix::io::fcntl_setfd(&owned, rustix::io::FdFlags::CLOEXEC)
        .map_err(|error| Error::NotOpen(error.into()))?;
    Ok(File::from(owned))
}

#[allow(unsafe_code)]
fn adopt_raw(raw: RawFd) -> io::Result<OwnedFd> {
    // SAFETY: `borrow_raw` asks that `raw` stay open while the borrow
    // lives. The borrow is used for one `fcntl(F_GETFD)` and dropped; that
    // call reads no memory through the number, and on a number that is not
    // open the kernel answers `EBADF`, which returns here before any
    // ownership is taken.
    let borrowed = unsafe { BorrowedFd::borrow_raw(raw) };
    rustix::io::fcntl_getfd(borrowed)?;
    // SAFETY: `raw` is open (checked just above), above 2 (so not a
    // standard stream `std` uses), and owned by nothing else in this
    // process: `adopt` lets this run once per process, and it runs before
    // the process opens any descriptor of its own, so `raw` can only be
    // the inherited one. Ownership is taken exactly once, here.
    Ok(unsafe { OwnedFd::from_raw_fd(raw) })
}
