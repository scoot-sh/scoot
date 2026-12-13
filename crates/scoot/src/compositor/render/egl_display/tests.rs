//! The EGL display registry, through `shared_display` and an `EGLContext`
//! on what it hands out -- the layer the one-process race was in -- rather
//! than whole `GlesBackend`s, whose loader probe can fork a multithreaded
//! test process. Like the other GLES tests, these assume a
//! loadable libEGL wherever the suite runs and fail loudly otherwise.

use std::sync::{Arc, Barrier};
use std::thread;

use smithay::backend::egl::{EGLContext, EGLDevice};

use super::{registry, shared_display};

/// The device a session's first GLES build prefers: hardware first, in
/// enumeration order (see `gles::candidates`).
fn device() -> EGLDevice {
    EGLDevice::enumerate()
        .expect("EGL devices")
        .min_by_key(EGLDevice::is_software)
        .expect("an EGL device")
}

/// Threads that open and drop at once, and how many rounds each runs.
///
/// The race this guards (one thread opening a device's display inside
/// Smithay's display setup while another drops that display's last
/// reference) is a window of a few instructions: CI hit it once in
/// one-process `cargo test`, and 16 threads x 150 full GLES builds here did
/// not hit it on the dev box before the fix. So this is a guard against a
/// regression that widens the window, not a reproduction;
/// [`a_device_display_outlives_its_last_context`] pins the invariant that
/// closes it, and fails without the fix every time.
const THREADS: usize = 4;
const ROUNDS: usize = 50;

/// What one-process `cargo test` does to the GLES tests, at the layer that
/// broke: several threads take the same device's display and a context on
/// it, and drop both, over and over, at once. Every open must succeed and
/// no thread may panic -- not in scoot, and not in Smithay's display setup
/// underneath it.
///
/// It goes through [`shared_display`] rather than `GlesBackend::new` so it
/// stays clear of `gles::lib_loadable`'s loader probe, which can fork this
/// multithreaded process (see `loader.rs`) and is not what this guards.
#[test]
fn concurrent_display_opens_and_drops_all_succeed() {
    let start = Arc::new(Barrier::new(THREADS));
    let workers: Vec<_> = (0..THREADS)
        .map(|_| {
            let start = Arc::clone(&start);
            thread::spawn(move || {
                start.wait();
                for round in 0..ROUNDS {
                    let display = shared_display(device())
                        .unwrap_or_else(|error| panic!("open {round} failed: {error}"));
                    let context = EGLContext::new(&display)
                        .unwrap_or_else(|error| panic!("context {round} failed: {error}"));
                    drop(context);
                    drop(display);
                }
            })
        })
        .collect();
    for worker in workers {
        worker.join().expect("an opening thread panicked");
    }
}

/// Once the last context on a device's display is gone, the display stays
/// up: the next open gets the very same display (the same handle, not just
/// the same raw pointer, which Mesa reuses either way) rather than one being
/// terminated and re-created -- the window another thread's open could
/// otherwise land in.
#[test]
fn a_device_display_outlives_its_last_context() {
    let display = shared_display(device()).expect("a display");
    let context = EGLContext::new(&display).expect("a context");
    let handle = display.get_display_handle();
    let weak = Arc::downgrade(&handle);
    drop((handle, context, display));
    let kept = weak
        .upgrade()
        .expect("the display must outlive its last context");

    let again = shared_display(device()).expect("a display after the drop");
    let _context = EGLContext::new(&again).expect("a context on it");
    assert!(
        Arc::ptr_eq(&kept, &again.get_display_handle()),
        "the next open must get the same display, not a new one"
    );
}

/// A panic on a thread holding the registry poisons its lock. That must
/// not turn every later open in the process into a panic, which is what one
/// panic in Smithay's own display set did to the rest of the CI run.
#[test]
fn a_poisoned_registry_still_hands_out_displays() {
    let poisoner = thread::spawn(|| {
        let _held = registry();
        panic!("poisoning the EGL display registry on purpose");
    });
    assert!(poisoner.join().is_err(), "the poisoning thread panicked");

    for round in 0..2 {
        let display = shared_display(device())
            .unwrap_or_else(|error| panic!("open {round} after the poisoning failed: {error}"));
        EGLContext::new(&display)
            .unwrap_or_else(|error| panic!("context {round} after the poisoning failed: {error}"));
    }
}
