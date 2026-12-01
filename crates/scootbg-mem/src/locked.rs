//! A small region of memory for a secret: never swapped, never in a core
//! dump, and zeroed before it is unmapped.
//!
//! [`LockedRegion::new`] maps fresh anonymous pages (the requested length
//! rounded up to the page size: 4 KiB on x86, 16 KiB on Asahi), then
//!
//! - `mlock`s them, so the kernel never writes them to swap;
//! - `madvise(MADV_DONTDUMP)`s them, so a core dump leaves them out;
//!
//! and on drop zeroes them with volatile stores ([`crate::wipe`]), unlocks
//! and unmaps them. A password entry's bytes and the frame built from them
//! (scootgreet's `post_auth_message_response`, a lock screen's PAM reply)
//! each live in one; `dev/design/scootgreet.md` ("The secret's path") has
//! the design.
//!
//! **Degrade, never fail.** `mlock` is refused under a low
//! `RLIMIT_MEMLOCK` (`EAGAIN`/`ENOMEM`) or by a policy (`EPERM`). A login
//! screen that refused to start over that would strand the user, so the
//! region is still returned, unlocked, and [`LockedRegion::is_locked`]
//! says so: the caller logs one warning (naming no secret) and goes on. The
//! same holds for `MADV_DONTDUMP` ([`LockedRegion::is_dont_dump`]). Only
//! the mapping itself failing (out of memory, address space) is an error.
//!
//! **Not `mlockall`.** It would lock every later allocation too, and under
//! an unprivileged 8 MiB `RLIMIT_MEMLOCK` turn ordinary allocations into
//! failures, which is an abort at the login screen.
//!
//! **What locking does not cover.** Hibernation writes locked pages into
//! the hibernation image. Another process of the same uid can read the
//! pages through `ptrace` or `/proc/PID/mem` unless the app sets
//! `PR_SET_DUMPABLE` to 0, which is the app's job, not this type's.
//!
//! **`memfd_secret` is not used.** It removes the pages from the kernel's
//! own direct map, which is stronger, but it needs `secretmem.enable` on
//! some kernels and fails outright where it is missing, and it would
//! still need this path as the fallback. It is the next step if the
//! threat model ever needs it.
//!
//! The type holds a raw pointer and so is neither `Send` nor `Sync`: the
//! shell apps run one thread, and a secret has no reason to cross one.

use core::ffi::c_void;
use core::ptr::{self, NonNull};
use std::io;

use rustix::mm::{Advice, MapFlags, ProtFlags, madvise, mlock, mmap_anonymous, munlock, munmap};

use crate::wipe::wipe;

#[cfg(test)]
mod tests;

/// A fixed-length, page-backed byte region that is locked in RAM, left out
/// of core dumps, and wiped and unmapped on drop. See the module docs.
pub struct LockedRegion {
    /// The mapping's start; dangling when `map_len` is 0 (nothing mapped).
    ptr: NonNull<u8>,
    /// The bytes [`LockedRegion::as_bytes`] exposes, as asked for.
    len: usize,
    /// The mapping's length: `len` rounded up to the page size, or 0.
    map_len: usize,
    locked: bool,
    dont_dump: bool,
}

// Prints the flags only: never the bytes (a derived `Debug` on a type
// holding a secret is how secrets reach logs and panic messages).
impl core::fmt::Debug for LockedRegion {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("LockedRegion")
            .field("locked", &self.locked)
            .field("dont_dump", &self.dont_dump)
            .finish_non_exhaustive()
    }
}

