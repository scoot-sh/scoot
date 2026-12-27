# Where Blood is faster than Rust, and where not

## In ten rows

Blood `ea793223d`, built with 0.0.24, and Rust `d82fd926c`, 27 December 2026; how, and all the other rows, below.

| | Rust | Blood |
|---|---|---|
| All programs built for release, nothing kept | 131 s | 55 s |
| All tests, built and run from nothing (Blood 0.0.23, `c0141e22f`) | 302 s | 90 s |
| The compositor starts | 21.9 ms | 6.3 ms |
| A letter in a terminal | 209 us | 53 us |
| A screenshot of 3840x2160 with text, asked for in a row | 934 ms | 12 ms |
| The launcher's first picture, by the clock | 6.6 ms | 4.5 ms |
| The heaviest frame, layers of turned windows | 56 ms | 35 ms |
| Memory of the compositor with a window | 21.5 MB | 12.5 MB |
| Memory of bar, wallpaper and notifications after 10 s | 8.8 MB | 4.4 MB |
| Size of all programs | 28.7 MB | 19.6 MB |

**Where Rust still wins:**

- The launcher starts 0.4 ms later in the first two seconds after a program was installed: 6.06 ms, Rust 5.65 (sooner in 16 of 60 rounds,
  p 0.0004; a first run of 12 rounds had 5.80 and 5.54, 3 of 12, level). It keeps no index of files that are younger than two
  seconds, as a change within the same tick of the disk's clock would not show, and reads them again. That stays so: an index that may miss a change is
  worse than 0.4 ms. After those two seconds it is Blood that starts sooner, 5.21 ms and 5.67 (41 of 60).
- An edit in the bar takes 1.2 s until all programs are there again as they ship, and 1.0 s with Rust set to build fast, which is less
  optimized. With Rust for release it is 32 s, and with Blood's `--quick` 0.81. (Blood 0.0.23, `c0141e22f`.)

Lost against itself: with Blood 0.0.24 an edit took longer than with 0.0.23, in the bar 0.61 s and not 0.56. Our
clang and its linker were mended for it (`08f09d8e0`), and it takes 0.50 now ("Blood 0.0.23 and 0.0.24" below).

**The lock is not on this page.** Its 25 rows were measured with a locker that was linked in another way than the shipped one, and are being measured again.

## How it was measured

On a virtual machine (aarch64, 12 cores, NixOS), on three cores that are kept for timings, one timing at a time; other work,
if there was any, ran on the other nine. Rust and Blood take turns, and which goes first changes each round. Rust is `d82fd926c`, built for
release. Blood is the Nix package of `ea793223d`, built with Blood 0.0.24: the programs that are timed are the ones that are
shipped. Those of `7ad05721c` are the same byte for byte; after it only tests, documents and `blood-build` changed. A part of this page
that has older builds names their commits.

Rust's programs here look for their libraries first in a folder that is gone, which those of its Nix package would not; what that costs their starts
is being measured.

Time is processor time by the kernel's clock of the process and its
helpers, unless a row says "by the clock". Memory is what the program holds with its own text counted whole.

A row is **won** or **lost** when a two-sided sign test on the pairs of rounds says so (p < 0.05). Else it is **level**: the rounds do not show
which is the faster. That is not a proof that both are the same, and more rounds could decide it. How many rounds there are is
fixed before the first; when a row is played again with more, both runs are on this page. The
last column says in how many rounds Blood took less. Medians move with the load and the clock of the machine: compare the two
columns of a row, not one row with another. One program's start is played three ways: as the first step of its use, with its files in memory, and from the disk.

## The table

