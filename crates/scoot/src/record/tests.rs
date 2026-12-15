use wayland_client::protocol::wl_shm::Format;

use super::{Batch, Constraints, settle_batch};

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
        settle_batch(Some((320, 200)), &[Format::Argb8888], Some(RECORDING)),
        Batch::Unchanged
    );
    assert_eq!(settle_batch(None, &[], Some(RECORDING)), Batch::Unchanged);
}
