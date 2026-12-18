//! What one flush pass costs, the work every wakeup ends with
//! (`post_dispatch`): [`State::flush_clients`], which flushes each client on
//! its own so a full socket is seen (see `client_flush.rs`), against
//! `DisplayHandle::flush_clients`, the one backend call it replaced, on the
//! same clients in the same process.
//!
//! The clients are raw connections with nothing queued, the steady state of
//! a wakeup that sent nothing (a flush with data queued is one `send` per
//! client either way). One scene also has a client behind, so the pass
//! checks its table of waits. Paired, alternating runs. Run by hand:
//!
//! ```text
//! cargo test --release -p scoot --bin scoot flush_pass_cost -- --ignored --nocapture --test-threads=1
//! ```
//!
//! Like the other suites that drive a real `State`, this needs a writable
//! `$XDG_RUNTIME_DIR`.

use std::io::{ErrorKind, Write};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use crate::compositor::decorations::Appearance;
use crate::compositor::test_support::Harness;
use crate::compositor::wayland_accept::admit;

/// Passes per timed run.
const PASSES: u32 = 100_000;

/// Paired runs per scene.
const PAIRS: usize = 9;

type Fixture = Harness<(), ()>;

/// `clients` connected as a session connects them, the first `behind` of
/// them flooded with replies they do not read until scoot waits on them.
fn scene(clients: usize, behind: usize) -> (Fixture, Vec<UnixStream>) {
    let mut fixture: Fixture = Harness::bare(Appearance::default());
    fixture
        .state
        .display_handle
        .set_default_max_buffer_size(crate::compositor::client_buffer::CLIENT_BUFFER_MAX);
    let mut ends = Vec::new();
    for _ in 0..clients {
        let (server, client) = UnixStream::pair().expect("a socket pair");
        admit(&mut fixture.state, server, None);
        client.set_nonblocking(true).expect("non-blocking");
        ends.push(client);
    }
    for end in ends.iter_mut().take(behind) {
        let mut bytes = Vec::new();
        for id in 2u32..20_002 {
            for word in [1u32, 12 << 16, id] {
                bytes.extend_from_slice(&word.to_ne_bytes());
            }
        }
        let mut sent = 0;
        while sent < bytes.len() {
            match end.write(&bytes[sent..]) {
                Ok(n) => sent += n,
                Err(e) if e.kind() == ErrorKind::WouldBlock => {}
                Err(e) => panic!("{e}"),
            }
            fixture
                .event_loop
                .dispatch(Some(Duration::ZERO), &mut fixture.state)
                .expect("a dispatch");
        }
        // Each dispatch reads the socket at most once (4 KiB).
        for _ in 0..1_000 {
            fixture
                .event_loop
                .dispatch(Some(Duration::ZERO), &mut fixture.state)
                .expect("a dispatch");
        }
    }
    assert_eq!(
        fixture.state.client_flush.behind(),
        behind,
        "the scene's backlog"
    );
    (fixture, ends)
}

fn time_new(fixture: &mut Fixture) -> Duration {
    let started = Instant::now();
    for _ in 0..PASSES {
        fixture.state.flush_clients();
    }
    started.elapsed()
}

fn time_old(fixture: &mut Fixture) -> Duration {
    let started = Instant::now();
    for _ in 0..PASSES {
        let _ = fixture.state.display_handle.flush_clients();
    }
    started.elapsed()
}

#[test]
#[ignore = "prints per-pass timings for a human; asserts nothing"]
fn flush_pass_cost() {
    for (clients, behind) in [(1, 0), (8, 0), (32, 0), (8, 1)] {
        let (mut fixture, _ends) = scene(clients, behind);
        time_new(&mut fixture);
        time_old(&mut fixture);
        let (mut old, mut new) = (Vec::new(), Vec::new());
        for _ in 0..PAIRS {
            old.push(time_old(&mut fixture) / PASSES);
            new.push(time_new(&mut fixture) / PASSES);
        }
        old.sort();
        new.sort();
        println!(
            "flush pass, {clients} clients, {behind} behind: \
             DisplayHandle::flush_clients median {:?} (min {:?}, max {:?}); \
             State::flush_clients median {:?} (min {:?}, max {:?}); {PAIRS} paired runs x {PASSES}",
            old[PAIRS / 2],
            old[0],
            old[PAIRS - 1],
            new[PAIRS / 2],
            new[0],
            new[PAIRS - 1],
        );
    }
}