| | | Rust | Blood | Less in |
|---|---|---|---|---|
| Compositor | start, ms | 21.9 | 6.28 | 12 of 12 |
|  | memory, KB | 19,514 | 10,774 | 12 of 12 |
|  | a window that opens, ms | 1.90 | 1.08 | 12 of 12 |
|  | memory with a window, KB | 22,054 | 12,810 | 12 of 12 |
|  | a move of the pointer, us | 53.3 | 35.2 | 12 of 12 |
|  | a letter in a terminal, us | 209 | 53.2 | 12 of 12 |
|  | a workspace switch, ms | 2.66 | 1.02 | 12 of 12 |
|  | a screenshot, ms | 6.95 | 1.18 | 12 of 12 |
|  | memory in the end, KB | 42,551 | 13,587 | 12 of 12 |
|  | peak of resident memory, KB | 49,272 | 17,336 | 12 of 12 |
|  | start, ms, files in memory | 25.3 | 8.21 | 40 of 40 |
|  | start, ms, files on disk | 24.6 | 8.78 | 40 of 40 |
|  | a reload of the same settings, by the clock, ms | 0.45 | 0.45 | 19 of 40, level |
|  | a reload with another gap, by the clock, ms | 0.55 | 0.56 | 17 of 40, level |
|  | a reload with another look, by the clock, ms | 0.56 | 0.58 | 16 of 40, level |
| Bar | start, ms | 2.40 | 2.06 | 10 of 12 |
|  | memory, KB | 4,834 | 1,826 | 12 of 12 |
|  | a window that opens, us | 428 | 169 | 11 of 12 |
|  | a workspace switch, us | 286 | 173 | 12 of 12 |
|  | memory in the end, KB | 4,966 | 1,808 | 12 of 12 |
|  | peak of resident memory, KB | 6,908 | 3,356 | 12 of 12 |
|  | start, ms, files in memory | 3.14 | 2.27 | 37 of 40 |
|  | start, ms, files on disk | 4.08 | 2.57 | 38 of 40 |
|  | memory at the start, KB | 4,839 | 2,269 | 12 of 12 |
|  | memory after 10 s, KB | 4,515 | 2,159 | 12 of 12 |
| Wallpaper | start, ms | 1.03 | 0.84 | 10 of 12 |
|  | memory, KB | 1,973 | 896 | 12 of 12 |
|  | a color, ms | 0.73 | 0.39 | 11 of 12 |
|  | a picture of 1920x1080, ms | 19.7 | 14.7 | 10 of 12 |
|  | memory with a picture, KB | 7,065 | 1,025 | 12 of 12 |
|  | memory in the end, KB | 7,065 | 1,025 | 12 of 12 |
|  | peak of resident memory, KB | 26,926 | 2,398 | 12 of 12 |
|  | start, ms, files in memory | 1.22 | 1.13 | 22 of 40, level |
|  | start, ms, files on disk | 1.48 | 1.26 | 31 of 40 |
|  | memory at the start, KB | 2,078 | 921 | 12 of 12 |
|  | memory after 10 s, KB | 2,067 | 914 | 12 of 12 |
| scootctl | a question, ms | 1.33 | 0.32 | 12 of 12 |
|  | a question, ms by the clock | 1.47 | 0.43 | 12 of 12 |
|  | a move of the pointer, ms | 1.32 | 0.32 | 12 of 12 |
|  | a move of the pointer, ms by the clock | 1.45 | 0.43 | 12 of 12 |
| Launcher | first start, ms | 3.64 | 3.34 | 9 of 12, level |
|  | start, ms | 5.54 | 5.80 | 3 of 12, level |
|  | memory, KB | 4,189 | 2,232 | 12 of 12 |
|  | a key, us | 450 | 321 | 12 of 12 |
|  | memory in the end, KB | 4,477 | 2,520 | 12 of 12 |
|  | peak of resident memory, KB | 6,956 | 4,580 | 12 of 12 |
|  | start, ms, files in memory | 4.03 | 3.42 | 35 of 40 |
|  | start, ms, files on disk | 4.69 | 3.79 | 35 of 40 |
|  | first start, ms, 60 rounds | 3.99 | 3.37 | 50 of 60 |
|  | start, ms, 60 rounds | 5.65 | 6.06 | 16 of 60, **lost** |
|  | first start, ms, programs installed before | 7.73 | 6.52 | 52 of 60 |
|  | start, ms, programs installed before | 5.67 | 5.21 | 41 of 60 |
|  | memory when it is open, KB | 3,369 | 1,849 | 12 of 12 |
|  | memory after 10 s, KB | 3,358 | 2,276 | 12 of 12 |
| Gallery | start, ms | 93.0 | 70.0 | 11 of 12 |
|  | start without the helpers, ms | 13.0 | 10.1 | 11 of 12 |
|  | memory, KB | 19,573 | 13,877 | 12 of 12 |
|  | a look further, ms | 2.15 | 1.48 | 12 of 12 |
|  | memory in the end, KB | 19,573 | 13,877 | 12 of 12 |
|  | peak of resident memory, KB | 24,388 | 18,164 | 12 of 12 |
|  | start, ms, files in memory | 92.1 | 60.6 | 40 of 40 |
|  | start, ms, files on disk | 84.3 | 59.5 | 40 of 40 |
| Notifications | start, ms | 1.42 | 1.34 | 8 of 12, level |
|  | memory, KB | 2,659 | 1,261 | 12 of 12 |
|  | a notification, ms | 1.31 | 1.01 | 12 of 12 |
|  | memory with cards, KB | 3,656 | 1,573 | 12 of 12 |
|  | the center opened and closed, ms | 1.95 | 0.94 | 12 of 12 |
|  | memory in the end, KB | 3,772 | 1,581 | 12 of 12 |
|  | peak of resident memory, KB | 6,150 | 3,064 | 12 of 12 |
|  | start, ms, files in memory | 1.46 | 1.35 | 27 of 40 |
|  | start, ms, files on disk | 1.92 | 1.54 | 32 of 40 |
|  | memory at the start, KB | 2,537 | 1,417 | 12 of 12 |
|  | memory after 10 s, KB | 2,474 | 1,400 | 12 of 12 |
| Portal | start, ms | 0.90 | 0.53 | 11 of 12 |
|  | memory, KB | 2,987 | 522 | 12 of 12 |
|  | a question, us | 17.8 | 12.7 | 12 of 12 |
|  | memory in the end, KB | 2,987 | 522 | 12 of 12 |
|  | peak of resident memory, KB | 4,368 | 1,736 | 12 of 12 |
|  | start, ms, files in memory | 0.90 | 0.53 | 37 of 40 |
|  | start, ms, files on disk | 0.95 | 0.45 | 40 of 40 |
| Switcher | fresh, KB | 2,815 | 1,093 | 40 of 40 |
|  | fresh, us | 2,248 | 1,907 | 31 of 40 |
|  | open, KB | 3,288 | 1,459 | 40 of 40 |
|  | open, us | 800 | 719 | 28 of 40 |
|  | at rest, KB | 3,142 | 1,309 | 40 of 40 |
|  | at rest, us | 2,947 | 2,338 | 38 of 40 |
| Text login | waits, KB | 1,618 | 785 | 33 of 40 |
|  | waits, us | 1,030 | 885 | 31 of 40 |
| Launcher | until the first picture, us | 5,035 | 3,296 | 39 of 40 |
|  | the same by the clock, us | 6,582 | 4,531 | 40 of 40 |
|  | until rest, us | 5,072 | 4,455 | 31 of 40 |
|  | memory at rest, KB | 5,431 | 2,441 | 40 of 40 |
|  | the first step, us | 812 | 615 | 34 of 40 |
|  | the second, us | 423 | 298 | 39 of 40 |
|  | the second to the fifth, us | 439 | 304 | 39 of 40 |
|  | memory after, KB | 5,719 | 2,729 | 40 of 40 |
|  | step 3 to 9, us | 450 | 319 | 39 of 40 |
|  | step 10 to 16, us | 440 | 294 | 40 of 40 |
|  | step 17 to 23, us | 441 | 303 | 39 of 40 |
|  | step 24, us | 466 | 339 | 40 of 40 |
| Gallery | until the first picture, us | 11,386 | 6,508 | 38 of 40 |
|  | the same by the clock, us | 15,155 | 10,458 | 36 of 40 |
|  | until rest, us | 17,071 | 12,614 | 38 of 40 |
|  | memory at rest, KB | 18,797 | 13,706 | 40 of 40 |
|  | the first step, us | 1,901 | 1,389 | 37 of 40 |
|  | the second, us | 2,216 | 1,489 | 39 of 40 |
|  | memory after, KB | 17,397 | 13,706 | 40 of 40 |
|  | step 3, us | 2,102 | 1,483 | 33 of 40 |
|  | step 4, us | 2,229 | 1,406 | 38 of 40 |
|  | step 5, us | 2,232 | 1,554 | 37 of 40 |
|  | step 6, us | 2,208 | 1,511 | 37 of 40 |
| Notifications | until rest, us | 2,795 | 2,604 | 26 of 40, level |
|  | memory at rest, KB | 2,631 | 1,235 | 40 of 40 |
|  | the first step, us | 1,372 | 975 | 37 of 40 |
|  | the second, us | 1,921 | 1,014 | 39 of 40 |
|  | memory after, KB | 3,520 | 1,547 | 40 of 40 |
|  | step 3, us | 2,281 | 1,150 | 40 of 40 |
|  | step 4, us | 1,136 | 1,088 | 28 of 40 |
|  | step 5, us | 1,104 | 1,019 | 29 of 40 |
|  | step 6, us | 1,188 | 1,042 | 28 of 40 |
| Login screen | until the first picture, us | 8,269 | 5,108 | 40 of 40 |
|  | the same by the clock, us | 9,009 | 5,770 | 40 of 40 |
|  | until rest, us | 13,359 | 7,456 | 40 of 40 |
|  | memory at rest, KB | 10,309 | 3,398 | 40 of 40 |
|  | the first step, us | 1,537 | 837 | 39 of 40 |
|  | the second, us | 1,398 | 886 | 35 of 40 |
|  | memory after, KB | 10,309 | 3,462 | 40 of 40 |
|  | step 3 to 8, us | 1,492 | 732 | 40 of 40 |
|  | step 9 to 14, us | 1,484 | 745 | 40 of 40 |
|  | step 15 to 20, us | 1,476 | 750 | 39 of 40 |
| Launcher | first picture with 2,000 programs, us | 11,690 | 9,957 | 39 of 40 |
|  | the same with no index kept, us | 31,098 | 19,436 | 40 of 40 |
| Cards over a frosted wallpaper | the pointer goes to another card, us | 944 | 910 | 20 of 24 |
|  | a new wallpaper, us | 2,150 | 1,171 | 24 of 24 |
|  | a card comes and goes, us | 19,711 | 13,845 | 24 of 24 |
| Compositor with 8 windows | a motion of the pointer, ns | 1,795 | 457 | 30 of 30 |
|  | a commit that changes nothing, ns | 566 | 71 | 30 of 30 |
|  | a step to the next column, ns | 6,127 | 1,412 | 30 of 30 |
| Compositor with 5 connections that say nothing | an answer, us | 5.68 | 4.90 | 30 of 30 |
|  | the same by the clock, us | 46.1 | 44.9 | 30 of 30 |
|  | the slowest hundredth of answers by the clock, us | 69.7 | 68.0 | 26 of 30 |
|  | a window that draws at every frame, ms a second | 32.0 | 15.6 | 30 of 30 |
|  | a question on a new connection, us | 16.4 | 13.5 | 30 of 30 |

