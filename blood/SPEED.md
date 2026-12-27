# Where Blood is faster than Rust, and where not

## In ten rows

Blood `dc197ce6b` (0.0.23) and Rust `d82fd926c`, 27 December 2026; how, and all the other rows, below.

| | Rust | Blood |
|---|---|---|
| All programs built again for release after an edit in the bar | 32.3 s | 1.2 s |
| All tests, built and run from nothing | 302 s | 90 s |
| The compositor starts | 12.8 ms | 3.53 ms |
| A letter in a terminal | 188 us | 60.0 us |
| A screenshot of 3840x2160 with text, asked for in a row (+) | 932 ms | 12 ms |
| The launcher's first picture, by the clock | 2.6 ms | 1.8 ms |
| The session is locked, by the clock | 12.2 ms | 4.0 ms |
| Memory of the compositor with a window | 21.6 MB | 12.8 MB |
| Memory of bar, wallpaper and notifications after 10 s | 8.8 MB | 4.7 MB |
| Size of all programs | 27.4 MB | 19.2 MB |

**Where Rust still wins:**

- The lock asks for the session 0.1 to 0.17 ms later: first it starts the process that asks PAM, so that no screen is ever locked
  with nothing behind it that could unlock it. Blood has the session locked and its first picture there sooner.

Closing the switcher was lost until it kept up to 512 KB of its picture for the next opening. Now it is level or better: at the
scales 1, 1.5 and 2 it takes 121, 156 and 210 us, Rust 129, 165 and 220 (sooner in 39, 31 and 37 of 60 rounds). The price is memory
at rest, 100 KB at scale 1 and 400 at 2: 1.3 to 1.7 MB in all, where Rust has 3.2.

Rows with (+) are of `f88b0faed`, built with Blood 0.0.24, and Rust in the same rounds; all others are of the two builds named above.

## How it was measured

On a virtual machine (aarch64, 12 cores, NixOS), on three cores that are kept for timings, one timing at a time; other work,
if there was any, ran on the other nine. Rust and Blood take turns, and which goes first changes each round. Rust is `d82fd926c`, built for
release; Blood is the Nix package of `dc197ce6b`, built with Blood 0.0.23. Lock, portal and login screen are byte for byte those of `501f04a7e`,
of which some rows of lock and portal are. Time is processor time by the kernel's clock of the process and its
helpers, unless a row says "by the clock". Memory is what the program holds with its own text counted whole.

A row is **won**, or marked as **lost**, when a sign test on the pairs of rounds says so (p < 0.05); else it is **level**. The
last column says in how many rounds Blood took less. Medians move with the load and the clock of the machine: compare the two
columns of a row, not one row with another. One program's start is played three ways: as the first step of its use, with its files in memory, and from the disk.

## The table

