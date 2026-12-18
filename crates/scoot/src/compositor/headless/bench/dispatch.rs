//! What the wayland display source costs a well-behaved client: a single
//! request's round trip, and a burst of requests read and answered in full,
//! through the real event loop (the display source dispatches, then
//! flushes). The figure to watch is the burst: a dispatch that reads each
//! client once per wakeup (see `dispatch_fairness.rs`) serves a burst over
//! several wakeups, and the bench counts them. Run by hand:
//!
//! ```text
//! cargo test --release -p scoot --bin scoot dispatch_cost -- --ignored --nocapture --test-threads=1
//! ```
//!
//! Like the other suites that drive a real `State`, this needs a writable
//! `$XDG_RUNTIME_DIR`.

use std::io::{ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use crate::compositor::decorations::Appearance;
use crate::compositor::test_support::Harness;
use crate::compositor::wayland_accept::admit;

/// Timed runs per scene; the median is reported with the extremes.
const RUNS: usize = 9;

/// The bytes scoot sends back for one sync.
const REPLY: usize = 24;

type Fixture = Harness<(), ()>;

fn scene(clients: usize) -> (Fixture, Vec<UnixStream>) {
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
    (fixture, ends)
}

fn syncs(first_id: u32, count: u32) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(12 * count as usize);
    for id in first_id..first_id + count {
        for word in [1u32, 12 << 16, id] {
            bytes.extend_from_slice(&word.to_ne_bytes());
        }
    }
    bytes
}

/// Each of the first `senders` clients sends `count` syncs at once (every
/// burst fits in its socket); then the loop is dispatched until every reply
/// has been read. Returns the wakeups (loop dispatches) it took.
fn burst(fixture: &mut Fixture, ends: &mut [UnixStream], senders: usize, bytes: &[u8]) -> u32 {
    let want = bytes.len() / 12 * REPLY;
    for end in ends.iter_mut().take(senders) {
        end.write_all(bytes).expect("the burst");
    }
    let mut got = vec![0usize; senders];
    let mut buf = [0u8; 1 << 16];
    let mut wakeups = 0;
    while got.iter().any(|&g| g < want) {
        fixture
            .event_loop
            .dispatch(Some(Duration::ZERO), &mut fixture.state)
            .expect("a dispatch");
        wakeups += 1;
        for (end, got) in ends.iter_mut().zip(got.iter_mut()) {
            loop {
                match end.read(&mut buf) {
                    Ok(n) if n > 0 => *got += n,
                    Err(e) if e.kind() != ErrorKind::WouldBlock => panic!("{e}"),
                    _ => break,
                }
            }
        }
    }
    wakeups
}

fn report(what: &str, mut times: Vec<Duration>, wakeups: u32) {
    times.sort();
    println!(
        "{what}: median {:?} (min {:?}, max {:?}), {wakeups} wakeups each; {RUNS} runs",
        times[RUNS / 2],
        times[0],
        times[RUNS - 1],
    );
}

#[test]
#[ignore = "prints timings for a human; asserts nothing"]
fn dispatch_cost() {
    // (clients connected, clients sending, syncs each, repeats per run)
    for (clients, senders, count, repeats) in [
        (1, 1, 1, 20_000u32),
        (32, 1, 1, 20_000),
        (1, 1, 2_000, 200),
        (8, 8, 500, 200),
    ] {
        let (mut fixture, mut ends) = scene(clients);
        let bytes = syncs(2, count);
        let mut wakeups = 0;
        burst(&mut fixture, &mut ends, senders, &bytes);
        let mut times = Vec::new();
        for _ in 0..RUNS {
            let started = Instant::now();
            for _ in 0..repeats {
                wakeups = burst(&mut fixture, &mut ends, senders, &bytes);
            }
            times.push(started.elapsed() / repeats);
        }
        report(
            &format!("{clients} clients, {senders} sending {count} syncs each, per burst"),
            times,
            wakeups,
        );
    }
}
