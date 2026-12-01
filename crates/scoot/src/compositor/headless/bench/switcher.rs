//! What one window-switcher step costs: Tab pressed and released through
//! `State::key` with Alt held and a cycle open over eight windows, with and
//! without a `switcher` subscriber (whose event is one small encode per
//! step). Run by hand, release:
//!
//! ```text
//! cargo test --release -p scoot --bin scoot switcher_step_cost -- --ignored --nocapture --test-threads=1
//! ```

use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use scoot_ipc::{EventKind, KeyCombo};
use smithay::backend::input::KeyState;
use smithay::input::keyboard::Keycode;

use super::{RUNS, RoundedFixture, rounded_scene};

/// Tab presses (each with its release) per timed run.
const STEPS: u32 = 10_000;

fn code(fixture: &mut RoundedFixture, key: &str) -> Keycode {
    fixture
        .state
        .keycode_for_combo(&KeyCombo {
            modifiers: vec![],
            key: key.into(),
        })
        .expect("a key on the test keymap")
}

fn time_steps(fixture: &mut RoundedFixture, tab: Keycode, steps: u32) -> Duration {
    let started = Instant::now();
    for _ in 0..steps {
        fixture.state.key(tab, KeyState::Pressed);
        fixture.state.key(tab, KeyState::Released);
    }
    started.elapsed()
}

#[test]
#[ignore = "prints per-step timings for a human; asserts nothing"]
fn switcher_step_cost() {
    for subscribed in [false, true] {
        let mut fixture = rounded_scene(8, 1);
        fixture.state.switcher.settings.command.clear();
        // Kept alive for the run; the reader drains nothing, so a few MiB
        // of events would drop the subscriber: drain on another thread.
        let _reader = subscribed.then(|| {
            let (server, client) = UnixStream::pair().expect("a pair");
            fixture
                .state
                .subscribe(9, server, vec![EventKind::Switcher]);
            std::thread::spawn(move || {
                let mut client = client;
                let _ = std::io::copy(&mut client, &mut std::io::sink());
            })
        });
        let alt = code(&mut fixture, "Alt_L");
        let tab = code(&mut fixture, "Tab");
        fixture.state.key(alt, KeyState::Pressed);
        time_steps(&mut fixture, tab, STEPS / 10);
        assert!(fixture.state.switcher.cycle.is_open());
        let mut runs: Vec<Duration> = (0..RUNS)
            .map(|_| time_steps(&mut fixture, tab, STEPS))
            .collect();
        runs.sort();
        let per = |d: Duration| d / (2 * STEPS);
        println!(
            "switcher step (Tab press or release), 8 windows, subscriber {subscribed}: median {:?} per key event (min {:?}, max {:?}; {} runs x {STEPS} presses)",
            per(runs[runs.len() / 2]),
            per(runs[0]),
            per(runs[runs.len() - 1]),
            runs.len(),
        );
        fixture.state.key(alt, KeyState::Released);
    }
}
