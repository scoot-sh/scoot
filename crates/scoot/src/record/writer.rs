//! Writing frames to a reader that may stall or go, without outliving a
//! stop signal by much more than [`GRACE`].
//!
//! `Write::write_all` retries a write the stop signal interrupted, so a
//! recorder blocked on a reader that stopped draining would ignore SIGINT
//! for as long as the reader stalls. Here a stop lets the frame being
//! written finish, so the stream does not end mid-image, for at most
//! [`GRACE`]: the wake-up timer the stop signal arms interrupts a blocked
//! write, and once the grace has run out the stream is over, even if that
//! cuts the frame being written short.

use std::io::{ErrorKind, Write};
use std::time::{Duration, Instant};

/// How long a stop waits for the frame being written to finish.
pub const GRACE: Duration = Duration::from_secs(1);

/// The stream's state across frames.
pub struct Writer {
    grace: Duration,
    /// When the writer first saw the stop.
    stop_seen: Option<Instant>,
    /// Whether the stream is over: the reader went, or the stop's grace ran
    /// out.
    closed: bool,
}

impl Writer {
    pub fn new(grace: Duration) -> Self {
        Self {
            grace,
            stop_seen: None,
            closed: false,
        }
    }

    pub fn closed(&self) -> bool {
        self.closed
    }

    /// Writes `frame` `count` times, or fewer if the stream ends, and says
    /// how many whole frames reached `out`. `stop` says whether a stop has
    /// been asked for, read before every write.
    pub fn write(
        &mut self,
        out: &mut impl Write,
        frame: &[u8],
        count: u64,
        stop: &dyn Fn() -> bool,
    ) -> u64 {
        let mut whole = 0;
        for _ in 0..count {
            if self.closed || frame.is_empty() {
                return whole;
            }
            if stop() {
                // Within the grace the slots still due are written, so a
                // recording ends where it was stopped.
                self.note_stop();
                if self.grace_over() {
                    self.closed = true;
                    return whole;
                }
            }
            if self.write_frame(out, frame, stop) {
                whole += 1;
            }
        }
        whole
    }

    /// Writes one frame; says whether all of it reached `out`.
    fn write_frame(&mut self, out: &mut impl Write, frame: &[u8], stop: &dyn Fn() -> bool) -> bool {
        let mut rest = frame;
        while !rest.is_empty() {
            match out.write(rest) {
                Ok(0) => {
                    self.closed = true;
                    return false;
                }
                Ok(written) => rest = &rest[written..],
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(_) => {
                    // EPIPE: the reader is done.
                    self.closed = true;
                    return false;
                }
            }
            if !rest.is_empty() && stop() {
                self.note_stop();
                if self.grace_over() {
                    self.closed = true;
                    return false;
                }
            }
        }
        true
    }

    fn note_stop(&mut self) {
        if self.stop_seen.is_none() {
            self.stop_seen = Some(Instant::now());
        }
    }

    fn grace_over(&self) -> bool {
        self.stop_seen
            .is_some_and(|seen| seen.elapsed() >= self.grace)
    }
}

#[cfg(test)]
mod tests;
