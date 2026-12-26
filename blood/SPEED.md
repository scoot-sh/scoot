# Where Blood is faster than Rust, and where not

## In ten rows

Blood at `62db4bf54` and Rust at `eb2856898`, 25 December 2026; how, and all the other rows, below.

| | Rust | Blood |
|---|---|---|
| The compositor starts | 14.9 ms | 4.7 ms |
| A window opens | 2.4 ms | 1.2 ms |
| A letter in a terminal | 508 us | 144 us |
| A screenshot | 6.0 ms | 1.2 ms |
| The launcher's first picture | 2.7 ms | 1.7 ms |
| The lock's first picture | 8.7 ms | 6.1 ms |
| Memory of the compositor with a window | 21.7 MB | 12.5 MB |
| Memory of bar, wallpaper and notifications at rest | 9.0 MB | 5.2 MB |
| Size of all programs | 26.8 MB | 18.2 MB |
| All tests, built and run from nothing (one round) | 415 s | 112 s |

## How it was measured

On a virtual machine (aarch64, 12 cores, NixOS), on three cores that are kept for timings, one timing at a time; other work ran on
the other nine. Rust and Blood take turns, and which goes first changes each round. Rust is `eb2856898`, built for
release; Blood is the Nix package of `62db4bf54`. Time is processor time by the kernel's clock of the process and its
helpers, unless a row says "by the clock". Memory is what the program holds with its own text counted whole.

A row is **won** or **lost** when a sign test on the pairs of rounds says so (p < 0.05); else it is **level**. The
last column says in how many rounds Blood took less. The compositor beside 8 windows and beside connections is
Blood's of `27cbdacc5`. Medians move with the load of the machine: compare the two
columns of a row, not one row with another.

## The table