## The popups of the bar

`bench/bar/popup-kinds.py`, 60 rounds, each kind in a bar that has shown none yet, beside a played sound server,
logind and tray. Microseconds, Rust and then Blood; the sign test gives p < 0.001 for each.

| | The first | The second | Closed or gone | From row to row |
|---|---|---|---|---|
| Volume | 528, 371 (55 of 60) | 372, 263 (54) | 261, 147 (58) | 68, 33 (60) |
| Power | 883, 589 (59) | 415, 321 (51) | 291, 152 (60) | 81, 59 (60) |
| Tray | 611, 493 (50) | 553, 445 (49) | 216, 116 (58) | 74, 56 (60) |
| Tooltip | 791, 581 (54) | 645, 418 (60) | 151, 89 (115 of 120) | |
| Toast | 443, 368 (48) | 450, 323 (51) | 247, 134 (111 of 120) | |
| Networks | 576, 366 (18 of 20) | 385, 260 (18) | 276, 171 (18) | 71, 61 (18) |
| Its tooltip | 614, 472 (18 of 20) | 587, 412 (20) | 142, 77 (38 of 40) | |

The last two are 20 rounds with three made-up networks in the air: `KINDS=4 ROUNDS=5 bench/bar/wifi.sh`.

What the bar does from `scootbar msg toast` to the drawn buffer of its first toast:

