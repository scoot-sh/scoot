//! The password's memory: scootui's [`SecretBuf`] in locked pages, with
//! scootlock's one rule on top: **no locked region, no lock screen**.
//!
//! Two buffers hold the secret: the field's, which the
//! [`PasswordEntry`](scootui::entry::PasswordEntry) types into, and the
//! auth thread's copy, which PAM reads. Both come from [`locked`], so both
//! are a `scootbg_mem::LockedRegion` underneath:
//!
//! - `mlock`ed: the bytes never reach swap. An unprivileged process may
//!   lock `RLIMIT_MEMLOCK` (8 MiB by default on current kernels), far more
//!   than the two pages asked for. When the kernel still refuses, the
//!   caller warns once ([`weakness`]) and goes on: refusing to lock the
//!   screen over swap hygiene would be the worse failure.
//! - `MADV_DONTDUMP`: a core dump leaves the pages out (scootlock aborts
//!   on panic, and is undumpable besides: `lock::harden`).
//! - `MADV_WIPEONFORK`: a PAM module that forks (`pam_exec`, a helper
//!   like `unix_chkpwd`) gets zeroed pages in the child.
//! - Wiped with volatile stores on every clear and on drop, unmapped
//!   after; `Debug` prints the protection flags, never a byte or a length.
//!
//! [`SecretBuf::locked`] never fails: when the region cannot be mapped at
//! all it falls back to the heap, which is right for a greeter that must
//! not strand a login. A lock screen holds the password for as long as the
//! session is locked, so scootlock refuses the fallback instead
//! ([`NoRegion`]) and does not lock: the session stays as it was, and the
//! failure is said.

use scootui::entry::{SecretBuf, SecretProtection, SecretStorage};

#[cfg(test)]
mod tests;

/// The largest secret, in bytes: the field's capacity and the auth
/// thread's copy. Four times what Linux-PAM accepts as one response
/// (`PAM_MAX_RESP_SIZE`, 512).
pub const MAX_SECRET_BYTES: usize = 1024;

/// The kernel would not map a region for the secret (out of memory or
/// address space): scootlock refuses to start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoRegion;

impl std::fmt::Display for NoRegion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("no locked memory region for the password could be mapped")
    }
}

/// `cap` zero bytes in a locked, never-dumped, wiped-on-fork region, or
/// [`NoRegion`] when the region could not be mapped (never the heap).
pub fn locked(cap: usize) -> Result<SecretBuf, NoRegion> {
    let buf = SecretBuf::locked(cap);
    require_region(buf.protection())?;
    Ok(buf)
}

/// Whether a buffer with `protection` may hold scootlock's secret: only in
/// a mapped region, never on the heap.
pub fn require_region(protection: SecretProtection) -> Result<(), NoRegion> {
    match protection.storage {
        SecretStorage::Region => Ok(()),
        SecretStorage::Heap | SecretStorage::HeapFallback => Err(NoRegion),
    }
}

/// What a region's `protection` lacks, in words for one warning (naming
/// no byte of the secret), or `None` when it has everything.
pub fn weakness(protection: SecretProtection) -> Option<&'static str> {
    if !protection.locked {
        Some("cannot be locked into memory (RLIMIT_MEMLOCK); it may be swapped out")
    } else if !protection.dont_dump {
        Some("cannot be left out of core dumps (MADV_DONTDUMP refused)")
    } else if !protection.wipe_on_fork {
        Some("is not wiped in forked children (MADV_WIPEONFORK refused)")
    } else {
        None
    }
}