| | | Rust | Blood | Less in |
|---|---|---|---|---|
| Compositor | start, ms | 16.5 | 5.01 | 12 of 12 |
|  | memory, KB | 18,742 | 10,326 | 12 of 12 |
|  | a window that opens, ms | 2.39 | 1.17 | 12 of 12 |
|  | memory with a window, KB | 21,746 | 12,536 | 12 of 12 |
|  | a move of the pointer, us | 162 | 112 | 12 of 12 |
|  | a letter in a terminal, us | 508 | 144 | 12 of 12 |
|  | a workspace switch, ms | 1.48 | 0.70 | 12 of 12 |
|  | a screenshot, ms | 6.01 | 1.22 | 12 of 12 |
|  | memory in the end, KB | 41,483 | 15,035 | 12 of 12 |
|  | peak of resident memory, KB | 49,046 | 20,816 | 12 of 12 |
|  | start, ms, files in memory | 14.9 | 4.69 | 40 of 40 |
|  | start, ms, files on disk | 19.5 | 5.16 | 40 of 40 |
|  | a reload of the same settings, by the clock, ms | 0.34 | 0.33 | 20 of 40 |
|  | a reload with another gap, by the clock, ms | 0.47 | 0.52 | 16 of 40 |
|  | a reload with another look, by the clock, ms | 0.44 | 0.50 | 14 of 40 |
| Bar | start, ms | 2.81 | 2.22 | 11 of 12 |
|  | memory at the start, KB (*) | 4,617 | 2,618 | 11 of 11 |
|  | memory after 10 s, KB (*) | 4,483 | 2,481 | 11 of 11 |
|  | the first picture, ms by the clock (*) | 5.5 | 4.3 | 47 of 60 |
|  | a window that opens, us | 315 | 182 | 12 of 12 |
|  | a workspace switch, us | 252 | 159 | 12 of 12 |
|  | memory in the end, KB | 4,906 | 1,852 | 12 of 12 |
|  | peak of resident memory, KB | 6,916 | 3,444 | 12 of 12 |
|  | start, ms, files in memory | 2.74 | 2.00 | 39 of 40 |
|  | start, ms, files on disk | 3.85 | 2.56 | 37 of 40 |
| Wallpaper | start, ms | 1.11 | 0.78 | 10 of 12 |
|  | memory at the start, KB (*) | 2,039 | 1,179 | 11 of 11 |
|  | memory after 10 s, KB (*) | 2,034 | 1,180 | 11 of 11 |
|  | the first picture, ms by the clock (*) | 3.8 | 2.7 | 48 of 60 |
|  | a color, ms | 1.12 | 0.61 | 12 of 12 |
|  | a picture of 1920x1080, ms | 23.0 | 18.7 | 11 of 12 |
|  | memory with a picture, KB | 6,962 | 1,044 | 12 of 12 |
|  | memory in the end, KB | 6,962 | 1,046 | 12 of 12 |
|  | peak of resident memory, KB | 26,998 | 2,492 | 12 of 12 |
|  | start, ms, files in memory | 1.05 | 0.81 | 35 of 40 |
|  | start, ms, files on disk | 1.44 | 0.98 | 39 of 40 |
| scootctl | a question, ms | 2.94 | 0.79 | 12 of 12 |
|  | a question, ms by the clock | 3.46 | 1.23 | 12 of 12 |
|  | a move of the pointer, ms | 2.95 | 0.78 | 12 of 12 |
|  | a move of the pointer, ms by the clock | 3.48 | 1.27 | 12 of 12 |
| Launcher | start, ms, files on disk | 4.67 | 3.43 | 36 of 40 |
|  | memory when it is open, KB (*) | 3,235 | 2,775 | 10 of 11 |
|  | memory after 10 s, KB (*) | 3,236 | 2,775 | 10 of 11 |
|  | the first picture, ms by the clock (*) | 5.6 | 3.7 | 54 of 60 |
| Gallery | start, ms, files on disk | 107 | 68.7 | 39 of 40 |
| Lock | start, ms, files on disk | 15.5 | 9.72 | 38 of 40 |
| Notifications | start, ms, files on disk | 2.45 | 1.72 | 33 of 40 |
|  | memory at the start, KB (*) | 2,472 | 1,496 | 11 of 11 |
|  | memory after 10 s, KB (*) | 2,434 | 1,492 | 11 of 11 |
|  | until the bus knows it, ms by the clock (*) | 2.9 | 2.5 | 41 of 60 |
| Portal | start, ms | 1.11 | 0.60 | 11 of 12 |
|  | memory, KB | 2,918 | 335 | 12 of 12 |
|  | a question, us | 34.2 | 23.3 | 11 of 12 |
|  | memory in the end, KB | 2,918 | 336 | 12 of 12 |
|  | peak of resident memory, KB | 4,368 | 1,598 | 12 of 12 |
|  | start, ms, files in memory | 0.94 | 0.59 | 39 of 40 |
|  | start, ms, files on disk | 1.40 | 0.64 | 38 of 40 |
| Switcher | fresh, KB | 2,682 | 1,212 | 40 of 40 |
|  | fresh, us | 1,111 | 860 | 35 of 40 |
|  | open, KB | 3,089 | 1,646 | 40 of 40 |
|  | open, us | 502 | 435 | 29 of 40 |
|  | at rest, KB | 2,944 | 1,392 | 40 of 40 |
|  | at rest, us | 1,737 | 1,466 | 33 of 40 |
| Text login | waits, KB | 1,444 | 824 | 116 of 120 |
|  | waits, us | 1,078 | 931 | 76 of 120 |
| Launcher | until the first picture, us | 2,724 | 1,664 | 40 of 40 |
|  | the same by the clock, us | 3,688 | 2,549 | 39 of 40 |
|  | until rest, us | 2,747 | 2,289 | 36 of 40 |
|  | memory at rest, KB | 4,006 | 2,682 | 40 of 40 |
|  | the first step, us | 446 | 363 | 28 of 40 |
|  | the second, us | 252 | 185 | 37 of 40 |
|  | the second to the fifth, us | 259 | 194 | 38 of 40 |
|  | memory after, KB | 4,294 | 3,036 | 40 of 40 |
|  | step 3 to 9, us | 264 | 207 | 38 of 40 |
|  | step 10 to 16, us | 253 | 198 | 38 of 40 |
|  | step 17 to 23, us | 261 | 197 | 38 of 40 |
|  | step 24, us | 254 | 207 | 35 of 40 |
| Gallery | until the first picture, us | 7,422 | 3,520 | 39 of 40 |
|  | the same by the clock, us | 9,857 | 6,769 | 39 of 40 |
|  | until rest, us | 11,341 | 8,296 | 39 of 40 |
|  | memory at rest, KB | 18,702 | 13,990 | 40 of 40 |
|  | the first step, us | 1,265 | 825 | 40 of 40 |
|  | the second, us | 1,196 | 837 | 37 of 40 |
|  | memory after, KB | 17,320 | 13,992 | 40 of 40 |
|  | step 3, us | 1,226 | 827 | 38 of 40 |
|  | step 4, us | 1,234 | 822 | 38 of 40 |
|  | step 5, us | 1,281 | 821 | 37 of 40 |
|  | step 6, us | 1,237 | 830 | 37 of 40 |
| Notifications | until rest, us | 1,388 | 1,126 | 93 of 120 |
|  | memory at rest, KB | 2,568 | 1,164 | 118 of 120 |
|  | the first step, us | 701 | 512 | 109 of 120 |
|  | the second, us | 959 | 500 | 116 of 120 |
|  | memory after, KB | 3,430 | 1,484 | 120 of 120 |
|  | step 3, us | 1,132 | 548 | 116 of 120 |
|  | step 4, us | 588 | 518 | 76 of 120 |
|  | step 5, us | 564 | 508 | 76 of 120 |
|  | step 6, us | 577 | 522 | 85 of 120 |
| Lock | until the first picture, us | 8,656 | 6,111 | 40 of 40 |
|  | the same by the clock, us | 9,870 | 7,637 | 37 of 40 |
|  | until rest, us | 14,104 | 9,168 | 40 of 40 |
|  | memory at rest, KB | 16,612 | 5,960 | 40 of 40 |
|  | the first step, us | 980 | 487 | 40 of 40 |
|  | the second, us | 819 | 519 | 35 of 40 |
|  | memory after, KB | 16,676 | 5,960 | 40 of 40 |
|  | step 3 to 8, us | 830 | 437 | 39 of 40 |
|  | step 9 to 14, us | 788 | 412 | 39 of 40 |
|  | step 15 to 20, us | 828 | 434 | 40 of 40 |
| Login screen | until the first picture, us | 8,234 | 6,167 | 38 of 40 |
|  | the same by the clock, us | 9,417 | 7,136 | 38 of 40 |
|  | until rest, us | 13,963 | 9,348 | 40 of 40 |
|  | memory at rest, KB | 9,642 | 3,814 | 40 of 40 |
|  | the first step, us | 1,107 | 597 | 38 of 40 |
|  | the second, us | 828 | 477 | 38 of 40 |
|  | memory after, KB | 9,642 | 3,814 | 40 of 40 |
|  | step 3 to 8, us | 873 | 453 | 40 of 40 |
|  | step 9 to 14, us | 820 | 478 | 39 of 40 |
|  | step 15 to 20, us | 838 | 487 | 40 of 40 |
| Launcher | first picture with 2,000 programs, us | 5,521 | 4,377 | 38 of 40 |
|  | the same with no index kept, us | 18,640 | 10,193 | 40 of 40 |
| Cards over a frosted wallpaper | the pointer goes to another card, us | 586 | 560 | 16 of 20 |
|  | a new wallpaper, us | 2,090 | 1,257 | 19 of 20 |
|  | a card comes and goes, us | 7,466 | 5,227 | 20 of 20 |
| Compositor with 8 windows | a motion of the pointer, ns | 2,317 | 759 | 29 of 30 |
|  | a commit that changes nothing, ns | 682 | 148 | 30 of 30 |
|  | a step to the next column, ns | 6,972 | 2,125 | 30 of 30 |
| Compositor with 5 connections that say nothing | an answer, us | 10.4 | 8.29 | 75 of 96 |
|  | the same by the clock, us | 35.9 | 33.8 | 66 of 96 |
|  | the slowest hundredth of answers by the clock, us | 266 | 248 | 57 of 96, level |
|  | a window that draws at every frame, ms a second | 19.5 | 9.83 | 96 of 96 |
|  | a question on a new connection, us | 25.8 | 21.1 | 68 of 96 |

