//! `scootlock`: scoot's screen locker, a client of `ext-session-lock-v1`.
//!
//! Locks every output, draws the lock screen from the active look over
//! scootbg's pre-blurred wallpaper, and ends the lock only after PAM
//! accepts the user's password. The binary (`main.rs`) is the CLI over
//! [`run`]; the integration tests drive [`run_with`] with scripted
//! authenticators of their own.
//!
//! ## Failing closed
//!
//! The one call that ends the lock takes an [`auth::Authenticated`], which
//! only a successful check makes (see [`auth`]). Every failure, from a
//! wrong password to a dead auth thread or a lost compositor, exits
//! without unlocking, and a locker that crashes or is killed leaves the
//! session locked: the compositor keeps it so, and accepts a new locker.
//!
//! The only `unsafe` is in [`sys`] (PAM and `getpwuid_r`); the password's
//! locked pages are scootbg-mem's, through scootui's `SecretBuf`
//! ([`secret`]).

// The allocation pins count heap allocations through this. Test-only.
#[cfg(test)]
#[global_allocator]
static COUNTING_ALLOC: scootbg_mem::CountingAlloc = scootbg_mem::CountingAlloc;

#[cfg(not(target_os = "linux"))]
compile_error!("scootlock runs on Linux only (Wayland and Linux-PAM)");

pub mod auth;
pub mod avatar;
pub mod backdrop;
pub mod band;
pub mod cli;
pub mod reader;
pub mod secret;
pub mod sys;
pub mod view;

pub use scootui::auth_screen::{bake, clock, input, layout, look};

mod lock;

pub use lock::harden;

pub use lock::{Options, exit};

use auth::Pam;

/// Lock with the real check: PAM, service `scootlock`, as the account
/// behind `getuid()`. What the binary runs, and the only authenticator it
/// can run.
pub fn run(options: &Options) -> i32 {
    lock::run(options, Pam::new)
}

/// Lock with `make_auth`'s authenticator (given the login name). For the
/// integration tests, which bring scripted authenticators compiled into
/// the test executable only; the binary never calls this.
#[doc(hidden)]
pub fn run_with<A: auth::Authenticator>(
    options: &Options,
    make_auth: impl FnOnce(std::ffi::CString) -> A,
) -> i32 {
    lock::run(options, make_auth)
}