| | | Rust | Blood | Less in |
|---|---|---|---|---|
| Compositor | start, ms | 12.8 | 3.53 | 12 of 12 |
|  | memory, KB | 19,588 | 11,036 | 12 of 12 |
|  | a window that opens, ms | 1.29 | 0.73 | 12 of 12 |
|  | memory with a window, KB | 22,116 | 13,070 | 12 of 12 |
|  | a move of the pointer, us | 65.1 | 42.0 | 12 of 12 |
|  | a letter in a terminal, us | 188 | 60.0 | 12 of 12 |
|  | a workspace switch, ms | 0.88 | 0.44 | 12 of 12 |
|  | a screenshot, ms | 5.64 | 0.77 | 12 of 12 |
|  | memory in the end, KB | 42,612 | 14,370 | 12 of 12 |
|  | peak of resident memory, KB | 49,268 | 18,090 | 12 of 12 |
|  | start, ms, files in memory | 23.2 | 7.87 | 40 of 40 |
|  | start, ms, files on disk | 16.3 | 5.00 | 40 of 40 |
|  | a reload of the same settings, by the clock, ms | 0.21 | 0.22 | 19 of 40, level |
|  | a reload with another gap, by the clock, ms | 0.23 | 0.24 | 15 of 40, level |
|  | a reload with another look, by the clock, ms | 0.24 | 0.22 | 20 of 40, level |
| Bar | start, ms | 2.15 | 1.52 | 12 of 12 |
|  | memory, KB | 4,853 | 1,866 | 12 of 12 |
|  | a window that opens, us | 243 | 151 | 12 of 12 |
|  | a workspace switch, us | 185 | 120 | 12 of 12 |
|  | memory in the end, KB | 4,974 | 1,852 | 12 of 12 |
|  | peak of resident memory, KB | 6,904 | 3,396 | 12 of 12 |
|  | start, ms, files in memory | 2.11 | 1.60 | 38 of 40 |
|  | start, ms, files on disk | 3.86 | 2.50 | 36 of 40 |
|  | memory at the start, KB (*) | 4,866 | 2,614 | 12 of 12 |
|  | memory after 10 s, KB (*) | 4,517 | 2,509 | 12 of 12 |
|  | the first picture, ms by the clock (*) | 2.6 | 2.1 | 54 of 60 |
| Wallpaper | start, ms | 0.89 | 0.80 | 10 of 12 |
|  | memory, KB | 1,983 | 916 | 12 of 12 |
|  | a color, ms | 0.72 | 0.42 | 12 of 12 |
|  | a picture of 1920x1080, ms | 19.6 | 13.5 | 12 of 12 |
|  | memory with a picture, KB | 7,035 | 1,099 | 12 of 12 |
|  | memory in the end, KB | 7,035 | 1,099 | 12 of 12 |
|  | peak of resident memory, KB | 26,912 | 2,488 | 12 of 12 |
|  | start, ms, files in memory | 1.11 | 1.08 | 18 of 40, level |
|  | start, ms, files on disk | 1.52 | 1.23 | 28 of 40 |
|  | memory at the start, KB (*) | 2,069 | 1,016 | 12 of 12 |
|  | memory after 10 s, KB (*) | 2,063 | 1,009 | 12 of 12 |
|  | the first picture, ms by the clock (*) | 1.8 | 1.6 | 48 of 60 |
| scootctl | a question, ms | 1.39 | 0.33 | 12 of 12 |
|  | a question, ms by the clock | 1.55 | 0.46 | 12 of 12 |
|  | a move of the pointer, ms | 1.37 | 0.33 | 12 of 12 |
|  | a move of the pointer, ms by the clock | 1.52 | 0.45 | 12 of 12 |
| Launcher | first start, ms | 3.56 | 3.29 | 10 of 12 |
|  | start, ms | 5.44 | 6.14 | 4 of 12, level |
|  | memory, KB | 4,828 | 2,372 | 12 of 12 |
|  | a key, us | 434 | 334 | 11 of 12 |
|  | memory in the end, KB | 5,116 | 2,724 | 12 of 12 |
|  | peak of resident memory, KB | 7,610 | 4,796 | 12 of 12 |
|  | start, ms, files in memory | 4.09 | 3.38 | 35 of 40 |
|  | start, ms, files on disk | 4.91 | 3.67 | 37 of 40 |
|  | memory when it is open, KB (*) | 3,327 | 2,056 | 12 of 12 |
|  | memory after 10 s, KB (*) | 3,318 | 2,482 | 12 of 12 |
|  | the first picture, ms by the clock (*) | 2.6 | 1.8 | 54 of 60 |
| Gallery | start, ms | 91.6 | 69.7 | 11 of 12 |
|  | start without the helpers, ms | 11.6 | 9.88 | 9 of 12, level |
|  | memory, KB | 20,210 | 14,016 | 12 of 12 |
|  | a look further, ms | 2.10 | 1.49 | 11 of 12 |
|  | memory in the end, KB | 20,210 | 14,016 | 12 of 12 |
|  | peak of resident memory, KB | 25,022 | 18,324 | 12 of 12 |
|  | start, ms, files in memory | 92.4 | 69.4 | 39 of 40 |
|  | start, ms, files on disk | 88.2 | 59.9 | 40 of 40 |
| Lock | start, ms | 14.4 | 12.1 | 10 of 12 |
|  | memory, KB | 17,968 | 8,940 | 12 of 12 |
|  | a key, us | 1,132 | 622 | 12 of 12 |
|  | memory in the end, KB | 18,032 | 8,940 | 12 of 12 |
|  | peak of resident memory, KB | 18,032 | 6,248 | 12 of 12 |
|  | start, ms, files in memory | 13.5 | 10.8 | 35 of 40 |
|  | start, ms, files on disk | 11.9 | 9.48 | 37 of 40 |
| Notifications | start, ms | 1.20 | 1.18 | 9 of 12, level |
|  | memory, KB | 2,642 | 1,116 | 12 of 12 |
|  | a notification, ms | 0.71 | 0.50 | 9 of 12, level |
|  | memory with cards, KB | 3,640 | 1,428 | 12 of 12 |
|  | the center opened and closed, ms | 1.14 | 0.49 | 10 of 12 |
|  | memory in the end, KB | 3,757 | 1,564 | 12 of 12 |
|  | peak of resident memory, KB | 6,110 | 3,072 | 12 of 12 |
|  | start, ms, files in memory | 1.07 | 1.09 | 21 of 40, level |
|  | start, ms, files on disk | 1.82 | 1.44 | 32 of 40 |
|  | memory at the start, KB (*) | 2,518 | 1,334 | 12 of 12 |
|  | memory after 10 s, KB (*) | 2,462 | 1,319 | 12 of 12 |
|  | until the bus knows it, ms by the clock (*) | 1.7 | 1.4 | 51 of 60 |
| Portal | start, ms | 0.90 | 0.53 | 12 of 12 |
|  | memory, KB | 2,989 | 402 | 12 of 12 |
|  | a question, us | 17.6 | 12.8 | 12 of 12 |
|  | memory in the end, KB | 2,989 | 402 | 12 of 12 |
|  | peak of resident memory, KB | 4,368 | 1,616 | 12 of 12 |
|  | start, ms, files in memory | 0.85 | 0.49 | 37 of 40 |
|  | start, ms, files on disk | 0.87 | 0.37 | 40 of 40 |
| Switcher | fresh, KB | 2,819 | 1,250 | 40 of 40 |
|  | fresh, us | 2,133 | 1,883 | 33 of 40 |
|  | open, KB | 3,289 | 1,688 | 40 of 40 |
|  | open, us (+) | 618 | 575 | 28 of 40 |
|  | at rest, KB | 3,143 | 1,438 | 40 of 40 |
|  | at rest, us | 2,886 | 2,808 | 27 of 40 |
| Text login | waits, KB | 1,617 | 924 | 36 of 40 |
|  | waits, us | 986 | 873 | 28 of 40 |
| Launcher | until the first picture, us | 3,644 | 2,272 | 33 of 40 |
|  | the same by the clock, us | 4,970 | 3,564 | 32 of 40 |
|  | until rest, us | 3,657 | 3,137 | 28 of 40 |
|  | memory at rest, KB | 4,101 | 2,726 | 40 of 40 |
|  | the first step, us | 636 | 543 | 32 of 40 |
|  | the second, us | 353 | 258 | 35 of 40 |
|  | the second to the fifth, us | 336 | 278 | 34 of 40 |
|  | memory after, KB | 4,389 | 3,078 | 40 of 40 |
|  | step 3 to 9, us | 368 | 306 | 36 of 40 |
|  | step 10 to 16, us | 332 | 297 | 36 of 40 |
|  | step 17 to 23, us | 305 | 317 | 32 of 40 |
|  | step 24, us | 408 | 225 | 34 of 40 |
| Gallery | until the first picture, us | 9,815 | 5,267 | 38 of 40 |
|  | the same by the clock, us | 13,239 | 8,704 | 35 of 40 |
|  | until rest, us | 14,832 | 10,164 | 35 of 40 |
|  | memory at rest, KB | 18,926 | 13,878 | 40 of 40 |
|  | the first step, us | 1,685 | 1,114 | 32 of 40 |
|  | the second, us | 1,907 | 1,115 | 34 of 40 |
|  | memory after, KB | 18,674 | 13,878 | 40 of 40 |
|  | step 3, us | 2,010 | 1,086 | 34 of 40 |
|  | step 4, us | 1,893 | 1,281 | 33 of 40 |
|  | step 5, us | 1,870 | 1,097 | 32 of 40 |
|  | step 6, us | 1,842 | 1,109 | 32 of 40 |
| Notifications | until rest, us | 2,485 | 2,384 | 23 of 40, level |
|  | memory at rest, KB | 2,640 | 1,112 | 38 of 40 |
|  | the first step, us | 1,263 | 933 | 35 of 40 |
|  | the second, us | 1,688 | 931 | 37 of 40 |
|  | memory after, KB | 3,529 | 1,424 | 40 of 40 |
|  | step 3, us | 2,122 | 1,060 | 38 of 40 |
|  | step 4, us | 1,077 | 1,039 | 22 of 40, level |
|  | step 5, us | 1,025 | 919 | 24 of 40, level |
|  | step 6, us | 1,061 | 1,003 | 24 of 40, level |
| Lock | until the first picture, us | 9,306 | 8,701 | 29 of 40 |
|  | the same by the clock, us | 10,067 | 9,939 | 27 of 40 |
|  | until rest, us | 14,298 | 11,897 | 35 of 40 |
|  | memory at rest, KB | 16,604 | 6,244 | 40 of 40 |
|  | the first step, us | 1,126 | 700 | 36 of 40 |
|  | the second, us | 1,223 | 747 | 35 of 40 |
|  | memory after, KB | 16,668 | 6,244 | 40 of 40 |
|  | step 3 to 8, us | 1,389 | 731 | 37 of 40 |
|  | step 9 to 14, us | 1,323 | 715 | 37 of 40 |
|  | step 15 to 20, us | 1,386 | 729 | 36 of 40 |
| Login screen | until the first picture, us | 8,137 | 7,688 | 28 of 40 |
|  | the same by the clock, us | 8,918 | 8,297 | 27 of 40 |
|  | until rest, us | 13,089 | 9,744 | 37 of 40 |
|  | memory at rest, KB | 9,846 | 3,560 | 40 of 40 |
|  | the first step, us | 1,558 | 848 | 38 of 40 |
|  | the second, us | 1,599 | 911 | 34 of 40 |
|  | memory after, KB | 9,846 | 3,624 | 40 of 40 |
|  | step 3 to 8, us | 1,474 | 784 | 37 of 40 |
|  | step 9 to 14, us | 1,447 | 753 | 38 of 40 |
|  | step 15 to 20, us | 1,462 | 757 | 38 of 40 |
| Launcher | first picture with 2,000 programs, us | 11,601 | 10,213 | 33 of 40 |
|  | the same with no index kept, us | 29,943 | 18,922 | 40 of 40 |
| Cards over a frosted wallpaper | the pointer goes to another card, us | 718 | 580 | 14 of 24, level |
|  | a new wallpaper, us | 2,043 | 1,072 | 23 of 24 |
|  | a card comes and goes, us | 9,600 | 7,388 | 23 of 24 |
| Compositor with 8 windows | a motion of the pointer, ns | 1,806 | 498 | 30 of 30 |
|  | a commit that changes nothing, ns | 592 | 77 | 30 of 30 |
|  | a step to the next column, ns | 6,449 | 1,524 | 30 of 30 |
| Compositor with 5 connections that say nothing | an answer, us | 5.76 | 5.04 | 30 of 30 |
|  | the same by the clock, us | 46.2 | 44.9 | 30 of 30 |
|  | the slowest hundredth of answers by the clock, us | 70.7 | 69.3 | 24 of 30 |
|  | a window that draws at every frame, ms a second | 27.7 | 15.2 | 30 of 30 |
|  | a question on a new connection, us | 15.5 | 13.2 | 30 of 30 |

