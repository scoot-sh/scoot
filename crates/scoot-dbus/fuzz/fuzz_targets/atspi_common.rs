// The AT-SPI server's answers and signals (`src/atspi/`'s `role`,
// `state`, `tree` and `wire`), compiled from scoot-dbus's source unchanged
// at this crate's root, where their `super::` and `crate::proto` paths
// resolve as they do under `atspi`: they use nothing but `std` and
// `proto`. `atspi_fuzz` holds what the target checks, shared with
// scoot-dbus's stable test that replays the corpus and `regressions/`
// (`src/atspi/fuzz.rs`). The bridge itself (`bridge.rs`) needs the
// connection's crates and is not compiled here.

#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../../src/proto.rs"]
pub mod proto;

#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../../src/atspi/role.rs"]
pub mod role;

#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../../src/atspi/state.rs"]
pub mod state;

#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../../src/atspi/tree.rs"]
pub mod tree;

#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../../src/atspi/wire.rs"]
pub mod wire;

#[rustfmt::skip]
#[path = "../../src/atspi/fuzz.rs"]
pub mod atspi_fuzz;
