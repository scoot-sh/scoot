//! An AT-SPI2 server: what lets a screen reader (Orca) see a screen that
//! draws its own pixels. scootgreet's login screen is the first user and
//! scootlock's lock screen the second.
//!
//! AT-SPI2 is D-Bus on a bus of its own, the accessibility bus. Its
//! address comes from `org.a11y.Bus.GetAddress` on the session bus, whose
//! service (at-spi-bus-launcher) starts it on demand. On it the app
//! registers its root with the registry (`Socket.Embed`), answers the
//! screen reader's calls on one object per control and says what changed
//! in signals (`Event.Object`, `Event.Window`). This module is that, on
//! this crate's own client, for a small, fixed table of controls:
//!
//! - [`tree`] is the table and what changed between two of them: pure,
//!   no bus. The app writes the controls it shows into
//!   [`Bridge::tree_mut`] (each turn, into buffers kept from the last),
//!   and [`Bridge::commit`] says the difference.
//! - [`wire`] is the replies and signals as bytes: pure.
//! - [`bridge`] is the lifecycle: the session bus, the address, the
//!   accessibility bus, the registration, who listens, then serving. Each
//!   connection is set up on the app's `poll`, never blocking it.
//!
//! The interfaces answered are `Accessible`, `Application` (the root),
//! `Component` and `Properties`, and nothing else: no `Action` (a
//! control is used with the screen's own keys), no `Selection` (a list's
//! rows are read as focus reaches each one) and no `Text`.
//!
//! Hand-rolled rather than AccessKit's adapter: that one measured 2.4 MB
//! of stripped release binary and 112 crates (zbus, an async executor, a
//! thread of its own), past the login screen's whole size budget and
//! against its one-thread, one-`poll` loop.
//!
//! What is never here: any text a control holds. A control has a role, a
//! name, a description and states; with no Text interface, a
//! password field's characters cannot reach the bus, whatever the app
//! puts in its table.

pub mod bridge;
pub mod role;
pub mod state;
pub mod tree;
pub mod wire;

pub use bridge::{Bridge, Politeness};
pub use tree::{Node, NodeId, Tree};

#[cfg(test)]
mod tests;

/// The atspi fuzz target's check, compiled here only for the test that
/// replays its corpus (`crates/scoot-dbus/fuzz` compiles the file itself,
/// with `role`, `state`, `tree` and `wire` beside it).
#[cfg(test)]
mod fuzz;