## The popups of the bar

`bench/bar/popup-kinds.py`, 50 rounds (the toast: 60), each kind in a bar that has shown none yet, beside a played sound server,
logind and tray. Microseconds, Rust and then Blood; "win" where the sign test gives p < 0.05.

| | The first | The second | Closed or gone | From row to row |
|---|---|---|---|---|
| Volume | 409, 305 (36 of 50, win) | 276, 215 (35, win) | 179, 130 (34, win) | 164, 92 (48, win) |
| Power | 477, 305 (37 of 40, win) | 197, 160 (30, win) | 122, 81 (36, win) | 100, 68 (33, win) |
| Tray | 332, 280 (46 of 60, win) | 290, 262 (40, win) | 101, 66 (48, win) | 79, 60 (52, win) |
| Tooltip | 593, 386 (39 of 50, win) | 422, 296 (42, win) | 88, 53 (73 of 100, win) | |
| Toast | 254, 162 (50 of 60, win) | 203, 141 (47, win) | 100, 55 (87 of 120, win) | |
| Networks | 377, 216 (18 of 20, win) | 265, 182 (15, win) | 175, 99 (15, win) | 146, 114 (17, win) |
| Its tooltip | 400, 262 (19, win) | 342, 213 (16, win) | 75, 43 (30 of 40, win) | |