## The popups of the bar

`bench/bar/popup-kinds.py`, 60 rounds, each kind in a bar that has shown none yet, beside a played sound server,
logind and tray. Microseconds, Rust and then Blood; the sign test gives p < 0.001 for each.

| | The first | The second | Closed or gone | From row to row |
|---|---|---|---|---|
| Volume | 243, 180 (50 of 60) | 172, 125 (53) | 112, 76 (56) | 61, 28 (58) |
| Power | 421, 304 (56) | 212, 159 (55) | 119, 79 (56) | 71, 51 (54) |
| Tray | 309, 258 (54) | 283, 237 (53) | 96, 59 (58) | 64, 47 (55) |
| Tooltip | 342, 247 (55) | 265, 198 (53) | 67, 43 (106 of 120) | |
| Toast | 182, 177 (44) | 183, 134 (53) | 106, 65 (103 of 120) | |
| Networks (*) | 377, 216 (18 of 20) | 265, 182 (15) | 175, 99 (15) | 146, 114 (17) |
| Its tooltip (*) | 400, 262 (19) | 342, 213 (16) | 75, 43 (30 of 40) | |

(*) Of an earlier build and a busier machine, 20 rounds, with three made-up networks in the air: `KINDS=4 ROUNDS=5 bench/bar/wifi.sh`.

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
| one | 1.39 | 1.28 | 17 of 20 | win |
| three | 1.37 | 1.26 | 14 of 20 | level |
| rounded | 1.42 | 1.25 | 15 of 20 | win |
| faded | 1.27 | 1.23 | 12 of 20 | level |
| at 125 | 2.22 | 2.17 | 12 of 20 | level |
| at 150 | 2.24 | 2.04 | 16 of 20 | win |
| at 200 | 2.07 | 1.76 | 17 of 20 | win |
| stretched | 2.29 | 2.30 | 10 of 20 | level |
| turned 90 | 1.89 | 0.81 | 18 of 20 | win |
| turned 180 | 1.86 | 0.55 | 20 of 20 | win |
| turned 270 | 0.91 | 0.76 | 19 of 20 | win |
| film | 0.30 | 0.21 | 20 of 20 | win |
| film stretched | 2.16 | 0.92 | 20 of 20 | win |
| many | 0.97 | 0.97 | 14 of 20 | level |
| dragged | 0.83 | 0.62 | 20 of 20 | win |
| layers plain | 16.9 | 13.3 | 16 of 16 | win |
| layers stretched | 53.7 | 38.6 | 16 of 16 | win |
| layers turned | 56.3 | 30.6 | 16 of 16 | win |

