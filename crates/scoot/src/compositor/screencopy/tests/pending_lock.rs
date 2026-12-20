//! A capture asked for while a lock is accepted but its blanked frame has
//! not been drawn: `service_captures`' `awaiting_blank` gate, reached the
//! way production reaches it.
//!
//! The shape is `--tty` while VT-switched away (or a reactivation that
//! failed): `render()` skips every frame, so the lock stays pending and the
//! framebuffer keeps the desktop, but the frame tick still runs
//! `service_captures`. A session's first frame is always due, so the gate is
//! the only thing between that client and the unlocked desktop.
//!
//! The suites in `tests.rs` that park a capture across a deferred lock
//! re-park an already-delivered session on a quiet screen, so nothing is due
//! while the lock is pending and `service_captures` returns before the gate.
//! They pin the re-arm after the confirm; this pins the gate itself.

use crate::compositor::test_support::contains;

use super::*;

#[test]
fn a_first_capture_asked_for_while_the_lock_is_undrawn_waits_and_never_gets_the_desktop() {
    let mut fixture = Fixture::start();
    fixture.run(Step::MapWindow(WINDOW_BGRA));
    // One full lock cycle first. It leaves the lock backdrop drawn once in
    // its live-lock color, so the pending lock below asks for no repaint on
    // every dispatch (`refresh_lock_state` repaints only when the backdrop's
    // color is stale). Without that, any client request would render the
    // blank and confirm the lock, and the gate would never be reached.
    fixture.run(Step::Lock);
    fixture.run(Step::Unlock);
    fixture.tick(Duration::from_millis(50));
    assert!(
        !fixture.state.session_lock.is_locked(),
        "the first lock must be gone"
    );
    assert!(
        contains(&fixture.pixels(), WINDOW_BGRA),
        "the framebuffer must hold the desktop before the second lock"
    );
    fixture.run(Step::StartSession {
        paint_cursors: false,
    });

    // The second lock lands while no frame can be drawn: no render target,
    // as in the deferred-lock suites, then the dirty flag consumed the way a
    // skipped `--tty` frame consumes it (`headless.rs`'s `render`).
    let backend = fixture.state.take_primary_backend().expect("a backend");
    fixture.run(Step::LockNoWait);
    fixture.state.needs_render = false;
    fixture.tick(Duration::from_millis(50));
    fixture.state.put_primary_backend(backend);
    assert!(
        fixture.state.session_lock.awaiting_blank(),
        "with no frame drawn, the lock must still be pending"
    );
    assert!(
        contains(&fixture.pixels(), WINDOW_BGRA),
        "the framebuffer must still hold the desktop: the state the gate is for"
    );

    // A fresh session's first capture: due at once, and asked for while the
    // framebuffer holds the desktop and the session already reads locked.
    fixture.run(Step::CaptureWithoutWaiting);
    let (outcome, captured) = fixture.run(Step::PollFrame).frame();
    assert!(
        !contains(&captured, WINDOW_BGRA),
        "a capture asked for while the lock is pending was handed the unlocked desktop"
    );
    assert_eq!(
        outcome,
        Outcome::Waiting,
        "a capture must stay parked while the lock is pending"
    );
    assert!(
        fixture.state.session_lock.awaiting_blank(),
        "nothing may have drawn the blank behind the test's back"
    );

    // The switch back: the next frame draws the blank, confirms the lock, and
    // the parked capture is served from it.
    fixture.state.request_render();
    let (outcome, captured) = fixture.run(Step::PollFrame).frame();
    assert!(!fixture.state.session_lock.awaiting_blank());
    assert_eq!(
        outcome,
        Outcome::Ready,
        "the blanked frame serves the parked capture"
    );
    assert!(
        contains(&captured, LOCK_BGRA),
        "and what it serves is the lock screen"
    );
    assert!(
        !contains(&captured, WINDOW_BGRA),
        "with no pixel of the desktop behind it"
    );
}
