//! One client or several write `wl_display.sync` without pause while a
//! well-behaved client sends a few syncs and a calloop timer is due. The
//! well-behaved client's replies (all of them, in order) and the timer must
//! come within [`BOUND`], not when the flood ends, and a flooding client is
//! slowed down, never disconnected for flooding: its own replies come back
//! complete and in order.
//!
//! Each flood stops on its own after [`FLOOD_FOR`], so a dispatch that
//! never returns while it lasts shows up as a measured delay and an
//! assertion, not as a hang; the watchdog is only a backstop.

use std::cell::Cell;
use std::io::{ErrorKind, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::reexports::wayland_server::backend::ClientId;

use crate::compositor::client_buffer::CLIENT_BUFFER_MAX;
use crate::compositor::decorations::Appearance;
use crate::compositor::state::ClientState;
use crate::compositor::test_support::Harness;
use crate::compositor::wayland_accept::admit;

type Fixture = Harness<(), ()>;

/// How long a well-behaved client or a timer may wait while others flood.
const BOUND: Duration = Duration::from_millis(500);

/// How long each flood lasts at most. Well past [`BOUND`], so a dispatch
/// held for the whole flood fails the bound by seconds.
const FLOOD_FOR: Duration = Duration::from_secs(4);

/// The syncs the well-behaved client sends.
const STEADY_SYNCS: u32 = 50;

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

/// A client inserted the way Smithay inserts XWayland: straight into the
/// display, with no socket recorded.
fn connect_like_xwayland(fixture: &mut Fixture) -> (UnixStream, ClientId) {
    let (server, client) = UnixStream::pair().expect("a socket pair");
    let id = fixture
        .state
        .display_handle
        .insert_client(server, Arc::new(ClientState::default()))
        .expect("an inserted client")
        .id();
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

/// Reads replies as they come, checking that the `wl_callback.done` ids are
/// the syncs' ids in order from 2, and counting them.
struct Replies {
    carry: Vec<u8>,
    next: u32,
    in_order: bool,
}

impl Replies {
    fn new() -> Self {
        Self {
            carry: Vec::new(),
            next: 2,
            in_order: true,
        }
    }

    fn take(&mut self, bytes: &[u8]) {
        self.carry.extend_from_slice(bytes);
        let whole = self.carry.len() / 12 * 12;
        for message in self.carry[..whole].as_chunks::<12>().0 {
            let word = |at: usize| {
                u32::from_ne_bytes([
                    message[at],
                    message[at + 1],
                    message[at + 2],
                    message[at + 3],
                ])
            };
            // `wl_callback.done` comes from the callback; `delete_id` from
            // the display (object 1).
            if word(0) != 1 {
                self.in_order &= word(0) == self.next;
                self.next += 1;
            }
        }
        self.carry.drain(..whole);
    }

    fn done(&self) -> u32 {
        self.next - 2
    }
}

/// How a flooding client behaves.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Flood {
    /// Writes without pause and reads every reply on a second thread.
    Reads,
    /// Writes without pause and never reads.
    NeverReads,
    /// Reads, but hangs up 100 ms in, in the middle of a write.
    HangsUp,
    /// Reads, connected the way XWayland is.
    LikeXwayland,
}

/// What one flooding client's threads saw.
struct Flooder {
    id: ClientId,
    kind: Flood,
    sent: Arc<AtomicU32>,
    answered: Arc<AtomicU32>,
    in_order: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

fn flood(fixture: &mut Fixture, kind: Flood, stop: &Arc<AtomicBool>) -> Flooder {
    let (client, id) = if kind == Flood::LikeXwayland {
        connect_like_xwayland(fixture)
    } else {
        connect(fixture)
    };
    let sent = Arc::new(AtomicU32::new(0));
    let answered = Arc::new(AtomicU32::new(0));
    let in_order = Arc::new(AtomicBool::new(true));
    let mut threads = Vec::new();
    if kind != Flood::NeverReads {
        let mut reader = client.try_clone().expect("a second handle");
        reader
            .set_read_timeout(Some(Duration::from_millis(20)))
            .expect("a read timeout");
        let (stop, answered, in_order) = (stop.clone(), answered.clone(), in_order.clone());
        threads.push(std::thread::spawn(move || {
            let mut replies = Replies::new();
            let mut buf = vec![0u8; 1 << 16];
            // Once stopped, it still reads what is already in its socket
            // (until a read times out): on a loaded machine this thread
            // can lag the replies scoot has sent it.
            loop {
                let stopping = stop.load(Ordering::Relaxed);
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => replies.take(&buf[..n]),
                    Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                        if stopping {
                            break;
                        }
                    }
                    Err(_) => break,
                }
                answered.store(replies.done(), Ordering::Relaxed);
            }
            answered.store(replies.done(), Ordering::Relaxed);
            in_order.store(replies.in_order, Ordering::Relaxed);
        }));
    }
    let mut writer = client;
    writer
        .set_write_timeout(Some(Duration::from_millis(20)))
        .expect("a write timeout");
    let (stop, sent_so_far) = (stop.clone(), sent.clone());
    threads.push(std::thread::spawn(move || {
        let started = Instant::now();
        let until = started
            + if kind == Flood::HangsUp {
                Duration::from_millis(100)
            } else {
                FLOOD_FOR
            };
        let mut next = 2u32;
        // Whole syncs only, so the count of syncs sent is exact.
        while !stop.load(Ordering::Relaxed) && Instant::now() < until {
            let bytes = syncs(next, 256);
            let mut at = 0;
            while at < bytes.len() && !stop.load(Ordering::Relaxed) {
                match writer.write(&bytes[at..]) {
                    Ok(n) => at += n,
                    Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                        if Instant::now() >= until {
                            break;
                        }
                    }
                    Err(_) => return,
                }
            }
            next += (at / 12) as u32;
            sent_so_far.store(next - 2, Ordering::Relaxed);
            if at < bytes.len() {
                break;
            }
        }
        if kind == Flood::HangsUp {
            // Mid-burst: part of a sync, then gone.
            let _ = writer.write(&syncs(next, 1)[..5]);
            let _ = writer.shutdown(Shutdown::Both);
        }
    }));
    Flooder {
        id,
        kind,
        sent,
        answered,
        in_order,
        threads,
    }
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

