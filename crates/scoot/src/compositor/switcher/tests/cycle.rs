//! One cycle as pure state: opening, stepping, wrapping, removal.

use scoot_core::{OutputId, WindowId};

use super::super::cycle::CYCLE_CAPACITY;
use super::super::{Cycle, Direction, Origin, Removal};
use crate::compositor::keybindings::Modifiers;

const ALT: Modifiers = Modifiers {
    super_: false,
    shift: false,
    ctrl: false,
    alt: true,
};

fn windows(ids: &[u64]) -> impl Iterator<Item = WindowId> + '_ {
    ids.iter().map(|&id| WindowId(id))
}

fn opened(ids: &[u64], focused: Option<u64>, direction: Direction) -> Cycle {
    let mut cycle = Cycle::new();
    assert!(cycle.open(
        windows(ids),
        focused.map(WindowId),
        direction,
        Origin::Keyboard { hold: ALT },
        Some(OutputId(1)),
    ));
    cycle
}

#[test]
fn next_opens_on_the_previous_window() {
    let cycle = opened(&[3, 2, 1], Some(3), Direction::Next);
    assert_eq!(cycle.selected(), Some(1));
    assert_eq!(cycle.selected_id(), Some(WindowId(2)));
    assert!(!cycle.is_visible(), "a cycle opens hidden");
    assert_eq!(cycle.output(), Some(OutputId(1)));
}

/// With nothing focused (an empty workspace in front), the most recent
/// window is the one to go back to.
#[test]
fn next_opens_on_the_most_recent_window_when_it_is_not_focused() {
    let cycle = opened(&[3, 2, 1], None, Direction::Next);
    assert_eq!(cycle.selected_id(), Some(WindowId(3)));
}

#[test]
fn prev_opens_on_the_least_recent_window() {
    let cycle = opened(&[3, 2, 1], Some(3), Direction::Prev);
    assert_eq!(cycle.selected_id(), Some(WindowId(1)));
}

#[test]
fn one_window_selects_itself_either_way() {
    for direction in [Direction::Next, Direction::Prev] {
        let cycle = opened(&[7], Some(7), direction);
        assert_eq!(cycle.selected_id(), Some(WindowId(7)));
    }
}

#[test]
fn no_candidates_open_nothing() {
    let mut cycle = Cycle::new();
    assert!(!cycle.open(windows(&[]), None, Direction::Next, Origin::Ipc, None));
    assert!(!cycle.is_open());
    assert_eq!(cycle.close(), None);
    assert_eq!(cycle.serial(), 0, "nothing opened, no new cycle number");
}

#[test]
fn steps_wrap_both_ways() {
    let mut cycle = opened(&[4, 3, 2, 1], Some(4), Direction::Next);
    let mut seen = Vec::new();
    for _ in 0..5 {
        cycle.step(Direction::Next);
        seen.push(cycle.selected_id().unwrap().0);
    }
    assert_eq!(seen, [2, 1, 4, 3, 2]);
    cycle.step(Direction::Prev);
    cycle.step(Direction::Prev);
    assert_eq!(cycle.selected_id(), Some(WindowId(4)));
    cycle.step(Direction::Prev);
    assert_eq!(cycle.selected_id(), Some(WindowId(1)));
}

#[test]
fn removing_keeps_the_selection_on_its_window_or_clamps() {
    let mut cycle = opened(&[5, 4, 3, 2, 1], Some(5), Direction::Next);
    cycle.step(Direction::Next); // on 3
    assert_eq!(cycle.remove(WindowId(5)), Removal::Removed);
    assert_eq!(cycle.selected_id(), Some(WindowId(3)), "a window before it");
    assert_eq!(cycle.remove(WindowId(2)), Removal::Removed);
    assert_eq!(cycle.selected_id(), Some(WindowId(3)), "a window after it");
    assert_eq!(cycle.remove(WindowId(9)), Removal::Absent);
    // The selected window itself, at the end: clamps onto the new last.
    cycle.step(Direction::Next); // on 1
    assert_eq!(cycle.selected_id(), Some(WindowId(1)));
    assert_eq!(cycle.remove(WindowId(1)), Removal::Removed);
    assert_eq!(cycle.selected_id(), Some(WindowId(3)));
    assert_eq!(cycle.windows(), &[WindowId(4), WindowId(3)]);
    assert_eq!(cycle.remove(WindowId(4)), Removal::Removed);
    assert_eq!(cycle.remove(WindowId(3)), Removal::Emptied);
    assert!(!cycle.is_open());
    assert_eq!(cycle.selected(), None);
}

#[test]
fn closing_answers_the_selection_once() {
    let mut cycle = opened(&[2, 1], Some(2), Direction::Next);
    cycle.set_visible();
    assert!(cycle.is_visible());
    assert_eq!(cycle.close(), Some(WindowId(1)));
    assert!(!cycle.is_visible());
    assert_eq!(cycle.close(), None);
    assert!(cycle.windows().is_empty());
    assert_eq!(cycle.output(), None);
    // Steps and selects on a closed cycle do nothing.
    cycle.step(Direction::Next);
    assert!(!cycle.select(WindowId(2)));
    assert_eq!(cycle.selected(), None);
}

#[test]
fn every_open_is_a_new_cycle_number() {
    let mut cycle = opened(&[2, 1], Some(2), Direction::Next);
    let first = cycle.serial();
    cycle.close();
    assert!(cycle.open(windows(&[2, 1]), None, Direction::Next, Origin::Ipc, None));
    assert_eq!(cycle.serial(), first + 1);
}

#[test]
fn select_picks_a_listed_window_only() {
    let mut cycle = opened(&[3, 2, 1], Some(3), Direction::Next);
    assert!(cycle.select(WindowId(1)));
    assert_eq!(cycle.selected(), Some(2));
    assert!(!cycle.select(WindowId(8)));
    assert_eq!(cycle.selected(), Some(2));
}

/// The snapshot holds the most recent `CYCLE_CAPACITY` windows, and
/// reopening refills the same buffer.
#[test]
fn the_snapshot_is_bounded_and_reused() {
    let many: Vec<u64> = (0..200).collect();
    let mut cycle = opened(&many, Some(0), Direction::Next);
    assert_eq!(cycle.windows().len(), CYCLE_CAPACITY);
    let capacity = cycle.capacity();
    cycle.close();
    let ((), allocations) = scootbg_mem::count_allocations(|| {
        for _ in 0..100 {
            cycle.open(
                windows(&many),
                Some(WindowId(0)),
                Direction::Prev,
                Origin::Ipc,
                None,
            );
            for _ in 0..70 {
                cycle.step(Direction::Next);
            }
            cycle.remove(WindowId(5));
            cycle.close();
        }
    });
    assert_eq!(allocations, 0);
    assert_eq!(cycle.capacity(), capacity);
}
