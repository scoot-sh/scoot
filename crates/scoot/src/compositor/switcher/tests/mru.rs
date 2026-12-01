//! The focus history: recency order, the capacity bound, removal.

use scoot_core::WindowId;

use super::super::Mru;
use super::super::mru::MRU_CAPACITY;

fn ids(mru: &Mru) -> Vec<u64> {
    mru.iter().map(|id| id.0).collect()
}

#[test]
fn a_focus_moves_the_window_to_the_front() {
    let mut mru = Mru::new();
    for id in 1..=4 {
        mru.touch(WindowId(id));
    }
    assert_eq!(ids(&mru), [4, 3, 2, 1]);
    mru.touch(WindowId(2));
    assert_eq!(ids(&mru), [2, 4, 3, 1]);
    // Touching the front changes nothing.
    mru.touch(WindowId(2));
    assert_eq!(ids(&mru), [2, 4, 3, 1]);
    assert_eq!(mru.rank(WindowId(3)), Some(2));
    assert_eq!(mru.get(1), Some(WindowId(4)));
    assert_eq!(mru.get(4), None);
    assert_eq!(mru.rank(WindowId(9)), None);
}

#[test]
fn an_unfocused_window_joins_at_the_back_once() {
    let mut mru = Mru::new();
    mru.touch(WindowId(1));
    mru.add_back(WindowId(2));
    mru.add_back(WindowId(2));
    mru.add_back(WindowId(1));
    assert_eq!(ids(&mru), [1, 2]);
}

#[test]
fn a_closed_window_leaves_and_an_unknown_one_is_a_no_op() {
    let mut mru = Mru::new();
    for id in 1..=3 {
        mru.touch(WindowId(id));
    }
    mru.remove(WindowId(2));
    mru.remove(WindowId(42));
    assert_eq!(ids(&mru), [3, 1]);
    mru.remove(WindowId(3));
    mru.remove(WindowId(1));
    assert_eq!(mru.len(), 0);
    assert_eq!(mru.get(0), None);
}

/// Past the capacity the least recent window falls off, and the buffer
/// never grows: every focus change after `new` is in place.
#[test]
fn the_history_is_bounded_and_never_reallocates() {
    let mut mru = Mru::new();
    let capacity = mru.capacity();
    assert!(capacity >= MRU_CAPACITY);
    for id in 0..(MRU_CAPACITY as u64 * 3) {
        mru.touch(WindowId(id));
        mru.add_back(WindowId(id + 100_000));
    }
    assert_eq!(mru.len(), MRU_CAPACITY);
    assert_eq!(mru.capacity(), capacity, "the buffer grew");
    let newest = MRU_CAPACITY as u64 * 3 - 1;
    assert_eq!(mru.get(0), Some(WindowId(newest)));
    assert_eq!(
        mru.get(MRU_CAPACITY - 1),
        Some(WindowId(newest + 1 - MRU_CAPACITY as u64))
    );
    // A window that fell off comes back at the front when it is focused.
    mru.touch(WindowId(0));
    assert_eq!(mru.rank(WindowId(0)), Some(0));
    assert_eq!(mru.len(), MRU_CAPACITY);
}

/// A focus change allocates nothing: a search and a rotation in place.
#[test]
fn touching_allocates_nothing() {
    let mut mru = Mru::new();
    for id in 0..MRU_CAPACITY as u64 {
        mru.touch(WindowId(id));
    }
    let ((), allocations) = scootbg_mem::count_allocations(|| {
        for id in 0..1000u64 {
            mru.touch(WindowId(id % 300));
            mru.add_back(WindowId(id));
            mru.remove(WindowId(id % 7));
            let _ = std::hint::black_box(mru.rank(WindowId(id)));
        }
    });
    assert_eq!(allocations, 0);
}
