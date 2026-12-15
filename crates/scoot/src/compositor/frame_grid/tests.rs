use std::time::{Duration, Instant};

use smithay::reexports::calloop::timer::TimeoutAction;

use super::*;

/// Boundary `k` of a grid whose epoch is `epoch`, by the same exact rational
/// the grid promises: `k / 60` of a second.
fn boundary(epoch: Instant, k: u64) -> Instant {
    epoch + Duration::from_nanos(k * 1_000_000_000 / 60)
}

fn grid_at(epoch: Instant) -> FrameGrid {
    FrameGrid::new(epoch, Duration::from_secs(1000))
}

#[test]
fn a_tick_that_finishes_early_waits_for_the_next_sixtieth_boundary() {
    let epoch = Instant::now();
    let grid = grid_at(epoch);
    // A frame that started on boundary 3 and finished 4 ms later.
    let now = boundary(epoch, 3) + Duration::from_millis(4);
    assert_eq!(grid.next_after(now), boundary(epoch, 4));
}

#[test]
fn a_tick_late_by_several_frames_skips_them_without_drifting_the_grid() {
    let epoch = Instant::now();
    let grid = grid_at(epoch);
    // A frame that ran 40 ms past boundary 10: boundaries 11 and 12 are gone,
    // and the next one is still on the grid, not 16 ms from now.
    let now = boundary(epoch, 10) + Duration::from_millis(40);
    assert_eq!(grid.next_after(now), boundary(epoch, 13));
}

#[test]
fn a_tick_ending_exactly_on_a_boundary_is_never_rescheduled_for_now() {
    let epoch = Instant::now();
    let grid = grid_at(epoch);
    let now = boundary(epoch, 7);
    let next = grid.next_after(now);
    assert!(
        next > now,
        "the next frame must be in the future, not a busy loop"
    );
    assert_eq!(next, boundary(epoch, 8));
}

#[test]
fn the_grid_runs_at_exactly_sixty_frames_a_second() {
    let epoch = Instant::now();
    let grid = grid_at(epoch);
    // 60 boundaries later is exactly one second later: no 16 ms rounding.
    let mut now = epoch;
    for _ in 0..60 {
        now = grid.next_after(now);
    }
    assert_eq!(now, epoch + Duration::from_secs(1));
}

#[test]
fn a_clock_reading_before_the_epoch_waits_for_the_epoch() {
    let epoch = Instant::now() + Duration::from_millis(50);
    let grid = grid_at(epoch);
    assert_eq!(grid.next_after(epoch - Duration::from_millis(10)), epoch);
}

#[test]
fn a_frame_is_stamped_with_the_boundary_it_was_drawn_for_not_when_it_finished() {
    let epoch = Instant::now();
    let mut grid = FrameGrid::new(epoch, Duration::from_secs(1000));
    grid.begin_tick(boundary(epoch, 5) + Duration::from_micros(300));
    let first = grid.presented();
    grid.begin_tick(boundary(epoch, 6) + Duration::from_millis(9));
    let second = grid.presented();
    assert_eq!(
        first,
        Duration::from_secs(1000) + Duration::from_nanos(5 * 1_000_000_000 / 60)
    );
    assert_eq!(
        second,
        Duration::from_secs(1000) + Duration::from_nanos(6 * 1_000_000_000 / 60)
    );
}

#[test]
fn consecutive_frames_are_stamped_one_sixtieth_apart_whatever_their_render_time() {
    let epoch = Instant::now();
    let mut grid = FrameGrid::new(epoch, Duration::from_secs(5));
    let mut stamps = Vec::new();
    // Render times from 0.1 ms to 15 ms, which a real 1080p frame spans.
    for (k, late_us) in [100u64, 15_000, 2_000, 9_000, 400].into_iter().enumerate() {
        grid.begin_tick(boundary(epoch, k as u64 + 1) + Duration::from_micros(late_us));
        stamps.push(grid.presented());
    }
    for pair in stamps.windows(2) {
        let gap = pair[1] - pair[0];
        assert!(
            gap.as_nanos().abs_diff(1_000_000_000 / 60) <= 1,
            "stamps {:?} apart",
            gap
        );
    }
}

#[test]
fn only_the_headless_backend_runs_on_the_grid() {
    let now = Instant::now();
    let mono = Duration::from_secs(1);
    assert!(FrameGrid::for_backend(false, false, now, mono).is_some());
    assert!(FrameGrid::for_backend(true, false, now, mono).is_none());
    assert!(FrameGrid::for_backend(false, true, now, mono).is_none());
}

#[test]
fn without_a_grid_the_timer_keeps_its_fixed_delay_after_each_frame() {
    // `--tty` and `--nested`: the same re-arm as before the grid existed.
    match rearm(None, Instant::now()) {
        TimeoutAction::ToDuration(delay) => {
            assert_eq!(delay, super::super::headless::FRAME_INTERVAL)
        }
        other => panic!("expected ToDuration, got {other:?}"),
    }
}

#[test]
fn with_a_grid_the_timer_rearms_on_the_next_boundary() {
    let epoch = Instant::now();
    let grid = grid_at(epoch);
    let now = boundary(epoch, 2) + Duration::from_millis(20);
    match rearm(Some(&grid), now) {
        TimeoutAction::ToInstant(at) => assert_eq!(at, boundary(epoch, 4)),
        other => panic!("expected ToInstant, got {other:?}"),
    }
}

#[test]
fn without_a_grid_a_capture_is_stamped_with_the_clock() {
    let clock_now = Duration::from_secs(77);
    assert_eq!(capture_stamp(None, clock_now), clock_now);
    let epoch = Instant::now();
    let mut grid = FrameGrid::new(epoch, Duration::from_secs(3));
    grid.begin_tick(boundary(epoch, 1));
    assert_eq!(
        capture_stamp(Some(&grid), clock_now),
        Duration::from_secs(3) + Duration::from_nanos(1_000_000_000 / 60)
    );
}
