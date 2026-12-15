use std::cell::Cell;
use std::io::{self, Write};
use std::time::{Duration, Instant};

use super::Writer;

/// A reader that takes `per_call` bytes a write, after `interrupts`
/// interrupted writes, or never takes anything when `stalled`.
struct Reader {
    taken: Vec<u8>,
    per_call: usize,
    interrupts: usize,
    stalled: bool,
    calls: usize,
}

impl Reader {
    fn draining(per_call: usize) -> Self {
        Self {
            taken: Vec::new(),
            per_call,
            interrupts: 0,
            stalled: false,
            calls: 0,
        }
    }
}

impl Write for Reader {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.calls += 1;
        if self.stalled {
            // A blocked write the wake-up timer interrupted.
            return Err(io::ErrorKind::Interrupted.into());
        }
        if self.interrupts > 0 {
            self.interrupts -= 1;
            return Err(io::ErrorKind::Interrupted.into());
        }
        let n = bytes.len().min(self.per_call);
        self.taken.extend_from_slice(&bytes[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_stop_ends_a_stream_whose_reader_has_stalled_once_the_grace_runs_out() {
    let mut reader = Reader::draining(0);
    reader.stalled = true;
    let mut writer = Writer::new(Duration::from_millis(50));
    // The stop lands while the first frame is blocked: the first check
    // says no, every later one yes.
    let checks = Cell::new(0);
    let stop = || {
        checks.set(checks.get() + 1);
        checks.get() > 1
    };
    let started = Instant::now();
    writer.write(&mut reader, &[7; 16], 1000, &stop);
    assert!(writer.closed());
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(reader.taken.is_empty());
}

#[test]
fn an_interrupted_write_with_no_stop_is_retried() {
    let mut reader = Reader::draining(usize::MAX);
    reader.interrupts = 3;
    let mut writer = Writer::new(Duration::ZERO);
    writer.write(&mut reader, b"frame", 2, &|| false);
    assert!(!writer.closed());
    assert_eq!(reader.taken, b"frameframe");
}

#[test]
fn a_stop_lets_the_frame_being_written_finish_within_the_grace() {
    // A reader that drains slowly: the stop after the first byte still
    // gets a whole image, so the stream never ends mid-frame.
    let mut reader = Reader::draining(1);
    let mut writer = Writer::new(Duration::from_secs(60));
    let checks = Cell::new(0);
    let stop = || {
        checks.set(checks.get() + 1);
        checks.get() > 1
    };
    writer.write(&mut reader, b"frame", 1, &stop);
    assert!(checks.get() > 1, "the stop was seen mid-frame");
    assert_eq!(reader.taken, b"frame");
}

#[test]
fn after_the_grace_no_further_frames_are_begun() {
    let mut reader = Reader::draining(usize::MAX);
    let mut writer = Writer::new(Duration::ZERO);
    writer.write(&mut reader, b"frame", 100, &|| true);
    assert!(writer.closed());
    assert!(
        reader.taken.is_empty(),
        "{} bytes written after the stop",
        reader.taken.len()
    );
}

#[test]
fn a_reader_that_goes_closes_the_stream() {
    struct Gone;
    impl Write for Gone {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut writer = Writer::new(Duration::from_secs(1));
    writer.write(&mut Gone, b"frame", 3, &|| false);
    assert!(writer.closed());
}

/// A reader that takes `room` bytes in all, then goes (EPIPE).
struct Leaves {
    taken: Vec<u8>,
    room: usize,
}

impl Write for Leaves {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let n = bytes.len().min(self.room - self.taken.len());
        if n == 0 {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        self.taken.extend_from_slice(&bytes[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn every_frame_written_whole_is_counted() {
    let mut reader = Reader::draining(2);
    let mut writer = Writer::new(Duration::from_secs(1));
    assert_eq!(writer.write(&mut reader, b"frame", 3, &|| false), 3);
    assert_eq!(reader.taken, b"frameframeframe");
}

#[test]
fn a_reader_that_goes_mid_frame_is_credited_only_the_whole_frames_before() {
    let mut reader = Leaves {
        taken: Vec::new(),
        room: 12,
    };
    let mut writer = Writer::new(Duration::from_secs(1));
    assert_eq!(writer.write(&mut reader, b"frame", 5, &|| false), 2);
    assert!(writer.closed());
    assert_eq!(writer.write(&mut reader, b"frame", 5, &|| false), 0);
}

#[test]
fn a_frame_the_grace_cuts_short_is_not_counted() {
    let mut reader = Reader::draining(0);
    reader.stalled = true;
    let mut writer = Writer::new(Duration::ZERO);
    let checks = Cell::new(0);
    let stop = || {
        checks.set(checks.get() + 1);
        checks.get() > 1
    };
    assert_eq!(writer.write(&mut reader, &[7; 16], 4, &stop), 0);
    assert!(writer.closed());
}

#[test]
fn frames_the_grace_stops_before_they_begin_are_not_counted() {
    let mut reader = Reader::draining(usize::MAX);
    let mut writer = Writer::new(Duration::ZERO);
    assert_eq!(writer.write(&mut reader, b"frame", 100, &|| true), 0);
}
