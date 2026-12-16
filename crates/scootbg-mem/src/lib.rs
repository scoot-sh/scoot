//! The only `unsafe` code in scootbg, and in scootbar.
//!
//! `scootbg` and `scootbar` are `#![forbid(unsafe_code)]`; everything that
//! has to be `unsafe` lives here, in small modules a reviewer can read end
//! to end:
//!
//! - [`alloc`]: the global allocator that gives every block of 128 KiB or
//!   more its own mapping, so freed heap goes back to the kernel, and the
//!   same out of line for a binary whose size counts (scootnotify);
//! - [`shm`]: the sealed-memfd buffer behind a `wl_shm` pool, with the
//!   fd closed once the compositor has its own copy;
//! - [`zeroed`]: a zeroed byte buffer that is both fallible and committed
//!   only as it is written, for decoders' output;
//! - [`file`]: a file mapped read-only for the process's life, only where
//!   it is a root-owned, unwritable file on a read-only mount (scootbar's font;
//!   scootbg does not use it);
//! - [`stop`]: SIGTERM, SIGINT and SIGHUP as a request the daemon's poll
//!   loop acts on, with a limit on how long it may take (scootbg only).
//! - `wipe` (feature `wipe`): zeroing a secret's bytes with volatile
//!   stores the optimizer cannot remove;
//! - `locked` (feature `locked`): [`LockedRegion`](locked::LockedRegion),
//!   a small mapping that is `mlock`ed and `MADV_DONTDUMP`, wiped and
//!   unmapped on drop, for a password and the frame built from it
//!   (scootgreet, a lock screen). Both features are off by default, so
//!   scootbg and scootbar do not build them.
//! - [`count`]: a counting global allocator for tests that pin an
//!   allocation-free path (scootbar's warm tick), forwarding everything to
//!   the system allocator, and able to refuse blocks past a size, for tests
//!   of what a refused allocation does.
//!
//! Every `unsafe` block carries a `// SAFETY:` argument and holds exactly
//! one unsafe operation (clippy's `undocumented_unsafe_blocks` and
//! `multiple_unsafe_ops_per_block`, both denied in `Cargo.toml`). The design
//! and its review are in
//! `https://linear.app/yackey-labs/issue/YAC-1095` §11.
//!
//! Pure Rust: `rustix` on its `linux_raw` backend, no `libc` crate. Linux
//! only.

// Off Linux, say so plainly: this is the first error a build of scootbg or
// scootbar (or of the whole workspace on a Mac) reports. rustc goes on to
// report `rustix`'s missing Linux-only items after it, so read the first.
#[cfg(not(target_os = "linux"))]
compile_error!(
    "scootbg-mem, scootbg and scootbar run on Linux only; on a Mac, \
     cargo check --workspace --exclude scootbar --exclude scootbg --exclude scootbg-mem \
     (dev/README.md)"
);

pub mod alloc;
pub mod count;
pub mod file;
#[cfg(feature = "locked")]
pub mod locked;
pub mod shm;
pub mod stop;
#[cfg(feature = "wipe")]
pub mod wipe;
pub mod zeroed;

pub use alloc::{CompactLargeAlloc, LargeAlloc};
pub use count::{CountingAlloc, count_allocations, refuse_from};
#[cfg(feature = "locked")]
pub use locked::{LockedRegion, Protection};
pub use shm::{ShmBuffer, ShmError};
#[cfg(feature = "wipe")]
pub use wipe::wipe;
pub use zeroed::zeroed_bytes;
