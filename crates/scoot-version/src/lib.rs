//! `scoot-version`: the version label `scoot`, `scootbg` and `scootbar`
//! print for `--version` and in their IPC `version` replies.
//!
//! `0.2.0` at a release tag or from a tree without `.git` (the release
//! tarball, a Nix build); `0.2.0+14.g615608c` from any other commit of a
//! checkout. `build_label.rs`, which the build script loads, works it out.

#![forbid(unsafe_code)]

/// This build's version: the repository version, plus `+<commits since the
/// last release tag>.g<commit>` for a build that is not a release.
pub const VERSION: &str = env!("SCOOT_BUILD_VERSION");
