//! Local time without libc: which zone is in force, read the way glibc
//! reads it ([`zone`]), and M0's TZif reader that turns an instant into a
//! local civil time in it ([`tzif`]). Moved from scootbar's clock so the
//! bar's clock and scootnotify's card times share one copy.
//!
//! `zone` is Linux-only (`statx`), like both of its users; `tzif` is pure
//! and builds anywhere, which the macOS check of this crate relies on.

pub mod tzif;
#[cfg(target_os = "linux")]
pub mod zone;
