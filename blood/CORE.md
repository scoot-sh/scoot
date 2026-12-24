# scoot-core in Blood

`blood/scoot-core` is all of `crates/scoot-core`: workspaces, scrolling columns,
floating windows, fullscreen and maximized, dialogs, several monitors, unplug and
replug. Nothing uses it yet. About 2,100 lines, against 6,600 in Rust (comments
included, tests not). Blood 0.0.20, measured 2026-12-23.

## What is proven, and how

**Same state as Rust after every step.** Two small programs read one script of
steps and print all state, private fields too, plus the answer of every query.
Compared byte for byte, with the finished code:

| Scripts | Steps | Differences |
|---|---|---|
| 43,890 random ones | 3,480,000 | 0 |
| 928 distinct recordings of the Rust crate's own tests | 19,656 | 0 |

The random scripts have five moods: ordinary use, hostile numbers (i32's
ends, empty areas, NaN widths, unknown ids), dialogs of dialogs with loops, hardly
any windows, and monitors that come and go. About 4 in 100 restores moved a window;
the rest were repeats or had nothing left to bring home.

The recordings hold every call the Rust tests made on a `World` (329 tests). What
those tests assert of a world's state so holds here. Assertions on private helper
functions are not carried over this way; the ones found were written again.

**Every run of `blood test` checks, without Rust** (28 tests):

- `fixtures/scripts.txt`: 425 scripts, each with a digest the Rust crate produced.
- Invariants after every step of random scripts: every window in exactly one
  place, a focus wherever there is a window, no empty column, covers cover, tiled
  windows never overlap, a dialog is above its parent, a bar's strip matches.
- A monitor unplugged and put back has all it had; leaving fullscreen restores
  every place; a warm frame allocates nothing.
- Every order of a few steps: 3,727 states (two windows, one a dialog) and 2,358
  (two monitors). By hand, once, with more steps: 32,763 and 5,759.

**Mutation.** 81 deliberate breaks. 72 are caught, three of them only after a test
was added for them. The other 9 were read one by one and change no behaviour; four
showed code that did nothing, now removed. More than half are caught by the Rust digests alone.

## Numbers

VM, 6 cores, shared and busy (load 5 to 12). Best run, or the range of runs.

| | Rust | Rust `fast-release` | Blood |
|---|---|---|---|
| Tests, clean | 17.8-20.1 s | | 4.9-5.7 s |
| Tests, after an edit | 9.4-12.7 s | | 2.1-2.6 s |
| Release, clean | 12.5 s | 5.7 s | 4.5-5.0 s |
| Release, after an edit | 11.1-12.7 s | 3.3-3.9 s | 2.6-3.0 s |
| Check, after an edit | 0.2 s | | 0.7-1.1 s |
| Check, clean (load 20) | 1.2-1.3 s | | 11-13 s |
| Step + arrange, 100 tiled windows | 3.4 us | 3.1 us | 1.8 us |
| with 3 floating | 10.5 us | 10.1 us | 5.8 us |
| with 3 dialogs | 10.6 us | 10.5 us | 5.9 us |
| with a chain of 64 dialogs | 25.6 us | 23.6 us | 16.8 us |
| random scripts | 1.3 us | 1.6 us | 1.1 us |
| Peak memory, three scenes | 5.2 / 3.4 / 9.6 MB | | 4.9 / 2.7 / 7.2 MB |
| Program size | 464 kB | 529 kB | 396 kB |

- The suites differ: Rust runs 365 tests (4 s of its time), Blood 28.
- `fast-release` is opt-level 2, 256 codegen units, no LTO, incremental.
- Part of the speed is a different interface: Rust's `arrange` returns a new list
  each frame, `arrange_into` fills one the caller keeps.

## Differences from Rust

- `handle_action` answers one optional effect, not a list; Rust never gives two.
- Size hints are fields of `WindowInfo`. Fullscreen and maximized share one module.
- Overflow wraps where Rust's release build wraps (below).

## Found in the Rust crate (kept as it is)

- Three sums are unchecked: `y += height + gap` (`arrange.rs`), the same in
  `floating.rs`, and `requested + FRAME_TOLERANCE` (`events.rs`). They panic with
  overflow checks on and wrap in release. They need sizes near i32's end, which no
  real output has. With them patched, 760,000 steps found no other panic.
- An output reported with a negative size keeps that as its usable area. No harm seen.

## Left

- A caller: the compositor port has to drive it.
- The Rust half of the comparison (`replay run`, `time`, `digest`) is a patch to
  the crate, `bench/core-replay/`. A new Rust behaviour needs new digests from it.
- The deeper model runs are not in the everyday tests.