The machine ran slower during the first eight rows than on 25 December (one window took Rust 0.62 ms then, and 1.39 now), and the pairs scatter more: the five level
rows were won then, 18 to 20 of 20.

"Stretched" is a window on a screen between two scales. In all of them the pictures of both are the same, byte for byte.

How long another program waits for an answer while those layers are drawn without end (`others-wait.py`), the mean in ms, 15 rounds in turns:

| | Rust | Blood | Less in | |
|---|---|---|---|---|
| layers plain | 7.5 | 5.0 | 15 of 15 | win |
| layers stretched | 25.7 | 16.5 | 15 of 15 | win |
| layers turned | 27.9 | 11.6 | 15 of 15 | win |

An answer goes out between two frames, so half to two thirds of the questions (plain) wait longer than 5 ms, and more with the heavier layers. Do not read this from
one run of `hostile/wire.py`: it asks 5 ms after each answer and falls into step with the frames, or out of it. Its median is
then about 1 ms or a whole frame, for the same program. A night's "360 ms, Rust 192" was that.

## Sizes

| KB | Rust | Blood | |
|---|---|---|---|
| Compositor with scootctl | 11,171 | 5,252 | win |
| Bar | 3,461 | 2,599 | win |
| Wallpaper | 2,053 | 2,020 | win |
| Launcher | 3,269 | 2,682 | win |
| Lock with its checker | 1,685 | 1,520 | win |
| Notifications | 2,309 | 2,198 | win |
| Portal | 773 | 365 | win |
| Login screen | 2,069 | 1,819 | win |