All but the last two rows are timed with Blood 0.0.23, its code of now and the order of functions below. Volume and tooltip are of a
run of 50 rounds on a busier machine, in which three rows of others were level: the second power popup (30 of 50), the second of the
tray (32) and the first toast (37 of 60). The power popup was then timed again with 40 rounds, and tray and toast with a list in which
they lie next to the start, 60 rounds. What the bar does from `scootbar msg toast` to the
drawn buffer of its first toast:

| | Rust | Blood before | Blood now |
|---|---|---|---|
| System calls | 26 | 18 | 17 |
| Messages to the compositor, in how many flushes | 24, 2 | 24, 2 | 15, 1 |
| Answers waited for | 1 | 1 | 0 |
| Page faults | 12 | 4 | 3 |

A toast is a piece of the bar (a subsurface), so it waits for no configure; where that would give other pixels, or a menu is open, it is
a popup as before. That alone was level: 258 and 245 us, 35 of 60 rounds, on a busier machine. The win came when `order.py` also traced a bar with a config
file, a sound server, popups and a toast, whose functions had been strewn over the program: such a bar rests in 1,980 KB of its own, not
2,680 (Rust: 3,916). All three answer the caller before they draw.

The machine was busier than when the other rows were timed before. The last two rows are of another run of 20 rounds, with three made-up networks in the air: `KINDS=4 ROUNDS=5 bench/bar/wifi.sh`.

Where there is no system bus, three runs of 16 rounds: the first popup 350 and 313, 343 and 323, 353 and 338 (less in
33 of 48, win); the same again 233 and 178, 214 and 175, 252 and 191 (34 of 48, win).

The letters that nearly every text has are read from the font's file at once: getting a letter drawn for the first
time fell from about 1,000 to 100 ns, of some 3,000 that such a letter costs (`TIMES=300 bench/probes/font-probe`).

## Frames of the compositor

| ms a frame | Rust | Blood | Less in | |
|---|---|---|---|---|
| one | 0.62 | 0.52 | 19 of 20 | win |
| three | 0.69 | 0.52 | 19 of 20 | win |
| rounded | 0.66 | 0.53 | 20 of 20 | win |
| faded | 0.68 | 0.57 | 20 of 20 | win |
| at 125 | 1.12 | 1.00 | 18 of 20 | win |
| at 150 | 1.09 | 0.92 | 20 of 20 | win |
| at 200 | 1.01 | 0.81 | 20 of 20 | win |
| stretched | 1.08 | 1.03 | 19 of 20 | win |
| turned 90 | 1.22 | 0.94 | 20 of 20 | win |
| turned 180 | 2.84 | 0.64 | 20 of 20 | win |
| turned 270 | 1.51 | 1.04 | 20 of 20 | win |
| film | 0.45 | 0.30 | 20 of 20 | win |
| film stretched | 2.98 | 0.85 | 20 of 20 | win |
| many | 0.68 | 0.52 | 19 of 20 | win |
| dragged | 0.59 | 0.47 | 20 of 20 | win |
| layers plain | 19.0 | 16.2 | 16 of 16 | win |
| layers stretched | 72.3 | 55.8 | 14 of 16 | win |
| layers turned | 85.0 | 70.4 | 14 of 16 | win |

