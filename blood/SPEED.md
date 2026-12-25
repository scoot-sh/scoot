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
| Launcher: at rest / at the end | 3,953 / 4,242 | 1,673 / 2,055 |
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

`bench/app-cost.py launcher`, processor time, 200 programs. A start is from exec to the first picture that is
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

Keys were behind because each row was written to the shared picture with a call. The table is of the rule
"mapped from a buffer's third picture", which left the second to the fifth key behind. The next two sections
have what is shipped now.

Two tests of the start disagreed because one made its desktop files just before. Blood does not keep what
it read of files younger than a moment, so it read all 200 again, and with the keymap in the sum the two were
not to be told apart (19 of 45). With files 3 s old it wins in a new session too.

## When a surface's memory is mapped, 2026-12-25

`bench/app-cost.py`, processor time in us, 40 to 48 rounds, Rust and Blood in turns. "Third" maps a buffer at
its third picture, "first" at its first, "kind" at its first unless the surface is drawn once. "Kind" is
shipped. The launcher and the gallery have nothing that is drawn once, so for them it does what "first" does;
it was not timed by itself there. In brackets: in how many rounds it was less than Rust.

| | Rust | Third | First | Kind |
|---|---|---|---|---|
| Launcher, start | 2,464 | 1,523 (46 of 48) | 1,731 (44) | |
| Its first key | 362 | 332 (34) | 352 (30, not to be told apart) | |
| The second to the fifth | 247 | 277 (13, **loss**) | 194 (37) | |
| Those after | 254 | 209 (43) | 209 (36) | |
| Its memory at rest | 3,905 KB | 2,745 KB (48) | 3,033 KB (48) | |
| Lock, first picture | 8,057 | 6,041 (39 of 44) | 6,691 (36) | 6,185 (41) |
| Its memory at rest | 16,598 KB | 6,084 KB (44) | 6,656 KB (44) | 6,660 KB (44) |
| Login, first picture | 8,367 | 6,381 (42 of 44) | 6,973 (35) | 6,640 (40) |
| Gallery, first picture | 8,070 | 4,361 (34 of 40) | 4,886 (34) | |
| Its first step | 1,156 | 1,024 (24, not to be told apart) | 742 (36) | |
| Notifications, the first card | 580 | 828 (3 of 40, **loss**) | 791 (5, **loss**) | 849 (3, **loss**) |
| The second card | 782 | 460 (39) | 487 (37) | 488 (35) |
| Those after | 632 | 531 (27) | 592 (29) | 532 (29) |

The bar draws into memory of its own: its program is the same, byte for byte, under all three.

## The first card and the first key, 2026-12-25

The same tool on the quiet cores, about 80 rounds, Rust and Blood in turns.

| Notifications | Rust | Blood | |
|---|---|---|---|
| The first card | 585 us | 416 us | win, 72 of 81 |
| The second | 721 us | 433 us | win, 75 of 81 |
| The third | 889 us | 508 us | win, 79 of 81 |
| The fourth to the sixth, each | 460 to 467 us | 457 to 481 us | not to be told apart, 33 to 36 of 81 |
| The start, until rest | 1,122 us | 895 us | win, 67 of 81 |
| Memory at rest | 2,436 KB | 1,167 KB | win, 81 of 81 |
| Memory after the cards | 3,289 KB | 1,551 KB | win, 81 of 81 |

| Launcher | Rust | Blood | |
|---|---|---|---|
| The first key | 340 us | 272 us | win, 69 of 80 |
| The second to the fifth | 198 us | 153 us | win, 70 of 80 |
| The start | 2,162 us | 1,347 us | win, 78 of 80 |
| Until rest | 2,184 us | 1,944 us | win, 64 of 80 |
| Memory at rest | 3,690 KB | 2,472 KB | win, 80 of 80 |

The first card was a loss (849 us against 580) because Blood opened the font for it a second time and copied
every outline. Between the call and the picture it read 617 KB and took 192 page faults; Rust reads 2 KB and
takes 78. Now the font opened at the start stays open, with its outlines left in the file, and only the letters
that are drawn are fetched: 3 KB and 47 faults. A font that would hold more than 256 KB is let go, as before,
so its first card reads it again. After a rest the heap is about 70 KB larger than when every font was let go.

A key's first picture needs a second buffer, for the compositor still shows the first. A new buffer that is
drawn whole is now asked for with one `madvise`, not page by page.

Both programs have a new list in `order/`: with the old one the notifier took 500 KB more at rest. Not timed:
the first card in a font too large to stay open.

## The keys on the lock and the login screen, and the later cards, 2026-12-25

The same way, 80 rounds.

