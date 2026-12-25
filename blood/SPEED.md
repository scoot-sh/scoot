# Where Blood is faster than Rust, and where not

## How it was measured

On vm2 (aarch64, 12 cores, NixOS), Rust and Blood in turns in one job, one timing job
at a time on three cores kept for them. Time is processor time from the kernel's
clock of the process and its helpers; the machine has no instruction counters.
Memory is PSS with the program's own text counted whole. Rust is eb2856898, built
for release.

A row is a **win** or a **loss** when a sign test on the pairs says so (p < 0.05); else
the two are **not to be told apart**.

## Memory, with functions in order: 2026-12-25

What a program runs lies side by side in it now (`PACKAGE.md`, "The order of functions"). These are the
programs of the package at 816c8b448, against Rust's of 2026-12-24. Kilobytes, medians of 9 rounds (login
screen 10), on a machine shared with other work. Blood had less in every round of every row.

| | Rust | Blood |
|---|---|---|
| Compositor: at rest / one window / at the end | 18,896 / 21,686 / 42,100 | 10,324 / 12,601 / 15,094 |
| Bar | 4,703 | 1,889 |
| Wallpaper: a color / a picture | 1,914 / 6,771 | 916 / 1,108 |
| Launcher: at rest / at the end (later, with the quicker key below; 12 rounds) | 3,720 / 4,003 | 1,596 / 2,560 |
| Switcher: waits / open / closed again | 2,727 / 3,203 / 3,057 | 1,350 / 1,722 / 1,472 |
| Notifications: at rest / with cards | 2,566 / 3,518 | 1,226 / 2,221 |
| Portal | 884 | 334 |
| Lock | 16,588 | 8,200 |
| Login screen | 10,132 | 3,682 |
| Text login | 1,461 | 869 |

What the order alone gives, the same code linked without and with it at 59b3b9c55, 20 rounds: launcher 3,534 to
2,034, bar 3,230 to 1,960, wallpaper 1,962 to 909, lock 10,016 to 8,612. No start and no key got slower by the
sign test. The bar is quicker when a window opens (17 of 20) and when the workspace changes (15 of 20).

What else made it less, before the order: a password's memory is two real pages and not two of 64 KB,
the switcher gives its picture back when it closes, and a font keeps room for its letters.

What is left in the switcher (`bench/memory-parts.py`): 712 KB of program text, 412 KB of its constants,
140 KB of heap. The screen reader's probe holds 624 KB against 506; the difference is program text, for
the probe is no package and has no list.

## After the fixes: 2026-12-25

Starts, with everything in the page cache, processor time, 40 rounds each. The
login screen is built at bc559c830; the others with the launcher's index (328bef291).

| Start | Rust | Blood | |
|---|---|---|---|
| scoot | 14.9 ms | 4.8 ms | win, 40 of 40 |
| Lock | 13.0 ms | 10.3 ms | win, 39 of 40 |
| Login screen | 17.0 ms | 12.0 ms | win, 35 of 40 |
| Portal | 1.4 ms | 0.7 ms | win, 34 of 40 |
| Bar | 2.6 ms | 1.7 ms | win, 33 of 40 |
| Launcher | 4.1 ms | 3.0 ms | win, 30 of 40 |
| Wallpaper | 0.9 ms | 0.8 ms | win, 27 of 40 |
| Notifications | 1.3 ms | 1.5 ms | **loss**, 11 of 40 |
| Launcher with 2,000 programs, both indexes kept (`--opt s`) | 5,953 us | 4,866 us | least 5,252 and 4,377; no sign test yet |
| Login screen, first picture on the clock | 25.5 ms | 20.7 ms | not to be told apart, 26 of 40 |

The login screen's memory, 9 rounds, before the dead keys were put off:

| | Rust | Blood | |
|---|---|---|---|
| In all | 9,454 KB | 5,983 KB | win, 9 of 9 |
| Written by it | 2,380 KB | 2,556 KB | not to be told apart, 4 of 9 |
| Most | 17,044 KB | 15,640 KB | win, 8 of 9 |

## The launcher, 2026-12-25, built as the package is at 470125198

`bench/launch-cost.py`, processor time, 200 programs. A start is from exec to the first picture that is
handed to the compositor; until rest is all that is used in the second after it too, the keymap included.

| | Rust | Blood | |
|---|---|---|---|
| Start, in a session that runs | 2.84 ms | 1.62 ms | win, 47 of 48 |
| The same on the clock | 4.01 ms | 2.79 ms | win, 44 of 48 |
| Until rest | 2.85 ms | 2.24 ms | win, 40 of 48 |
| Start, a new session each time | 2.21 ms | 1.31 ms | win, 39 of 40 |
| Until rest | 2.23 ms | 1.84 ms | win, 36 of 40 |
| The first key | 404 us | 353 us | win, 34 of 48 |
| A key after it, mean of 23 | 264 us | 216 us | win, 43 of 48 |

Keys were behind because each row was written to the shared picture with a call. With only that changed,
40 rounds: calls alone 282 us a key against Rust's 269 (less in 17 of 40), mapped from a buffer's third
picture 236 (35 of 40, what is shipped), from the first 210 (37 of 40), but then the first key is no win.

Two tests of the start disagreed because one made its desktop files just before. Blood does not keep what
it read of files younger than a moment, so it read all 200 again, and with the keymap in the sum the two were
not to be told apart (19 of 45). With files 3 s old it wins in a new session too.

## Still open

| | Rust | Blood |
|---|---|---|
| Launcher, the second to the fifth key: a **loss**, less in 11 of 40 (19 of 48 in the later run). The two buffers are still written by calls there, or mapped for the first time. Mapped from the first picture on it is less in 33 of 40, and the first key in 24 of 40, which decides nothing | 259 us | 284 us |

Not to be told apart now: a notification's card (4 of 9), opening the switcher (5 of 9). The
notifications start sooner than Rust's (8 of 9), and each of the eight packaged programs is smaller
than Rust's. Not measured yet: starts with a cold page cache, and scoot with the later work on the GPU.

## Before the fixes: 2026-12-24, Blood at 9e0cbd150, 9 rounds

Medians, with no sign test yet. Losses first.