"Stretched" is a window on a screen between two scales. In all of them the pictures of both are the same, byte for byte.

How long another program waits for an answer while those layers are drawn without end (`others-wait.py`), the mean in ms, two
series of 15 rounds in turns:

| | Rust | Blood | Less in | |
|---|---|---|---|---|
| layers plain | 8.9, 7.8 | 7.5, 6.9 | 12 and 7 of 15 | level |
| layers stretched | 56.9, 46.4 | 30.2, 26.0 | 15 and 15 of 15 | win |
| layers turned | 74.9, 57.9 | 61.5, 41.6 | 11 and 11 of 15 | level, leans to Blood |

An answer goes out between two frames, so half of the questions (plain) to nine in ten wait longer than 5 ms, in both alike. Do not read this from
one run of `hostile/wire.py`: it asks 5 ms after each answer and falls into step with the frames, or out of it. Its median is
then about 1 ms or a whole frame, for the same program. A night's "360 ms, Rust 192" was that.

## Sizes

| KB | Rust | Blood | |
|---|---|---|---|
| Compositor with scootctl | 11,171 | 5,187 | win |
| Bar | 3,461 | 2,496 | win |
| Wallpaper | 2,053 | 1,934 | win |
| Launcher | 3,269 | 2,757 | win |
| Lock with its checker | 1,685 | 1,530 | win |
| Notifications | 2,309 | 2,133 | win |
| Portal | 773 | 327 | win |
| Login screen | 2,069 | 1,846 | win |

## Building and testing

**These are first numbers**: a series of rounds with Rust and Blood in turns (`build-rounds.sh`) follows on the last code.
Seconds by the clock. Rows with a * are one round, in turns, on nine cores that others used too; the rest was taken earlier
with the whole machine, not in turns.

| | Rust | Blood |
|---|---|---|
| All tests built and run, from nothing * | 415 (11,257 tests) | 112 (2,172 tests) |
| Again, without a change * | 311 | 22, for 601 of them run each time |
| All tests, from nothing | 87 to build them, not run | 60 to build and run them |
| After an edit in the bar | 8 to 9, not run | 10 to 12, run |
| After an edit in what programs share | 21 to 26, not run | 11 to 22, run |
| The bar's tests built and run after an edit in it * | 18.4 | 2.1 |
| All programs as they ship, from nothing | the compositor alone is not done after 184 | 54 to 74 |

For trying an edit both can build all programs quicker than they ship. Five rounds in turns, on nine cores that others used
too, so the clock is rough; seconds by the clock, and of processor time in brackets. From nothing is one round.

| After | Rust, set to build fast | Blood, `--quick` | Blood as it ships |
|---|---|---|---|
| nothing kept | 162 (720) | 44 (285) | 144 (582) |
| no change ** | 0.1 (0.1) | 0.1 (0.1) | not measured again |
| an edit in the bar ** | 1.7 (1.8) | 0.9 (0.9) | not measured again |
| an edit in what only the shell apps share | 2.2 (5.0) | 1.8 (2.8) | 1.8 (3.6) |
| an edit in the fade of the compositor, the bar and the wallpaper | 5.3 (10.9) | 3.9 (5.0) | 5.6 (6.5) |
| an edit in the compositor | 9.7 (10.1) | 1.8 (3.5) | 2.8 (4.4) |

- Rust's is less optimized, in 256 parts and with all that makes an edit quick. `scripts/blood-build --quick` is not optimized
  at all: its compositor starts in 8.5 ms and not 6.0, and takes 17.3 MB and not 13.8. The wallpaper scales a picture in
  85 ms and not 18.
- ** Taken later, five rounds on three quiet cores, one side after the other and not in turns, Rust's
  files on the disk and Blood's in memory, for want of room. The next series takes both rows again. Without a change the two are
  not told apart. Until then `blood-build` had Blood look through all ten programs and link each again, 0.2 to 0.9 s each,
  where cargo builds none, or the bar alone. Now it leaves a program alone whose files, compiler and settings are the same,
  as cargo does; cargo goes by the dates of files, `blood-build` by what is in them. Of the 0.9 s after an edit in the bar
  nearly all is Blood's own.
