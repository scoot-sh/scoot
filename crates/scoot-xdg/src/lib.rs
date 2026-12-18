//! The freedesktop.org formats the shell apps read, in one small crate:
//!
//! - [`desktop_entry`]: the Desktop Entry Specification's file format,
//!   bounded (scootlaunch's index, scootui's icon-theme index files,
//!   scootgreet's `wayland-sessions`);
//! - [`locale`]: localized keys (`Name[de_DE]`), the spec's lookup order;
//! - [`try_exec`]: whether a `TryExec` target can be run.
//!
//! No Wayland, no D-Bus, no I/O past `TryExec`'s `stat` and `access`:
//! each consumer reads its own files, with its own bounds, and hands the
//! bytes here. `desktop_entry` and `locale` are `std`-only, so a fuzz
//! target can compile them by `#[path]` with nothing else.

pub mod desktop_entry;
pub mod locale;
pub mod try_exec;
