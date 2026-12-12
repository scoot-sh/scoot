//! Local time without libc: which zone is in force, read the way glibc
//! reads it ([`zone`]), and M0's TZif reader that turns an instant into a
//! local civil time in it ([`tzif`]). Moved from scootbar's clock so the
//! bar's clock and scootnotify's card times share one copy.
//!
//! [`wall`] turns a local time of day into an instant, across
//! daylight-saving changes (scootnotify's quiet hours, scootbg's times of
//! day).
//!
//! `zone` is Linux-only (`statx`), like its users; `tzif` and `wall` are
//! pure and build anywhere, which the macOS check of this crate relies on.

pub mod tzif;
pub mod wall;
#[cfg(target_os = "linux")]
pub mod zone;
