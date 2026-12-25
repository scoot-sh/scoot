//! What one repaint commit costs the compositor, with the pointer resting on
//! the committing window: the commit handler's tail and the once-per-dispatch
//! work it leaves behind (the bbox recompute, and re-running the pointer's hit
//! test). A video or a terminal under a still pointer pays this at its frame
//! rate. Each call is one commit followed by one dispatch's flush, the worst
//! ratio a client can reach. Run by hand:
//!
//! ```text
//! cargo test --release -p scoot --bin scoot commit_cost -- --ignored --nocapture --test-threads=1
//! ```
//!
//! Like the other suites that drive a real `State`, this needs a writable
//! `$XDG_RUNTIME_DIR`.

use std::time::{Duration, Instant};

use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::wayland::compositor::CompositorHandler;

use super::{RUNS, RoundedFixture, rounded_scene};

/// Commits per timed run.
const CALLS: u32 = 20_000;

fn time_commits(fixture: &mut RoundedFixture, surface: &WlSurface, calls: u32) -> Duration {
    let started = Instant::now();
    for _ in 0..calls {
        CompositorHandler::commit(&mut fixture.state, surface);
        fixture.state.flush_window_commits();
        fixture.state.flush_stale_pointer_focus();
    }
    started.elapsed()
}

#[test]
#[ignore = "prints per-commit timings for a human; asserts nothing"]
fn commit_cost() {
    for windows in [1, 8] {
        let mut fixture = rounded_scene(windows, 1);
        // The view follows the newest window, so take one that is on screen.
        let placement = *fixture
            .state
            .world
            .arrange()
            .placements
            .iter()
            .rfind(|placement| placement.visible)
            .expect("a visible window");
        fixture.state.pointer_move(
            f64::from(placement.rect.x + 2),
            f64::from(placement.rect.y + 2),
        );
        fixture.settle();
        let surface = fixture.state.windows[&placement.id]
            .toplevel()
            .expect("an xdg window")
            .wl_surface()
            .clone();
        assert!(
            fixture
                .state
                .seat
                .get_pointer()
                .and_then(|p| p.current_focus())
                .is_some(),
            "the pointer must rest on a window"
        );
        time_commits(&mut fixture, &surface, CALLS / 10);
        let mut runs: Vec<Duration> = (0..RUNS)
            .map(|_| time_commits(&mut fixture, &surface, CALLS))
            .collect();
        runs.sort();
        let per = |d: Duration| d / CALLS;
        println!(
            "commit + flush, {windows} client windows: median {:?} (min {:?}, max {:?}; {} runs x {CALLS})",
            per(runs[runs.len() / 2]),
            per(runs[0]),
            per(runs[runs.len() - 1]),
            runs.len(),
        );
    }
}
