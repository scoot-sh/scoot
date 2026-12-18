//! One client writes `wl_display.sync` without pause (and reads its
//! replies on another thread, so the backend never disconnects it for a
//! full buffer), while a well-behaved client sends one sync and a calloop
//! timer is due. Both must be served within [`BOUND`], not when the flood
//! ends.
//!
//! The flood stops on its own after [`FLOOD_FOR`], so a dispatch that never
//! returns while it lasts shows up as a measured delay and an assertion,
//! not as a hang; the watchdog is only a backstop.

use std::cell::Cell;
use std::io::{ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::reexports::wayland_server::backend::ClientId;

use crate::compositor::client_buffer::CLIENT_BUFFER_MAX;
use crate::compositor::decorations::Appearance;
use crate::compositor::test_support::Harness;
use crate::compositor::wayland_accept::admit;

type Fixture = Harness<(), ()>;

/// How long a well-behaved client or a timer may wait while another client
/// floods.
const BOUND: Duration = Duration::from_millis(500);

/// How long each flood lasts. Well past [`BOUND`], so a dispatch held for
/// the whole flood fails the bound by seconds.
const FLOOD_FOR: Duration = Duration::from_secs(4);

/// The bytes scoot sends back for one sync.
const REPLY: usize = 24;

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

/// A client writing syncs without pause until `stop` or [`FLOOD_FOR`],
/// with a second thread reading every reply. Returns the two threads.
fn flood(client: UnixStream, stop: Arc<AtomicBool>) -> [std::thread::JoinHandle<()>; 2] {
    let mut reader = client.try_clone().expect("a second handle");
    reader
        .set_read_timeout(Some(Duration::from_millis(50)))
        .expect("a read timeout");
    let read_stop = stop.clone();
    let read = std::thread::spawn(move || {
        let mut buf = vec![0u8; 1 << 16];
        while !read_stop.load(Ordering::Relaxed) {
            match reader.read(&mut buf) {
                Ok(0) => return,
                Ok(_) => {}
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                Err(_) => return,
            }
        }
    });
    let mut writer = client;
    writer
        .set_write_timeout(Some(Duration::from_millis(50)))
        .expect("a write timeout");
    let write = std::thread::spawn(move || {
        let until = Instant::now() + FLOOD_FOR;
        let mut id = 2u32;
        while !stop.load(Ordering::Relaxed) && Instant::now() < until {
            let bytes = syncs(id, 256);
            id = id.wrapping_add(256).max(2);
            let mut sent = 0;
            while sent < bytes.len() && !stop.load(Ordering::Relaxed) {
                match writer.write(&bytes[sent..]) {
                    Ok(n) => sent += n,
                    Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                    Err(_) => return,
                }
            }
        }
    });
    [write, read]
}

/// Sets its flag when dropped, so a test that panics also stands its
/// watchdog down (under one-process `cargo test` the watchdog would
/// otherwise end the whole run).
struct Done(Arc<AtomicBool>);

impl Drop for Done {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// Ends the process if the test is still running after `limit`: a dispatch
/// that never returns, even after every flood has stopped, fails the test
/// instead of hanging the run.
fn watchdog(limit: Duration) -> Done {
    let done = Arc::new(AtomicBool::new(false));
    let flag = done.clone();
    std::thread::spawn(move || {
        let until = Instant::now() + limit;
        while !flag.load(Ordering::Relaxed) {
            if Instant::now() >= until {
                eprintln!("the test ran past {limit:?}: a compositor dispatch hung");
                std::process::exit(99);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    });
    Done(done)
}

/// What the test measured for the well-behaved client and the timer.
struct Served {
    reply: Option<Duration>,
    timer: Option<Duration>,
}

/// With `flooders` flooding, sends one sync from a fresh well-behaved
/// client and arms a 1 ms timer, then dispatches until both are served or
/// the flood has long ended.
fn serve_beside(fixture: &mut Fixture, flooders: usize) -> Served {
    let stop = Arc::new(AtomicBool::new(false));
    let mut threads = Vec::new();
    for _ in 0..flooders {
        let (client, _) = connect(fixture);
        threads.extend(flood(client, stop.clone()));
    }
    let (mut steady, _) = connect(fixture);
    steady.set_nonblocking(true).expect("non-blocking");
    // Let the floods fill their sockets first, dispatching nothing.
    std::thread::sleep(Duration::from_millis(20));
    let start = Instant::now();
    let fired: Rc<Cell<Option<Instant>>> = Rc::new(Cell::new(None));
    let on_fire = fired.clone();
    fixture
        .event_loop
        .handle()
        .insert_source(
            Timer::from_duration(Duration::from_millis(1)),
            move |_, _, _| {
                on_fire.set(Some(Instant::now()));
                TimeoutAction::Drop
            },
        )
        .expect("a timer");
    steady.write_all(&syncs(2, 1)).expect("the steady client's sync");
    let mut got = 0;
    let mut replied = None;
    let mut buf = [0u8; 256];
    let give_up = start + FLOOD_FOR * 2;
    while (replied.is_none() || fired.get().is_none()) && Instant::now() < give_up {
        fixture
            .event_loop
            .dispatch(Some(Duration::from_millis(1)), &mut fixture.state)
            .expect("a compositor dispatch");
        while let Ok(n) = steady.read(&mut buf) {
            if n == 0 {
                break;
            }
            got += n;
        }
        if replied.is_none() && got >= REPLY {
            replied = Some(start.elapsed());
        }
    }
    stop.store(true, Ordering::Relaxed);
    for thread in threads {
        let _ = thread.join();
    }
    Served {
        reply: replied,
        timer: fired.get().map(|at| at - start),
    }
}

fn assert_served(served: &Served, what: &str) {
    let reply = served.reply.expect("the steady client's reply never came");
    let timer = served.timer.expect("the timer never fired");
    assert!(
        reply < BOUND,
        "{what}: the well-behaved client waited {reply:?} for its reply (bound {BOUND:?})"
    );
    assert!(
        timer < BOUND,
        "{what}: the timer fired {timer:?} late (bound {BOUND:?})"
    );
}

#[test]
fn a_client_that_never_stops_writing_cannot_hold_back_other_clients_or_timers() {
    let _done = watchdog(FLOOD_FOR * 4);
    let mut fixture = fixture();
    let served = serve_beside(&mut fixture, 1);
    assert_served(&served, "one flooding client");
}
