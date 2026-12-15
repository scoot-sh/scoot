//! The grid as the frame timer really uses it: `ensure_ticking`'s first
//! deadline and `frame_tick`'s re-arm on a live headless `State`, so
//! reverting either call site to the fixed 16 ms delay fails here.

use std::time::{Duration, Instant};

use smithay::reexports::calloop::timer::TimeoutAction;

use super::{FrameGrid, first_deadline};
use crate::compositor::animation::{Easing, ViewportSlide};
use crate::compositor::decorations::Appearance;
use crate::compositor::headless::{FRAME_INTERVAL, frame_tick};
use crate::compositor::test_support::Harness;

/// A headless harness whose screen keeps moving: a long viewport slide on
/// its output, so every tick asks for another.
fn moving() -> Harness<(), ()> {
    let mut harness: Harness<(), ()> = Harness::headless(Appearance::default(), 64);
    let (output, _) = harness.state.outputs.at(0).expect("the headless output");
    harness.state.viewport_slides.push(ViewportSlide {
        output,
        from_x: 64,
        start: Instant::now(),
        duration: Duration::from_secs(60),
        easing: Easing::Linear,
    });
    harness.state.request_render();
    harness
}

#[test]
fn a_moving_headless_screen_rearms_the_frame_timer_on_the_next_grid_boundary() {
    let mut harness = moving();
    let epoch = Instant::now() - Duration::from_millis(5);
    let grid = FrameGrid::new(epoch, Duration::from_secs(1));
    harness.state.frame_grid = Some(grid);
    let before = Instant::now();
    let action = frame_tick(before, &mut (), &mut harness.state);
    let after = Instant::now();
    match action {
        TimeoutAction::ToInstant(at) => {
            assert!(at > before, "the next frame is in the future");
            assert!(
                at == grid.next_after(before) || at == grid.next_after(after),
                "{at:?} is not a grid boundary"
            );
        }
        other => panic!("a moving screen on the grid re-armed with {other:?}"),
    }
}

#[test]
fn a_moving_screen_with_no_grid_rearms_after_the_fixed_delay() {
    // `--tty`, `--nested` and every harness: the pacing they always had.
    let mut harness = moving();
    assert!(harness.state.frame_grid.is_none());
    match frame_tick(Instant::now(), &mut (), &mut harness.state) {
        TimeoutAction::ToDuration(delay) => assert_eq!(delay, FRAME_INTERVAL),
        other => panic!("expected ToDuration, got {other:?}"),
    }
}

#[test]
fn an_idle_timer_on_the_grid_first_fires_on_a_boundary() {
    let epoch = Instant::now();
    let grid = FrameGrid::new(epoch, Duration::from_secs(1));
    let now = epoch + Duration::from_millis(20);
    assert_eq!(first_deadline(Some(&grid), now), grid.next_after(now));
    assert!(first_deadline(Some(&grid), now) < now + FRAME_INTERVAL);
}

#[test]
fn an_idle_timer_with_no_grid_first_fires_after_the_fixed_delay() {
    let now = Instant::now();
    assert_eq!(first_deadline(None, now), now + FRAME_INTERVAL);
}

#[test]
fn a_frame_asked_for_from_idle_on_the_grid_waits_for_the_boundary_not_the_fixed_delay() {
    // The live timer from `ensure_ticking`: with the grid's first boundary
    // well off, a frame asked for now must not be drawn 16 ms later, and
    // must be drawn once the boundary passes.
    //
    // Only a tick that finished before the boundary can show an early
    // draw, so a run whose tick overran it (a stalled box) proves nothing
    // and is tried again with twice the lead.
    let mut lead = Duration::from_millis(500);
    let (mut harness, epoch) = loop {
        let mut harness: Harness<(), ()> = Harness::headless(Appearance::default(), 64);
        harness.tick(Duration::from_millis(100));
        assert!(
            !harness.state.timer_armed,
            "the timer idles before the request"
        );
        let epoch = Instant::now() + lead;
        harness.state.frame_grid = Some(FrameGrid::new(epoch, Duration::from_secs(1)));
        harness.state.request_render();
        harness.tick(Duration::from_millis(100));
        let drawn = !harness.state.needs_render;
        if Instant::now() < epoch {
            assert!(!drawn, "the frame was drawn before the grid's boundary");
            break (harness, epoch);
        }
        assert!(
            lead < Duration::from_secs(30),
            "no 100 ms tick finished within {lead:?} of wall time"
        );
        lead *= 2;
    };
    let patience = epoch + Duration::from_secs(10);
    while harness.state.needs_render && Instant::now() < patience {
        harness.tick(Duration::from_millis(10));
    }
    assert!(
        !harness.state.needs_render,
        "the frame was never drawn on the boundary"
    );
}
