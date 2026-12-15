//! The harness's patience when it is handed a progress channel: time a
//! client spends on its own work, ticking as it goes, is not held against
//! the compositor; a client that stops ticking without an answer still
//! fails the wait one patience after its last tick; and a tick counts from
//! when it was sent, so a compositor dispatch that stalls is not forgiven
//! by a tick read afterwards -- one sent during the stall, or right after.
//!
//! The patience is shortened so each case takes about a second instead of
//! several `PATIENCE`s. The clients here never speak Wayland: what is under
//! test is the wait, not a protocol.

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use smithay::reexports::calloop::timer::{TimeoutAction, Timer};

use super::Harness;
use crate::compositor::decorations::Appearance;

/// The shortened patience these cases wait with.
const SHORT: Duration = Duration::from_millis(300);

/// How often the clients here tick: well inside [`SHORT`].
const TICK: Duration = Duration::from_millis(50);

/// How long a client "stuck" on the compositor stays stuck before it gives
/// up on its own -- long enough that only a timeout ends the wait before
/// it, short enough that a broken wait fails the test in seconds rather
/// than hanging it until nextest's terminate-after.
const STUCK: Duration = Duration::from_secs(3);

/// The timeout the harness panics with.
const TIMED_OUT: &str = "timed out waiting for client 0 to answer or be disconnected";

type Fixture = Harness<Sender<Instant>, ()>;

fn panic_message(panic: &(dyn Any + Send)) -> &str {
    panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or_default()
}

/// A client that keeps ticking for five patiences of its own work before it
/// answers is waited for, and its answer comes back: its time was progress,
/// not a compositor that stopped serving.
#[test]
fn a_client_that_keeps_progressing_is_waited_for_past_the_patience() {
    let mut harness: Fixture = Harness::bare(Appearance::default());
    harness.spawn(|_stream, steps, acks| {
        let progress = steps.recv().map_err(|e| e.to_string())?;
        let busy_until = Instant::now() + SHORT * 5;
        while Instant::now() < busy_until {
            thread::sleep(TICK);
            progress.send(Instant::now()).map_err(|e| e.to_string())?;
        }
        acks.send(()).map_err(|e| e.to_string())
    });
    let (progress, ticks) = channel();

    let started = Instant::now();
    let answer = harness.answer_or_disconnect(progress, Some(&ticks), SHORT);

    assert_eq!(answer, Ok(()));
    assert!(
        started.elapsed() >= SHORT * 5,
        "answered before the client's own work was done"
    );
}

/// A client that ticks for a while and then neither ticks nor answers --
/// as one stuck on a compositor that stopped serving would -- fails the
/// wait with the usual timeout, about one patience after its last tick: the
/// earlier ticks bought it time, and no more.
#[test]
fn a_client_that_stops_progressing_still_times_out_one_patience_after() {
    let mut harness: Fixture = Harness::bare(Appearance::default());
    let last_tick = Arc::new(Mutex::new(None));
    let recorded = Arc::clone(&last_tick);
    harness.spawn(move |_stream, steps, _acks| {
        let progress = steps.recv().map_err(|e| e.to_string())?;
        for _ in 0..10 {
            thread::sleep(TICK);
            let now = Instant::now();
            *recorded.lock().expect("the last-tick lock") = Some(now);
            progress.send(now).map_err(|e| e.to_string())?;
        }
        thread::sleep(STUCK);
        Err("stuck, and never timed out".into())
    });
    let (progress, ticks) = channel();

    let outcome = catch_unwind(AssertUnwindSafe(|| {
        harness.answer_or_disconnect(progress, Some(&ticks), SHORT)
    }));
    let gave_up = Instant::now();

    let panic =
        outcome.expect_err("a client that stopped progressing was waited for until it quit");
    assert!(
        panic_message(&*panic).contains(TIMED_OUT),
        "{}",
        panic_message(&*panic)
    );
    let last_tick = last_tick
        .lock()
        .expect("the last-tick lock")
        .expect("the client ticked");
    let after = gave_up - last_tick;
    assert!(
        after >= SHORT,
        "gave up {after:?} after the last tick, before a patience had passed"
    );
    assert!(
        after < SHORT * 4,
        "gave up {after:?} after the last tick: the patience was not honoured"
    );
}

