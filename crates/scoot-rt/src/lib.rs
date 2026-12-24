//! `scoot-rt`: the leaf `scootui`, `scoot-dbus` and the compositor depend on.
//!
//! Panic-free printing, the runtime directory, the easing curves the
//! compositor's window slides and the shell apps' card motion share, the
//! timing a look change runs at ([`fade`]: the wallpaper transition's
//! curve, which the window chrome and the bar cross-fade along), and
//! the local time zone the bar's clock and the notification cards read
//! ([`tz`]), with `std` and `rustix` only. Extracted from `scootbar` (`src/print.rs`, `src/control/paths.rs`'s
//! `runtime_dir`) so the drawing crate and the D-Bus crate share one copy
//! instead of each carrying its own. For other crates' tests only (the
//! `test-support` feature), `test_support` writes a stand-in script
//! that can be run at once, checks socket path lengths, and closes sockets
//! for real beside tests that spawn children.
//!
//! No `unsafe` here.

#![forbid(unsafe_code)]

use std::path::PathBuf;

pub mod easing;
pub mod fade;
pub mod print;
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;
pub mod tz;

/// The runtime directory: `$XDG_RUNTIME_DIR`, or its conventional
/// fallback. Unlike the control socket's directory, unset here falls back
/// instead of erroring: the session bus, the pulse socket and a
/// directory watch all wait on the fallback rather than refuse. One
/// helper for all three (the D-Bus client, the tray and the volume
/// module), so the fallback cannot drift between them.
pub fn runtime_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR")
        && !dir.is_empty()
    {
        return PathBuf::from(dir);
    }
    PathBuf::from(format!("/run/user/{}", rustix::process::getuid().as_raw()))
}