impl LockedRegion {
    /// `len` zero bytes in fresh pages, locked and excluded from core dumps
    /// where the kernel allows it (see [`LockedRegion::is_locked`]).
    /// `len` 0 maps nothing and is a valid, empty region.
    ///
    /// # Errors
    ///
    /// Only when the mapping cannot be made (out of memory or address
    /// space), or `len` rounded up to a page overflows.
    pub fn new(len: usize) -> io::Result<Self> {
        if len == 0 {
            return Ok(Self {
                ptr: NonNull::dangling(),
                len: 0,
                map_len: 0,
                // Nothing is held, so nothing can reach swap or a dump.
                locked: true,
                dont_dump: true,
            });
        }
        let page = rustix::param::page_size();
        let map_len = len
            .checked_next_multiple_of(page)
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        // SAFETY: a fresh private anonymous mapping at an address of the
        // kernel's choosing (null hint, no `MAP_FIXED`), so nothing that
        // exists is replaced; `map_len` is non-zero.
        let mapped = unsafe {
            mmap_anonymous(
                ptr::null_mut(),
                map_len,
                ProtFlags::READ | ProtFlags::WRITE,
                MapFlags::PRIVATE,
            )
        }?;
        let Some(ptr) = NonNull::new(mapped.cast::<u8>()) else {
            // `mmap` never returns null without `MAP_FIXED`; were it to,
            // the region would be unusable, and there is nothing to unmap
            // that we could name.
            return Err(io::Error::from(io::ErrorKind::OutOfMemory));
        };
        // SAFETY: `mapped..mapped + map_len` is the mapping just made and
        // owned by nothing else; `mlock` changes no byte of it, only
        // whether the kernel may page it out.
        let locked = unsafe { mlock(mapped, map_len) }.is_ok();
        // SAFETY: the same range; `MADV_DONTDUMP` sets a flag on the
        // mapping and changes no byte of it.
        let dont_dump = unsafe { madvise(mapped, map_len, Advice::LinuxDontDump) }.is_ok();
        // Anonymous pages arrive zeroed, so there is nothing to clear here.
        Ok(Self {
            ptr,
            len,
            map_len,
            locked,
            dont_dump,
        })
    }

    /// The region's bytes: all `len` of them, as last written.
    pub fn as_bytes(&self) -> &[u8] {
        // SAFETY: `ptr` starts `len` readable, initialized bytes (anonymous
        // pages are zero-filled; `len <= map_len`), or is dangling and
        // well-aligned with `len` 0; `&self` rules out a live `&mut`.
        unsafe { core::slice::from_raw_parts(self.ptr.as_ptr(), self.len) }
    }

    /// The region's bytes, writable.
    pub fn as_mut_bytes(&mut self) -> &mut [u8] {
        // SAFETY: as in `as_bytes`, plus writable (`PROT_WRITE`), and
        // `&mut self` makes this the only reference into the region.
        unsafe { core::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.len) }
    }

    /// The length asked for (not the page-rounded mapping's).
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Whether `mlock` succeeded, so no byte here can be written to swap.
    /// False under a low `RLIMIT_MEMLOCK` or a refusing policy: the region
    /// works the same, without that guarantee.
    pub fn is_locked(&self) -> bool {
        self.locked
    }

    /// Whether `MADV_DONTDUMP` took, so a core dump leaves these pages out.
    pub fn is_dont_dump(&self) -> bool {
        self.dont_dump
    }

    /// Zero every byte (volatile stores, [`crate::wipe`]).
    pub fn wipe(&mut self) {
        wipe(self.as_mut_bytes());
    }
}

impl Drop for LockedRegion {
    fn drop(&mut self) {
        self.wipe();
        if self.map_len == 0 {
            return;
        }
        let start = self.ptr.as_ptr().cast::<c_void>();
        if self.locked {
            // SAFETY: the range this region mapped and locked, which no
            // reference outlives (`&mut self`, in drop). Unmapping below
            // unlocks anyway; doing it first keeps the lock count exact if
            // the unmap were refused. A refusal leaves it locked and
            // changes no byte, so it is ignored.
            let _ = unsafe { munlock(start, self.map_len) };
        }
        // SAFETY: the range this region mapped, page-aligned (`mmap`'s
        // result) and `map_len` long; no reference into it outlives this
        // call (`&mut self`, in drop), and nothing touches it afterwards.
        // A refusal (impossible for a range we mapped) leaks zeroed pages.
        let _ = unsafe { munmap(start, self.map_len) };
    }
}
