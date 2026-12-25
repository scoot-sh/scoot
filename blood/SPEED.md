# Where Blood is faster than Rust, and where not

## What is there

| Script (`bench/`) | Does |
|---|---|
| `speed.py` | Every program against Rust's, in turns: time, memory, sizes. `STARTS=1` only starts, `COLD=1` with nothing in the page cache |
| `greet-cost.sh` | The same for the login screen |
| `launch-index.sh` | The launcher's start with 2,000 programs |
| `launch-kept.py` | Changes desktop files at random between starts and compares each start with one that kept nothing |
| `notify-frost.sh`, `notify-frost-cost.sh` | Notification cards over a wallpaper that changes: pictures, and time |
| `speed-plants.py` | Plants bugs in what was made faster; every one must make a test fail |

## How it was measured

On vm2 (aarch64, 12 cores, NixOS), Rust and Blood in turns in one job, one timing job
at a time on three cores kept for them. Time is processor time from the kernel's
clock of the process and its helpers; the machine has no instruction counters.
Memory is PSS with the program's own text counted whole. Rust is eb2856898, built
for release.

A row is a **win** or a **loss** when a sign test on the pairs says so (p < 0.05); else
the two are **not to be told apart**.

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

## After the fixes

| | Rust | Blood | |
|---|---|---|---|
| Launcher, 2,000 programs, both indexes kept (40 rounds; Blood built with `--opt s`) | 5,953 us | 4,866 us | least: 5,252 and 4,377 us |
| Login screen, start (40 rounds) | 17.0 ms | 12.0 ms | win, 35 of 40 |
| Login screen, first picture (40 rounds) | 25.5 ms | 20.7 ms | not to be told apart, 26 of 40 |
| Login screen, memory (9 rounds) | 9,454 KB | 5,983 KB | win, 9 of 9 |
| Login screen, memory it wrote (9 rounds) | 2,380 KB | 2,556 KB | not to be told apart, 4 of 9 |
| Login screen, most memory (9 rounds) | 17,044 KB | 15,640 KB | win, 8 of 9 |

Memory rows of the login screen were taken before the dead keys were put off.