| | Rust | Blood before | Blood now |
|---|---|---|---|
| System calls | 26 | 18 | 17 |
| Messages to the compositor, in how many flushes | 24, 2 | 24, 2 | 15, 1 |
| Answers waited for | 1 | 1 | 0 |
| Page faults | 12 | 4 | 3 |

A toast is a piece of the bar (a subsurface), so it waits for no configure; where that would give other pixels, or a menu is open, it is
a popup as before. All three answer the caller before they draw.

Where there is no system bus, three runs of 16 rounds: the first popup 350 and 313, 343 and 323, 353 and 338 (less in
33 of 48, win); the same again 233 and 178, 214 and 175, 252 and 191 (34 of 48, win).

The letters that nearly every text has are read from the font's file at once: getting a letter drawn for the first
time fell from about 1,000 to 100 ns, of some 3,000 that such a letter costs (`TIMES=300 bench/probes/font-probe`).

## Frames of the compositor

| ms a frame | Rust | Blood | Less in | |
|---|---|---|---|---|
| one | 1.49 | 1.23 | 19 of 20 | win |
| three | 1.46 | 1.20 | 20 of 20 | win |
| rounded | 1.51 | 1.20 | 18 of 20 | win |
| faded | 1.50 | 1.22 | 19 of 20 | win |
| at 125 | 2.44 | 2.25 | 17 of 20 | win |
| at 150 | 2.43 | 2.12 | 18 of 20 | win |
| at 200 | 2.26 | 1.76 | 18 of 20 | win |
| stretched | 2.37 | 2.28 | 15 of 20 | win |
| turned 90 | 3.11 | 2.17 | 20 of 20 | win |
| turned 180 | 3.98 | 1.46 | 20 of 20 | win |
| turned 270 | 3.47 | 2.36 | 19 of 20 | win |
| film | 0.98 | 0.64 | 18 of 20 | win |
| film stretched | 3.90 | 1.86 | 20 of 20 | win |
| many | 1.41 | 1.24 | 18 of 20 | win |
| dragged | 1.22 | 1.06 | 17 of 20 | win |
| layers plain | 17.0 | 13.4 | 16 of 16 | win |
| layers stretched | 52.5 | 38.9 | 15 of 16 | win |
| layers turned | 56.2 | 35.2 | 16 of 16 | win |

"Stretched" is a window on a screen between two scales. In all of them the pictures of both are the same, byte for byte.

How long another program waits for an answer while those layers are drawn without end (`others-wait.py`), the mean in ms, 15 rounds in turns:

| | Rust | Blood | Less in | |
|---|---|---|---|---|
| layers plain | 7.2 | 5.0 | 15 of 15 | win |
| layers stretched | 26.1 | 15.1 | 15 of 15 | win |
| layers turned | 28.4 | 11.7 | 15 of 15 | win |

An answer goes out between two frames, so half to two thirds of the questions (plain) wait longer than 5 ms, and more with the heavier layers. Do not read this from
one run of `hostile/wire.py`: it asks 5 ms after each answer and falls into step with the frames, or out of it. Its median is
then about 1 ms or a whole frame, for the same program. A night's "360 ms, Rust 192" was that.

## Sizes

| KB | Rust | Blood | |
|---|---|---|---|
| Compositor with scootctl | 11,171 | 5,188 | win |
| Bar | 3,461 | 2,498 | win |
| Wallpaper | 2,053 | 1,925 | win |
| Launcher | 3,269 | 2,720 | win |
| Lock with its checker | 1,685 | 1,430 | win |
| Notifications | 2,309 | 2,145 | win |
| Portal | 773 | 362 | win |
| Login screen | 2,069 | 1,742 | win |
| Look tool | 1,285 | 1,179 | win |

All programs of Blood together are 19,648,792 bytes, those of Rust 28,748,928.

On a Mac scoot is its client alone: 2,457 KB, and Rust's 2,638. That one brings a library of Nix along, and with all it needs
takes 46.3 MB on the disk, Blood's 2.5. A program that does nothing takes 136 KB in Blood, and 1.47 MB of memory where C's takes 1.39.

| On an Apple silicon Mac that others used too, medians, in turns | Rust | Blood | Quicker in |
|---|---|---|---|
| Built from nothing, s | 28.0 | 6.8 | 5 of 5 |
| after an edit in `scoot-ipc`, s | 24.6 | 1.1 | 8 of 8 |
| after an edit in `scoot/main`, s | 13.6 | 0.91 | 8 of 8 |
| with no change, s | 0.062 | 0.070 | 1 of 8 |
| `--version`, ms | 1.44 | 1.16 | 40 of 40 |
| `msg help`, ms | 1.47 | 1.19 | 40 of 40 |
| `look list`, ms | 1.73 | 1.44 | 40 of 40 |
| `look validate linen`, ms | 4.30 | 2.31 | 40 of 40 |
| `look new`, ms | 4.86 | 3.52 | 40 of 40 |
| `look build linen`, ms | 79.5 | 28.0 | 40 of 40 |
| `look apply linen`, for the first time, ms | 112 | 54 | 40 of 40 |
| `look apply linen`, again, ms | 11.0 | 6.5 | 40 of 40 |
| `look toolkit off`, one flush of the disk in both, ms | 6.00 | 5.93 | 31 of 40 |
| Memory at most, `msg version`, MB | 1.97 | 1.88 | 7 of 7 |
| Memory at most, `look apply linen`, MB | 4.59 | 3.82 | 7 of 7 |

