//! A client that stops reading gets the events scoot holds for it as soon
//! as it reads again, with nothing else waking scoot; one that keeps up is
//! never waited on; and the edges (a client that never reads, hangs up,
//! breaks its connection, has no known socket, or is one of several behind)
//! end the wait without spinning or keeping a connection open.
//!
//! Each client is a raw socket sending `wl_display.sync`: every one costs
//! scoot 24 bytes back (`wl_callback.done` and `wl_display.delete_id`), so a
//! client that does not read fills its socket with replies, and the rest
//! wait in wayland-backend's buffer, under the session's
//! [`CLIENT_BUFFER_MAX`].

use std::io::{ErrorKind, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::time::{Duration, Instant};

use smithay::reexports::wayland_server::backend::ClientId;

use super::Waiting;
use crate::compositor::client_buffer::CLIENT_BUFFER_MAX;
use crate::compositor::decorations::Appearance;
use crate::compositor::state::ClientState;
use crate::compositor::test_support::Harness;
use crate::compositor::wayland_accept::admit;

type Fixture = Harness<(), ()>;

/// Replies past the kernel's socket buffer (about 200 KB here) and well
/// inside [`CLIENT_BUFFER_MAX`]: 480 KB.
const SYNCS: u32 = 20_000;

/// The bytes scoot sends back for one sync.
const REPLY: usize = 24;

/// How long a client waits for what it is owed before the test fails.
const PATIENCE: Duration = Duration::from_secs(10);

/// A compositor with no backend, its client buffer capped as a session's is
/// (`client_buffer::configure`, which `run` applies to the display).
fn fixture() -> Fixture {
    let fixture: Fixture = Harness::bare(Appearance::default());
    fixture
        .state
        .display_handle
        .set_default_max_buffer_size(CLIENT_BUFFER_MAX);
    fixture
}

fn clients(fixture: &Fixture) -> Vec<ClientId> {
    let mut ids = Vec::new();
    fixture
        .state
        .display_handle
        .backend_handle()
        .with_all_clients(|id| ids.push(id));
    ids
}

/// A client connected the way the listening socket connects one.
fn connect(fixture: &mut Fixture) -> (UnixStream, ClientId) {
    let before = clients(fixture);
    let (server, client) = UnixStream::pair().expect("a socket pair");
    admit(&mut fixture.state, server, None);
    let id = clients(fixture)
        .into_iter()
        .find(|id| !before.contains(id))
        .expect("the admitted client");
    client.set_nonblocking(true).expect("non-blocking");
    (client, id)
}

/// A client inserted with no socket recorded, as Smithay inserts XWayland.
fn connect_unknown(fixture: &mut Fixture) -> (UnixStream, ClientId) {
    let (server, client) = UnixStream::pair().expect("a socket pair");
    let id = fixture
        .state
        .display_handle
        .insert_client(server, Arc::new(ClientState::default()))
        .expect("an inserted client")
        .id();
    client.set_nonblocking(true).expect("non-blocking");
    (client, id)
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

fn dispatch(fixture: &mut Fixture, timeout: Duration) {
    fixture
        .event_loop
        .dispatch(Some(timeout), &mut fixture.state)
        .expect("a compositor dispatch");
}

/// Sends `count` syncs from `client` (ids from `first_id`) without reading a
/// reply, letting scoot read them as they come. Stops early if scoot drops
/// the client. Returns whether the client is still connected.
fn flood(
    fixture: &mut Fixture,
    client: &mut UnixStream,
    id: &ClientId,
    first_id: u32,
    count: u32,
) -> bool {
    let bytes = syncs(first_id, count);
    let mut sent = 0;
    while sent < bytes.len() {
        match client.write(&bytes[sent..]) {
            Ok(n) => sent += n,
            Err(e) if e.kind() == ErrorKind::WouldBlock => {}
            Err(e) if e.kind() == ErrorKind::BrokenPipe => break,
            Err(e) => panic!("the flood's write failed: {e}"),
        }
        dispatch(fixture, Duration::ZERO);
        if !clients(fixture).contains(id) {
            return false;
        }
    }
    for _ in 0..20 {
        dispatch(fixture, Duration::ZERO);
    }
    clients(fixture).contains(id)
}

/// Reads until `want` bytes have arrived, end of file, or [`PATIENCE`],
/// dispatching (and nothing else) while the socket is empty: no input, no
/// IPC, no flush by hand. Returns the bytes read and whether it hit EOF.
fn drain(fixture: &mut Fixture, client: &mut UnixStream, want: usize) -> (usize, bool) {
    let deadline = Instant::now() + PATIENCE;
    let mut got = 0;
    let mut buf = vec![0u8; 1 << 16];
    while got < want && Instant::now() < deadline {
        match client.read(&mut buf) {
            Ok(0) => return (got, true),
            Ok(n) => got += n,
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                dispatch(fixture, Duration::from_millis(10))
            }
            Err(e) if e.kind() == ErrorKind::ConnectionReset => return (got, true),
            Err(e) => panic!("the client's read failed: {e}"),
        }
    }
    (got, false)
}

fn waiting(fixture: &Fixture, id: &ClientId) -> Option<Waiting> {
    fixture.state.client_flush.waiting(id)
}

#[test]
fn a_client_that_reads_again_gets_its_held_events_with_nothing_else_waking_scoot() {
    let mut fixture = fixture();
    let (mut client, id) = connect(&mut fixture);
    assert!(flood(&mut fixture, &mut client, &id, 2, SYNCS));
    assert_eq!(
        waiting(&fixture, &id),
        Some(Waiting::Writable),
        "the flood did not fill the client's socket, so this proves nothing"
    );
    let want = REPLY * SYNCS as usize;
    let (got, _) = drain(&mut fixture, &mut client, want);
    assert_eq!(
        got, want,
        "the client read {got} of {want} bytes: scoot held the rest with nothing to send them"
    );
    assert_eq!(
        fixture.state.client_flush.behind(),
        0,
        "the wait outlived the backlog"
    );
}

#[test]
fn a_client_that_keeps_up_is_never_waited_on() {
    let mut fixture = fixture();
    let (mut client, id) = connect(&mut fixture);
    let chunk = 500;
    for round in 0..(SYNCS / chunk) {
        assert!(flood(
            &mut fixture,
            &mut client,
            &id,
            2 + round * chunk,
            chunk
        ));
        assert_eq!(
            waiting(&fixture, &id),
            None,
            "a client that keeps up was waited on"
        );
        let want = REPLY * chunk as usize;
        let (got, _) = drain(&mut fixture, &mut client, want);
        assert_eq!(got, want, "round {round}");
    }
    assert_eq!(fixture.state.client_flush.behind(), 0);
    assert_eq!(
        fixture.state.client_flush.counts().wakes,
        0,
        "a wakeup for a client that kept up"
    );
}

/// The wait taken follows both whether the flush found the socket full and
/// whether scoot knows the client's socket: all four cases.
#[test]
fn the_wait_follows_a_full_socket_and_whether_scoot_knows_it() {
    for (known, full, expected) in [
        (true, true, Some(Waiting::Writable)),
        (false, true, Some(Waiting::Retry)),
        (true, false, None),
        (false, false, None),
    ] {
        let mut fixture = fixture();
        let (mut client, id) = if known {
            connect(&mut fixture)
        } else {
            connect_unknown(&mut fixture)
        };
        let count = if full { SYNCS } else { 100 };
        assert!(flood(&mut fixture, &mut client, &id, 2, count));
        assert_eq!(
            waiting(&fixture, &id),
            expected,
            "socket known: {known}, socket full: {full}"
        );
        let want = REPLY * count as usize;
        let (got, _) = drain(&mut fixture, &mut client, want);
        assert_eq!(got, want, "socket known: {known}, socket full: {full}");
        assert_eq!(
            waiting(&fixture, &id),
            None,
            "socket known: {known}, socket full: {full}"
        );
    }
}

/// XWayland's socket is Smithay's, never handed out: such a client is
/// retried on a timer that backs off, and only while it is behind.
#[test]
fn a_client_with_no_known_socket_is_retried_until_it_catches_up() {
    let mut fixture = fixture();
    let (mut client, id) = connect_unknown(&mut fixture);
    assert!(flood(&mut fixture, &mut client, &id, 2, SYNCS));
    assert_eq!(waiting(&fixture, &id), Some(Waiting::Retry));
    let want = REPLY * SYNCS as usize;
    let (got, _) = drain(&mut fixture, &mut client, want);
    assert_eq!(got, want);
    assert_eq!(fixture.state.client_flush.behind(), 0);
    let wakes = fixture.state.client_flush.counts().wakes;
    for _ in 0..20 {
        dispatch(&mut fixture, Duration::from_millis(10));
    }
    assert_eq!(
        fixture.state.client_flush.counts().wakes,
        wakes,
        "the retry timer outlived the backlog"
    );
}

/// The backend's cap still disconnects a client that never reads, and the
/// wait on it goes with it: the client sees its connection end (the
/// duplicate fd the watch held is closed), and nothing waits on it.
#[test]
fn a_client_that_never_reads_is_still_disconnected_at_the_cap_and_not_kept_open() {
    let mut fixture = fixture();
    let (mut client, id) = connect(&mut fixture);
    // 2.4 MB of replies: past the cap and any kernel buffer.
    let past = 100_000;
    assert!(REPLY * past as usize > 2 * CLIENT_BUFFER_MAX);
    assert!(
        !flood(&mut fixture, &mut client, &id, 2, past),
        "a client that never read was kept past the cap"
    );
    dispatch(&mut fixture, Duration::ZERO);
    assert_eq!(
        fixture.state.client_flush.behind(),
        0,
        "a wait on a dropped client"
    );
    let (_, ended) = drain(&mut fixture, &mut client, usize::MAX);
    assert!(ended, "the dropped client's connection stayed open");
}

/// A client that hangs up while scoot waits on it: the wait ends, and the
/// hung-up socket (always ready) does not make the watch spin.
#[test]
fn a_client_that_hangs_up_while_waited_on_ends_the_wait_without_spinning() {
    let mut fixture = fixture();
    let (mut client, id) = connect(&mut fixture);
    assert!(flood(&mut fixture, &mut client, &id, 2, SYNCS));
    assert_eq!(waiting(&fixture, &id), Some(Waiting::Writable));
    drop(client);
    for _ in 0..20 {
        dispatch(&mut fixture, Duration::from_millis(10));
    }
    assert_eq!(
        fixture.state.client_flush.behind(),
        0,
        "a wait on a client that hung up"
    );
    let wakes = fixture.state.client_flush.counts().wakes;
    assert!(wakes <= 1, "{wakes} wakeups for one hang-up");
}

/// A connection that breaks while events are queued (the client shut its
/// reading side, then read what it had): the watch that finds it broken ends
/// rather than firing on a socket that stays writable, the failure is logged
/// once however many passes see it, and nothing watches it after.
#[test]
fn a_broken_connection_is_logged_once_and_not_watched() {
    let mut fixture = fixture();
    let (mut client, id) = connect(&mut fixture);
    assert!(flood(&mut fixture, &mut client, &id, 2, SYNCS));
    assert_eq!(waiting(&fixture, &id), Some(Waiting::Writable));
    client.shutdown(Shutdown::Read).expect("a shutdown");
    // What was already sent can still be read, which makes room in the
    // socket: the watch fires, and its flush finds the pipe broken.
    let mut buf = vec![0u8; 1 << 16];
    for _ in 0..20 {
        while matches!(client.read(&mut buf), Ok(n) if n > 0) {}
        dispatch(&mut fixture, Duration::from_millis(10));
    }
    let wakes = fixture.state.client_flush.counts().wakes;
    assert!(
        (1..=2).contains(&wakes),
        "{wakes} wakeups for one broken connection, which has room to write"
    );
    assert_eq!(waiting(&fixture, &id), Some(Waiting::Failed));
    for _ in 0..5 {
        fixture.state.flush_clients();
    }
    assert_eq!(waiting(&fixture, &id), Some(Waiting::Failed));
    assert_eq!(fixture.state.client_flush.counts().failures_logged, 1);
}

/// Several clients behind at once each get theirs, in any order they read.
#[test]
fn several_clients_behind_at_once_each_get_their_events() {
    let mut fixture = fixture();
    let mut connected: Vec<_> = (0..4).map(|_| connect(&mut fixture)).collect();
    for (client, id) in &mut connected {
        assert!(flood(&mut fixture, client, id, 2, SYNCS));
    }
    assert_eq!(fixture.state.client_flush.behind(), 4);
    let want = REPLY * SYNCS as usize;
    for (index, (client, _)) in connected.iter_mut().enumerate().rev() {
        let (got, _) = drain(&mut fixture, client, want);
        assert_eq!(got, want, "client {index}");
    }
    assert_eq!(fixture.state.client_flush.behind(), 0);
}

/// A client that is behind does not hold up one that keeps up.
#[test]
fn a_client_behind_does_not_hold_up_another() {
    let mut fixture = fixture();
    let (mut slow, slow_id) = connect(&mut fixture);
    let (mut fast, fast_id) = connect(&mut fixture);
    assert!(flood(&mut fixture, &mut slow, &slow_id, 2, SYNCS));
    assert_eq!(waiting(&fixture, &slow_id), Some(Waiting::Writable));
    assert!(flood(&mut fixture, &mut fast, &fast_id, 2, 100));
    let (got, _) = drain(&mut fixture, &mut fast, REPLY * 100);
    assert_eq!(got, REPLY * 100);
    assert_eq!(waiting(&fixture, &fast_id), None);
    assert_eq!(waiting(&fixture, &slow_id), Some(Waiting::Writable));
}