fn dispatch(fixture: &mut Fixture) {
    fixture
        .event_loop
        .dispatch(Some(Duration::from_millis(1)), &mut fixture.state)
        .expect("a compositor dispatch");
}

/// With one flooding client per entry of `floods`, sends [`STEADY_SYNCS`]
/// from a fresh well-behaved client and arms a 1 ms timer, then dispatches
/// until both are served (or long after the floods end). Asserts the bound,
/// the well-behaved client's replies, and that every flooder that reads is
/// still connected when the well-behaved client has been served; then stops
/// the floods, drains what the reading flooders are owed, and returns them.
fn serve_beside(fixture: &mut Fixture, floods: &[Flood]) -> Vec<Flooder> {
    let stop = Arc::new(AtomicBool::new(false));
    let flooders: Vec<_> = floods
        .iter()
        .map(|&kind| flood(fixture, kind, &stop))
        .collect();
    let (mut steady, _) = connect(fixture);
    steady.set_nonblocking(true).expect("non-blocking");
    // Let the floods fill their sockets first, dispatching nothing: each
    // flooder has written a burst before the well-behaved client starts.
    // A fixed 20 ms was not always enough on a loaded machine, and a flood
    // that had not started by the time the well-behaved client was served
    // was never read at all.
    let ready_by = Instant::now() + FLOOD_FOR;
    while flooders.iter().any(|f| f.sent.load(Ordering::Relaxed) == 0) {
        assert!(Instant::now() < ready_by, "a flood never started writing");
        std::thread::sleep(Duration::from_millis(1));
    }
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
    // In two writes, so the second lands while the floods are being served.
    let bytes = syncs(2, STEADY_SYNCS);
    let half = bytes.len() / 2 / 12 * 12;
    steady
        .write_all(&bytes[..half])
        .expect("the steady client's syncs");
    let mut replies = Replies::new();
    let mut replied = None;
    let mut wrote_rest = false;
    let mut buf = [0u8; 4096];
    let give_up = start + FLOOD_FOR * 2;
    while (replied.is_none() || fired.get().is_none()) && Instant::now() < give_up {
        dispatch(fixture);
        if !wrote_rest {
            steady
                .write_all(&bytes[half..])
                .expect("the rest of the syncs");
            wrote_rest = true;
        }
        while let Ok(n) = steady.read(&mut buf) {
            if n == 0 {
                break;
            }
            replies.take(&buf[..n]);
        }
        if replied.is_none() && replies.done() == STEADY_SYNCS {
            replied = Some(start.elapsed());
        }
    }
    let connected = clients(fixture);
    eprintln!(
        "{floods:?}: replies after {replied:?}, timer after {:?}",
        fired.get().map(|at| at - start)
    );
    let reply = replied.expect("the well-behaved client's replies never all came");
    let timer = fired
        .get()
        .map(|at| at - start)
        .expect("the timer never fired");
    assert!(
        replies.in_order,
        "{floods:?}: the well-behaved client's replies came out of order"
    );
    assert!(
        reply < BOUND,
        "{floods:?}: the well-behaved client waited {reply:?} for its replies (bound {BOUND:?})"
    );
    assert!(
        timer < BOUND,
        "{floods:?}: the timer fired {timer:?} late (bound {BOUND:?})"
    );
    for flooder in &flooders {
        if matches!(flooder.kind, Flood::Reads | Flood::LikeXwayland) {
            assert!(
                connected.contains(&flooder.id),
                "a {:?} flooder was disconnected",
                flooder.kind
            );
        }
    }
    stop.store(true, Ordering::Relaxed);
    let mut flooders = flooders;
    for flooder in &mut flooders {
        for thread in flooder.threads.drain(..) {
            thread.join().expect("a flood thread");
        }
    }
    flooders
}

