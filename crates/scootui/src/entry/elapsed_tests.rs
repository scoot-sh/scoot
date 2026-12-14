//! The skew window: how far before its event a frame may be stamped and
//! still read as "not started yet", and where that window ends.

use super::elapsed::elapsed_ms;

#[test]
fn a_frame_up_to_five_seconds_before_its_event_has_not_started() {
    for at in [10_000u32, 100, 0, u32::MAX - 100] {
        assert_eq!(elapsed_ms(at, at), 0, "at {at}");
        assert_eq!(elapsed_ms(at.wrapping_sub(1), at), 0, "at {at}");
        assert_eq!(elapsed_ms(at.wrapping_sub(5_000), at), 0, "at {at}");
    }
}

#[test]
fn a_frame_more_than_five_seconds_before_its_event_reads_the_whole_gap() {
    for at in [10_000u32, 100, 0, u32::MAX - 100] {
        // 5 001 ms before: past the window, so the wrapped difference is
        // the real one (weeks), never 0.
        assert_eq!(
            elapsed_ms(at.wrapping_sub(5_001), at),
            u32::MAX - 5_000,
            "at {at}"
        );
        assert_eq!(
            elapsed_ms(at.wrapping_sub(60_000), at),
            u32::MAX - 59_999,
            "at {at}"
        );
    }
}

#[test]
fn a_frame_after_its_event_reads_the_wrapped_difference() {
    assert_eq!(elapsed_ms(1_500, 1_000), 500);
    assert_eq!(elapsed_ms(49, u32::MAX - 50), 100);
    assert_eq!(elapsed_ms(u32::MAX - 5_001, 0), u32::MAX - 5_001);
}