## Building and testing

Seconds by the clock, medians, both sides of `c0141e22f`, with the whole machine (12 cores) and Rust and Blood in turns
(`build-rounds.sh`). All programs are built each time. In brackets the processor time.

| After | Rust, for release | Blood, as it ships | Rust, set to build fast | Blood, `--quick` |
|---|---|---|---|---|
| no change | 0.10 (0.1) | 0.09 (0.1) | 0.084 (0.08) | 0.045 (0.06) |
| an edit in the bar | 32.3 (32) | 1.2 (1.5) | 1.03 (1.2) | 0.81 (0.9) |
| an edit in the compositor | 90.4 (90) | 1.3 (2.0) | 4.8 (6.9) | 1.1 (1.6) |
| an edit in the fade of the compositor, the bar and the wallpaper | 105 (276) | 1.7 (8.3) | 2.9 (7.9) | 1.5 (6.1) |
| an edit in what only the shell apps share | 42.1 (120) | 1.0 (4.2) | 1.4 (3.8) | 0.89 (3.2) |
| nothing kept | 131 (442) | 61.8 (354) | 56.0 (492) | 28.0 (207) |

The edits of the last two columns are twelve rounds, who begins changing by turns, with the `blood-build` that hashes the programs side by side; the
others are three (Rust for release, nothing kept) or five.