With no change Rust is ahead by 8 ms: Blood reads again what it noted of the last build. These builds are for the desk, with plain `clang`:
with a script in its place, as the package has for the order of functions, Blood does not find the work of the C compiler again, and
each build takes 3 s.

## Building and testing

Seconds by the clock, medians, with the whole machine (12 cores) and Rust and Blood in turns
(`build-rounds.sh`). All programs are built each time. In brackets the processor time. The last row is of `7ad05721c` and Blood 0.0.24, three rounds; the
others are of `c0141e22f` and Blood 0.0.23, and are being measured again.

| After | Rust, for release | Blood, as it ships | Rust, set to build fast | Blood, `--quick` |
|---|---|---|---|---|
| no change | 0.10 (0.1) | 0.09 (0.1) | 0.084 (0.08) | 0.045 (0.06) |
| an edit in the bar | 32.3 (32) | 1.2 (1.5) | 1.03 (1.2) | 0.81 (0.9) |
| an edit in the compositor | 90.4 (90) | 1.3 (2.0) | 4.8 (6.9) | 1.1 (1.6) |
| an edit in the fade of the compositor, the bar and the wallpaper | 105 (276) | 1.7 (8.3) | 2.9 (7.9) | 1.5 (6.1) |
| an edit in what only the shell apps share | 42.1 (120) | 1.0 (4.2) | 1.4 (3.8) | 0.89 (3.2) |
| nothing kept (0.0.24) | 131 (435) | 55.2 (282) | 57.2 (495) | 20.2 (125) |

The edits of the last two columns are twelve rounds, who begins changing by turns, with the `blood-build` that hashes the programs side by side; the
others are three (Rust for release, nothing kept) or five. The third round of Blood as it ships from nothing took 91 s and not 53 or 55, in all rounds less than Rust.

- No change, set to build fast, is a series of its own of 45 rounds, all won, in `nix develop .#blood`. cargo looks at the dates of
  files, `blood-build` reads what is in them and in the programs. It took 0.104 s: the shell's plain `sha256sum` does not use the
  processor's own instructions, so the shell now has one that does. With the plain one it takes 0.086 s, and cargo 0.084. The other four
  edits are won in 12 of 12. They are of before `blood-build` looked when each file was last changed, which adds 0.04 s to a build after an edit
  (0.60 and 0.63 s in the bar, longer in 27 of 40 rounds) and nothing where nothing changed.
- Blood as it ships beside Rust set to build fast, which is less optimized: the edit in the bar takes 1.2 s and not 1.0.
  The other edits are quicker there too.
- Rust set to build fast is `release` with opt-level 2, 256 parts, no LTO, and all that makes an edit quick.
  `scripts/blood-build --quick` is not optimized at all: its compositor starts in 8.5 ms and not 6.0, and takes 17.3 MB and
  not 13.8. The wallpaper scales a picture in 85 ms and not 18.
- `blood-build` leaves a program alone when its files, those of what it uses, the compiler and the settings are the same.
  Before, Blood looked through all ten and linked each again. Of the 0.8 s after an edit in the bar nearly all is Blood's.

All tests built and run, `c0141e22f` with Blood 0.0.23, three rounds, the bar's five, in brackets the processor time:

| After | Rust (11,293 tests) | Blood (about 2,900 tests) |
|---|---|---|
| nothing kept | 302 (1,165) | 90 (475) |
| no change | 234 (719) | 23 (73) |
| an edit in the bar | 242 (737) | 25 (86) |
| an edit in the shared fade | 297 (1,192) | 32 (72) |
| an edit in the bar, the bar's tests alone | 16.7 (17) | 2.1 (3.3) |

- The two suites are not of the same size: their rows are how long one waits to hear that all is well, not the cost of a
  test. Blood runs again only what an edit reaches, and some that it always runs; nextest runs all.
- Two tests of Rust's `scootnotify` fail on this machine in every round that was looked at, one of `scoot-dbus` in some; why was not looked into.

An edit costs a second only with a store for each program, as `scripts/blood-build` has it: ten programs built in one
store drive each other out of it, and the same edit took 27 to 49 s.

### Blood 0.0.23 and 0.0.24

Seconds by the clock on three cores, medians of 12 rounds in turns, after an edit. "Mended" is with the clang of `nix/blood.nix` since
`08f09d8e0`, which links with lld and has Blood's questions answered beforehand; what is shipped stayed the same byte for byte.

| | 0.0.23 | 0.0.24 | 0.0.24, mended |
|---|---|---|---|
| `blood build --dev`, an edit in the bar | 0.555 | 0.606 | 0.497 |
| The same, in the compositor | 0.917 | 0.983 | 0.786 |
| `blood-build --quick`, an edit in the bar | 0.95 | 1.07 | 0.87 |
| The same, in the compositor | 1.40 | 1.41 | 1.10 |

The two rows of `--quick` are noisy. From nothing 0.0.24 is the quicker: 36.2 s and not 52.8 with `--quick`, 91 and not 103 as it ships (five rounds, before the mend).

## What is proven, and how

- **The pictures are Rust's**, but for `PICTURES.md`: the wallpaper's (`bg-copies.sh`), the frames (`blend.py` compares each), the
  cards over a wallpaper that changes (`notify-frost.sh`), the launcher (`launch-panel.py`), the lock and the login screen
  (`lock-parity.sh`, `greet-parity.sh`).