| | Rust | Blood |
|---|---|---|
| Launcher, start with 2,000 programs, Rust's index kept | 8.6 ms | 13.9 ms |
| Login screen, memory it wrote | 3.4 MB | 4.3 MB |
| Login screen, first picture (5 rounds) | 14.7 ms | 20.1 ms |
| Login screen, start | 13.5 ms | 14.9 ms |
| Login screen, size | 2.12 MB | 2.76 MB |
| Lock, size (Blood's checker: 0.20 MB more) | 1.73 MB | 2.10 MB |
| Lock, start | 15.3 ms | 15.8 ms |
| Notifications, start | 2.3 ms | 3.9 ms |
| Notifications, one card | 0.8 ms | 1.1 ms |
| Bar, start | 4.9 ms | 5.7 ms |
| Wallpaper, memory at rest | 1,910 KB | 2,161 KB |
| Wallpaper, size | 2.10 MB | 2.36 MB |
| Launcher, memory at the end | 4,359 KB | 4,458 KB |
| Launcher, size | 3.35 MB | 3.48 MB |
| scoot, start | 22.2 ms | 7.7 ms |
| scoot, memory at rest / with a window / at the end | 17,416 / 20,166 / 40,661 KB | 13,311 / 15,350 / 15,898 KB |
| scoot, window / workspace | 2.7 / 1.7 ms | 2.5 / 0.8 ms |
| scoot, pointer / letter | 177 / 635 us | 126 / 200 us |
| scoot, screenshot | 8.3 ms | 1.3 ms |
| scoot, most memory / size | 49,276 / 11,171 KB | 19,760 / 5,187 KB |
| scootctl, question / move | 3.3 / 3.0 ms | 0.9 / 0.9 ms |
| Bar, memory / most | 4,591 / 6,908 KB | 2,939 / 4,532 KB |
| Bar, window / workspace | 416 / 267 us | 248 / 182 us |
| Bar, size | 3,461 KB | 2,563 KB |
| Wallpaper, start | 1.8 ms | 1.8 ms |
| Wallpaper, color / picture | 1.1 / 31.5 ms | 0.7 / 21.6 ms |
| Wallpaper, memory with a picture / most | 6,770 / 17,996 KB | 2,220 / 3,672 KB |
| Launcher, first start / start | 6.8 / 3.7 ms | 4.6 / 3.0 ms |
| Launcher, memory / most | 3,891 / 6,960 KB | 3,799 / 6,676 KB |
| Launcher, key | 318 us | 309 us |
| Gallery, start with its helpers / without | 124 / 14.9 ms | 54.9 / 14.9 ms |
| Gallery, memory / most | 19,492 / 24,388 KB | 15,596 / 20,444 KB |
| Gallery, next look | 1.6 ms | 1.6 ms |
| Lock, memory / most | 16,616 / 17,012 KB | 11,856 / 15,792 KB |
| Lock, key | 663 us | 388 us |
| Notifications, memory / with cards / most | 2,424 / 3,320 / 6,078 KB | 2,162 / 2,968 / 5,072 KB |
| Notifications, center | 1.4 ms | 0.6 ms |
| Notifications, size | 2,309 KB | 2,179 KB |
| Portal, start / question | 1.2 ms / 44 us | 0.8 ms / 32 us |
| Portal, memory / most / size | 2,920 / 4,370 / 773 KB | 452 / 1,716 / 387 KB |
| New wallpaper under cards (3 rounds) | 2,386 us | 1,451 us |
| Card moves / comes or goes (3 rounds) | 1,035 / 17,305 us | 980 / 13,516 us |

At rest every one of them uses no processor time, in both languages.

## What is proven, and how

- The launcher's kept index never shows a program that was removed or changed: 320
  starts after random changes on whole programs gave the same as starts that kept
  nothing. In one run of 80 such starts Rust's own index was out of date 44 times.
- The login screen's glow comes from a table. All 8.6 billion cases of color, ink,
  step, strength and dither were compared with the pixel's own sum, by a C program
  with the same arithmetic; one of them differed and is now taken care of and tested.
- The lock and the login screen read the table of dead keys at the first key that may
  need it. `bench/passwords.txt` has 11 passwords (dead keys on three layouts, Compose,
  a table of one's own, two damaged ones, Amharic, no locale). Both programs take all.
- Pictures of the lock, the login screen, the launcher and notification cards are the
  same as Rust's, but for what is listed below.

## Pictures that differ from Rust's

- `shadow-tight` of the launcher at scale 1.5: by 10 of 255 at most. It did so before
  this work.
- After logind goes away, Blood shows the caret again at once and Rust does not.
- Not from this work: in `wear-live.sh` the toast "Look changed to" has another font,
  size and corner than Rust's, and edges of popups and of the launcher differ.

## The scripts

| Script (`bench/`) | Does |
|---|---|
| `speed.py` | Every program against Rust's, in turns: time, memory, sizes. `STARTS=1` only starts, `COLD=1` with nothing in the page cache |
| `greet-cost.sh` | The same for the login screen |
| `launch-index.sh` | The launcher's start with 2,000 programs |
| `launch-kept.py` | Changes desktop files at random between starts and compares each start with one that kept nothing |
| `notify-frost.sh`, `notify-frost-cost.sh` | Notification cards over a wallpaper that changes: pictures, and time |
| `plants speed` | Plants bugs in what was made faster; every one must make a test fail |