| | Rust | Blood | |
|---|---|---|---|
| Lock, the first key | 1,190 us | 716 us | win, 75 of 80 |
| Lock, the second | 944 us | 581 us | win, 68 of 80 |
| Lock, those after | 980 us | 590 us | win, 80 of 80 |
| Lock, memory at rest | 14,572 KB | 6,652 KB | win, 80 of 80 |
| Login, the first key | 1,159 us | 735 us | win, 69 of 80 |
| Login, the second | 1,030 us | 625 us | win, 67 of 80 |
| Login, those after | 1,030 us | 606 us | win, 80 of 80 |
| Login, memory at rest | 8,729 KB | 4,500 KB | win, 80 of 80 |

A key cost no fault, no read and no allocation, but 44% of its time went into working out the lit ground under
the field again. Now that ground is kept from the first key on: about 200 KB more, and nothing of what is
typed is in it. What the lock wipes is as before.

Each still picture of the cards went into a new file of 574 KB, and a sixth of the time was the kernel finding
pages for it. Now the file that the compositor gave back is drawn in again. So one more file of that size is
kept for a second after each; it is not mapped, and the memory numbers here do not count it. It goes with the
layers kept from the last motion, so the daemon wakes once, as before. The wash of a card is copied from the
row above where the ground is the same. What is left is mostly the copy of the picture into its file (22%), which Rust does not
make: it draws in the file itself.

Timed again on the merged code, the fourth to the sixth card together: 1,943 us against 1,678 and 1,879 against
1,643, less in 29 of 32.

Tried in the bar as well, asking for a popup's or the bar's own whole buffer at once: no row gained, so it is
not there.

## The popups of the bar, 2026-12-25

`bench/popup-kinds.py`, 20 rounds, each kind in a bar that has shown none yet, beside a played sound server,
logind and tray. Microseconds, Rust and then Blood; "win" where the sign test gives p < 0.05.

| | The first | The second | Closed or gone | From row to row |
|---|---|---|---|---|
| Volume | 252, 188 (15 of 20, win) | 200, 162 (15, win) | 150, 114 (14) | 79, 34 (20, win) |
| Power | 467, 336 (18, win) | 208, 169 (13) | 171, 113 (16, win) | 93, 62 (20, win) |
| Tray | 361, 297 (13) | 339, 272 (12) | 121, 68 (18, win) | 82, 61 (17, win) |
| Tooltip | 332, 225 (18, win) | 295, 212 (15, win) | 74, 44 (35 of 40, win) | |
| Toast | 214, 214 (10) | 184, 155 (16, win) | 96, 48 (37 of 40, win) | |
| Networks | 377, 216 (18, win) | 265, 182 (15, win) | 175, 99 (15, win) | 146, 114 (17, win) |
| Its tooltip | 400, 262 (19, win) | 342, 213 (16, win) | 75, 43 (30 of 40, win) | |

The last two rows are of another run, with three made-up networks in the air: `KINDS=4 ROUNDS=5 bench/wifi.sh`.

Where there is no system bus, three runs of 16 rounds: the first popup 254 and 287, 230 and 224, 309 and 229 (less in
30 of 48: not proven); the same again 171 and 146, 173 and 145, 201 and 166 (39 of 48, win).

The bar's first popup was a loss, 510 us against 389 with 48 page faults against 24. It has 4 now:

- The list in `order/` was traced without any popup, so the code of the first lay in 12 places of 64 KB. The bar
  held 2,650 KB after it, and now 1,850 (Rust: 4,900).
- A popup is painted in the bar's own strip, 16 KB at a time and not 48.
- It is written to its file, which is not mapped: what is drawn once or twice does not pay for 22 faults.
- Letters are laid by rows, and two channels of a pixel are mixed at once.
- What a popup shows was read twice when it was the first thing to happen to the bar.
- Its pool goes with its buffer. Ended at once, the pool made the compositor answer, and the bar woke for that alone.
- The bar's first picture is written to both of its buffers. The second was made and painted when a popup closed.

## Still open

Not to be told apart: the bar's first toast (214 us both); its first popup where there is no system bus; the tray's
menu, the second opening of the power menu and the closing of the volume, all lower but not proven; opening the
switcher (5 of 9). The
notifications start sooner than Rust's, and each of the eight packaged programs is smaller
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
| `popup-kinds.py` | Each kind of the bar's popups, its tooltip and its toast: first, second, closed, from row to row |
| `launch-index.sh` | The launcher's start with 2,000 programs |
| `launch-kept.py` | Changes desktop files at random between starts and compares each start with one that kept nothing |
| `notify-frost.sh`, `notify-frost-cost.sh` | Notification cards over a wallpaper that changes: pictures, and time |
| `plants speed` | Plants bugs in what was made faster; every one must make a test fail |
