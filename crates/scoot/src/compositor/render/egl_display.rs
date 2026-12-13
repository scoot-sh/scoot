//! One EGL display per EGL device, kept for the life of the process.
//!
//! # Why scoot keeps them
//!
//! Smithay's `EGLDisplay::new` (pinned fork rev, `backend/egl/display.rs`)
//! tracks every display it has opened in a process-wide set of weak handles
//! keyed by the raw `EGLDisplay`, because `eglGetPlatformDisplay` hands back
//! the same display for the same device. Under that set's lock it drops the
//! dead entries, finds the live one for the display it just got, and
//! `upgrade().unwrap()`s it. Nothing stops another thread from dropping that
//! display's last strong reference -- its last GLES backend -- between those
//! two steps, since a drop does not take the lock. The `upgrade` then returns
//! `None` and panics *while holding the lock*, which poisons it, and every
//! `EGLDisplay::new` after that in the process panics on the poisoned lock.
//! That drop also runs `eglTerminate` on the display another thread may be
//! initializing.
//!
//! The compositor builds and drops its GLES backends on one thread (`State`
//! is single-threaded), so it cannot meet this. One-process `cargo test`
//! can, and did: its GLES tests build and drop backends on many threads.
//!
//! Holding one strong reference per device here closes both windows at the
//! source: a display opened through [`shared_display`] never loses its last
//! reference, so Smithay's set never holds a dead entry for it, and it is
//! never terminated while the process runs. Every build after the first on a
//! device gets a clone, so Smithay's display setup -- and its lock -- is
//! reached once per device, under this module's lock.
//!
//! # What it costs
//!
//! A display is never terminated before the process exits. The compositor
//! keeps its renderer's display for the whole session anyway; what is new is
//! that a device whose display opened but whose context or renderbuffer then
//! failed (the next candidate is tried; see `gles.rs`) keeps that display
//! too. That is at most one per EGL device, and the device list is fixed for
//! the life of the process (see `GlesDevice`).

use std::sync::{Mutex, MutexGuard, PoisonError};

use smithay::backend::egl::{EGLDevice, EGLDisplay, Error};

use super::gles::GlesDevice;

/// Every display opened through [`shared_display`], one per device.
///
/// A `Vec`, not a map: it holds one entry per EGL device that has been
/// built on, which is one or two on every machine scoot runs on.
static DISPLAYS: Mutex<Vec<(GlesDevice, EGLDisplay)>> = Mutex::new(Vec::new());

/// The registry, locked.
///
/// A poisoned lock is taken as it is: nothing here can be left half-done by
/// a panic (an entry is pushed whole or not at all), so one panic on some
/// thread must not turn every later GLES build into another.
fn registry() -> MutexGuard<'static, Vec<(GlesDevice, EGLDisplay)>> {
    DISPLAYS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The EGL display for `device`, opening it on the first call for that
/// device and handing out a clone of the same display on every call after.
///
/// `identity` must be `GlesDevice::of(&device)`; the caller has it already.
/// A failure to open is returned and nothing is kept, so the next call for
/// the device tries again.
pub(super) fn shared_display(device: EGLDevice, identity: GlesDevice) -> Result<EGLDisplay, Error> {
    let mut displays = registry();
    if let Some((_, display)) = displays.iter().find(|(known, _)| *known == identity) {
        return Ok(display.clone());
    }
    // SAFETY: `EGLDisplay::new`'s contract is that nothing *else* in this
    // process calls `eglGetPlatformDisplay`/`eglTerminate` behind Smithay's
    // back, so that Smithay's own refcounting of displays stays truthful.
    // scoot only reaches EGL through Smithay, and this is the one place the
    // GLES renderer opens a display.
    let display = unsafe { EGLDisplay::new(device) }?;
    displays.push((identity, display.clone()));
    Ok(display)
}

#[cfg(test)]
mod tests;
