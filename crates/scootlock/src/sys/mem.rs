//! The secret's memory: a page of its own, kept out of swap and core
//! dumps, zeroed on every clear and on drop.
//!
//! The password never lives on the heap. Each [`SecretBuf`] is an
//! anonymous private mapping of whole pages, so no allocator ever hands
//! its bytes to anyone else and no `realloc` ever leaves a copy behind:
//!
//! - `mlock`ed, best effort: the bytes never reach swap. An unprivileged
//!   process may lock `RLIMIT_MEMLOCK` (8 MiB by default on current
//!   kernels, 64 KiB on old ones), far more than the two pages scootlock
//!   asks for; when it still fails the caller warns once and goes on,
//!   because refusing to lock the screen over swap hygiene would be the
//!   worse failure.
//! - `MADV_DONTDUMP`: a core dump (scootlock aborts on panic) leaves the
//!   page out.
//! - `MADV_WIPEONFORK`: a PAM module that forks (`pam_exec`, a helper
//!   like `unix_chkpwd`) gets a zeroed page in the child, not a copy of
//!   the password it was never handed.
//!
//! Zeroing is a volatile write of every byte followed by a compiler
//! fence ([`wipe`]), so the stores survive optimization even when the
//! buffer is never read again (the drop case). The `zeroize` crate does
//! the same thing; it is not used because this module already owns the
//! memory with `unsafe`, the loop is four lines, and a new crate would
//! need its own license and advisory review for those four lines.
//!
//! The coordinator's plan is to move this to a shared locked buffer in
//! `scootbg-mem`/`scootui` once that lands; [`SecretBuf`] is the whole
//! surface (one type, a handful of methods), so the swap is local.

#![allow(unsafe_code)]

use std::ffi::c_void;
use std::io;
use std::ptr::NonNull;
use std::sync::atomic::{Ordering, compiler_fence};

use rustix::mm::{Advice, MapFlags, ProtFlags};

/// Zero `bytes` with volatile stores the optimizer cannot drop, then
/// fence. For every short-lived copy of secret material outside a
/// [`SecretBuf`] too (the keyboard's per-key text buffer).
pub fn wipe(bytes: &mut [u8]) {
    for byte in bytes.iter_mut() {
        // SAFETY: `byte` is a valid, aligned, exclusive reference.
        unsafe { std::ptr::write_volatile(byte, 0) };
    }
    compiler_fence(Ordering::SeqCst);
}

/// A fixed-size secret buffer in its own locked, undumpable pages. Never
/// resized, never `Debug`-printed, zeroed on drop.
pub struct SecretBuf {
    ptr: NonNull<u8>,
    /// The usable length (what the caller asked for).
    len: usize,
    /// The mapping's length: `len` rounded up to whole pages.
    map_len: usize,
    /// Whether `mlock` succeeded (the caller warns when it did not).
    locked: bool,
}

// SAFETY: the buffer is plain memory this value owns exclusively (no
// aliasing pointer escapes except through `&`/`&mut self` borrows), so it
// may move to the auth thread like a `Box<[u8]>` would.
unsafe impl Send for SecretBuf {}

impl std::fmt::Debug for SecretBuf {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SecretBuf")
            .field("len", &self.len)
            .field("locked", &self.locked)
            .finish_non_exhaustive()
    }
}

impl SecretBuf {
    /// `len` zeroed bytes (at least one) in fresh anonymous pages. Fails
    /// only when the kernel refuses the mapping (out of memory or address
    /// space): the caller refuses to start then.
    pub fn new(len: usize) -> io::Result<Self> {
        let len = len.max(1);
        let page = rustix::param::page_size();
        let map_len = len
            .checked_next_multiple_of(page)
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        // SAFETY: a fresh anonymous private mapping at an address the
        // kernel picks; nothing else refers to it.
        let raw = unsafe {
            rustix::mm::mmap_anonymous(
                std::ptr::null_mut(),
                map_len,
                ProtFlags::READ | ProtFlags::WRITE,
                MapFlags::PRIVATE,
            )
        }?;
        let ptr = NonNull::new(raw.cast::<u8>())
            .ok_or_else(|| io::Error::from(io::ErrorKind::OutOfMemory))?;
        // SAFETY (all three): `raw` is the start of our own `map_len`-byte
        // mapping. The advice and the lock change no Rust-visible state.
        // Failures are tolerated: they weaken hygiene, never correctness.
        unsafe {
            let _ = rustix::mm::madvise(raw, map_len, Advice::LinuxDontDump);
            let _ = rustix::mm::madvise(raw, map_len, Advice::LinuxWipeOnFork);
        }
        let locked = unsafe { rustix::mm::mlock(raw, map_len) }.is_ok();
        Ok(Self {
            ptr,
            len,
            map_len,
            locked,
        })
    }

    /// Whether the pages are locked out of swap.
    pub fn mlocked(&self) -> bool {
        self.locked
    }

    /// The usable length, fixed for life.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Always false: the buffer holds at least one byte.
    pub fn is_empty(&self) -> bool {
        false
    }

    pub fn as_slice(&self) -> &[u8] {
        // SAFETY: `ptr` is valid for `len <= map_len` bytes for the life
        // of `self`, initialized (anonymous pages start zeroed), and the
        // shared borrow of `self` excludes any `&mut`.
        unsafe { std::slice::from_raw_parts(self.ptr.as_ptr(), self.len) }
    }

    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        // SAFETY: as `as_slice`, with the exclusive borrow of `self`.
        unsafe { std::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.len) }
    }

    /// Zero every byte.
    pub fn wipe(&mut self) {
        wipe(self.as_mut_slice());
    }

    /// The buffer for the life of the process: what the password entry
    /// borrows (it zeroes the slice on every clear and on its own drop).
    /// The pages stay locked and undumpable; they are never unmapped, so
    /// the `'static` borrow is sound.
    pub fn leak(self) -> &'static mut [u8] {
        let this = std::mem::ManuallyDrop::new(self);
        // SAFETY: the mapping is never unmapped (`Drop` cannot run on a
        // `ManuallyDrop`), and this is the only reference ever made to
        // it from here on.
        unsafe { std::slice::from_raw_parts_mut(this.ptr.as_ptr(), this.len) }
    }
}

impl Drop for SecretBuf {
    fn drop(&mut self) {
        self.wipe();
        let raw = self.ptr.as_ptr().cast::<c_void>();
        // SAFETY: our own mapping of `map_len` bytes; no borrow of it
        // outlives `self`, which is being dropped.
        unsafe {
            if self.locked {
                let _ = rustix::mm::munlock(raw, self.map_len);
            }
            let _ = rustix::mm::munmap(raw, self.map_len);
        }
    }
}