- No change, set to build fast, is a series of its own of 45 rounds, all won, in `nix develop .#blood`. cargo looks at the dates of
  files, `blood-build` reads what is in them and in the programs. It took 0.104 s: the shell's plain `sha256sum` does not use the
  processor's own instructions, so the shell now has one that does. With the plain one it takes 0.086 s, and cargo 0.084. The other four
  edits are won in 12 of 12. They are of before `blood-build` looked when each file was last changed, which adds 0.04 s to a build after an edit
  (0.60 and 0.63 s in the bar, longer in 27 of 40 rounds) and nothing where nothing changed.
- Blood as it ships beside Rust set to build fast, which is less optimized: the edit in the bar takes 1.2 s and not 1.0, from
  nothing 62 s and not 56. The other edits are quicker there too.
- Rust set to build fast is `release` with opt-level 2, 256 parts, no LTO, and all that makes an edit quick.
  `scripts/blood-build --quick` is not optimized at all: its compositor starts in 8.5 ms and not 6.0, and takes 17.3 MB and
  not 13.8. The wallpaper scales a picture in 85 ms and not 18.
- `blood-build` leaves a program alone when its files, those of what it uses, the compiler and the settings are the same.
  Before, Blood looked through all ten and linked each again. Of the 0.8 s after an edit in the bar nearly all is Blood's.

All tests built and run, three rounds, the bar's five, in brackets the processor time:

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

`bench/lock/lock-start.py`, 60 rounds in turns on three quiet cores; ms by the clock, medians. Both lockers have a pretended
checker. Blood's is its real one on a pretended PAM (`lock-check`), linked with the shipped list of functions: a process that has to be there before it locks, and its start is
in the time. Blood is `f88b0faed` (+) with `--opt s`, Rust `d82fd926c`.

