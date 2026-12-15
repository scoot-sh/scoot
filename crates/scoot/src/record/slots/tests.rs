use std::time::Duration;

use super::*;

/// Grid boundary `k` from a base, as the headless compositor stamps frames.
fn at(base: Duration, k: u64) -> Duration {
    base + Duration::from_nanos(k * 1_000_000_000 / 60)
}

const BASE: Duration = Duration::from_secs(100);

#[test]
fn every_frame_drawn_on_consecutive_boundaries_gets_its_own_slot() {
    let mut slots = Slots::default();
    // Ten frames, one per boundary: each one ends the slot of the one before.
    assert_eq!(slots.arrive(at(BASE, 0)), 0);
    for k in 1..10 {
        assert_eq!(slots.arrive(at(BASE, k)), 1, "frame {k}");
    }
    assert_eq!(slots.finish(), 1);
    assert_eq!(
        slots.stats(),
        Stats {
            fresh: 10,
            repeated: 0,
            hitches: 0
        }
    );
}

#[test]
fn a_still_screen_repeats_its_last_frame_in_real_time() {
    let mut slots = Slots::default();
    slots.arrive(at(BASE, 0));
    // Half a second of nothing changing: the frame is written once per slot
    // as each slot closes, not all at once when the next frame comes.
    let mut written = 0;
    for k in 1..=30 {
        written += slots.tick(at(BASE, k));
    }
    // A slot is written one slot after it ends, so the last two are still
    // open at boundary 30.
    assert_eq!(written, 29);
    // The next frame, at boundary 31, closes the rest.
    assert_eq!(slots.arrive(at(BASE, 31)), 2);
    assert_eq!(slots.finish(), 1);
    assert_eq!(
        slots.stats(),
        Stats {
            fresh: 2,
            repeated: 30,
            hitches: 0
        }
    );
}

#[test]
fn the_output_keeps_real_time_when_frames_are_missed() {
    let mut slots = Slots::default();
    slots.arrive(at(BASE, 0));
    // Frames 1 to 3 never came (the compositor or the reader was late).
    assert_eq!(slots.arrive(at(BASE, 4)), 4);
    assert_eq!(slots.finish(), 1);
    // Five slots in all, boundaries 0 to 4: the clip is as long as it ran.
    assert_eq!(
        slots.stats(),
        Stats {
            fresh: 2,
            repeated: 3,
            hitches: 0
        }
    );
}

#[test]
fn render_time_jitter_never_moves_a_frame_into_its_neighbours_slot() {
    let mut slots = Slots::default();
    // Stamps up to 8 ms either side of the boundary still land in its slot.
    let early = Duration::from_millis(8);
    assert_eq!(slots.arrive(at(BASE, 0)), 0);
    assert_eq!(slots.arrive(at(BASE, 1) + early), 1);
    assert_eq!(slots.arrive(at(BASE, 2) - early), 1);
    assert_eq!(slots.arrive(at(BASE, 3)), 1);
    assert_eq!(slots.finish(), 1);
    assert_eq!(
        slots.stats(),
        Stats {
            fresh: 4,
            repeated: 0,
            hitches: 0
        }
    );
}

#[test]
fn two_frames_in_one_slot_keep_the_newer() {
    let mut slots = Slots::default();
    slots.arrive(at(BASE, 0));
    // A second frame in the same slot replaces the first: nothing written.
    assert_eq!(slots.arrive(at(BASE, 0) + Duration::from_millis(2)), 0);
    assert_eq!(slots.arrive(at(BASE, 1)), 1);
    assert_eq!(slots.finish(), 1);
    assert_eq!(
        slots.stats(),
        Stats {
            fresh: 2,
            repeated: 0,
            hitches: 0
        }
    );
}

#[test]
fn a_frame_arriving_after_its_slot_was_written_takes_the_next_one() {
    let mut slots = Slots::default();
    slots.arrive(at(BASE, 0));
    // Slots 0 to 4 written by the clock.
    assert_eq!(slots.tick(at(BASE, 6)), 5);
    // A frame stamped for slot 3 turns up late: the past is already
    // written, so it shows in the first slot still open, never rewinds.
    assert_eq!(slots.arrive(at(BASE, 3)), 0);
    assert_eq!(slots.finish(), 1);
    assert_eq!(
        slots.stats(),
        Stats {
            fresh: 2,
            repeated: 4,
            hitches: 0
        }
    );
}

#[test]
fn nothing_is_written_before_the_first_frame() {
    let mut slots = Slots::default();
    assert_eq!(slots.tick(at(BASE, 50)), 0);
    assert_eq!(slots.next_deadline(), None);
    assert_eq!(slots.finish(), 0);
    assert_eq!(
        slots.stats(),
        Stats {
            fresh: 0,
            repeated: 0,
            hitches: 0
        }
    );
}

#[test]
fn the_next_deadline_is_when_the_oldest_open_slot_closes() {
    let mut slots = Slots::default();
    slots.arrive(at(BASE, 10));
    // Slot 0 is centred on boundary 10, ends half a slot later, and closes
    // one slot after that.
    let deadline = slots.next_deadline().expect("a frame is held");
    let expected = at(BASE, 10)
        + Duration::from_nanos(1_000_000_000 / 120)
        + Duration::from_nanos(1_000_000_000 / 60);
    assert!(
        deadline.abs_diff(expected) <= Duration::from_nanos(2),
        "{deadline:?}"
    );
    // Ticking exactly at that deadline writes slot 0 and moves on.
    assert_eq!(slots.tick(deadline), 1);
    assert!(slots.next_deadline().expect("still held") > deadline);
}

#[test]
fn finishing_twice_writes_the_last_frame_once() {
    let mut slots = Slots::default();
    slots.arrive(at(BASE, 0));
    assert_eq!(slots.finish(), 1);
    assert_eq!(slots.finish(), 0);
}

#[test]
fn a_frame_one_to_three_slots_late_in_motion_counts_as_a_hitch_and_a_long_pause_does_not() {
    let mut slots = Slots::default();
    slots.arrive(at(BASE, 0));
    slots.arrive(at(BASE, 1)); // on time
    slots.arrive(at(BASE, 3)); // one frame missed: a hitch
    slots.arrive(at(BASE, 7)); // three missed: a hitch
    slots.arrive(at(BASE, 40)); // a still screen, then motion again
    assert_eq!(slots.stats().hitches, 2);
}

#[test]
fn a_change_shortly_after_a_still_screen_is_not_a_hitch() {
    let mut slots = Slots::default();
    slots.arrive(at(BASE, 0));
    slots.arrive(at(BASE, 40)); // a key press after a still screen
    slots.arrive(at(BASE, 42)); // the client's redraw two frames later
    assert_eq!(slots.stats().hitches, 0);
}

#[test]
fn motion_at_half_rate_is_all_hitches() {
    let mut slots = Slots::default();
    slots.arrive(at(BASE, 0));
    for k in 1..=10 {
        slots.arrive(at(BASE, 2 * k));
    }
    // The first gap has no motion before it; the other nine are hitches.
    assert_eq!(slots.stats().hitches, 9);
}
