//! With exactly one output, the first blanked frame confirms the lock
//! whatever its surface's state.
//!
//! The undrawn-surface rule -- an admitted, acked surface with no buffer yet
//! keeps its output from counting as blanked -- exists so that with several
//! outputs one screen cannot still be showing a placeholder when `locked`
//! goes out (see `multi_output`). With one output it does not apply: the
//! backdrop already covers the only screen, and a locker that draws only
//! after `locked` (which the protocol allows) would otherwise wait for a
//! confirmation that waits for it. `--headless` and `--nested` always have
//! one output, and so does a one-monitor `--tty`.
//!
//! One test per confirm path, each with the surface admitted and acked but
//! undrawn when its blank is recorded: the headless render, the `--tty`
//! vblank, the `--tty` fallback timeout and the `--nested` host commit.

use std::time::Instant;

use scoot_core::OutputId;

use super::*;
use crate::compositor::render::Backend;
use crate::compositor::session_lock::LOCK_VBLANK_TIMEOUT;

/// A pending lock with an admitted, acked, undrawn surface on the one
/// output, set up with the render target taken away so no frame can blank or
/// confirm before the test does. Answers the target, for the caller to put
/// back.
fn pending_with_an_undrawn_surface(fixture: &mut Fixture) -> Backend {
    let backend = fixture.state.take_primary_backend().expect("a backend");
    fixture.send_step(0, Step::LockNoWait);
    fixture.settle();
    assert!(matches!(fixture.wait_for_ack(0), Ack::Done));
    fixture.run(Step::LockSurface {
        lock: 0,
        color: None,
    });
    assert!(
        fixture.state.session_lock.awaiting_blank(),
        "with no frame drawn, the blank must still be outstanding"
    );
    let report = fixture.report();
    assert!(
        report.lock_configures[0].is_some(),
        "the surface must be admitted and configured"
    );
    assert_eq!(report.locked, 0);
    backend
}

fn primary(fixture: &Fixture) -> (OutputId, smithay::output::Output) {
    fixture
        .state
        .outputs
        .primary_entry()
        .map(|(id, output)| (id, output.clone()))
        .expect("an output")
}

/// Asserts the lock confirmed and the locker heard `locked` exactly once.
fn assert_confirmed(fixture: &mut Fixture, path: &str) {
    assert!(
        !fixture.state.session_lock.awaiting_blank(),
        "{path}: one output's blank must confirm the lock with its surface undrawn"
    );
    assert_eq!(
        fixture.report().locked,
        1,
        "{path}: the locker must hear `locked`"
    );
}

#[test]
fn the_first_headless_frame_confirms_over_an_undrawn_surface() {
    let mut fixture = Fixture::new();
    let backend = pending_with_an_undrawn_surface(&mut fixture);
    fixture.state.put_primary_backend(backend);
    fixture.state.request_render();
    fixture.state.render();
    assert_confirmed(&mut fixture, "the headless render");
    // The screen it confirmed over is the backdrop, not the desktop.
    assert_whole_screen_is(&fixture.pixels(), BLACK_BGRA, "the confirmed frame");
}

#[test]
fn the_vblank_confirms_over_an_undrawn_surface() {
    let mut fixture = Fixture::new();
    let backend = pending_with_an_undrawn_surface(&mut fixture);
    let (id, _) = primary(&fixture);
    // What `--tty`'s render records once flip 7 carries the blank.
    let _ = fixture
        .state
        .session_lock
        .await_vblank(id, Some(7), Instant::now());
    fixture.state.note_flip_completed(id, Some(7));
    assert_confirmed(&mut fixture, "the vblank");
    fixture.state.put_primary_backend(backend);
}

#[test]
fn the_fallback_timeout_confirms_over_an_undrawn_surface() {
    let mut fixture = Fixture::new();
    let backend = pending_with_an_undrawn_surface(&mut fixture);
    let (id, _) = primary(&fixture);
    let t0 = Instant::now();
    let _ = fixture.state.session_lock.await_vblank(id, Some(7), t0);
    // The vblank never comes (switched away, a discarded flip).
    fixture.state.note_blank_timeout(t0 + LOCK_VBLANK_TIMEOUT);
    assert_confirmed(&mut fixture, "the fallback timeout");
    fixture.state.put_primary_backend(backend);
}

#[test]
fn the_host_commit_confirms_over_an_undrawn_surface() {
    let mut fixture = Fixture::new();
    let backend = pending_with_an_undrawn_surface(&mut fixture);
    let (id, output) = primary(&fixture);
    // `--nested`'s render tail for a frame the host committed at once.
    assert!(
        !fixture
            .state
            .note_nested_frame(id, &output, 1, true, Instant::now()),
        "a committed frame confirms with no fallback to arm"
    );
    assert_confirmed(&mut fixture, "the host commit");
    fixture.state.put_primary_backend(backend);
}
