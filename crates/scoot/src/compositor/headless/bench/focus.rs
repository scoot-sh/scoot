//! What one window-focus change costs: `act(FocusColumn)` back and forth
//! across an eight-window strip, the path every focus move takes
//! (`set_focus`, which also updates the window switcher's focus history).
//! Run by hand, release:
//!
//! ```text
//! cargo test --release -p scoot --bin scoot focus_change_cost -- --ignored --nocapture --test-threads=1
//! ```

use std::time::{Duration, Instant};

use scoot_core::{Action, Horizontal};

use super::{RUNS, RoundedFixture, rounded_scene};

/// Focus changes per timed run.
const CHANGES: u32 = 4_000;

fn time_changes(fixture: &mut RoundedFixture, changes: u32) -> Duration {
    let started = Instant::now();
    for i in 0..changes {
        let direction = if i % 2 == 0 {
            Horizontal::Left
        } else {
            Horizontal::Right
        };
        fixture.state.act(Action::FocusColumn(direction));
    }
    started.elapsed()
}

#[test]
#[ignore = "prints per-change timings for a human; asserts nothing"]
fn focus_change_cost() {
    let mut fixture = rounded_scene(8, 1);
    time_changes(&mut fixture, CHANGES / 10);
    let mut runs: Vec<Duration> = (0..RUNS)
        .map(|_| time_changes(&mut fixture, CHANGES))
        .collect();
    runs.sort();
    let per = |d: Duration| d / CHANGES;
    println!(
        "focus change, 8 client windows: median {:?} per change (min {:?}, max {:?}; {} runs x {CHANGES})",
        per(runs[runs.len() / 2]),
        per(runs[0]),
        per(runs[runs.len() - 1]),
        runs.len(),
    );
}
