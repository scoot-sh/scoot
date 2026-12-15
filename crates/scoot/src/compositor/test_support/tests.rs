//! The harness's patience when it is handed a progress channel: time a
//! client spends on its own work, ticking as it goes, is not held against
//! the compositor, and a client that stops ticking without an answer still
//! fails the wait one patience after its last tick.
//!
//! The patience is shortened so each case takes about a second instead of
//! several `PATIENCE`s. The clients here never speak Wayland: what is under
//! test is the wait, not a protocol.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use super::Harness;
use crate::compositor::decorations::Appearance;

/// The shortened patience these cases wait with.
const SHORT: Duration = Duration::from_millis(300);

/// How often the clients here tick: well inside [`SHORT`].
const TICK: Duration = Duration::from_millis(50);

/// A client that keeps ticking for five patiences of its own work before it
/// answers is waited for, and its answer comes back: its time was progress,
/// not a compositor that stopped serving.
#[test]
fn a_client_that_keeps_progressing_is_waited_for_past_the_patience() {
    let mut harness: Harness<Sender<()>, ()> = Harness::bare(Appearance::default());
    harness.spawn(|_stream, steps, acks| {
        let progress = steps.recv().map_err(|e| e.to_string())?;
        let busy_until = Instant::now() + SHORT * 5;
        while Instant::now() < busy_until {
            thread::sleep(TICK);
            progress.send(()).map_err(|e| e.to_string())?;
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
    let mut harness: Harness<Sender<()>, ()> = Harness::bare(Appearance::default());
    harness.spawn(|_stream, steps, _acks| {
        let progress = steps.recv().map_err(|e| e.to_string())?;
        for _ in 0..10 {
            thread::sleep(TICK);
            progress.send(()).map_err(|e| e.to_string())?;
        }
        // Stuck: no tick, no answer, until the harness drops its sender.
        let _ = steps.recv();
        Ok(())
    });
    let (progress, ticks) = channel();

    let started = Instant::now();
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        harness.answer_or_disconnect(progress, Some(&ticks), SHORT)
    }));
    let waited = started.elapsed();

    let panic = outcome.expect_err("a client that stopped progressing was waited for forever");
    let message = panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or_default();
    assert!(
        message.contains("timed out waiting for client 0 to answer or be disconnected"),
        "{message}"
    );
    let ticking = TICK * 10;
    assert!(
        waited >= ticking + SHORT,
        "gave up {waited:?} in, before a patience had passed since the last tick"
    );
    assert!(
        waited < ticking + SHORT * 4,
        "waited {waited:?}: the patience after the last tick was not honoured"
    );
}

/// Without a progress channel the wait is what it always was: a patience
/// of wall time from the step, however busy the client is.
#[test]
fn without_a_progress_channel_the_patience_is_wall_time() {
    let mut harness: Harness<Sender<()>, ()> = Harness::bare(Appearance::default());
    harness.spawn(|_stream, steps, acks| {
        let progress = steps.recv().map_err(|e| e.to_string())?;
        let busy_until = Instant::now() + SHORT * 5;
        while Instant::now() < busy_until {
            thread::sleep(TICK);
            let _ = progress.send(());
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
