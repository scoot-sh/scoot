# The wallpaper app and the looks

Two packages: `scoot-look` (reads, checks, resolves and renders looks; a
library for every app, and a command) and `scootbg` (command line, daemon,
pictures, slideshows, workspaces, transitions, downloads, the copies for the
lock screen and panels). They stand for `crates/scoot-look`,
`crates/scootbg-mem` and `crates/scootbg`.

## How it is built

- An event only changes state; `settle()` then does whatever is next, and
  doing it twice changes nothing. The rules (whose wish counts, what a screen
  does, slideshows, hours, workspaces) are cores without I/O.
- The daemon never holds a pixel. A child (`--draw`) downloads, decodes and
  scales into shared memory that the daemon hands to the compositor unmapped.
  Another (`--play`) plays a transition, a third (`--keep`) writes the state.
- Shared with other apps: `scootkit/display.blood` (Wayland ids and
  dispatch), `words.blood`, and additions to `proc`, `sys`, `control`.

## What is proven, and how

Each daemon script runs the same steps on a headless scoot with two outputs
and compares answers, state, log, copies and screenshots, with Rust against
itself as the control. The controls showed no differing pixel; their text
differed only by a directory's name and once by an output not yet configured.

| Check | Result |
|---|---|
| `look.sh`, seeds 1-4 (not re-run at the end) | 1533 cases same |
| `bg-cli.pl`, seeds 1-3, 1500 random each | 8238 command lines same |
| `bg-any.pl`, 5 random runs | 516 screenshots, all same |
| 8 written step files | 330 screenshots: 322 same, 7 JPEG by 1 or 2 levels, 1 by one level in a stray pixel |
| `bg-pictures.sh`, 420 whole and damaged files | 302 same, 104 JPEG within 4 levels, 14 judged otherwise, no crash |
| `bg-ways.sh`, 7600 random transition frames (not re-run at the end) | all same |
| Tests | scoot-look 27, scootbg 51, scootkit 38 |

`pkg/verify` walks every order of a compositor's events for one screen, and
of wishes and workspaces. Pictures by `bg-wallpapers.sh`; downloads use a
stand-in curl (`bg-curl`), and the script refuses to run without it.

**Planted bugs.** 37 in the last round, each caught by a failing test. 14 had got
away at first, eight of them in scoot-look, where only the comparison had
looked. 13 of those got tests; one (a clamp in the scaler that only guards
against rounding) is still not covered and is not among the 37.

## Measured

VM with other work on it (load 5 to 9), 1920x1080. Ranges are over runs.

| | Rust | Blood |
|---|---|---|
| Memory (PSS), nothing shown | 1.9 MiB | 2.1 MiB |
| Memory after pictures | 7.0-7.3 MiB, 4.0 of it shared pixels | 2.2 MiB; the 7.9 MiB of pixels are there but not mapped, so not counted |
| Private memory after pictures | 1.3-1.5 MiB | 0.22 MiB |
| Memory during a transition | 23.5-24.0 MiB | 26.0-26.3 MiB |
| Color set, until shown | 5-10 ms | 5-8 ms |
| PNG 1000x700 | 62-109 ms | 73-111 ms |
| JPEG 900x1200 | 65-101 ms | 73-94 ms |
| PNG 2600x1500 | 130-176 ms | 159-207 ms |
| 200 queries, processes included | 0.8-1.1 s | 0.55-1.9 s |
| Processor, idle | 0 | 0 |
| Processor, 2 s fade | 130-160 ms at about 30 frames/s | 600-670 ms at about 56 |
| Clean build, debug | 50 s | 12 s |
| Clean build, release | 124 s | 13 s, scoot-look 20 s more |
| Release rebuild after an edit | 71-73 s | 2.6 s |
| Tests after an edit | not measured: no room on the VM's disk | 1.7 s |
| scootbg binary | 2.10 MB | 2.30 MB |
| scoot-look binary | 1.32 MB | 1.12 MB |

The Rust builds include the crates they depend on, and Blood's compiler
cache outside the store was not emptied.

**Where Blood does not win:** large pictures (up to a fifth slower), memory
while idle before anything is shown and during a transition, and processor
time for a transition: twice the frames cost four times as much.

## What Blood made better

- Transitions run at the screen's pace. Rust asks for its frame callback
  after the commit and so waits out a 32 ms grace each time.
- After a picture the daemon is as small as before it.
- A decoder's crash costs a child, not the daemon.
- The model checker found orders of events that no example had.

## Differences kept

- JPEG: Blood's decoder gives libjpeg's pixels; Rust's is up to 4 levels off.
- A section that names a missing workspace picture is refused at once by name.
  Rust answers that all is well and logs it as "restored". Blood's answer can
  come before the other outputs have been redrawn.
- A workspace that was cleared and set again is listed last. Rust keeps every
  cleared one for ever, and so its place.
- Wording of TOML, JSON and decoder errors; a failed download is said once for
  each output; 12 connections at a time, not 16.

## Still missing

- scoot-look: importing base16, a look from a picture's colors, shadow
  presets, app accents, avatar colors, mixing, catalog extras, sunrise and
  sunset, and its state file.
- scootbg: environment overrides that only Rust's debug builds read.
- Not tested: real hardware, unplugging a real monitor, a real download.

## Bugs found in Rust

1. An `[wallpaper]` header without content when only `wallpaper.image` is
   overridden and the file is missing.
2. The worst wallpaper for contrast is the gray nearest in lightness, not the
   one with the least contrast. Kept, so that the verdicts agree.
3. Damaged progressive JPEGs are shown as garbage.
4. Cleared workspace wallpapers pile up in memory for ever.
5. An animation is decoded whole to show its first frame.
6. Transitions run at about 30 frames a second (see above).
7. A missing workspace picture in a section is left out of the answer.
8. A transition whose next picture is not ready half way is dropped, and the
   picture then appears at once.
9. Without a cache directory a section is faulted even if it has no URL.