- **The table of the login screen's glow** gives what the sum of each pixel gives: a C program compared all 8.6 billion
  cases of color, ink, step, strength and dither. One differed; it is handled, and tested.
- **The launcher's kept index** never shows a program that was removed or changed: 320 starts after random changes were
  the same as starts that kept nothing. In 80 such starts Rust's own index was out of date 44 times.
- **Passwords with dead keys**: `passwords.txt` has 11, on three layouts, with Compose, damaged tables and Amharic. The lock and
  the login screen take all, though they read the table only at the first key that needs it.
- **The tests notice when it breaks**: `plants speed` plants 125 bugs in what was made faster, and a test fails for each.
- **Warm paths take no memory** where a test with `@budget(max_heap_allocs: 0)` holds them.

## What Blood made better

- **An effect in the type.** What draws needs no `Libc`, so every fast path runs in a test against the slow one, on random
  pictures, with no compositor. Three ways of adding rows were tried and thrown away that way.
- **`@budget`** turns "this path takes no memory" from a hope into a test that fails.
- **Names that stay the same from build to build** let the linker lay what a start runs side by side (`PACKAGE.md`, "The order of
  functions"). The kernel maps 64 KB around each page that is touched: the
  same code took 1.0 to 1.5 MB less with the list than without, in each of the four programs that were compared.
- **Tests that come back in seconds** after an edit, so each idea was measured instead of argued about.

## What Blood made different

| What | Shorter, safer or faster |
|---|---|
| The rows of a scaled wallpaper are added up together, and a ground is kept whole or not at all | shorter by a type; the peak is a tenth of Rust's |
| A surface maps a buffer at its first picture, but one that is drawn once writes its rows with a call | faster: no page faults for a picture that is never drawn again |
| The font of the first card stays open, with its outlines in the file | faster: 3 KB read for it, not 617 |
| The sender of a notification is found with one read for each parent | faster, and safer: a name with brackets in it is read right |
| The lock and the login screen wake for the next picture only when they may draw it | fewer wakes; the due time is one value, not a flag beside a timer |
| The lit ground under a password is kept from the first key on; nothing of what is typed is in it | faster; what is wiped is as before |
| The file of a card's picture that the compositor gave back is drawn in again | faster: the kernel need not find 574 KB for each. One more such file is kept for a second |
| The table of dead keys is read at the first key that may need it | 1 MB less in a lock that waits |
| A popup of the bar is painted in the bar's own strip and written to its file | faster: 4 page faults for the first popup, not 48 |
| The checker that asks PAM is a process of its own | safer: when it dies, the session stays locked, and the lock asks another |

### The order of functions, traced from what is shipped

Two builds of the same code, in turns, with `order-cost.py`, 6 rounds: with the lists that were traced from builds with
`--symbols` and from the start and a few actions, and with those traced from the shipped programs and a day's use. KB, each
less in 6 of 6 but where it says level:

| | At rest | After use |
|---|---|---|
| Compositor | 10,783, 9,949 | with a window 13,190, 12,229 |
| Bar | 3,094, 1,819 | 3,095, 1,820 |
| Wallpaper | 1,300, 764 | with a picture 1,684, 957 |
| Launcher | 3,330, 2,156 | 3,622, 2,445 |
| Lock | 4,499, 4,118 | 4,560, 4,557, level |
| Notifications | 2,301, 1,094 | 2,482, 1,466 |
| Shortcuts portal | 498, 348 | 498, 349 |
| Login screen, 5 rounds | 4,044, 3,261 | |

In a look, some merges earlier: compositor 12,545 and 12,037, bar 3,194 and 2,490, gallery 14,947 and 14,345, notifications 2,282
and 1,521. The lock in a look is level: with the whole list it held 360 KB less there, but 35 KB more without a look, so
the list is kept short (`SPARE` in `order.py`). A question by `scootctl` brings in 96 pages, not 124. The first picture (30
rounds; the login 20) and every time that was measured are not to be told apart. The launcher without any list holds 3,786: so
does what `scripts/blood-build` makes. Rust's held 4,271 to 6,309 beside it.

**When the lists are older than the code.** With those from before a merge that renamed 18 of the wallpaper's 831 names and brought
49 new functions, 6 rounds, against new lists: as `link.sh` was, the compositor held 3 % more at rest, the bar 10 %, the
wallpaper 59 %; now that it places new functions itself, 2 %, 7 % and 25 % (194 KB). What stays are functions that were there and
did not run at the start when the list was traced, and do now: only a new trace knows them. After the next merge eight programs were
level and the compositor, with 295 new functions, held 10 % more until it was traced again. Placing takes 0.11 s of the link of
the compositor, the largest, in packages only, and saves the second link that an old list took.

**One program, two numbers:** the same bytes held 10,914 KB written by the linker and 11,918 moved there from another disk.
`speed.py` and `order-cost.py` now have each program read from the disk again first; then copies agree to the KB.

Two rules came out of it. A buffer that is drawn whole is asked for with one `madvise`, not page by page. And a list of the
order of functions is as old as the code: after a merge the notifier lacked 83 functions and held 0.8 MB more. So the
linker now places new functions itself, and the night says when the lists are due (`PACKAGE.md`).

## A reload of the settings

Both answer when the new settings are in use, before the picture is drawn. `compositor/reload.py`, 40 rounds of 15 questions: the
three rows in the table are **level** (p 0.87, 0.43 and 0.27), none is won.
Blood took 0.94 to 1.11 ms before. What it no longer does when nothing asks for it:

- It looked for the pointer's theme each time: most of its 610 system calls. Now only for another pointer, or when a disk was silent.
- It read the list of mounts, twice, to know which files may hang. Now the kernel tells of a change (`mounts.follow`), and says in
  one call that a file is on the root's own disk (`openat2` over no mount). Rust does not ask.
- It read the usual settings, the look and the shortcuts again. Now only from another text.

A reload takes 59 us of processor time and Rust's 55, medians of 10 series of 4,000, where it was 609.

After a new look the whole screen is drawn, and Blood does that at once, Rust at its next tick. Who asks and is woken on
the compositor's core waits for that picture: that is the lean. On cores of their own both took the same (0.27 and 0.29 ms).
With its picture a new look takes 350 us in Blood and 370 in Rust, two series of 1,000: level. It was 1,100: a plain area is now
filled 64 bytes at a time behind one check, and the frame lies on 2 MB pages, as Rust's did. That is for every frame that is drawn in memory.

Where the time of another gap goes, of about 230 us in the compositor: whether the files' disks answer 30, the look 22, the config
read and parsed 36, applied 19, windows placed and the log 27, the rest 5, and 93 in the one `send` that wakes who asked. That last is the
kernel's, for Rust too. To give way to the asker before the frame was tried (`sched_yield`): no gain in 40 rounds (25 of 40 at best),
so it was left out. That series had "the same" sooner than Rust in 27 of 40; over all five it is 76 of 140, so level. The fifth, 40 rounds on another
afternoon hour, had 21, 18 and 17 of 40 for the three rows: level again.

## Not won

Lost are the rows at the top of this page. Level, so not proven either way: the three reloads, and the rows marked so in the
table. The start of the wallpaper with its files in memory is about 1 ms in both; from the disk it is won.

## The switcher at three scales

`memory-parts.py switcher`, 60 rounds at each scale; us, Rust and Blood, and in how many Blood took less:

| | Scale 1 | 1.5 | 2 |
|---|---|---|---|
| Fresh | 2,093, 1,873 (41) | 2,084, 1,849 (43) | 2,152, 1,870 (48) |
| Opens | 847, 761 (39) | 1,297, 1,050 (53) | 1,895, 1,522 (53) |
| A window further | 572, 448 (49) | 1,037, 713 (60) | 1,674, 1,112 (60) |
| Closes | 133, 122 (37, level) | 160, 158 (33, level) | 218, 200 (36, level) |
| Opens again | 590, 455 (54) | 1,052, 698 (59) | 1,600, 1,044 (60) |
| Closes again | 108, 103 (34, level) | 131, 113 (43) | 147, 144 (32, level) |
| Memory at rest, KB | 3,165, 1,314 | 3,173, 1,514 | 3,173, 1,710 |

Closing was lost until up to 512 KB of the picture were kept for the next opening. The price is memory at rest, 100 KB at
scale 1 and 400 at 2.

## Files that never close

A client can hand over a file whose close never ends, and scoot must not wait for it. What that costs when nobody does, `840f0952d`
(before) against `501f04a7e`, both built by `blood-build`; three later mends to the same code are in it:

| | Before | Now | Less in |
|---|---|---|---|
| An answer beside 5 connections, us | 5.42 | 5.56 | 5 of 30, slower |
| An answer beside 50 connections, us | 5.59 | 5.83 | 5 of 30, slower |
| The same by the clock, 5 and 50, us | 45.6, 45.6 | 45.5, 45.9 | 16 and 9 of 30, the second slower |
| A window that draws, 5 and 50, ms a second | 15.8, 16.2 | 16.0, 15.7 | level |
| The compositor's start, ms | 7.7 | 8.2 | 19 of 60, slower |
| Memory at the end of a use, KB | 16,618 | 18,498 | 2 of 12, more |

So it costs 0.14 to 0.24 us an answer, and about half a millisecond of the start: scoot keeps 62 numbers for what it starts, and asks the kernel with one child whether
a program can have a table of files of its own. The same program against itself was level (32 of 60). The memory at the end is most likely another of the mends: the room of a screenshot is kept for a second,
and the last step of that use is a screenshot. Beside five connections, at the start and in memory scoot stays well under Rust.

## Many screenshots in a row

`shots.py`, 60 over one connection, with two terminals full of text; six rounds at each size:

| | Rust, 1920x1080 | Blood | Rust, 3840x2160 | Blood |
|---|---|---|---|---|
| Until it is there, ms | 225 | 3.2 | 934 | 12 |
| The slowest of 20, ms | 226 | 4.6 | 968 | 15 |
| Work for it, ms | 18 | 3.4 | 65 | 12 |
| Memory before, KB | 27,673 | 18,982 | 76,093 | 67,356 |
| Memory at most, KB | 64,990 | 29,704 | 210,994 | 105,768 |
| Memory 2.5 s after, KB | 37,915 | 19,282 | 173,960 | 67,671 |
| The picture's size, KB | 2,128 | 377 | 8,736 | 1,343 |

Medians of three series of two rounds. Blood took less in 6 of 6. Letters have few colors, which come back a few pixels later: the
file says where, which is shorter than the color and sooner written. Before that it was 1 to 2 % larger than Rust's and took 30 ms.

Rust sends a large answer in pieces of what the socket takes, one for each frame (`RUST-BUGS.md`, S61), so most of its time is waiting. Its own `scoot msg screenshot` waits as long.

## A card without a GPU, and one with Mesa's software driver

`card/vkms-screens.py`, on a card that only the kernel pretends (`vkms`): ms of processor time a frame, and frames a second. Three rounds, medians, too few for a
sign test.

| | Rust | Blood |
|---|---|---|
| Drawn by the CPU: a window | 3.46 at 48 | 1.21 at 60 |
|  the whole screen | 4.19 at 47 | 1.64 at 60 |
|  the pointer | 1.02 at 60 | 0.34 at 60 |
| Drawn by GL: a window | 0.77 at 55 | 0.39 at 60 |
|  the whole screen | 0.66 at 56 | 0.38 at 60 |
|  the pointer | 0.40 at 60 | 0.33 at 60 |

## The start of bar, notifier, wallpaper and launcher

Memory at the start and after 10 s is in the table, 12 rounds. The first picture was held against Rust with the build of `dc197ce6b` (Blood 0.0.23), 60 rounds, ms by the clock:

| | Rust | Blood | Less in |
|---|---|---|---|
| Bar, the first picture | 2.6 | 2.1 | 54 of 60 |
| Wallpaper, the first picture | 1.8 | 1.6 | 48 of 60 |
| Launcher, the first picture | 2.6 | 1.8 | 54 of 60 |
| Notifications, until the bus knows it | 1.7 | 1.4 | 51 of 60 |

The programs of `ea793223d` were played against those, 60 rounds: the bar is sooner in 39, the other three are level.

- **Memory** is counted as in `bench/memory.sh`: the program's own file whole, the rest by its share, when the program first answers or
  shows itself, and 10 s later. New lists of functions took 64 to 127 KB from each of the four (bar 2,740 to 2,613). The notifier is known to the bus
  0.04 ms later with its new list than with the old (in 41 of 60 rounds); the other three first pictures are level.
- **The first picture** is when it is sent to the compositor, seen between the two; the notifier has started when the bus knows
  its name (`order-cost.py`, "NAME, first"). A stopwatch that asked by starting a client again and again had called three of these
  four level: the client took as long as the start.
- **Both without the wrapper** that puts `curl` on the wallpaper daemon's PATH. Both packages have the same one.

Where the time went on 26 December: medians of 15 starts under `strace --seccomp-bpf`, which adds some to each; ms, Rust and then Blood. For Rust's notifier the wait is
within its own work, as it does not wait in a poll.

| | Kernel and linker, until the program runs | Until it connects | Its own work after that | Waiting for the compositor or the bus |
|---|---|---|---|---|
| Notifier | 0.59, 0.43 | 0.70, 0.50 | 0.98, 0.56 | 0.00, 0.54 |
| Wallpaper | 0.97, 0.46 | 0.44, 0.78 | 2.99, 1.99 | 0.24, 0.29 |
| Launcher | 0.85, 0.64 | 1.53, 0.87 | 2.32, 1.55 | 0.20, 0.19 |

The notifier read the list of mounts three times before the bus knew it, and followed each layer of an overlay each time. Bar, notifier and
wallpaper now keep the list open, as the compositor does, and ask the kernel whether it changed. The notifier's start fell from 1.9 to 1.5 ms of processor time
(29 of 40 rounds). The bar (26 of 40) and the wallpaper (22 of 40) are not to be told apart from before; they ask fewer questions of the kernel.

## Still shaped like Rust, or missing

- The cards are drawn in memory of their own and then copied into the file for the compositor; Rust draws in the file.
  The copy is a fifth of what a card costs.
- The programs are single threads, as Rust's are, but for scootbg's scaling.
- Not measured: the GPU, other machines than this one, and real hardware.
- The time of a start counts the kernel's part too, for which a program can do little: about half of the launcher's.

## Found in Rust on the way

They are in `RUST-BUGS.md`: L1, the launcher's index that can be out of date, is the one that this work met.

## The scripts

| Script (`bench/`) | Does |
|---|---|
| `all-speed.py` | The whole table of this page, in short turns that can stop and go on |
| `speed.py` | Every program against Rust's: start, memory, use. `STARTS=1` only starts, `COLD=1` from the disk |
| `app-cost.py` | Until the first picture and each step after it, for several builds at once |
| `blend.py` | What a frame costs, and whether both draw the same |
| `shots.py` | 200 screenshots in a row over one connection, at two sizes |
| `others-wait.py` | How long a program waits while another keeps the heaviest frames coming |
| `memory-parts.py` | Where the memory of the quietest programs lies |
| `build-times.py`, `build-rounds.sh` | Building and testing: from nothing, after an edit, again; all rows in turns |
| `popup-kinds.py` | Each kind of the bar's popups, its tooltip and its toast: first, second, closed, from row to row |
| `reload.py` | A reload of the same settings, of another gap and of another look, until it is answered |
| `crowd-cost.py`, `rest-cost.py` | The compositor beside connections that say nothing; a commit and a motion with 1 and 8 windows |
| `order.sh` | Writes the order of functions again |
| `order-age.sh` | Whether the lists are as good as new ones |
| `order-cost.py` | Two builds that differ in it, in turns: memory, page faults, the first picture |
| `launch-index.sh`, `launch-kept.py` | The launcher with 2,000 programs; its index after random changes |
| `notify-frost.sh`, `notify-frost-cost.sh` | Cards over a wallpaper that changes: pictures, and time |
| `bg-copies.sh` | The wallpaper's pictures beside Rust's |
| `greet-cost.sh` | The login screen, from its first sign of life |
| `plants speed` | Plants bugs in what was made faster |
