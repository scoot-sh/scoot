//! The EGL display registry, through the only thing that uses it: building
//! and dropping GLES backends. Like the other GLES tests, these assume a
//! loadable libEGL wherever the suite runs and fail loudly otherwise.

use std::sync::{Arc, Barrier};
use std::thread;

use super::registry;
use crate::compositor::render::gles::GlesBackend;

/// Threads that build and drop at once, and how many rounds each runs.
///
/// The race this guards (a build on one thread while another drops the
/// device's last backend, inside Smithay's display setup) is a window of a
/// few instructions: CI hit it once in one-process `cargo test`, and 16
/// threads x 150 rounds here did not hit it on the dev box before the fix.
/// So this is a guard against a regression that makes the window wide, not
/// a reproduction; [`a_device_display_outlives_its_last_backend`] pins the
/// invariant that closes it, and fails without the fix every time.
const THREADS: usize = 4;
const ROUNDS: usize = 40;

/// What one-process `cargo test` does to the GLES tests: several threads
/// build a backend on the same device and drop it, over and over, at
/// once. Every build must succeed and no thread may panic -- not in
/// scoot, and not in Smithay's display setup underneath it.
#[test]
fn concurrent_gles_builds_and_drops_all_succeed() {
    let start = Arc::new(Barrier::new(THREADS));
    let workers: Vec<_> = (0..THREADS)
        .map(|_| {
            let start = Arc::clone(&start);
            thread::spawn(move || {
                start.wait();
                for round in 0..ROUNDS {
                    let backend = GlesBackend::new(16, 16, None)
                        .unwrap_or_else(|error| panic!("build {round} failed: {error}"));
                    drop(backend);
                }
            })
        })
        .collect();
    for worker in workers {
        worker.join().expect("a builder thread panicked");
    }
}

/// Once a device's last backend is gone, its EGL display stays up: the
/// next build gets the same display rather than one being terminated and
/// re-created -- the window another thread's build could otherwise land in.
#[test]
fn a_device_display_outlives_its_last_backend() {
    let first = GlesBackend::new(16, 16, None).expect("a GLES backend");
    let handle = first.renderer.egl_context().display().get_display_handle();
    let raw = **handle;
    let weak = Arc::downgrade(&handle);
    drop(handle);
    drop(first);
    assert!(
        weak.upgrade().is_some(),
        "the display must outlive its last backend"
    );

    let again = GlesBackend::new(16, 16, None).expect("a rebuild after the drop");
    let rebuilt = **again.renderer.egl_context().display().get_display_handle();
    assert_eq!(rebuilt, raw, "the rebuild must get the same display");
}

/// A panic on a thread holding the registry poisons its lock. That must
/// not turn every later GLES build in the process into a panic, which is
/// what one panic in Smithay's own display set did to the rest of the CI
/// run.
#[test]
fn a_poisoned_registry_still_hands_out_displays() {
    let poisoner = thread::spawn(|| {
        let _held = registry();
        panic!("poisoning the EGL display registry on purpose");
    });
    assert!(poisoner.join().is_err(), "the poisoning thread panicked");

    let backend = GlesBackend::new(16, 16, None).expect("a build after the poisoning");
    drop(backend);
    let again = GlesBackend::new(16, 16, None).expect("another build after the poisoning");
    drop(again);
}