- By the clock the edits in the shell apps' code and in the shared fade are not proven to be quicker than Rust's.
- An earlier table had 2.5 s for Rust and 2.7 s for Blood after a shared edit. Rust's was then in code that its compositor does
  not use, Blood's in code that it does. Now both edit the same function.
- Of an edit in the fade the compositor alone takes 1.6 s, side by side with the bar's 1.0; the other eight look for a tenth of a
  second each and write nothing. The 1.6 s are Blood's own: 0.5 to compile the one part of 197 that changed, 0.4 to check, 0.3
  to find and write that part, 0.1 to link. The script adds about 0.1 s.
- The two suites are not of the same size: their rows are how long one waits to hear that all is well, not the cost of a
  test. Three of Rust's tests failed on this machine; why was not looked into.

An edit costs a second only with a store for each program, as `scripts/blood-build` has it: ten programs built in one
store drive each other out of it, and the same edit took 27 to 49 s.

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

## From the lock's start until the session is locked

`bench/lock/lock-start.py`, 60 rounds in turns on three quiet cores while others used the other nine; ms by the clock, medians. Both lockers have
a pretended checker (`lock-probe`, `lock-probe-rust`). Blood's is a process that has to be there before it locks, and its start is
in the time. Blood is `544a688c7` with `--opt s`, its compositor a build of 2026-12-26 02:02; Rust is `eb2856898`.

| Screens | Point | Rust | Blood | Blood sooner in |
|---|---|---|---|---|
| 1 | locked | 8.09 | 2.58 | 59 of 60 |
|  | the first picture | 9.84 | 8.12 | 52 of 60 |
|  | the field is on the screen (`--ready-fd`) | 25.6 | 21.4 | 37 of 60, not proven |
| 2 | locked | 30.1 | 19.9 | 55 of 60 |
|  | the first picture | 20.8 | 18.4 | 45 of 60 |
|  | the field is on both screens | 31.6 | 26.8 | 48 of 60 |

Each locker is on the compositor of its own language here. With both on Rust's compositor "locked" is level (30 and 29 of 60), as it
waits for the compositor; Blood's first picture is sooner there too (48 and 57 of 60). With `libpam` loaded into both of Blood's
processes, as only its checker has it when shipped, each row that is won is still won.

## A reload of the settings

Both answer when the new settings are in use, before the picture is drawn. `compositor/reload.py`, 40 rounds of 15 questions, with
others at work on the machine: the three rows in the table are **level**, none is won, and a new look leans to Rust (p = 0.08).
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

## Still open

- The lock's field on one screen: 4 ms sooner by the medians, but not proven.
- Level, not won: the slowest hundredth of answers beside five connections that say nothing.
- After three of four kinds of edits Blood's quick build is not proven quicker by the clock than Rust's; a quiet machine must tell.

## The start of bar, notifier, wallpaper and launcher

The rows with (*) are of 26 December 2026: Blood is `2a13a3d83` with one descriptor kept for the mounts, as the Nix package builds it,
with the lists of `order/`; Rust is `eb2856898`. The machine was busy (load 8 to 38, the timings on the three kept cores), in turns.

- **Memory** is counted as in `bench/memory.sh`: the program's own file whole, the rest by its share, when the program first answers or
  shows itself, and 10 s later. It is more than in the table before (the bar held 1,854 KB, the wallpaper 860). The lists are older than the code
  that reads files on silent disks, and it is not proven that this is the reason.
- **The first picture** is when it is sent to the compositor, seen between the two; the notifier has started when the bus knows
  its name (`order-cost.py`, "NAME, first"). A stopwatch that asked by starting a client again and again had called three of these
  four level: the client took as long as the start.
- **Both without the wrapper** that puts `curl` on the wallpaper daemon's PATH. Both packages have the same one.

Where the time goes: medians of 15 starts under `strace --seccomp-bpf`, which adds some to each; ms, Rust and then Blood. For Rust's notifier the wait is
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