#[test]
fn a_client_that_never_stops_writing_cannot_hold_back_other_clients_or_timers() {
    let _done = watchdog(FLOOD_FOR * 4);
    let mut fixture = fixture();
    serve_beside(&mut fixture, &[Flood::Reads]);
}

/// The most request bytes one dispatch may read from one client: the
/// backend's input buffer (`DEFAULT_MAX_BUFFER_SIZE` in wayland-backend's
/// `rs/mod.rs`), which a bounded pass fills at most once per client.
const READ_PER_DISPATCH: usize = 4096;

/// How many times the flooder fills its socket and lets scoot dispatch once.
const FLOOD_ROUNDS: u32 = 64;

/// How many dispatches in a row may answer nothing before the drain gives up
/// (each one waits at most 1 ms for something to do).
const STALL_LIMIT: u32 = 1000;

/// A flooder is slowed, not dropped. It keeps its socket full; each
/// dispatch reads at most one input buffer of its requests, so after `n`
/// dispatches at most `n` buffers' worth of syncs is answered; and once it
/// stops, every sync it sent is answered, in order, and it is still
/// connected.
///
/// Counted, not timed, so load on the machine can't change the outcome: on
/// the unbounded dispatch the first dispatch answers the whole socket, and
/// the replies it can't flush pile up in the backend's buffer, round after
/// round, until the 1 MiB cap disconnects the flooder.
#[test]
fn a_flooding_client_is_read_once_per_dispatch_gets_every_reply_in_order_and_stays_connected() {
    let _done = watchdog(FLOOD_FOR * 4);
    let mut fixture = fixture();
    let (mut client, id) = connect(&mut fixture);
    client.set_nonblocking(true).expect("non-blocking");
    let mut replies = Replies::new();
    let mut buf = vec![0u8; 1 << 16];
    let mut dispatches = 0usize;
    let mut serve = |fixture: &mut Fixture, client: &mut UnixStream, replies: &mut Replies| {
        dispatch(fixture);
        dispatches += 1;
        while let Ok(n) = client.read(&mut buf) {
            if n == 0 {
                break;
            }
            replies.take(&buf[..n]);
        }
        let answered = replies.done() as usize;
        assert!(
            answered * 12 <= dispatches * READ_PER_DISPATCH,
            "{dispatches} dispatches answered {answered} syncs: more than one \
             {READ_PER_DISPATCH}-byte read of the flooder's socket per dispatch"
        );
    };
    // One thread: fill the socket until the kernel refuses more, dispatch
    // once, read every reply that came; again. Bursts are written whole,
    // across rounds if need be, so the count of syncs sent is exact.
    let mut burst = Vec::new();
    let mut at = 0;
    let mut sent = 0u32;
    for _ in 0..FLOOD_ROUNDS {
        loop {
            if at == burst.len() {
                burst = syncs(2 + sent, 512);
                sent += 512;
                at = 0;
            }
            match client.write(&burst[at..]) {
                Ok(n) => at += n,
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) => panic!("the flood's write failed: {e}"),
            }
        }
        serve(&mut fixture, &mut client, &mut replies);
    }
    while at < burst.len() {
        match client.write(&burst[at..]) {
            Ok(n) => at += n,
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                serve(&mut fixture, &mut client, &mut replies);
            }
            Err(e) => panic!("the flood's write failed: {e}"),
        }
    }
    let mut stalled = 0;
    while replies.done() < sent && stalled < STALL_LIMIT {
        let before = replies.done();
        serve(&mut fixture, &mut client, &mut replies);
        stalled = if replies.done() == before {
            stalled + 1
        } else {
            0
        };
    }
    assert_eq!(replies.done(), sent, "every sync sent is answered");
    assert!(replies.in_order, "the flooder's replies came out of order");
    assert!(
        clients(&fixture).contains(&id),
        "the flooder was disconnected"
    );
}