/// A tick sent while the harness thread is busy inside a compositor
/// dispatch -- the client's last tick, sent just before it flushes, read
/// only once the dispatch handling the flush is over -- counts from when it
/// was sent. A dispatch that stalls longer than the patience fails the wait
/// even though the client answers soon after, as a compositor that takes
/// that long over an attack must.
#[test]
fn a_tick_read_after_a_stalled_dispatch_does_not_excuse_the_stall() {
    let mut harness: Fixture = Harness::bare(Appearance::default());
    let (stalling, stall_started) = channel();
    let (stalled, stall_over) = channel();
    harness.spawn(move |_stream, steps, acks| {
        let progress = steps.recv().map_err(|e| e.to_string())?;
        stall_started.recv().map_err(|e| e.to_string())?;
        progress.send(Instant::now()).map_err(|e| e.to_string())?;
        stall_over.recv().map_err(|e| e.to_string())?;
        // Answer a moment after the stall, as a client the compositor
        // finally got to would: time for the harness to look at its clock.
        thread::sleep(TICK * 4);
        acks.send(()).map_err(|e| e.to_string())
    });
    harness
        .event_loop
        .handle()
        .insert_source(Timer::immediate(), move |_, _, _| {
            let _ = stalling.send(());
            thread::sleep(SHORT * 3);
            let _ = stalled.send(());
            TimeoutAction::Drop
        })
        .expect("a stalling timer");
    let (progress, ticks) = channel();

    let outcome = catch_unwind(AssertUnwindSafe(|| {
        harness.answer_or_disconnect(progress, Some(&ticks), SHORT)
    }));

    let panic = outcome.expect_err("a dispatch stalled for three patiences was forgiven");
    assert!(
        panic_message(&*panic).contains(TIMED_OUT),
        "{}",
        panic_message(&*panic)
    );
}

/// The same stall, with the client back at its own work the moment the
/// stall ends -- as one whose mid-batch round trip the stalled dispatch
/// finally answered would be -- and its fresh tick already waiting when the
/// harness looks at its clock. A dispatch that ran past the deadline set
/// before it is a stall, whatever the client sends afterwards.
#[test]
fn a_tick_sent_right_after_a_stalled_dispatch_does_not_excuse_the_stall() {
    let mut harness: Fixture = Harness::bare(Appearance::default());
    let (stalling, stall_started) = channel();
    let (stalled, stall_over) = channel();
    let (resumed, client_resumed) = channel();
    harness.spawn(move |_stream, steps, acks| {
        let progress = steps.recv().map_err(|e| e.to_string())?;
        stall_started.recv().map_err(|e| e.to_string())?;
        stall_over.recv().map_err(|e| e.to_string())?;
        progress.send(Instant::now()).map_err(|e| e.to_string())?;
        resumed.send(()).map_err(|e| e.to_string())?;
        thread::sleep(TICK * 4);
        acks.send(()).map_err(|e| e.to_string())
    });
    harness
        .event_loop
        .handle()
        .insert_source(Timer::immediate(), move |_, _, _| {
            let _ = stalling.send(());
            thread::sleep(SHORT * 3);
            let _ = stalled.send(());
            // Return only once the client's fresh tick is in the channel,
            // so the harness finds it on its first look: no race decides
            // this case.
            let _ = client_resumed.recv();
            TimeoutAction::Drop
        })
        .expect("a stalling timer");
    let (progress, ticks) = channel();

    let outcome = catch_unwind(AssertUnwindSafe(|| {
        harness.answer_or_disconnect(progress, Some(&ticks), SHORT)
    }));

    let panic = outcome.expect_err("a stall was forgiven by the tick the client sent after it");
    assert!(
        panic_message(&*panic).contains(TIMED_OUT),
        "{}",
        panic_message(&*panic)
    );
}

/// Without a progress channel the wait is what it always was: a patience
/// of wall time from the step, however busy the client is.
#[test]
fn without_a_progress_channel_the_patience_is_wall_time() {
    let mut harness: Fixture = Harness::bare(Appearance::default());
    harness.spawn(|_stream, steps, acks| {
        let progress = steps.recv().map_err(|e| e.to_string())?;
        let busy_until = Instant::now() + SHORT * 5;
        while Instant::now() < busy_until {
            thread::sleep(TICK);
            let _ = progress.send(Instant::now());
        }
        let _ = acks.send(());
        Ok(())
    });
    let (progress, _ticks) = channel();

    let outcome = catch_unwind(AssertUnwindSafe(|| {
        harness.answer_or_disconnect(progress, None, SHORT)
    }));

    assert!(
        outcome.is_err(),
        "a busy client was waited for past the patience with no progress channel"
    );
}
