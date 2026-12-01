//! Zeroing a secret's bytes so the stores survive optimization.
//!
//! `slice.fill(0)` just before a buffer is freed or goes out of scope is a
//! dead store the optimizer may delete, and `core::hint::black_box` is
//! documented as best-effort only. [`wipe`] writes every byte with
//! `ptr::write_volatile`, which the compiler must emit, then a
//! `compiler_fence` so no later code is reordered before the zeros land.
//! This is what the `zeroize` crate does; it is here, in the family's one
//! audited `unsafe` crate, so the shell apps take no new dependency for
//! one loop.
//!
//! Volatile stores cannot be merged or vectorized: wiping the 1 KiB a
//! password entry holds measured about 165 ns in a release build (against
//! about 17 ns for `fill(0)`), on a clear or a drop, never per frame.

use core::ptr;
use core::sync::atomic::{Ordering, compiler_fence};

#[cfg(test)]
mod tests;

/// Zero every byte of `bytes` with volatile stores.
pub fn wipe(bytes: &mut [u8]) {
    for byte in bytes.iter_mut() {
        // SAFETY: `byte` is a `&mut u8`: non-null, aligned, valid for a
        // write of one `u8` and not aliased while this runs.
        unsafe { ptr::write_volatile(byte, 0) };
    }
    compiler_fence(Ordering::SeqCst);
}
