//! Pure state, no I/O: the live set, the expiry clocks, DND and its
//! quiet hours, rules, and the history ring.

pub mod dnd;
pub mod expiry;
pub mod history;
pub mod rules;
pub mod schedule;
pub mod store;
