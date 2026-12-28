# Dependency forks

There are none. scoot is written in Blood, and its Wayland, D-Bus, picture and
font code is its own (`blood/`); what it links is the distribution's.

Before 0.10 scoot was in Rust and carried two forks under the `scoot-sh` GitHub
org, [`smithay`](https://github.com/scoot-sh/smithay/tree/scoot/cursor-dmabuf-storage)
and [`wayland-rs`](https://github.com/scoot-sh/wayland-rs/tree/scoot/bounded-dispatch).
The branches stay, since 0.10.0 and older need them to build. What each commit
fixed, what fails without it and what was weighed instead:
`git show rust-final:dev/forks.md`. Blood's own code has to hold to the same:
a transfer that no one reads, a client that writes without pause, descriptors
that no one claims.

If a dependency is ever patched again:

- **A fork is the last resort**, under `scoot-sh`, pinned by exact commit: one
  upstream commit plus the fewest possible on top.
- Its entry here, in the same PR, lists what each commit fixes, the test that
  fails without it, and the alternatives in scoot with why each failed, checked
  against the pinned source. "The fork was simpler" is not a reason.
- **Nothing is sent upstream** from this project: that is the maintainer's
  decision, made later, per fork.
