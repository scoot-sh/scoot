use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use wayland_client::protocol::wl_shm::Format;

use super::slots::Slots;
use super::writer::Writer;
use super::{
    Batch, Constraints, RESIZED, Stream, Written, note_stop_signal, rejected_buffer, settle_batch,
};

const RECORDING: Constraints = Constraints {
    width: 320,
    height: 200,
    format: Format::Xrgb8888,
};

#[test]
fn a_first_batch_records_at_its_size_preferring_an_opaque_format() {
    assert_eq!(
        settle_batch(
            Some((320, 200)),
            &[Format::Argb8888, Format::Xrgb8888],
            None
        ),
        Batch::First(RECORDING)
    );
    assert_eq!(
        settle_batch(Some((320, 200)), &[Format::Argb8888], None),
        Batch::First(Constraints {
            format: Format::Argb8888,
            ..RECORDING
        })
    );
}

#[test]
fn a_first_batch_with_no_usable_size_or_format_is_refused() {
    assert_eq!(
        settle_batch(None, &[Format::Xrgb8888], None),
        Batch::Unusable
    );
    assert_eq!(
        settle_batch(Some((0, 200)), &[Format::Xrgb8888], None),
        Batch::Unusable
    );
    assert_eq!(
        settle_batch(Some((320, 200)), &[Format::Rgb565], None),
        Batch::Unusable
    );
}

#[test]
fn an_output_that_shrinks_while_recording_stops_the_recording() {
    // The compositor still accepts the old, larger buffers after a shrink
    // and fills only their corner, so no failed frame would ever say so.
    assert_eq!(
        settle_batch(Some((160, 100)), &[Format::Xrgb8888], Some(RECORDING)),
        Batch::Resized
    );
    assert_eq!(
        settle_batch(Some((320, 100)), &[Format::Xrgb8888], Some(RECORDING)),
        Batch::Resized
    );
}

#[test]
fn an_output_that_grows_while_recording_stops_the_recording() {
    assert_eq!(
        settle_batch(Some((640, 400)), &[Format::Xrgb8888], Some(RECORDING)),
        Batch::Resized
    );
}

#[test]
fn a_later_batch_at_the_same_size_changes_nothing() {
    assert_eq!(
        settle_batch(
            Some((320, 200)),
            &[Format::Argb8888, Format::Xrgb8888],
            Some(RECORDING)
        ),
        Batch::Unchanged
    );
    assert_eq!(
        settle_batch(None, &[Format::Xrgb8888], Some(RECORDING)),
        Batch::Unchanged
    );
    // A batch that names no formats says nothing about them.
    assert_eq!(settle_batch(None, &[], Some(RECORDING)), Batch::Unchanged);
}

#[test]
fn a_later_batch_at_the_same_size_without_the_recording_format_drops_it() {
    assert_eq!(
        settle_batch(Some((320, 200)), &[Format::Argb8888], Some(RECORDING)),
        Batch::FormatDropped
    );
    assert_eq!(
        settle_batch(None, &[Format::Rgb565], Some(RECORDING)),
        Batch::FormatDropped
    );
}

#[test]
fn a_later_batch_that_changes_both_size_and_format_is_a_resize() {
    assert_eq!(
        settle_batch(Some((640, 400)), &[Format::Argb8888], Some(RECORDING)),
        Batch::Resized
    );
}

#[test]
fn a_buffer_rejected_after_its_format_was_dropped_names_the_format() {
    let message = rejected_buffer(true, Format::Xrgb8888);
    assert_eq!(
        message,
        "the compositor no longer accepts the recording's pixel format (Xrgb8888); recording stopped"
    );
    assert_ne!(message, RESIZED);
}

#[test]
fn a_buffer_rejected_for_no_stated_reason_does_not_claim_a_resize() {
    assert_eq!(
        rejected_buffer(false, Format::Xrgb8888),
        "the compositor rejected the capture buffer; recording stopped"
    );
}

#[test]
fn a_stop_signal_raises_the_stop_and_arms_the_wake_up_timer_itself() {
    static STOP: AtomicBool = AtomicBool::new(false);
    static ARMED: AtomicUsize = AtomicUsize::new(0);
    fn arm() {
        ARMED.fetch_add(1, Ordering::Relaxed);
    }
    note_stop_signal(&STOP, arm);
    assert!(STOP.load(Ordering::Relaxed));
    assert_eq!(ARMED.load(Ordering::Relaxed), 1);
}

#[test]
fn a_stop_that_lands_between_the_check_and_a_stalled_write_still_ends_the_stream() {
    // The race: the writer reads "no stop", the signal arrives, then the
    // write blocks on a reader that has stalled. Only a timer armed by the
    // signal itself can interrupt that write.
    static STOP: AtomicBool = AtomicBool::new(false);
    static ARMED: AtomicBool = AtomicBool::new(false);
    fn arm() {
        ARMED.store(true, Ordering::Relaxed);
    }
    struct StallsAsTheSignalLands;
    impl Write for StallsAsTheSignalLands {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            if !STOP.load(Ordering::Relaxed) {
                note_stop_signal(&STOP, arm);
            }
            assert!(
                ARMED.load(Ordering::Relaxed),
                "the write blocked with no timer armed to interrupt it"
            );
            Err(io::ErrorKind::Interrupted.into())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut writer = Writer::new(Duration::ZERO);
    let stop = || STOP.load(Ordering::Relaxed);
    assert_eq!(
        writer.write(&mut StallsAsTheSignalLands, b"frame", 3, &stop),
        0
    );
    assert!(writer.closed());
}

/// A reader that takes `room` bytes in all, then goes (EPIPE).
struct Leaves {
    taken: usize,
    room: usize,
}

impl Write for Leaves {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let n = bytes.len().min(self.room - self.taken);
        if n == 0 {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        self.taken += n;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn stream_holding(frame: &[u8]) -> Stream {
    Stream {
        slots: Slots::default(),
        held: frame.to_vec(),
        scratch: Vec::new(),
        writer: Writer::new(Duration::from_secs(1)),
        held_fresh: true,
        written: Written::default(),
    }
}

#[test]
fn the_summary_counts_a_held_frame_fresh_once_then_as_repeats() {
    let mut stream = stream_holding(b"frame");
    let mut reader = Leaves {
        taken: 0,
        room: usize::MAX,
    };
    stream.write_held(&mut reader, 1);
    stream.write_held(&mut reader, 3);
    assert_eq!(
        stream.written,
        Written {
            fresh: 1,
            repeated: 3
        }
    );
}

#[test]
fn the_summary_counts_only_whole_frames_that_reached_the_reader() {
    // Five slots were due; the reader took two frames and part of a third.
    let mut stream = stream_holding(b"frame");
    let mut reader = Leaves { taken: 0, room: 12 };
    stream.write_held(&mut reader, 5);
    stream.write_held(&mut reader, 5);
    assert_eq!(
        stream.written,
        Written {
            fresh: 1,
            repeated: 1
        }
    );
}

#[test]
fn a_held_frame_the_reader_never_took_whole_is_not_counted_fresh() {
    let mut stream = stream_holding(b"frame");
    let mut reader = Leaves { taken: 0, room: 3 };
    stream.write_held(&mut reader, 2);
    assert_eq!(stream.written, Written::default());
}