#[test]
fn several_clients_flooding_at_once_cannot_hold_back_another() {
    let _done = watchdog(FLOOD_FOR * 4);
    let mut fixture = fixture();
    let flooders = serve_beside(&mut fixture, &[Flood::Reads; 8]);
    for flooder in &flooders {
        assert!(
            flooder.in_order.load(Ordering::Relaxed),
            "a flooder's replies came out of order"
        );
        assert!(
            flooder.answered.load(Ordering::Relaxed) > 0,
            "a flooder was never served"
        );
    }
}

/// A flooder that never reads fills its socket with replies: scoot waits on
/// it (`client_flush.rs`) and the backend disconnects it once its buffer
/// passes the cap, as for any client that stops reading. Neither the wait
/// nor the flood holds back anyone else, and nothing is left waiting.
#[test]
fn a_client_that_floods_and_never_reads_cannot_hold_back_another() {
    let _done = watchdog(FLOOD_FOR * 4);
    let mut fixture = fixture();
    let flooders = serve_beside(&mut fixture, &[Flood::NeverReads, Flood::Reads]);
    assert!(flooders[0].sent.load(Ordering::Relaxed) > 0);
    drop(flooders);
    for _ in 0..50 {
        dispatch(&mut fixture);
    }
    assert_eq!(
        fixture.state.client_flush.behind(),
        0,
        "a gone client is still waited on"
    );
}

/// A flooder that hangs up in the middle of a request is dropped, and its
/// going holds back no one.
#[test]
fn a_flooding_client_that_hangs_up_mid_burst_is_dropped_without_holding_back_another() {
    let _done = watchdog(FLOOD_FOR * 4);
    let mut fixture = fixture();
    // The hang-up comes 100 ms in; the well-behaved client is served long
    // before it, so serve it a second time after.
    let flooders = serve_beside(&mut fixture, &[Flood::HangsUp, Flood::Reads]);
    let gone = flooders[0].id.clone();
    let deadline = Instant::now() + Duration::from_secs(5);
    while clients(&fixture).contains(&gone) && Instant::now() < deadline {
        dispatch(&mut fixture);
    }
    assert!(
        !clients(&fixture).contains(&gone),
        "the client that hung up is still connected"
    );
    serve_beside(&mut fixture, &[Flood::Reads]);
}

/// XWayland is a client of the same display (Smithay inserts it with no
/// socket recorded): a flood from it is bounded the same way.
#[test]
fn a_client_connected_like_xwayland_that_floods_cannot_hold_back_another() {
    let _done = watchdog(FLOOD_FOR * 4);
    let mut fixture = fixture();
    let flooders = serve_beside(&mut fixture, &[Flood::LikeXwayland]);
    assert!(flooders[0].in_order.load(Ordering::Relaxed));
}