| Screens | Point | Rust | Blood | Blood sooner in |
|---|---|---|---|---|
| 1 | asks for the lock | 2.08 | 2.25 | 23 of 60, level |
|  | locked | 11.1 | 2.64 | 60 of 60 |
|  | the first picture | 11.3 | 8.11 | 55 of 60 |
|  | the field is on the screen (`--ready-fd`) | 26.1 | 25.1 | 28 of 60, level |
| 2 | asks for the lock | 1.77 | 1.87 | 18 of 60, **lost** |
|  | locked | 27.6 | 10.9 | 60 of 60 |
|  | the first picture | 16.8 | 10.8 | 59 of 60 |
|  | the field is on both screens | 28.1 | 21.3 | 46 of 60 |

The lost point is 0.1 ms, and nobody sees it: what counts is when the session is locked and when the field shows. The first picture was
lost on one screen (19 of 60) until the glow behind the clock was painted in a third of the time. The field shows with a later frame of the
compositor, so it comes no sooner for that: of 200 rounds against the locker before, on one screen, it was sooner in 109, level.
Each locker is on the compositor of its own language here. In an earlier series, with both on Rust's compositor "locked" is level (30 and 29 of 60), as it
waits for the compositor; Blood's first picture is sooner there too (48 and 57 of 60). With `libpam` loaded into both of Blood's
processes, as only its checker has it when shipped, each row that is won is still won.

## A reload of the settings

Both answer when the new settings are in use, before the picture is drawn. `compositor/reload.py`, 40 rounds of 15 questions: the
three rows in the table are **level** (p 0.87, 0.15 and 1), none is won.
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

Lost are the rows at the top of this page. Level, so not proven either way: the three reloads, and the rows marked so in the table. The start of the notifier with its
files in memory and that of the wallpaper are about 1 ms in both; from the disk both are won.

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

`shots.py`, 60 over one connection, with two terminals full of text; six rounds at each size, all (+):

| | Rust, 1920x1080 | Blood | Rust, 3840x2160 | Blood |
|---|---|---|---|---|
| Until it is there, ms | 216 | 3.2 | 932 | 12 |
| The slowest of 20, ms | 235 | 5.0 | 968 | 15 |
| Work for it, ms | 21 | 3.2 | 72 | 12 |
| Memory before, KB | 27,575 | 19,657 | 75,995 | 67,337 |
| Memory at most, KB | 64,940 | 29,872 | 210,666 | 105,736 |
| Memory 2.5 s after, KB | 37,819 | 19,819 | 173,670 | 67,593 |
| The picture's size, KB | 2,128 | 377 | 8,736 | 1,343 |

Medians of three series of two rounds. Blood took less in 6 of 6. Letters have few colors, which come back a few pixels later: the
file says where, which is shorter than the color and sooner written. Before that it was 1 to 2 % larger than Rust's and took 30 ms.

Rust sends a large answer in pieces of what the socket takes, one for each frame (`RUST-BUGS.md`, S61), so most of its time is waiting. Its own `scoot msg screenshot` waits as long.

## A card without a GPU, and one with Mesa's software driver

`card/vkms-screens.py`, on a card that only the kernel pretends (`vkms`): ms of processor time a frame, and frames a second. Three rounds, medians, too few for a
sign test.

| | Rust | Blood |
|---|---|---|
| Drawn by the CPU: a window | 3.19 at 49 | 1.12 at 60 |
|  the whole screen | 3.83 at 48 | 1.50 at 60 |
|  the pointer | 1.01 at 60 | 0.32 at 60 |
| Drawn by GL: a window | 0.65 at 56 | 0.37 at 60 |
|  the whole screen | 0.52 at 56 | 0.35 at 60 |
|  the pointer | 0.38 at 60 | 0.32 at 60 |

## The start of bar, notifier, wallpaper and launcher

The rows with (*) are of the same two builds as the table: 12 rounds for memory, 60 for the first picture.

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
