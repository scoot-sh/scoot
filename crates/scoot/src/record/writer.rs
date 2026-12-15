//! Writing frames to a reader that may stall or go, without outliving a
//! stop signal by much more than [`GRACE`].
//!
//! `Write::write_all` retries a write the stop signal interrupted, so a
//! recorder blocked on a reader that stopped draining would ignore SIGINT
//! for as long as the reader stalls. Here a stop lets the frame being
//! written finish, so the stream does not end mid-image, for at most
//! [`GRACE`]: the caller's wake-up timer interrupts a blocked write, and
//! once the grace has run out the stream is over.

use std::io::{ErrorKind, Write};
use std::time::{Duration, Instant};

/// How long a stop waits for the frame being written to finish.
pub const GRACE: Duration = Duration::from_secs(1);

/// The stream's state across frames.
pub struct Writer {
    grace: Duration,
    /// When the writer first saw the stop.
    stop_seen: Option<Instant>,
    /// Arms a timer that interrupts blocked writes, called once on stop.
    wake_up: fn(),
    /// Whether the stream is over: the reader went, or the stop's grace ran
    /// out.
    closed: bool,
}

impl Writer {
    pub fn new(grace: Duration, wake_up: fn()) -> Self {
        Self {
            grace,
            stop_seen: None,
            wake_up,
            closed: false,
        }
    }

    pub fn closed(&self) -> bool {
        self.closed
    }

    /// Writes `frame` `count` times, or fewer if the stream ends. `stop`
    /// says whether a stop has been asked for, read before every write.
    pub fn write(
        &mut self,
        out: &mut impl Write,
        frame: &[u8],
        count: u64,
        stop: &dyn Fn() -> bool,
    ) {
        for _ in 0..count {
            if self.closed || frame.is_empty() {
                return;
            }
            if stop() {
                // Within the grace the slots still due are written, so a
                // recording ends where it was stopped.
                self.note_stop();
                if self.grace_over() {
                    self.closed = true;
                    return;
                }
            }
            self.write_frame(out, frame, stop);
        }
    }

    fn write_frame(&mut self, out: &mut impl Write, frame: &[u8], stop: &dyn Fn() -> bool) {
        let mut rest = frame;
        while !rest.is_empty() {
            match out.write(rest) {
                Ok(0) => {
                    self.closed = true;
                    return;
                }
                Ok(written) => rest = &rest[written..],
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(_) => {
                    // EPIPE: the reader is done.
                    self.closed = true;
                    return;
                }
            }
            if !rest.is_empty() && stop() {
                self.note_stop();
                if self.grace_over() {
                    self.closed = true;
                    return;
                }
            }
        }
    }

    fn note_stop(&mut self) {
        if self.stop_seen.is_none() {
            self.stop_seen = Some(Instant::now());
            (self.wake_up)();
        }
    }

    fn grace_over(&self) -> bool {
        self.stop_seen
            .is_some_and(|seen| seen.elapsed() >= self.grace)
    }
}

#[cfg(test)]
mod tests;
