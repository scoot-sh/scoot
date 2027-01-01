# Where Blood is faster than Rust, and where not

## 0.10.0 beside Rust

Both of commit `28613d150`, on GitHub's machines (run 52411360013, 2026-12-28): **304 rows won, 4 level, 2 lost.** `bench/speed/marks/0.10.0.json` has every row. The commit of the release itself comes on top of that one and changes no code.

### Lost

| | | Rust | Blood | Less in |
|---|---|---|---|---|
| Wallpaper of 12000x9000 | png-rgb-8-5-l, memory at most, MB | 322 | 335 | one number |
| Reload, ms by the clock | a look | 0.052 | 0.091 | 1 of 60 |

- **A reload with another look.** The answer goes out before the new look is drawn, but the kernel wakes the asker on the compositor's core, where it waits while Blood draws.
  Rust sleeps until its next tick first, up to 16.7 ms. So Rust answers sooner and draws the new look later. On our own machine, headless, 60 rounds, ms by the clock (`compositor/look-shown.py`), Rust and Blood of `f7fb258ca`:

  | | Rust | Blood | Less in |
  |---|---|---|---|
  | until the answer | 0.212 | 0.194 | 35 of 60, level |
  | until the new look is drawn and a client that films has it | 9.39 | 0.509 | 60 of 60 |
  | processor time for all of it | 0.449 | 0.385 | 41 of 60 |

  A run before, while the Mac was busier, had 12.4 and 1.41 for the second row (59 of 60). **Blood is sooner mostly by waiting less, not by working less**, and by about one tick at most.
  Headless is no screen: a real one shows a frame at its next refresh, for both, so there a person gains less than these figures say. That was not measured.
  The row also moves by itself: Blood against its own copy had 0.067 and 0.095 ms, less in 2 of 12.
- **The memory of one kind of picture**, an interlaced PNG of 12000x9000. Blood maps the file, and its pages count as Blood's memory, though the kernel can drop them at any time.
  Its own memory is 165 MB and Rust's 310, on our own machine and of `f7fb258ca`, where the row came out the same in 12 of 12 rounds (322 and 336 MB). Blood takes 833 ms for that picture and Rust 1,520.
  **Mended since** (`0ffce1293`): the pages are given back as they are read. On our own machine 322 MB in Rust and 169 in Blood, 1,085 and 489 ms, 60 of 60 rounds.

- **Not played on GitHub, and lost too**: how soon the launcher, the bar and a new panel are on the screen, by up to 9 ms. Mended since; [their own part](#until-something-new-is-on-the-screen) has all figures.

The rounds behind both reasons are in `bench/speed/marks/0.10.0-raw.txt`. They were played with `f7fb258ca` and the lists of functions that 0.10.0 has.
Between it and 0.10.0 one thing changed in the programs: when scoot tries the locker once more. 0.10.0 itself was not played for them.

### Level

| | | Rust | Blood | Less in |
|---|---|---|---|---|
| Bar | a second at rest, us | 0 | 0 | 1 of 2 |
| Portal | a question, us | 38.3 | 36.6 | 17 of 30 |
| Reload, ms by the clock | the same | 0.049 | 0.05 | 26 of 60 |
|  | a gap | 0.053 | 0.051 | 32 of 60 |

"Level" says that the rounds do not show which is the faster, not that both are the same.

**Not like for like, and not counted:** an edit in the bar: Rust built to try, Blood as it ships, 2.26 s and 2.60, Blood sooner in 2 of 6. Rust set to build fast is less optimized than what ships.

## Until something new is on the screen

A client films a headless output and has the next picture that looks another way (`compositor/first-shown.py`, 60 rounds on 29 December, ms by the clock, medians; each program on its own compositor).
**"Now" is `02859c7ed` in all tables of this part, except the last row, the one in a window of another desktop.** The review found two faults there: a client could hear of two frames for one refresh, and a frame that waited behind one the screen had not answered counted as shown.
They are mended since. The first mend held a client in a window of another desktop to 56 frames a second after one empty commit when the host shows more than 60, and that is mended too. After the first mend only that last row was timed, of `c1449388a`, and after the second nothing. That a picture right after an empty frame still does not wait is held by tests with a played clock, headless and on a played screen (`scoot/blank_tests.blood`).
**Three of these rows were lost** by `0787bf8c8`, and the launcher's by 0.10.0 too: this counts the wait for the compositor's frame, which the rows of 0.10.0 above do not. They are mended since.

| Until it is seen | Rust | Blood before | Blood now | Now less than Rust in |
|---|---|---|---|---|
| The launcher, from its start | 14.9 | 21.0, **lost** (13 of 60) | 2.42 | 60 of 60 |
| The bar, from its start | 14.6 | 23.4, **lost** (12) | 4.53 | 60 of 60 |
| A panel, whose picture comes 1.5 ms after its empty commit | 10.5 | 14.0, **lost** (13) | 0.71 | 60 of 60 |
| The same, 60 ms after | 13.3 | 0.77 (60) | 0.76 | 60 of 60 |
| A notification, from the call | 12.3 | 4.01, level (33) | 3.06 | 60 of 60 |

- **Why it was lost.** Every new panel asks for its size with an empty commit. The compositor drew a frame for that one, which showed nothing, and then rested until the next: so the picture, 1 or 2 ms later, waited for it, up to 25 ms.
  Now a frame that shows nothing new keeps no other waiting. Four more may follow it before the next beat, and then they wait as before.
  A client hears of a frame once for each refresh and no more, whatever the frames had. Played, 60 Hz, one client drawing each frame it hears of and one that commits nothing new: both hear 60 a second. Before, the first had 30.
- **On a screen** of 60 Hz, which only the kernel pretends (`vkms`, `card/vkms-screens.py RUST BLOOD first`, 20 rounds of 10 panels), until a panel whose picture comes 1.5 ms after its empty commit is on it:

  | | | Rust | Blood before | Blood now | Now less than Rust, than before in |
  |---|---|---|---|---|---|
  | The processor draws | 1.5 ms after | 15.4 | 25.8 | 8.90, 8.46 | 20 of 20, 20 of 20 |
  | | 60 ms after | 18.3 | 11.4 | 11.2, 10.8 | 20 of 20, 15 of 20 |
  | The GPU draws (Mesa's software driver) | 1.5 ms after | 15.3 | 26.6 | 10.3, 10.3 | 20 of 20, 20 of 20 |
  | | 60 ms after | 18.3 | 12.0 | 12.1, 11.3 | 20 of 20, 10 of 20 |

  "Blood now" has two figures as it was played against each of the others. The one before, against itself, had 11.4 and 8.37 ms for the second row (17 of 20): that row says nothing of the mend.
- **What it costs elsewhere: nothing that shows.** Processor time of the compositor, ms for each second (`compositor/blank-cost.py`, 60 rounds):

  | | Rust | Blood before | Blood now | Now less than before in |
  |---|---|---|---|---|
  | Nobody says anything | 0 | 0 | 0 | no round differs |
  | A panel draws for each frame | 20.2 | 8.47 | 8.11 | 45 of 60 |
  | A panel commits nothing new for each frame | 14.9 | 3.57 | 3.58 | 27 of 60, level |
  | 2,000 empty commits a second, each with another margin | 16.2 | 2.78 | 2.74 | 25 of 60, level |

  The last row in a window of another desktop (`HOST=SCOOT`), of `c1449388a`, the first form of the mended code, 20 rounds twice: 6.49 and 5.94 before, 7.01 and 6.07 now, less than before in 6 and 9 of 20: level. Rust was not measured there.
- **A limit that is left.** In a window of a desktop that shows 144 frames a second, a client that needs 17 to 20 ms for a picture, beside one that commits only empty frames: 28 to 30 pictures a second. Alone it has 36 to 47, and beside the other it had 24 to 26 before the change (live runs by the reviewer: the pair twice for each picture time, the client alone once).
  An empty frame that is told while the client draws holds back the news of its picture, by up to 16.7 ms.
- **A run before it**, of `28613d150` with a first form of the script: the launcher 12.7 and 21.4 (8 of 60), the panel after 1.5 ms 7.08 and 14.3, after 60 ms 0.14 and 0.88 (40 rounds).
  That form took any new picture for the end. Rust hands out the same picture once more for an empty commit, so its figures there are too low, and the 0.14 is not one of the panel at all.
- **The rows of the launcher's start that were made with screenshots decide nothing** (below, "start"). Two commands for each look take about 2 ms, more than the launcher needs, and a screenshot is drawn for who asks, whatever the screen waits for.
  The same two launchers took 4.75 and 5.88 ms by them on Blood's compositor (Blood less in 6 of 60) and 18.1 and 9.61 on Rust's (20 rounds). They stay on this page as they were.
- Rust's programs are of `28613d150`, Blood's launcher, bar and notifier too; its compositor before is `0787bf8c8`. Headless is no screen: a real one shows a frame at its next refresh. No real one was measured.

## Marks to beat

What 0.10.0 takes where a person feels it, on GitHub's machines:

| | Blood 0.10.0 | From a tenth to nine tenths of the rounds | Rust |
|---|---|---|---|
| The compositor gives its first answer | 6.14 ms | 5.87 to 6.41 | 23.3 |
| The bar's first picture | 2.87 ms | 2.74 to 3.09 | 3.92 |
| The login screen's first picture | 10.1 ms | 9.89 to 10.4 | 17.4 |
| The launcher's first picture | 2.46 ms | 2.32 to 2.63 | 3.71 |
| The same with 2,000 programs | 8.47 ms | not kept | 10.2 |
| A key in the launcher | 235 us | 214 to 252 | 440 |
| A letter in a terminal | 124 us | 112 to 136 | 542 |
| A workspace switch | 0.554 ms | 0.535 to 0.578 | 1.71 |
| A frame with three windows | 0.443 ms | 0.404 to 0.461 | 0.789 |
| The heaviest frame, stretched layers | 86.5 ms | 86.4 to 86.6 | 159 |
| A notification | 0.802 ms | 0.771 to 0.853 | 1.20 |
| A screenshot of 3840x2160, asked for in a row | 21.1 ms | 20.7 to 21.2 | 91.0 |
| A JPEG of 3840x2160 as the wallpaper | 82.5 ms | not kept | 112 |
| Memory of the compositor with a window | 12,910 KB | 12,570 to 14,270 | 23,090 |
| Building after an edit in the bar, to try it | 1.46 s | 1.44 to 1.71 | 2.26 |
| All tests, after an edit in the bar | 51.0 s | 50.5 to 51.4 | 747 |

"Not kept": the script told only the median of these rows, and the run's files have no more. The scripts keep every round now, so the next mark has them.

Not on GitHub: a new look is drawn after 0.51 ms, headless (a tenth to nine tenths: 0.45 to 1.29), and the session is locked after 1.98 ms (27 December, below).

**A figure from another day's machine proves nothing.** GitHub's runners are not all alike: this run had processors of 2 kinds (`0xd49` for bar, build-again, build-apps, build-bar, build-compositor, build-shared, first, frames-1, frames-2, launcher, login, programs, screen, starts, suite-again, suite-bar, suite-nothing-1, suite-nothing-2, suite-shared; `0xd84` for build-nothing, large, pictures, starts-3, use).
So the workflow `blood-speed.yml` plays a newer Blood against the program of a mark, by turns on one machine. A row that is slower by more than 2 % is played once more, and is lost, and the run red,
when the pairs of both times together say so. What is slower by 2 % or less is told under a heading of its own. The figures of the mark stand beside that to read, and decide nothing.

**0.10.0 stays an opponent.** 1.9 % slower with each release would never be red against the release before. So a later version gets a mark only from a run against 0.10.0, where small steps add up.

### Where there is most to gain

- **What is lost or level**: the two rows above; the portal's question; a reload, whose answer could do with one opening of each of its three files where there are two (6 system calls fewer).
- **What is won by less than 10 %:**

| | | Rust | Blood | Less by |
|---|---|---|---|---|
| Wallpaper | a picture of 1920x1080, ms | 31.9 | 30.3 | 4.8 % |
| Size, KB | scootnotify | 2,309 | 2,194 | 5.0 % |
| Cards over a frosted wallpaper | the pointer goes to another card, us | 1,112 | 1,009 | 9.3 % |
| Wallpaper | start, ms | 1.38 | 1.25 | 9.6 % |
| Size, KB | scoot-look | 1,285 | 1,161 | 9.6 % |

- **What takes longest:**
  - Frames of large layers: 86.5 ms stretched, 71.3 turned and 24.1 plain, where a screen of 60 Hz has 16.7. Every other frame is under 1.5.
  - The gallery of looks: 93.7 ms until it is there, 13.7 without its helpers. So most of it is the helpers'.
  - Wallpapers: 154 ms for a lossless WebP of 3840x2160 and 1,605 for one of 12000x9000. In memory a progressive JPEG of 12000x9000 (358 MB), the interlaced PNG and a PNG with alpha (228 MB).
  - Screenshots of 3840x2160: 21.1 ms of work each, and 106,200 KB at most.
  - Building with files out of memory: 7.76 s after an edit in shared code, 2.87 with them in memory. From nothing: 98.4 s for all programs as they ship, 293 for all tests.

## All that 0.10.0 won

| | | Rust | Blood | Less in |
|---|---|---|---|---|
| Popups | volume: the first, us | 503 | 309 | 60 of 60 |
|  | volume: closed, us | 237 | 129 | 60 of 60 |
|  | volume: the second, us | 351 | 242 | 60 of 60 |
|  | volume: from row to row, us | 152 | 72.9 | 60 of 60 |
|  | power: the first, us | 777 | 562 | 60 of 60 |
|  | power: closed, us | 236 | 138 | 59 of 60 |
|  | power: the second, us | 378 | 285 | 60 of 60 |
|  | power: from row to row, us | 170 | 116 | 57 of 60 |
|  | tray: the first, us | 632 | 555 | 56 of 60 |
|  | tray: closed, us | 195 | 108 | 59 of 60 |
|  | tray: the second, us | 590 | 492 | 56 of 60 |
|  | tray: from row to row, us | 166 | 115 | 56 of 60 |
|  | tip: the first, us | 700 | 408 | 59 of 60 |
|  | tip: gone, us | 148 | 89.3 | 118 of 120 |
|  | tip: the second, us | 517 | 329 | 60 of 60 |
|  | toast: the first, us | 332 | 275 | 57 of 60 |
|  | toast: gone, us | 167 | 93.2 | 116 of 120 |
|  | toast: the second, us | 311 | 236 | 59 of 60 |
| Compositor beside 5 connections | work for an answer, us | 12.1 | 7.47 | 60 of 60 |
|  | an answer by the clock, us | 20.4 | 17.8 | 60 of 60 |
|  | the slowest hundredth, us | 24.6 | 21.3 | 60 of 60 |
|  | a window that draws, ms a second | 19.1 | 6.94 | 60 of 60 |
|  | a question on a new connection, us | 30.3 | 21.9 | 60 of 60 |
| Compositor beside 50 connections | work for an answer, us | 16.4 | 7.26 | 60 of 60 |
|  | an answer by the clock, us | 25.4 | 17.6 | 60 of 60 |
|  | the slowest hundredth, us | 29.8 | 21.2 | 60 of 60 |
|  | a window that draws, ms a second | 19.6 | 6.97 | 60 of 60 |
|  | a question on a new connection, us | 35.9 | 21.4 | 60 of 60 |
| Another program waits, mean ms | layers_plain | 15.9 | 9.8 | 15 of 15 |
|  | layers_stretched | 119 | 51.4 | 15 of 15 |
|  | layers_turned | 109 | 37.7 | 15 of 15 |
| Build, s: built to try | nothing changed | 0.171 | 0.122 | 6 of 6 |
| Build, s: all programs as they ship | nothing changed | 0.173 | 0.117 | 6 of 6 |
| Build, s: built to try | after an edit in what the apps share | 3.12 | 1.70 | 6 of 6 |
|  | after an edit in what the apps share, files out of memory | 5.38 | 4.74 | 6 of 6 |
| Build, s: all programs as they ship | after an edit in what the apps share | 115 | 2.65 | 6 of 6 |
| Build, s: built to try | after an edit in the bar | 2.26 | 1.46 | 6 of 6 |
|  | after an edit in the bar, files out of memory | 4.39 | 2.69 | 6 of 6 |
| Build, s: all programs as they ship | after an edit in the bar | 77.5 | 2.60 | 6 of 6 |
| Build, s: the bar's tests, built and run | after an edit in the bar | 28.9 | 3.4 | 6 of 6 |
| Build, s: built to try | after an edit in the compositor | 10.8 | 1.78 | 6 of 6 |
|  | after an edit in the compositor, files out of memory | 14.5 | 3.51 | 6 of 6 |
| Build, s: all programs as they ship | after an edit in the compositor | 214 | 2.26 | 6 of 6 |
| Build, s: built to try | nothing kept | 130 | 38.5 | 6 of 6 |
| Build, s: all programs as they ship | nothing kept | 198 | 98.4 | 6 of 6 |
| Build, s: built to try | after an edit in shared code | 5.32 | 2.87 | 6 of 6 |
|  | after an edit in shared code, files out of memory | 9.90 | 7.76 | 6 of 6 |
| Build, s: all programs as they ship | after an edit in shared code | 217 | 3.77 | 6 of 6 |
| From the start, by the clock | scoot: the first answer, ms by the clock | 23.3 | 6.14 | 60 of 60 |
|  | scootbar: the first picture, ms by the clock | 3.92 | 2.87 | 60 of 60 |
|  | scootbg: the first picture, ms by the clock | 2.21 | 1.80 | 60 of 60 |
|  | scootlaunch: the first picture, ms by the clock | 3.71 | 2.46 | 60 of 60 |
|  | scootnotify: the bus knows it, ms by the clock | 2.11 | 1.81 | 57 of 60 |
| Wallpaper | start, ms | 1.38 | 1.25 | 57 of 60 |
|  | memory, KB | 2,166 | 864 | 60 of 60 |
|  | a color, ms | 1.20 | 0.707 | 60 of 60 |
|  | a picture of 1920x1080, ms | 31.9 | 30.3 | 60 of 60 |
|  | memory with a picture, KB | 7,368 | 1,062 | 60 of 60 |
|  | memory in the end, KB | 7,368 | 1,062 | 60 of 60 |
|  | peak of resident memory, KB | 26,930 | 2,288 | 60 of 60 |
| Notifications | start, ms | 2.31 | 2.02 | 60 of 60 |
|  | memory, KB | 2,591 | 1,185 | 60 of 60 |
|  | a notification, ms | 1.20 | 0.802 | 60 of 60 |
|  | memory with cards, KB | 4,284 | 2,225 | 60 of 60 |
|  | the center opened and closed, ms | 1.83 | 0.738 | 60 of 60 |
|  | memory in the end, KB | 4,400 | 2,293 | 60 of 60 |
|  | peak of resident memory, KB | 7,488 | 3,576 | 60 of 60 |
| A frame, ms | one | 0.727 | 0.394 | 40 of 40 |
|  | three | 0.789 | 0.443 | 40 of 40 |
|  | rounded | 0.777 | 0.429 | 40 of 40 |
|  | faded | 0.78 | 0.430 | 40 of 40 |
|  | at 125 | 1.56 | 1.06 | 40 of 40 |
|  | at 150 | 1.55 | 1.06 | 40 of 40 |
|  | at 200 | 1.51 | 0.818 | 40 of 40 |
|  | stretched | 1.6 | 1.08 | 40 of 40 |
|  | turned 90 | 1.53 | 1.03 | 40 of 40 |
|  | turned 180 | 3.6 | 0.718 | 40 of 40 |
|  | turned 270 | 1.52 | 1.02 | 40 of 40 |
|  | film | 0.415 | 0.227 | 40 of 40 |
|  | film stretched | 3.43 | 1.46 | 40 of 40 |
|  | many | 0.818 | 0.449 | 40 of 40 |
|  | dragged | 0.743 | 0.589 | 40 of 40 |
|  | layers plain | 40.0 | 24.1 | 40 of 40 |
|  | layers stretched | 159 | 86.5 | 40 of 40 |
|  | layers turned | 147 | 71.3 | 40 of 40 |
|  | one on paper | 0.805 | 0.651 | 40 of 40 |
|  | three on paper | 0.862 | 0.67 | 40 of 40 |
| Wallpaper of 12000x9000 | png-rgb-8-5-l, ms | 1,520 | 833 | 12 of 12 |
|  | png-rgb-8-5-p, ms | 1,362 | 748 | 12 of 12 |
|  | png-rgb-8-5-p, memory at most, MB | 322 | 177 | one number |
|  | png-rgba-8-5-p, ms | 1,837 | 1,000 | 12 of 12 |
|  | png-rgba-8-5-p, memory at most, MB | 425 | 228 | one number |
|  | png-g-8-5-p, ms | 888 | 324 | 12 of 12 |
|  | png-g-8-5-p, memory at most, MB | 322 | 58 | one number |
|  | png-pal-8-5-p, ms | 659 | 370 | 12 of 12 |
|  | png-pal-8-5-p, memory at most, MB | 322 | 49 | one number |
|  | jpeg-420, ms | 914 | 657 | 12 of 12 |
|  | jpeg-420, memory at most, MB | 323 | 30 | one number |
|  | jpeg-444, ms | 1,120 | 786 | 12 of 12 |
|  | jpeg-444, memory at most, MB | 322 | 36 | one number |
|  | jpeg-gray, ms | 736 | 304 | 12 of 12 |
|  | jpeg-gray, memory at most, MB | 322 | 19 | one number |
|  | jpeg-420-prog, ms | 1,383 | 983 | 12 of 12 |
|  | jpeg-420-prog, memory at most, MB | 632 | 358 | one number |
|  | webp-lossy, ms | 1,804 | 1,111 | 12 of 12 |
|  | webp-lossy, memory at most, MB | 476 | 16 | one number |
|  | webp-lossless, ms | 2,837 | 1,605 | 12 of 12 |
|  | webp-lossless, memory at most, MB | 735 | 169 | one number |
| Launcher | first start, ms | 5.61 | 4.42 | 60 of 60 |
|  | start, ms | 4.39 | 3.79 | 60 of 60 |
|  | memory, KB | 5,567 | 2,979 | 60 of 60 |
|  | a key, us | 440 | 235 | 60 of 60 |
|  | memory in the end, KB | 5,855 | 3,267 | 60 of 60 |
|  | peak of resident memory, KB | 8,182 | 5,170 | 60 of 60 |
|  | first start, ms, programs installed before | 5.89 | 4.70 | 60 of 60 |
|  | start, ms, programs installed before | 4.42 | 3.79 | 60 of 60 |
|  | memory, KB, programs installed before | 6,444 | 2,978 | 60 of 60 |
|  | a key, us, programs installed before | 443 | 237 | 60 of 60 |
|  | memory in the end, KB, programs installed before | 6,732 | 3,266 | 60 of 60 |
|  | peak of resident memory, KB, programs installed before | 9,056 | 5,172 | 60 of 60 |
| Launcher with 2,000 programs | until its first picture, us | 10,250 | 8,466 | 60 of 60 |
|  | until its first picture, us, no index kept | 30,550 | 16,250 | 60 of 60 |
| Text login | waits, KB | 1,775 | 833 | 57 of 60 |
|  | waits, us | 1,065 | 931 | 57 of 60 |
| Login screen | until the first picture, us | 16,180 | 8,989 | 60 of 60 |
|  | the same by the clock, us | 17,420 | 10,130 | 60 of 60 |
|  | until rest, us | 23,980 | 14,480 | 60 of 60 |
|  | memory at rest, KB | 10,480 | 4,191 | 60 of 60 |
|  | the first step, us | 1,063 | 898 | 59 of 60 |
|  | the second, us | 1,127 | 506 | 60 of 60 |
|  | memory after, KB | 10,480 | 4,255 | 60 of 60 |
|  | step 3 to 8, us | 911 | 476 | 60 of 60 |
|  | step 9 to 14, us | 910 | 452 | 60 of 60 |
|  | step 15 to 20, us | 899 | 468 | 60 of 60 |
| Compositor at rest | 1 windows, ns a commit | 1,699 | 154 | 30 of 30 |
|  | 1 windows, ns a commit with the same input | 2,145 | 188 | 30 of 30 |
|  | 1 windows, ns a commit with other input | 2,142 | 192 | 30 of 30 |
|  | 1 windows, ns a motion | 5,537 | 919 | 30 of 30 |
|  | 1 windows, ns a step to a column | 3,300 | 1,396 | 30 of 30 |
|  | 8 windows, ns a commit | 1,723 | 161 | 30 of 30 |
|  | 8 windows, ns a commit with the same input | 2,150 | 189 | 30 of 30 |
|  | 8 windows, ns a commit with other input | 2,148 | 199 | 30 of 30 |
|  | 8 windows, ns a motion | 4,363 | 920 | 30 of 30 |
|  | 8 windows, ns a step to a column | 10,270 | 2,936 | 30 of 30 |
| Wallpaper of 1920x1080 | png-rgb-8-5-l, ms | 36.6 | 26.3 | 12 of 12 |
|  | png-rgb-8-5-l, memory at most, MB | 26 | 11 | one number |
|  | png-rgb-8-5-p, ms | 35.4 | 24.2 | 12 of 12 |
|  | png-rgb-8-5-p, memory at most, MB | 26 | 8 | one number |
|  | png-rgba-8-5-p, ms | 45.1 | 28.4 | 12 of 12 |
|  | png-rgba-8-5-p, memory at most, MB | 28 | 10 | one number |
|  | png-g-8-5-p, ms | 24.9 | 16.5 | 12 of 12 |
|  | png-g-8-5-p, memory at most, MB | 26 | 6 | one number |
|  | png-pal-8-5-p, ms | 20.5 | 15.4 | 12 of 12 |
|  | png-pal-8-5-p, memory at most, MB | 26 | 6 | one number |
|  | jpeg-420, ms | 27 | 21 | 11 of 12 |
|  | jpeg-420, memory at most, MB | 26 | 6 | one number |
|  | jpeg-444, ms | 32.3 | 25.2 | 12 of 12 |
|  | jpeg-444, memory at most, MB | 26 | 6 | one number |
|  | jpeg-gray, ms | 22.7 | 16.5 | 12 of 12 |
|  | jpeg-gray, memory at most, MB | 26 | 6 | one number |
|  | jpeg-420-prog, ms | 38.7 | 30.6 | 12 of 12 |
|  | jpeg-420-prog, memory at most, MB | 26 | 12 | one number |
|  | webp-lossy, ms | 51.4 | 37 | 12 of 12 |
|  | webp-lossy, memory at most, MB | 26 | 6 | one number |
|  | webp-lossless, ms | 63.1 | 39.2 | 12 of 12 |
|  | webp-lossless, memory at most, MB | 26 | 16 | one number |
|  | gif, ms | 50.4 | 16.6 | 12 of 12 |
|  | gif, memory at most, MB | 36 | 7 | one number |
| Wallpaper of 3840x2160 | png-rgb-8-5-l, ms | 157 | 97.4 | 12 of 12 |
|  | png-rgb-8-5-l, memory at most, MB | 42 | 33 | one number |
|  | png-rgb-8-5-p, ms | 148 | 86.9 | 12 of 12 |
|  | png-rgb-8-5-p, memory at most, MB | 42 | 19 | one number |
|  | png-rgba-8-5-p, ms | 184 | 108 | 12 of 12 |
|  | png-rgba-8-5-p, memory at most, MB | 50 | 23 | one number |
|  | png-g-8-5-p, ms | 108 | 45.7 | 12 of 12 |
|  | png-g-8-5-p, memory at most, MB | 42 | 10 | one number |
|  | png-pal-8-5-p, ms | 88.8 | 56.5 | 12 of 12 |
|  | png-pal-8-5-p, memory at most, MB | 42 | 10 | one number |
|  | jpeg-420, ms | 112 | 82.5 | 12 of 12 |
|  | jpeg-420, memory at most, MB | 43 | 9 | one number |
|  | jpeg-444, ms | 133 | 95.4 | 12 of 12 |
|  | jpeg-444, memory at most, MB | 43 | 10 | one number |
|  | jpeg-gray, ms | 97.3 | 44.6 | 12 of 12 |
|  | jpeg-gray, memory at most, MB | 43 | 7 | one number |
|  | jpeg-420-prog, ms | 158 | 117 | 12 of 12 |
|  | jpeg-420-prog, memory at most, MB | 60 | 34 | one number |
|  | webp-lossy, ms | 202 | 134 | 12 of 12 |
|  | webp-lossy, memory at most, MB | 48 | 7 | one number |
|  | webp-lossless, ms | 265 | 154 | 12 of 12 |
|  | webp-lossless, memory at most, MB | 68 | 31 | one number |
|  | gif, ms | 207 | 57.7 | 12 of 12 |
|  | gif, memory at most, MB | 108 | 18 | one number |
| Compositor | start, ms | 25.0 | 6.28 | 30 of 30 |
|  | memory, KB | 20,650 | 10,950 | 30 of 30 |
|  | a window that opens, ms | 2.57 | 1.29 | 30 of 30 |
|  | memory with a window, KB | 23,090 | 12,910 | 30 of 30 |
|  | a move of the pointer, us | 99.8 | 60.0 | 30 of 30 |
|  | a letter in a terminal, us | 542 | 124 | 30 of 30 |
|  | a workspace switch, ms | 1.71 | 0.554 | 30 of 30 |
|  | a screenshot, ms | 5.96 | 1.30 | 30 of 30 |
|  | memory in the end, KB | 43,580 | 14,350 | 30 of 30 |
|  | peak of resident memory, KB | 49,920 | 17,940 | 30 of 30 |
| scootctl | a question, ms | 3.61 | 0.938 | 30 of 30 |
|  | a question, ms by the clock | 3.87 | 1.15 | 30 of 30 |
|  | a move of the pointer, ms | 3.59 | 0.950 | 30 of 30 |
|  | a move of the pointer, ms by the clock | 3.83 | 1.17 | 30 of 30 |
| Bar | start, ms | 4.36 | 2.94 | 30 of 30 |
|  | memory, KB | 5,508 | 2,482 | 30 of 30 |
|  | a window that opens, us | 423 | 269 | 30 of 30 |
|  | a workspace switch, us | 287 | 149 | 30 of 30 |
|  | memory in the end, KB | 5,584 | 2,430 | 30 of 30 |
|  | peak of resident memory, KB | 7,428 | 3,876 | 30 of 30 |
| Portal | start, ms | 1.25 | 0.812 | 30 of 30 |
|  | memory, KB | 3,105 | 543 | 30 of 30 |
|  | memory in the end, KB | 3,105 | 545 | 30 of 30 |
|  | peak of resident memory, KB | 4,364 | 1,644 | 30 of 30 |
| Gallery | start, ms | 162 | 93.7 | 30 of 30 |
|  | start without the helpers, ms | 21.5 | 13.7 | 30 of 30 |
|  | memory, KB | 21,720 | 14,620 | 30 of 30 |
|  | a look further, ms | 1.62 | 0.849 | 30 of 30 |
|  | memory in the end, KB | 21,720 | 14,620 | 30 of 30 |
|  | peak of resident memory, KB | 26,270 | 18,740 | 30 of 30 |
| Size, KB | scoot | 11,280 | 5,188 | one number |
|  | scootbar | 3,461 | 2,507 | one number |
|  | scootbg | 2,053 | 1,678 | one number |
|  | scootlaunch | 3,333 | 2,726 | one number |
|  | scootlock | 1,685 | 1,463 | one number |
|  | scootnotify | 2,309 | 2,194 | one number |
|  | scootgreet | 2,069 | 1,771 | one number |
|  | scoot-look | 1,285 | 1,161 | one number |
|  | scoot-globalshortcuts-portal | 773 | 348 | one number |
| Cards over a frosted wallpaper | the pointer goes to another card, us | 1,112 | 1,009 | 12 of 12 |
|  | a new wallpaper, us | 4,498 | 2,350 | 12 of 12 |
|  | a card comes and goes, us | 16,250 | 8,284 | 12 of 12 |
| Screenshots in a row, 1920x1080 | ms until it is there | 50.0 | 5.26 | 12 of 12 |
|  | ms, the slowest of 20 | 66.7 | 5.37 | 12 of 12 |
|  | ms of work | 17.3 | 5.24 | 12 of 12 |
|  | KB, the picture | 2,327 | 418 | 12 of 12 |
|  | KB held before | 30,410 | 19,160 | 12 of 12 |
|  | KB held at most | 67,190 | 29,780 | 12 of 12 |
|  | KB held 2.5 s after | 40,640 | 19,760 | 12 of 12 |
| Screenshots in a row, 3840x2160 | ms until it is there | 91.0 | 21.1 | 12 of 12 |
|  | ms, the slowest of 20 | 133 | 21.3 | 12 of 12 |
|  | ms of work | 67.9 | 21.1 | 12 of 12 |
|  | KB, the picture | 9,409 | 1,425 | 12 of 12 |
|  | KB held before | 77,120 | 67,540 | 12 of 12 |
|  | KB held at most | 214,100 | 106,200 | 12 of 12 |
|  | KB held 2.5 s after | 177,700 | 67,860 | 12 of 12 |
| Compositor | start, ms, files in memory | 23.4 | 4.77 | 30 of 30 |
|  | start, ms, files on disk | 24.1 | 4.96 | 30 of 30 |
| Bar | start, ms, files in memory | 3.05 | 1.99 | 30 of 30 |
|  | start, ms, files on disk | 3.37 | 2.21 | 29 of 30 |
| Portal | start, ms, files in memory | 0.851 | 0.543 | 30 of 30 |
|  | start, ms, files on disk | 0.971 | 0.620 | 30 of 30 |
| Gallery | start, ms, files in memory | 127 | 80.0 | 30 of 30 |
|  | start, ms, files on disk | 127 | 80.2 | 30 of 30 |
|  | until the first picture, us | 10,140 | 5,375 | 30 of 30 |
|  | the same by the clock, us | 10,870 | 6,130 | 30 of 30 |
|  | until rest, us | 14,400 | 8,789 | 30 of 30 |
|  | memory at rest, KB | 20,580 | 14,450 | 30 of 30 |
|  | the first step, us | 1,416 | 699 | 30 of 30 |
|  | the second, us | 1,423 | 686 | 30 of 30 |
|  | memory after, KB | 19,600 | 14,450 | 30 of 30 |
|  | step 3, us | 1,432 | 705 | 30 of 30 |
|  | step 4, us | 1,401 | 681 | 30 of 30 |
|  | step 5, us | 1,414 | 704 | 30 of 30 |
|  | step 6, us | 1,433 | 680 | 30 of 30 |
| Wallpaper | start, ms, files in memory | 1.21 | 1.08 | 56 of 60 |
|  | start, ms, files on disk | 1.70 | 1.42 | 58 of 60 |
| Notifications | start, ms, files in memory | 2.06 | 1.85 | 60 of 60 |
|  | start, ms, files on disk | 2.69 | 2.26 | 59 of 60 |
| Launcher | start, ms, files in memory | 5.35 | 4.13 | 60 of 60 |
|  | start, ms, files on disk | 6.09 | 4.62 | 60 of 60 |
| Build, s: all tests, built and run | nothing changed | 733 | 50.3 | 6 of 6 |
|  | after an edit in the bar | 747 | 51.0 | 6 of 6 |
|  | nothing kept | 908 | 293 | 6 of 6 |
|  | after an edit in shared code | 875 | 52.1 | 6 of 6 |
| Launcher | until the first picture, us | 3,110 | 1,910 | 60 of 60 |
|  | the same by the clock, us | 3,560 | 2,258 | 60 of 60 |
|  | until rest, us | 3,123 | 2,582 | 60 of 60 |
|  | memory at rest, KB | 6,333 | 2,907 | 60 of 60 |
|  | the first step, us | 582 | 381 | 60 of 60 |
|  | the second, us | 340 | 155 | 60 of 60 |
|  | the second to the fifth, us | 329 | 149 | 60 of 60 |
|  | memory after, KB | 6,621 | 3,195 | 60 of 60 |
|  | step 3 to 9, us | 330 | 154 | 60 of 60 |
|  | step 10 to 16, us | 322 | 145 | 60 of 60 |
|  | step 17 to 23, us | 325 | 145 | 60 of 60 |
|  | step 24, us | 347 | 168 | 60 of 60 |
| Notifications | until rest, us | 1,557 | 1,356 | 57 of 60 |
|  | memory at rest, KB | 2,545 | 1,132 | 60 of 60 |
|  | the first step, us | 1,013 | 825 | 60 of 60 |
|  | the second, us | 1,213 | 540 | 60 of 60 |
|  | memory after, KB | 4,126 | 2,172 | 60 of 60 |
|  | step 3, us | 1,584 | 599 | 60 of 60 |
|  | step 4, us | 764 | 579 | 60 of 60 |
|  | step 5, us | 759 | 533 | 60 of 60 |
|  | step 6, us | 771 | 548 | 60 of 60 |
| Switcher | fresh, KB | 3,349 | 1,748 | 60 of 60 |
|  | fresh, us | 1,322 | 1,122 | 56 of 60 |
|  | open, KB | 3,786 | 2,110 | 60 of 60 |
|  | open, us | 601 | 441 | 60 of 60 |
|  | at rest, KB | 3,640 | 1,960 | 60 of 60 |
|  | at rest, us | 2,338 | 1,214 | 60 of 60 |

## How 0.10.0 was measured

`.github/workflows/blood-speed.yml`, on GitHub's runners for arm (Ubuntu 24.04, 4 cores). **A row that is lost there or on our own machine is a lost row.**

- Both programs of a pair run in the same job, by turns. A job never has only one side.
- The programs are the packages of the flake, built once in that run. Sizes are theirs; the compositor's has `scootctl` in it.
- Won or lost is what a two-sided sign test on the pairs says (p < 0.05). "One number" is a size, or the most memory in all rounds, and is compared as it is.
- Rounds are 60, and fewer for what takes long; the last column tells. Build rows have 6, the fewest with which a row can be won.
- Before each part Blood is played against a copy of itself, with a fifth of the rounds: of 301 rows 12 came out as lost and 19 as won. 35 of the 301 are the memory of a picture in whole MB, which moves by one; of the other 266, 4 were lost and 9 won.
- The build rows are those of a desk. A runner sets the variable `CI`, and by that `scripts/blood-build` builds every program anew, whatever was edited, while Cargo builds only what changed.
  It is taken out for both sides. A trial of one round that still had it took 2.56 s in Rust and 6.54 in Blood for an edit in the bar with files out of memory. No timed step has a cache of GitHub's or kache.
- The two suites are not of the same size: their rows are how long one waits to hear that all is well. Blood runs again only what an edit reaches, and some that it always runs; nextest runs all.
- Of Rust's 11,295 tests 34 failed in the suite rows, and 35 in at least one of the runs; which one more, we did not look into. 31 need a GPU, which a runner has not, and fail within 0.1 s: that makes Rust's suite shorter, not longer.
  Three fail on our own machine too: the registry of `scoot-dbus`'s `atspi`, and two of the notifier's icons.
- For some rows their script told only the median, and so the mark has no tenths of them.

Not played there: the lock, whose shipped program may meet a stand-in for PAM only on our own machine; the bar's networks and the pretended cards, which need kernel modules;
the switcher at other scales and memory after 10 s, whose scripts are not in the repository; a real GPU, real DRM, and the rows of the Mac.

## 0.10.0 on our own machine

A virtual machine with 12 cores on a Mac that others use. Rust and Blood of `28613d150`, by turns, medians, with what GitHub's machines cannot play: the lock, the switcher at three scales, popups with networks, pretended screens, memory after 10 s.
The rows of all three runs are in `bench/speed/marks/0.10.0-own-machine.txt`, with two kinds left out and not counted here.
"A second at rest" is not listed where every round was 0 on both sides: 6 programs in the first run, 5 in the fresh rounds, 1 in the last. Memory in whole MB, of large pictures, is listed only where Blood's was not the lower one.

| | Rows | Won | Level | Lost |
|---|---|---|---|---|
| First run, 12 to 120 rounds | 328 | 287 | 40 | 1 |
| Fresh rounds, mostly 60, of what the first left open | 158 | 138 | 19 | 1 |
| The wallpaper of `0ffce1293`, a mend after 0.10.0, against the same Rust | 48 | 47 | 1 | 0 |

- **The one row lost, in both runs:** the memory of an interlaced PNG of 12000x9000, 322 MB in Rust and 335 in Blood, as on GitHub. `0ffce1293` mends it: 322 and 169 MB, and the picture is there after 1,085 and 489 ms (60 of 60).
- **What was played again was laid down before the first round:** a script with a row that was lost or won by little (p from .01 to .2), whichever side it leaned to, was played again whole. Both runs stand here.
- In the second run many rows took up to twice as long, for both sides. We did not look into why; only the pairs of one run say something.
- **A narrow row says little here.** Blood against its own copy had 2 of 19 rows as won or lost by chance.
- The programs are the packages as they ship, byte for byte, with a stand-in for `libpam`: PAM's own time is in neither side's lock.
- **None of these programs has the later change to when a panel's first picture is drawn** ([its own part](#until-something-new-is-on-the-screen)), and no row was played again after it or after the faults that its review found.
- Building was not played again: GitHub's rows above have it, all won.

**Level where it was last played.** Rust / Blood, and in how many rounds Blood took less:

| | | First run | Fresh rounds | `0ffce1293` |
|---|---|---|---|---|
| Wallpaper | start, ms, files in memory | 1.05 / 0.98, 37 of 60, **level** | 1.20 / 1.09, 43 of 60 | 1.22 / 1.16, 37 of 60, **level** |
| Launcher | start, ms | 5.09 / 5.51, 23 of 60, **level** | 5.99 / 5.94, 30 of 60, **level** |  |
| Notifications | start, ms | 1.41 / 1.41, 33 of 60, **level** | 1.31 / 1.35, 34 of 60, **level** |  |
|  | until rest, us | 1,044 / 1,014, 31 of 60, **level** | 2,343 / 2,055, 36 of 60, **level** |  |
|  | step 4, us | 478 / 452, 34 of 60, **level** | 1,009 / 971, 36 of 60, **level** |  |
|  | step 6, us | 477 / 481, 30 of 60, **level** | 951 / 1,004, 28 of 60, **level** |  |
| Lock, ms, screens 1 | asked for the lock | 2.28 / 2.25, 54 of 120, **level** |  |  |
| As shipped, scootlaunch | start by the clock, ms | 7.253 / 7.626, 5 of 12, **level** | 8.49 / 8.927, 25 of 60, **level** |  |
| As shipped, scootnotify | start by the clock, ms | 6.437 / 6.438, 5 of 12, **level** | 6.532 / 6.159, 36 of 60, **level** |  |
| Switcher, us, scale 1 | cancel | 58 / 60, 29 of 60, **level** | 102 / 87, 32 of 60, **level** |  |
|  | cancel again | 52 / 50, 31 of 60, **level** | 103 / 97, 30 of 60, **level** |  |
| Switcher, us, scale 1.5 | cancel again | 56 / 55, 30 of 60, **level** | 143 / 133, 37 of 60, **level** |  |
| Switcher, us, scale 2 | cancel | 94 / 95, 30 of 60, **level** | 252 / 271, 32 of 60, **level** |  |
|  | cancel again | 74 / 69, 30 of 60, **level** | 178 / 176, 34 of 60, **level** |  |
| Reload, ms by the clock | the same | 0.345 / 0.454, 24 of 60, **level** | 0.432 / 0.379, 37 of 60, **level** |  |
|  | a gap | 0.569 / 0.550, 27 of 60, **level** | 0.504 / 0.431, 28 of 60, **level** |  |
|  | a look | 0.567 / 0.591, 25 of 60, **level** | 0.457 / 0.470, 25 of 60, **level** |  |
| Cards over a frosted wallpaper | a move to another card, us | 775.5 / 760, 16 of 24, **level** | 866.5 / 859, 34 of 60, **level** |  |
| As shipped, scootbg | start by the clock, ms | 5.444 / 4.903, 11 of 12 | 5.25 / 4.924, 37 of 60, **level** |  |
| Popups | tray: the second, us | 357 / 303, 39 of 60 | 528 / 477, 35 of 60, **level** |  |

Level by their nature are six more: a second at rest of the bar and of the lock (0 on both sides but for one round of Rust's each), screenshots refused (none, at two sizes), and the pointer on a pretended screen, 60 frames a second with the GPU and without.

**Level in one run and won in the last:**

| | | First run | Fresh rounds | `0ffce1293` |
|---|---|---|---|---|
| Bar | start, ms, files in memory | 2.49 / 2.22, 9 of 12, **level** | 3.07 / 2.32, 53 of 60 |  |
| Notifications | start, ms, files in memory | 1.40 / 1.43, 35 of 60, **level** | 1.50 / 1.39, 42 of 60 |  |
| Launcher | start, ms, programs installed before | 2.72 / 3.08, 32 of 60, **level** | 5.74 / 5.25, 42 of 60 |  |
| Text login | waits, us | 946 / 854, 8 of 12, **level** | 971 / 827, 48 of 60 |  |
| Launcher | until rest, us | 3,744 / 3,319, 37 of 60, **level** | 4,452 / 4,075, 45 of 60 |  |
| Gallery | the same by the clock, us | 13,897 / 9,219, 9 of 12, **level** | 14,698 / 10,559, 58 of 60 |  |
|  | until rest, us | 15,512 / 11,098, 9 of 12, **level** | 16,420 / 12,500, 57 of 60 |  |
|  | step 6, us | 1,824 / 1,264, 9 of 12, **level** | 2,020 / 1,513, 56 of 60 |  |
| Notifications | step 5, us | 538 / 573, 33 of 60, **level** | 980 / 881, 40 of 60 |  |
| Switcher, us, scale 1 | fresh | 903 / 736, 36 of 60, **level** | 1559 / 1569, 40 of 60 |  |
|  | open | 387 / 365, 34 of 60, **level** | 734 / 601, 45 of 60 |  |
| Switcher, us, scale 1.5 | cancel | 78 / 71, 34 of 60, **level** | 211 / 186, 40 of 60 |  |
| Switcher, us, scale 2 | fresh | 993 / 811, 37 of 60, **level** | 2080 / 1889, 44 of 60 |  |
| Many who hold a question open | 5 held us, the slowest hundredth | 71.75 / 70.90, 20 of 30, **level** | 71.62 / 70.21, 51 of 60 |  |
| Popups | tray: the first, us | 433 / 348, 36 of 60, **level** | 597 / 546, 41 of 60 |  |
|  | wifi_tip: the first, us | 540 / 465, 14 of 20, **level** | 535 / 429, 45 of 60 |  |
| Wallpaper | start, ms | 1.14 / 1.06, 39 of 60 | 0.98 / 1.02, 34 of 60, **level** | 0.95 / 0.86, 41 of 60 |

**Three rows are won by the pairs though Blood's median is the higher one**, each in one run:

- The switcher's first opening at scale 1, in the fresh rounds: 1,559 and 1,569 us, less in 40 of 60.
- The first start of the launcher with programs installed before, in the first run: 4.27 and 4.51 ms, 40 of 60. In the fresh rounds it is won plainly, 7.48 and 6.52, 45 of 60.
- A picture of 1920x1080, in the run of `0ffce1293`: 28.9 and 30.0 ms, 51 of 60; the means are 29.3 and 26.9. In the two runs before it is won plainly, 34.9 and 32.6, then 34.1 and 31.3, 55 of 60 in both.

**Some of what was won**. The file has the rest, but for the memory rows that are left out there:

| | | First run | Fresh rounds | `0ffce1293` |
|---|---|---|---|---|
| From the start, scoot | the first answer, ms by the clock | 11.0 / 3.2, 60 of 60 |  |  |
| From the start, scootbar | the first picture, ms by the clock | 2.6 / 1.9, 56 of 60 |  |  |
| From the start, scootlaunch | the first picture, ms by the clock | 2.2 / 1.4, 59 of 60 |  |  |
| From the start, scootbg | the first picture, ms by the clock | 3.2 / 2.8, 44 of 60 |  | 1.8 / 1.6, 50 of 60 |
| From the start, scootnotify | the bus knows it, ms by the clock | 4.0 / 3.4, 50 of 60 |  |  |
| Compositor | a letter in a terminal, us | 208 / 53.8, 12 of 12 |  |  |
|  | a workspace switch, ms | 1.96 / 0.88, 12 of 12 |  |  |
|  | memory with a window, KB | 22,605 / 12,788, 12 of 12 |  |  |
| Lock, ms, screens 1 | locked | 12.62 / 2.69, 119 of 120 |  |  |
|  | the first picture | 10.97 / 7.69, 112 of 120 |  |  |
| Lock, ms, screens 2 | locked | 27.28 / 11.71, 120 of 120 |  |  |
|  | the first picture | 16.77 / 10.86, 118 of 120 |  |  |
| A frame, ms | layers stretched | 53.1 / 35.9, 16 of 16 |  |  |
|  | layers turned | 55.7 / 34.8, 16 of 16 |  |  |
| As shipped, scootbar | memory after 10 s, KB | 4558 / 2174, 12 of 12 | 4538 / 2175, 60 of 60 |  |
| As shipped, scootlaunch | memory after 10 s, KB | 3436 / 2344, 12 of 12 | 3413 / 2349, 60 of 60 |  |

## Before that, on our own machine: 0.10.0 but for its last change

A virtual machine with 12 cores on a Mac that others use, 60 rounds in turns, medians. Blood is `f7fb258ca` with the lists of functions that 0.10.0 has:

| | | Rust | Blood | Less in |
|---|---|---|---|---|
| By the clock, ms | the compositor's first answer | 11.0 | 3.2 | 60 of 60 |
|  | the bar's first picture | 2.6 | 1.9 | 56 of 60 |
|  | the launcher's first picture | 2.2 | 1.4 | 59 of 60 |
|  | the wallpaper's first picture | 3.2 | 2.8 | 44 of 60 |
|  | the bus knows the notifier | 4.0 | 3.4 | 50 of 60 |
| Wallpaper | start, ms | 1.14 | 1.06 | 39 of 60 |
|  | memory, KB | 1,975 | 701 | 59 of 60 |
|  | a color, ms | 1.76 | 1.05 | 60 of 60 |
|  | a picture, ms | 34.9 | 32.6 | 55 of 60 |
|  | peak of resident memory, KB | 26,908 | 2,284 | 60 of 60 |
| Notifications | start, ms | 1.41 | 1.41 | 33 of 60, level |
|  | memory, KB | 2,635 | 1,042 | 59 of 60 |
|  | a notification, ms | 1.29 | 1.04 | 56 of 60 |
|  | the center opened and closed, ms | 1.98 | 1.03 | 60 of 60 |
|  | peak of resident memory, KB | 6,172 | 2,948 | 60 of 60 |
| Portal | start, ms | 0.90 | 0.56 | 49 of 60 |
|  | memory, KB | 2,942 | 406 | 60 of 60 |
|  | a question, us | 30.4 | 23.7 | 38 of 60, level |
| Reload, ms by the clock | the same | 0.202 | 0.198 | 30 of 60, level |
|  | a gap | 0.240 | 0.220 | 33 of 60, level |
|  | a look | 0.241 | 0.219 | 34 of 60, level |

- The wallpaper's start is won by one round, so it is as good as level here; on GitHub it is 57 of 60. The Mac was a little busier than our rule allows during the rows of the portal and the reload.
- **What a copy does here:** Blood against its own copy, with the Mac busy, had 4 of 39 rows as won or lost, where chance alone makes 2. A narrow row on this machine is worth less than one of GitHub's.
- **Lost some builds before, and mended:** at `77346dd32` the notifier's start took 1.57 ms and Rust's 1.27, and its file 2,364 KB and Rust's 2,309. The lists of the order of functions were written anew after that; the size came of threads of the library, which a lock that waits had brought in. Now the start is level here and won on GitHub, and the file has 2,194 KB.
- **The bar's menu, cut at its edge**, 69 rounds, us, Rust and Blood, and in how many Blood took less: opens 664 and 655 (level), closes 141 and 98 (56), opens again 517 and 547 (level), from row to row 95 and 53 (66), a turn of the wheel 35 and 26 (53).
- **A cold edit in the bar, built to try**, 6 rounds: 1.75 s and 1.2, Blood sooner in 6 of 6, with the files in memory 1.3 and 0.9 (6 of 6).

## Before that, on our own machine: 27 December in ten rows

From here on the page is that of 27 December, with older builds than 0.10.0. It has what GitHub's machines cannot play.

Blood `c2386ac63`, built with 0.0.24, and Rust `d82fd926c`, 27 December 2026; how, and all the other rows, below.

| | Rust | Blood |
|---|---|---|
| All programs built for release, nothing kept | 131 s | 55 s |
| All programs built again after an edit in the bar | 31.3 s | 1.1 s |
| All tests, built and run from nothing | 299 s | 82 s |
| The compositor starts | 18.9 ms | 6.05 ms |
| A letter in a terminal | 203 us | 58.0 us |
| A screenshot of 3840x2160 with text, asked for in a row | 934 ms | 12 ms |
| The session is locked, by the clock | 12.2 ms | 1.98 ms |
| The heaviest frame, layers of turned windows | 59.7 ms | 37.5 ms |
| Memory of the compositor with a window | 21.4 MB | 12.6 MB |
| Size of all programs | 28.7 MB | 19.6 MB |

**Where Rust still wins**, when building, none when running:

- **An edit in the bar, as it ships, beside Rust set to build fast**, which is less optimized: Rust takes 1.08 s and Blood 1.27, Blood sooner in 2 of 12 rounds.
  Our script takes about 0.15 s of it, the rest is Blood's own run, and most of what it takes longer than with `--quick` is clang at `-O3` (0.53 s and not 0.16, both slowed by `strace`). Less of that would be another program than the one that ships.
  With their files out of memory it is level: 1.38 and 1.49 s, 3 of 12. With Rust for release it is 31.3 s, and with `--quick` Blood takes 0.74.

An edit in shared code with `--quick` and cold files was lost here too, and is mended ("Building and testing").

No row of the programs themselves is lost. **Level**, so not shown to be faster:

| | | Rust | Blood | Less in |
|---|---|---|---|---|
| Wallpaper | start, ms | 1.09 | 0.97 | 7 of 12 |
| Notifications | start, ms | 1.43 | 1.34 | 9 of 12 |
| Notifications | until rest, us | 1,230 | 1,298 | 23 of 40 |
| Notifications | step 4, us | 465 | 436 | 26 of 40 |
| Notifications | step 5, us | 462 | 426 | 25 of 40 |
| Notifications | step 6, us | 458 | 442 | 23 of 40 |
| Launcher | start, ms | 2.62 | 2.72 | 25 of 60 |
| Launcher | start, ms, programs installed before | 2.95 | 3.09 | 34 of 60 |
| Switcher | open, us | 491 | 437 | 26 of 40 |
| Launcher | until rest, us | 3,079 | 2,894 | 25 of 40 |
| Compositor | a reload of the same settings, by the clock, ms | 0.45 | 0.45 | 19 of 40 |
|  | a reload with another gap, by the clock, ms | 0.55 | 0.56 | 17 of 40 |
|  | a reload with another look, by the clock, ms | 0.56 | 0.58 | 16 of 40 |
| Switcher, 60 rounds (its part below) | closes at scale 1, 1.5 and 2, us | 133, 160, 218 | 122, 158, 200 | 37, 33, 36 |
|  | closes again at scale 1 and 2, us | 108, 147 | 103, 144 | 34, 32 |

Some of these were won on this page before, and are level in the run that counts now.

| | | Before: Rust, Blood | Less in | Now |
|---|---|---|---|---|
| Wallpaper | start, ms | 1.03, 0.84 | 10 of 12 | 1.09, 0.97 (7 of 12) |
| Notifications | step 4, us | 1,136, 1,088 | 28 of 40 | 465, 436 (26 of 40) |
| Notifications | step 5, us | 1,104, 1,019 | 29 of 40 | 462, 426 (25 of 40) |
| Notifications | step 6, us | 1,188, 1,042 | 28 of 40 | 458, 442 (23 of 40) |
| Switcher | open, us | 800, 719 | 28 of 40 | 491, 437 (26 of 40) |
| Launcher | until rest, us | 5,072, 4,455 | 31 of 40 | 3,079, 2,894 (25 of 40) |
| Launcher | start, ms, programs installed before | 5.67, 5.21 | 41 of 60 | 2.95, 3.09 (34 of 60) |

The start of the wallpaper with 24 rounds was 0.98 and 0.91 (13 of 24), level too; its starts alone are won, 29 of 40 with files in memory and 33 from the disk. The launcher's later start has a part of its own below.
The start of the notifications was played twice more with 60 rounds: 1.55 and 1.45 ms, then 1.28 and 1.19, Blood sooner in 43 of 60 both times, so won. The first of the two ran
beside a search of ours over the machine's disk, which is why it was played again. The table keeps the 12 rounds of its own series, where 9 of 12 is level.

## How that was measured

On a virtual machine (aarch64, 12 cores, NixOS), on three cores that are kept for timings, one timing at a time; other work,
if there was any, ran on the other nine. The machine is a guest of a Mac on which others work too. Rust and Blood take turns, and which goes first changes each round. Rust is `d82fd926c`, built for
release. Blood is the Nix package of `c2386ac63`, built with Blood 0.0.24: **the programs that are timed are the ones that are
shipped**. Each script holds the hashes of what it is given against a list from the package before its first round, and ends if one differs
(`bench/shipped.py`). The rows of the compositor and `scootctl` are of that package; those of launcher, gallery and switcher of
`e60480d28`'s, those of the other programs of `5f58b2ddd`'s: what each measured is the same byte for byte in all later ones. A part of this page that has older builds names their commits.

**The lock** is the shipped one too, with a stand-in for libpam that refuses every password at once: PAM's own time is in neither side.

What changed since the page of 27 December's first merge:

- Its rows of the lock had been taken with `lock-check`, a locker of the same code with a pretended checker, linked in another way than
  the package's. They were taken off, and are here again with the shipped bytes.
- Rust's programs, as they were built for the bench, looked for their libraries first in a folder that is gone, which those of its Nix package would not. The
  copies that are timed now have that folder taken out of their search path. For the compositor's start it was worth less than the
  rounds scatter. No start that was won before is level or lost with it, but for the wallpaper's and the switcher's named above.
- A locker was started at the same place in the compositor's frame each time. Now it is another place each round, as with a person:
  that showed that "the field is on the screen" was lost, which is mended (below).
- The frames were all won there. Played again on a faster hour of the machine most plain frames were level and a stretched one lost, and with
  twice the rounds the plain one was lost. **That page did not show it.** The drawing is mended; all three runs are below.

Time is processor time by the kernel's clock of the process and its
helpers, unless a row says "by the clock". Memory is what the program holds with its own text counted whole.

A row is **won** or **lost** when a two-sided sign test on the pairs of rounds says so (p < 0.05). Else it is **level**: the rounds do not show
which is the faster. That is not a proof that both are the same, and more rounds could decide it. How many rounds there are is
fixed before the first; when a row is played again, all runs are on this page, and no round is left out. The
last column says in how many rounds Blood took less. Medians move with the load and the clock of the machine: compare the two
columns of a row, not one row with another. One program's start is played three ways: as the first step of its use, with its files in memory, and from the disk.

## The table of 27 December

27 December, afternoon and evening. "Start" beside other rows of a program is the first step of its use; the rows in us that come after "until the first picture" are of another script, which follows each step. The wallpaper's picture is a PNG that `speed.py` makes of slow ramps and one color that jumps; other kinds are in "The wallpaper's pictures".

| | | Rust | Blood | Less in |
|---|---|---|---|---|
| Compositor | start, ms | 18.9 | 6.05 | 24 of 24 |
|  | memory, KB | 19,371 | 10,831 | 24 of 24 |
|  | a window that opens, ms | 1.80 | 1.06 | 23 of 24 |
|  | memory with a window, KB | 21,916 | 12,871 | 24 of 24 |
|  | a move of the pointer, us | 68.8 | 43.8 | 24 of 24 |
|  | a letter in a terminal, us | 203 | 58.0 | 23 of 24 |
|  | a workspace switch, ms | 1.53 | 0.69 | 24 of 24 |
|  | a screenshot, ms | 6.67 | 1.10 | 24 of 24 |
|  | memory in the end, KB | 42,412 | 13,063 | 24 of 24 |
|  | peak of resident memory, KB | 49,272 | 16,828 | 24 of 24 |
|  | start, ms, files in memory | 20.6 | 6.17 | 80 of 80 |
|  | start, ms, files on disk | 22.0 | 6.74 | 80 of 80 |
| Bar | start, ms | 3.64 | 2.57 | 11 of 12 |
|  | memory, KB | 4,807 | 1,813 | 12 of 12 |
|  | a window that opens, us | 420 | 254 | 11 of 12 |
|  | a workspace switch, us | 337 | 204 | 12 of 12 |
|  | memory in the end, KB | 4,932 | 1,801 | 12 of 12 |
|  | peak of resident memory, KB | 6,908 | 3,358 | 12 of 12 |
|  | start, ms, files in memory | 2.13 | 1.63 | 37 of 40 |
|  | start, ms, files on disk | 2.84 | 1.87 | 40 of 40 |
| Wallpaper | start, ms | 1.09 | 0.97 | 7 of 12, level |
|  | memory, KB | 1,983 | 885 | 12 of 12 |
|  | a color, ms | 0.80 | 0.45 | 12 of 12 |
|  | a picture of 1920x1080, ms | 21.5 | 15.4 | 11 of 12 |
|  | memory with a picture, KB | 7,036 | 1,007 | 12 of 12 |
|  | memory in the end, KB | 7,036 | 1,007 | 12 of 12 |
|  | peak of resident memory, KB | 26,936 | 2,400 | 12 of 12 |
|  | start, ms, files in memory | 0.98 | 0.92 | 29 of 40 |
|  | start, ms, files on disk | 1.11 | 0.93 | 33 of 40 |
| scootctl | a question, ms | 1.54 | 0.35 | 24 of 24 |
|  | a question, ms by the clock | 1.72 | 0.48 | 24 of 24 |
|  | a move of the pointer, ms | 1.54 | 0.35 | 24 of 24 |
|  | a move of the pointer, ms by the clock | 1.70 | 0.48 | 24 of 24 |
| Launcher | first start, ms | 3.46 | 2.43 | 53 of 60 |
|  | start, ms | 2.62 | 2.72 | 25 of 60, level |
|  | memory, KB | 4,116 | 2,721 | 60 of 60 |
|  | a key, us | 242 | 175 | 55 of 60 |
|  | memory in the end, KB | 4,402 | 3,009 | 60 of 60 |
|  | peak of resident memory, KB | 6,960 | 5,108 | 60 of 60 |
|  | first start, ms, programs installed before | 4.27 | 3.86 | 48 of 60 |
|  | start, ms, programs installed before | 2.95 | 3.09 | 34 of 60, level |
|  | memory, KB, programs installed before | 4,130 | 2,517 | 60 of 60 |
|  | a key, us, programs installed before | 282 | 190 | 57 of 60 |
|  | memory in the end, KB, programs installed before | 4,418 | 2,805 | 60 of 60 |
|  | peak of resident memory, KB, programs installed before | 6,960 | 4,908 | 60 of 60 |
|  | start, ms, files in memory | 3.46 | 2.53 | 37 of 40 |
|  | start, ms, files on disk | 3.57 | 2.72 | 36 of 40 |
| Gallery | start, ms | 86.4 | 58.0 | 12 of 12 |
|  | start without the helpers, ms | 11.9 | 7.95 | 12 of 12 |
|  | memory, KB | 19,530 | 13,841 | 12 of 12 |
|  | a look further, ms | 1.56 | 0.89 | 12 of 12 |
|  | memory in the end, KB | 19,530 | 13,841 | 12 of 12 |
|  | peak of resident memory, KB | 24,388 | 18,160 | 12 of 12 |
|  | start, ms, files in memory | 90.1 | 58.6 | 40 of 40 |
|  | start, ms, files on disk | 82.7 | 58.6 | 40 of 40 |
| Lock | start, ms | 10.1 | 6.02 | 12 of 12 |
|  | memory, KB | 12,032 | 3,414 | 12 of 12 |
|  | a key, us | 405 | 242 | 12 of 12 |
|  | memory in the end, KB | 12,096 | 3,414 | 12 of 12 |
|  | peak of resident memory, KB | 18,842 | 5,484 | 12 of 12 |
|  | start, ms, files in memory | 12.2 | 7.75 | 40 of 40 |
|  | start, ms, files on disk | 11.6 | 6.92 | 40 of 40 |
| Notifications | start, ms | 1.43 | 1.34 | 9 of 12, level |
|  | memory, KB | 2,699 | 1,242 | 12 of 12 |
|  | a notification, ms | 0.93 | 0.79 | 10 of 12 |
|  | memory with cards, KB | 3,706 | 1,554 | 12 of 12 |
|  | the center opened and closed, ms | 1.47 | 0.74 | 11 of 12 |
|  | memory in the end, KB | 3,822 | 1,562 | 12 of 12 |
|  | peak of resident memory, KB | 6,232 | 3,020 | 12 of 12 |
|  | start, ms, files in memory | 1.28 | 1.21 | 27 of 40 |
|  | start, ms, files on disk | 1.91 | 1.66 | 35 of 40 |
| Portal | start, ms | 0.86 | 0.50 | 12 of 12 |
|  | memory, KB | 2,964 | 504 | 12 of 12 |
|  | a question, us | 24.1 | 17.4 | 10 of 12 |
|  | memory in the end, KB | 2,964 | 504 | 12 of 12 |
|  | peak of resident memory, KB | 4,368 | 1,740 | 12 of 12 |
|  | start, ms, files in memory | 0.74 | 0.49 | 36 of 40 |
|  | start, ms, files on disk | 0.78 | 0.41 | 36 of 40 |
| Switcher | fresh, KB | 2,772 | 1,068 | 40 of 40 |
|  | fresh, us | 1,045 | 891 | 32 of 40 |
|  | open, KB | 3,240 | 1,430 | 40 of 40 |
|  | open, us | 491 | 437 | 26 of 40, level |
|  | at rest, KB | 3,095 | 1,280 | 40 of 40 |
|  | at rest, us | 1,647 | 1,348 | 32 of 40 |
| Text login | waits, KB | 1,591 | 761 | 37 of 40 |
|  | waits, us | 695 | 611 | 28 of 40 |
| Launcher | until the first picture, us | 3,068 | 2,071 | 36 of 40 |
|  | the same by the clock, us | 4,001 | 2,918 | 36 of 40 |
|  | until rest, us | 3,079 | 2,894 | 25 of 40, level |
|  | memory at rest, KB | 4,051 | 2,469 | 40 of 40 |
|  | the first step, us | 542 | 425 | 32 of 40 |
|  | the second, us | 319 | 206 | 36 of 40 |
|  | the second to the fifth, us | 310 | 204 | 36 of 40 |
|  | memory after, KB | 4,339 | 2,757 | 40 of 40 |
|  | step 3 to 9, us | 300 | 206 | 39 of 40 |
|  | step 10 to 16, us | 289 | 182 | 39 of 40 |
|  | step 17 to 23, us | 289 | 190 | 39 of 40 |
|  | step 24, us | 298 | 221 | 37 of 40 |
| Gallery | until the first picture, us | 7,563 | 4,018 | 34 of 40 |
|  | the same by the clock, us | 11,847 | 7,022 | 30 of 40 |
|  | until rest, us | 12,274 | 8,838 | 32 of 40 |
|  | memory at rest, KB | 18,760 | 13,685 | 40 of 40 |
|  | the first step, us | 1,149 | 863 | 34 of 40 |
|  | the second, us | 1,121 | 755 | 33 of 40 |
|  | memory after, KB | 17,360 | 13,685 | 40 of 40 |
|  | step 3, us | 1,088 | 825 | 33 of 40 |
|  | step 4, us | 962 | 812 | 31 of 40 |
|  | step 5, us | 1,242 | 753 | 35 of 40 |
|  | step 6, us | 1,344 | 826 | 34 of 40 |
| Lock | until the first picture, us | 7,922 | 4,485 | 40 of 40 |
|  | the same by the clock, us | 8,497 | 5,274 | 40 of 40 |
|  | until rest, us | 12,217 | 7,036 | 40 of 40 |
|  | memory at rest, KB | 11,674 | 3,086 | 40 of 40 |
|  | the first step, us | 873 | 546 | 36 of 40 |
|  | the second, us | 646 | 453 | 34 of 40 |
|  | memory after, KB | 11,738 | 3,086 | 40 of 40 |
|  | step 3 to 8, us | 632 | 389 | 39 of 40 |
|  | step 9 to 14, us | 601 | 386 | 39 of 40 |
|  | step 15 to 20, us | 634 | 385 | 40 of 40 |
| Notifications | until rest, us | 1,230 | 1,298 | 23 of 40, level |
|  | memory at rest, KB | 2,624 | 1,228 | 40 of 40 |
|  | the first step, us | 598 | 439 | 30 of 40 |
|  | the second, us | 818 | 465 | 36 of 40 |
|  | memory after, KB | 3,513 | 1,540 | 40 of 40 |
|  | step 3, us | 1,020 | 464 | 37 of 40 |
|  | step 4, us | 465 | 436 | 26 of 40, level |
|  | step 5, us | 462 | 426 | 25 of 40, level |
|  | step 6, us | 458 | 442 | 23 of 40, level |
| Login screen | until the first picture, us | 7,386 | 4,610 | 34 of 40 |
|  | the same by the clock, us | 8,108 | 5,410 | 33 of 40 |
|  | until rest, us | 12,304 | 6,645 | 37 of 40 |
|  | memory at rest, KB | 10,264 | 3,381 | 40 of 40 |
|  | the first step, us | 1,057 | 666 | 33 of 40 |
|  | the second, us | 919 | 584 | 36 of 40 |
|  | memory after, KB | 10,264 | 3,445 | 40 of 40 |
|  | step 3 to 8, us | 764 | 491 | 39 of 40 |
|  | step 9 to 14, us | 738 | 433 | 38 of 40 |
|  | step 15 to 20, us | 746 | 432 | 40 of 40 |

These come from scripts of their own, with the package of `ea793223d` and Rust's programs as they were built, dead folder and all. The reloads are by the clock, the memory "at the start" is taken
when a program first answers or shows itself:

| | | Rust | Blood | Less in |
|---|---|---|---|---|
| Compositor | a reload of the same settings, by the clock, ms | 0.45 | 0.45 | 19 of 40, level |
|  | a reload with another gap, by the clock, ms | 0.55 | 0.56 | 17 of 40, level |
|  | a reload with another look, by the clock, ms | 0.56 | 0.58 | 16 of 40, level |
| Bar | memory at the start, KB | 4,839 | 2,269 | 12 of 12 |
|  | memory after 10 s, KB | 4,515 | 2,159 | 12 of 12 |
| Wallpaper | memory at the start, KB | 2,078 | 921 | 12 of 12 |
|  | memory after 10 s, KB | 2,067 | 914 | 12 of 12 |
| Launcher | memory when it is open, KB | 3,369 | 1,849 | 12 of 12 |
|  | memory after 10 s, KB | 3,358 | 2,276 | 12 of 12 |
| Notifications | memory at the start, KB | 2,537 | 1,417 | 12 of 12 |
|  | memory after 10 s, KB | 2,474 | 1,400 | 12 of 12 |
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

## From the lock's start until the session is locked

`lock/lock-start.py`, 120 rounds in turns, each at another place in the compositor's frame; ms by the clock, medians. Each locker is
the shipped one, on the compositor of its own language, with the stand-in for libpam in both. PAM's own time is in neither.

| Screens | Point | Rust | Blood | Blood sooner in |
|---|---|---|---|---|
| 1 | asks for the lock | 1.73 | 1.65 | 82 of 120 |
|  | locked | 12.2 | 1.98 | 119 of 120 |
|  | the first picture | 8.77 | 5.86 | 115 of 120 |
|  | the field is on the screen (`--ready-fd`) | 18.3 | 11.4 | 96 of 120 |
| 2 | asks for the lock | 1.68 | 1.61 | 73 of 120 |
|  | locked | 24.8 | 9.69 | 120 of 120 |
|  | the first picture | 14.4 | 8.95 | 119 of 120 |
|  | the field is on the screen (`--ready-fd`) | 25.3 | 13.9 | 113 of 120 |

The run before, with the compositor of `5f58b2ddd`, also 120 rounds:

| Screens | Point | Rust | Blood | Blood sooner in |
|---|---|---|---|---|
| 1 | asks for the lock | 1.65 | 1.64 | 66 of 120, level |
|  | locked | 12.2 | 1.98 | 119 of 120 |
|  | the first picture | 7.60 | 5.19 | 112 of 120 |
|  | the field is on the screen (`--ready-fd`) | 20.2 | 13.3 | 93 of 120 |
| 2 | asks for the lock | 1.91 | 1.85 | 64 of 120, level |
|  | locked | 27.1 | 9.69 | 120 of 120 |
|  | the first picture | 15.2 | 8.64 | 117 of 120 |
|  | the field is on the screen (`--ready-fd`) | 27.9 | 15.4 | 112 of 120 |

**Two losses were found here and mended.** 120 rounds, main's first Blood (`ea793223d`) and the locker that asks sooner, before the compositor was mended:

| Screens | Point | Rust | Blood, first | Blood, asks sooner |
|---|---|---|---|---|
| 1 | asks for the lock | 1.88 | 2.07 (32 of 120, **lost**) | 1.87 (62 of 120, level) |
|  | locked | 12.6 | 2.41 (120 of 120) | 2.22 (120 of 120) |
|  | the first picture | 9.76 | 6.82 (115 of 120) | 6.64 (119 of 120) |
|  | the field is on the screen (`--ready-fd`) | 18.6 | 22.6 (46 of 120, **lost**) | 21.0 (48 of 120, **lost**) |
| 2 | asks for the lock | 1.79 | 1.97 (23 of 120, **lost**) | 1.78 (58 of 120, level) |
|  | locked | 25.6 | 9.98 (120 of 120) | 10.1 (120 of 120) |
|  | the first picture | 15.4 | 9.85 (120 of 120) | 9.95 (120 of 120) |
|  | the field is on the screen (`--ready-fd`) | 26.2 | 22.3 (83 of 120) | 22.8 (87 of 120) |

- **Blood asked for the lock 0.2 ms later.** It asks only when the process that asks PAM is there, so that no screen is ever locked with nothing behind it that could
  unlock it, and it started that process after it had looked up who is locking. Both go on at once now (`d4148b956`).
- **The field came later on one screen.** The frame that hides the session was followed by a rest of nearly two frames of a screen without a card, as after any frame
  that follows a rest. The lock's own picture now gets the very next one (`5f58b2ddd`). At rest behind a lock nothing changed: 0 wakes in 5 s, in 7 of 7 rounds, on one and two screens (`lock/locked-rest.py`).
- An older series of 60 rounds began each locker at the same place in the frame. There the field was sooner than Rust's in 41 of 60 on one screen and 45 on two with the first Blood,
  in 23 (level) and 42 with the one that asks sooner: it says more about that place than about the lockers, so the place is another one each time now.

## The launcher's start, in all its runs

Right after a program was installed (60 rounds each), ms, and in how many Blood took less:

| Blood of | First start | A later start |
|---|---|---|
| `ea793223d` | 3.99, 3.37 (50) | 5.65, 6.06 (16, **lost**) |
| `9d90ebc2a`, keeps what it read of a new program | 3.50, 2.86 (53) | 3.97, 4.60 (24, level) |
| `5f58b2ddd`, the same launcher once more | 3.58, 2.73 (55) | 2.76, 2.81 (26, level) |
| `e60480d28`, removes the old index first | 3.46, 2.43 (53) | 2.62, 2.72 (25, level) |

With programs that were installed before:

| Blood of | Rounds | First start | A later start |
|---|---|---|---|
| `ea793223d` | 60 | 7.73, 6.52 (52) | 5.67, 5.21 (41) |
| `9d90ebc2a`, stopped when the program changed | 8 | 4.99, 3.75 (5, level) | 2.91, 3.41 (4, level) |
| `5f58b2ddd`, stopped for the same reason | 20 | 4.37, 3.39 (14, level) | 3.00, 2.25 (14, level) |
| `e60480d28` | 60 | 4.27, 3.86 (48) | 2.95, 3.09 (34, level) |

The first launcher kept no index of files younger than two seconds, as a change within the same tick of the disk's clock would not show, and read them again: that was the
loss. Now it keeps them when the disk tells times finely enough or their clock has moved on, and reads again only what could have changed unseen.
Of about 2.1 ms of a later start half is the kernel's, 0.45 is libxkbcommon's reading of the keyboard, as in Rust, and 0.38 is Blood's own code, with no
function over 0.02. The Mac under the machine had a load of 10.6 to 22.2 in the third run and 6.9 to 26.6 in the last. The first 40 rounds of the third ran while other tests of ours loaded it too.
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

## The wallpaper's pictures

28 December, Blood `89f4fdc0f` built with Blood 0.0.24 and the package's settings (it is not the package's own file), Rust `eb2856898`.
By the clock, from `scootbg set FILE` until it answers, on a screen of 1920x1080 without a window. Rust and Blood by turns. A round
counts only if the Mac under the machine had a load below 6 before and after it: that was laid down first, and the ones that did not were played again.
Memory is the most that one process of the wallpaper held.

**The made-up picture.** All rows here are one picture: a plasma from navy to orange with noise over it (`seed` 7), made as large as the row
says and saved in each way, JPEG at quality 88 and WebP at 80. Where a kind has two rows, it was played again with 30 rounds, and both are here.

| Picture | Size | Rust, ms | Blood, ms | Less in | Rust, MB | Blood, MB |
|---|---|---|---|---|---|---|
| PNG, interlaced | 1920x1080 | 23.5 | 20.4 | 11 of 12 | 26 | 13 |
| PNG, interlaced | 3840x2160 | 92.0 | 69.5 | 12 of 12 | 42 | 30 |
| PNG, color | 1920x1080 | 30.2 | 24.1 | 12 of 12 | 26 | 10 |
| PNG, color | 3840x2160 | 93.2 | 46.0 | 12 of 12 | 42 | 16 |
| PNG, with alpha | 1920x1080 | 29.6 | 18.6 | 12 of 12 | 28 | 11 |
| PNG, with alpha | 3840x2160 | 114.8 | 49.9 | 12 of 12 | 50 | 19 |
| PNG, gray | 1920x1080 | 20.1 | 16.2 | 10 of 12 | 26 | 7 |
|  | 1920x1080 | 31.0 | 23.7 | 27 of 30 | 26 | 7 |
| PNG, gray | 3840x2160 | 78.0 | 37.4 | 12 of 12 | 42 | 9 |
| PNG, 200 colors | 1920x1080 | 27.1 | 23.0 | 11 of 12 | 26 | 8 |
|  | 1920x1080 | 27.5 | 23.7 | 28 of 30 | 26 | 8 |
| PNG, 200 colors | 3840x2160 | 37.5 | 27.3 | 12 of 12 | 42 | 11 |
| JPEG, 4:2:0 | 1920x1080 | 31.9 | 27.6 | 10 of 12 | 26 | 8 |
|  | 1920x1080 | 31.3 | 28.5 | 27 of 30 | 26 | 8 |
| JPEG, 4:2:0 | 3840x2160 | 49.8 | 40.2 | 12 of 12 | 43 | 11 |
| JPEG, 4:4:4 | 1920x1080 | 26.3 | 20.7 | 10 of 12 | 26 | 9 |
| JPEG, 4:4:4 | 3840x2160 | 63.3 | 50.2 | 12 of 12 | 42 | 12 |
| JPEG, gray | 1920x1080 | 18.1 | 16.2 | 9 of 12, level | 26 | 7 |
|  | 1920x1080 | 29.0 | 24.7 | 28 of 30 | 26 | 7 |
| JPEG, gray | 3840x2160 | 46.9 | 31.3 | 12 of 12 | 42 | 8 |
| JPEG, progressive 4:2:0 | 1920x1080 | 28.4 | 25.8 | 8 of 12, level | 26 | 15 |
|  | 1920x1080 | 44.6 | 37.7 | 30 of 30 | 26 | 15 |
| JPEG, progressive 4:2:0 | 3840x2160 | 104.2 | 80.7 | 11 of 12 | 60 | 36 |
| WebP, lossy | 1920x1080 | 54.2 | 41.7 | 10 of 12 | 26 | 7 |
| WebP, lossy | 3840x2160 | 120.1 | 88.9 | 12 of 12 | 48 | 9 |
| WebP, lossless | 1920x1080 | 71.3 | 41.5 | 12 of 12 | 26 | 16 |
| WebP, lossless | 3840x2160 | 220.1 | 126.7 | 12 of 12 | 68 | 24 |
| GIF | 1920x1080 | 53.8 | 26.9 | 12 of 12 | 36 | 10 |
| GIF | 3840x2160 | 138.3 | 51.0 | 12 of 12 | 108 | 19 |

The largest, in five rounds each. Five of five are too few for the test above to say "won":

| Picture | Size | Rust, ms | Blood, ms | Less in | Rust, MB | Blood, MB |
|---|---|---|---|---|---|---|
| PNG, color | 12000x9000 | 790.1 | 261.7 | 5 of 5 | 322 | 75 |
| PNG, with alpha | 12000x9000 | 1029.0 | 318.7 | 5 of 5 | 425 | 85 |
| PNG, gray | 12000x9000 | 500.4 | 137.0 | 5 of 5 | 321 | 27 |
| PNG, interlaced | 12000x9000 | 997.8 | 358.5 | 5 of 5 | 322 | 250 |
| JPEG, 4:2:0 | 12000x9000 | 338.3 | 214.0 | 5 of 5 | 323 | 26 |
| JPEG, progressive 4:2:0 | 12000x9000 | 577.4 | 443.3 | 5 of 5 | 632 | 355 |
| WebP, lossy | 12000x9000 | 968.8 | 697.0 | 5 of 5 | 476 | 17 |
| WebP, lossless | 12000x9000 | 1759.8 | 922.4 | 5 of 5 | 733 | 90 |
| PNG, color | 16384x16384 | 1801.5 | 584.1 | 5 of 5 | 781 | 145 |
| JPEG, 4:2:0 | 16384x16384 | 778.0 | 517.2 | 5 of 5 | 782 | 37 |

A GIF of 12000x9000 is shown by Blood in 177 ms with 145 MB. Rust refuses it ("Out of Memory").
A progressive JPEG of 16384x16384 with full color took the most memory of all that were tried: 1,627 MB, and Rust 2,317 MB. What a picture may take is
bounded by what the machine has free; one that needs more is refused with words that say so.

The memory in this table counts the pages of the picture's file that were read, and most of an interlaced PNG's was that. Since then they are given
back as the picture is read (`scootbg/rows/pages.blood`). The process that draws, by itself, on VM1, with other pictures than those above, so
compare only within a row; each is 12000x9000, drawn for 3840x2160, most memory in MB:

| Picture | File, MB | Before | After |
|---|---|---|---|
| PNG, color | 250 | 251 | 13 |
| PNG, interlaced | 250 | 406 | 168 |
| JPEG, 4:2:0 | 29 | 47 | 21 |
| JPEG, progressive 4:2:0 | 29 | 704 | 677 |
| GIF | 93 | 205 | 117 |
| WebP, lossless | 209 | 224 | 26 |

No time changed by more than two equal builds differ from each other there. From a disk the kernel may show 2 MB of a file at a time, so some
megabytes of it can count.

**Every kind.** `bg-kinds.py` makes every kind of picture the wallpaper reads: PNG by colors, bits, filter and interlacing, JPEG by samples, marks and
passes, WebP and GIF, each noisy, smooth and from a photo: 645 of them. In a pass over all with three rounds each (`70d6a0952`) Blood held
less memory in every one. Its middle time was the longer in one (a palette of 2 colors, noisy, 18.6 against 15.8 ms) and the same
or 1 % longer in two. The 38 in which it was within 10 % of Rust were played with 30 rounds: Blood took less in 25 to 30 of them, in each kind.
With `89f4fdc0f` and 12 rounds it took less in 11 or 12 in all of them but two of a palette, which were level with 9 of 12: 16 colors, noisy (12.2 and
11.6 ms), and 256 colors, smooth (21.4 and 18.2 ms). The other 607 kinds have those three rounds only.

Colors of 16 bits had been lost before (a noisy one 39.9 ms in Rust, 46.8 in Blood): only pixels of 3 or 4 bytes had been
undone eight rows at a time. Now all are.

## Frames of the compositor

| ms a frame | Rust | Blood | Less in | |
|---|---|---|---|---|
| one | 0.44 | 0.33 | 36 of 40 | win |
| three | 0.51 | 0.34 | 39 of 40 | win |
| rounded | 0.77 | 0.43 | 39 of 40 | win |
| faded | 0.66 | 0.42 | 40 of 40 | win |
| at 125 | 1.29 | 0.82 | 39 of 40 | win |
| at 150 | 1.33 | 1.10 | 35 of 40 | win |
| at 200 | 1.29 | 0.80 | 40 of 40 | win |
| stretched | 1.24 | 0.88 | 37 of 40 | win |
| turned 90 | 1.27 | 0.97 | 30 of 40 | win |
| turned 180 | 2.74 | 0.54 | 40 of 40 | win |
| turned 270 | 1.46 | 1.10 | 31 of 40 | win |
| film | 0.41 | 0.32 | 34 of 40 | win |
| film stretched | 2.80 | 1.02 | 40 of 40 | win |
| many | 0.71 | 0.49 | 37 of 40 | win |
| dragged | 0.66 | 0.54 | 36 of 40 | win |
| layers plain | 15.4 | 12.8 | 26 of 32 | win |
| layers stretched | 56.9 | 39.1 | 32 of 32 | win |
| layers turned | 59.7 | 37.5 | 28 of 32 | win |
| one on paper | 0.80 | 0.67 | 29 of 32 | win |
| three on paper | 0.86 | 0.69 | 29 of 32 | win |

"Stretched" is a window on a screen between two scales. "On paper" is with a wallpaper behind, as the desktop has it; the others lie on
the background color. In all of them the pictures of both are the same, byte for byte.

**This page once said that every frame is won, and that was not so.** The same drawing code, played again at a time when the machine ran nearly twice as fast, was level in nine of
these rows and lost one; with twice the rounds for three of its parts another one was lost. Half of a plain frame of Blood's went into painting the ground: the background color
was painted under a window that is mixed over it a moment later. Now what covers the whole damaged part is mixed with that color itself, and a picture that is made larger is
mixed with whole loads (`c2386ac63`). The compositor of `ea793223d` against that of `5f58b2ddd`, 20 rounds, was level in all four rows that were played, so it was the machine's speed and not a change of the code. ms, Rust and Blood:

| | `ea793223d`, morning | `5f58b2ddd`, evening | The same, twice the rounds |
|---|---|---|---|
| one | 1.49, 1.23 (19 of 20) | 0.69, 0.75 (7 of 20, level) | 0.45, 0.49 (9 of 40, **lost**) |
| three | 1.46, 1.20 (20 of 20) | 0.86, 0.80 (13 of 20, level) | 0.53, 0.53 (30 of 40) |
| rounded | 1.51, 1.20 (18 of 20) | 0.79, 0.85 (8 of 20, level) | 0.47, 0.48 (24 of 40, level) |
| faded | 1.50, 1.22 (19 of 20) | 0.79, 0.79 (11 of 20, level) | 0.49, 0.49 (28 of 40) |
| at 125 | 2.44, 2.25 (17 of 20) | 1.28, 1.57 (6 of 20, level) | 0.98, 1.02 (20 of 40, level) |
| at 150 | 2.43, 2.12 (18 of 20) | 1.23, 1.32 (9 of 20, level) | 1.19, 1.16 (22 of 40, level) |
| at 200 | 2.26, 1.76 (18 of 20) | 1.19, 1.16 (10 of 20, level) | 1.10, 0.95 (36 of 40) |
| stretched | 2.37, 2.28 (15 of 20) | 1.16, 1.27 (4 of 20, **lost**) | 1.17, 1.12 (23 of 40, level) |
| turned 90 | 3.11, 2.17 (20 of 20) | 1.49, 1.12 (20 of 20) |  |
| turned 180 | 3.98, 1.46 (20 of 20) | 3.02, 0.96 (20 of 20) |  |
| turned 270 | 3.47, 2.36 (19 of 20) | 1.53, 1.27 (17 of 20) |  |
| film | 0.98, 0.64 (18 of 20) | 0.49, 0.37 (17 of 20) |  |
| film stretched | 3.90, 1.86 (20 of 20) | 3.15, 1.21 (20 of 20) |  |
| many | 1.41, 1.24 (18 of 20) | 0.91, 0.84 (12 of 20, level) |  |
| dragged | 1.22, 1.06 (17 of 20) | 0.86, 0.72 (16 of 20) |  |
| layers plain | 17.0, 13.4 (16 of 16) | 15.1, 12.5 (16 of 16) |  |
| layers stretched | 52.5, 38.9 (15 of 16) | 56.4, 40.4 (16 of 16) |  |
| layers turned | 56.2, 35.2 (16 of 16) | 68.1, 44.8 (12 of 16, level) | 70.0, 43.7 (30 of 32) |

A search of ours ran over the machine's disk for two minutes during the first rounds of "one" to "faded" in the last column; they are counted like the others.

How long another program waits for an answer while those layers are drawn without end (`others-wait.py`), the mean in ms, 15 rounds in turns:

| | Rust | Blood | Less in | |
|---|---|---|---|---|
| layers plain | 7.2 | 5.0 | 15 of 15 | win |
| layers stretched | 26.1 | 15.1 | 15 of 15 | win |
| layers turned | 28.4 | 11.7 | 15 of 15 | win |

An answer goes out between two frames, so half to two thirds of the questions (plain) wait longer than 5 ms, and more with the heavier layers. Do not read this from
one run of `hostile/wire.py`: it only says whether a limit is kept. Until January 2027 it also asked 5 ms after each answer and fell into
step with the frames, or out of it: its median was then about 1 ms or a whole frame, for the same program. A night's "360 ms, Rust 192" was that.

## Sizes

| KB | Rust | Blood | |
|---|---|---|---|
| Compositor with scootctl | 11,171 | 5,188 | win |
| Bar | 3,461 | 2,498 | win |
| Wallpaper | 2,053 | 1,925 | win |
| Launcher | 3,269 | 2,721 | win |
| Lock with its checker | 1,685 | 1,431 | win |
| Notifications | 2,309 | 2,145 | win |
| Portal | 773 | 362 | win |
| Login screen | 2,069 | 1,742 | win |
| Look tool | 1,285 | 1,179 | win |

All programs of Blood together are 19,650,080 bytes, those of Rust 28,748,928.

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
(`build-rounds.sh`), with Blood 0.0.24. All programs are built each time. In brackets the processor time.

| After | Rust, for release | Blood, as it ships | Rust, set to build fast | Blood, `--quick` |
|---|---|---|---|---|
| no change | 0.09 (0.09) | 0.04 (0.05) | 0.11 (0.10) | 0.04 (0.07) |
| an edit in the bar | 31.3 (31.3) | 1.11 (1.45) | 1.09 (1.30) | 0.73 (0.92) |
| an edit in the compositor | 89.9 (89.8) | 1.06 (1.79) | 5.05 (7.03) | 0.91 (1.44) |
| an edit in the fade of the compositor, the bar and the wallpaper | 105 (272) | 1.46 (7.50) | 3.03 (8.36) | 1.22 (6.11) |
| an edit in what only the shell apps share | 45.5 (131) | 1.08 (4.18) | 1.45 (4.06) | 0.82 (3.39) |
| nothing kept | 131 (435) | 55.2 (282) | 57.2 (495) | 20.2 (125) |

Three rounds of Rust for release and of all from nothing, five of the rest, twelve of the last two columns' edits. The third round of Blood as it ships from nothing took 91 s and not 53 or 55, in all rounds less than Rust.

**The edits with `--quick` were measured three times**, seconds, Rust's and Blood's, and in how many rounds Blood took less:

| After an edit in | Beside the builds for release, 5 rounds | By themselves, 12 rounds | With their files out of memory, 8 rounds |
|---|---|---|---|
| the bar | 1.06, 1.17 (3 of 5, level) | 1.09, 0.73 (12 of 12) | 1.35, 1.34 (5 of 8, level) |
| the compositor | 4.89, 1.48 (5 of 5, level) | 5.05, 0.91 (12 of 12) | 5.44, 1.68 (8 of 8) |
| the shared fade | 2.93, 2.25 (3 of 5, level) | 3.03, 1.22 (12 of 12) | 3.36, 4.79 (0 of 8, **lost**) |
| what the apps share | 1.40, 1.84 (2 of 5, level) | 1.45, 0.82 (12 of 12) | 1.73, 2.97 (0 of 8, **lost**) |

Of five rounds a sign test can never say "won". Rust built for release between those rounds, which reads and writes gigabytes: the other two series point to what `--quick` keeps having left the memory then.
By themselves the first rounds are no slower than the later ones, and Blood read next to nothing from the disk. In the last series the kernel was asked to drop what each side keeps
before each edit, with Rust's compiler, but of Blood's only the script that starts it: that favored Blood, which lost two rows all the same. It read from the disk again, MB, medians, Rust and Blood: 472 and 144 for
the bar, 825 and 177 for the compositor, 1,295 and 828 for the fade, 740 and 487 for the apps. All 12 rounds of the series by themselves, in the order they ran:

| Round | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| the bar, Rust | 1.28 | 1.12 | 1.09 | 1.08 | 1.09 | 1.48 | 1.05 | 1.19 | 1.07 | 1.13 | 1.07 | 1.04 |
| the bar, Blood | 0.73 | 0.71 | 0.92 | 0.70 | 0.72 | 1.28 | 0.69 | 1.09 | 0.87 | 0.80 | 0.69 | 0.67 |
| the compositor, Rust | 5.29 | 5.22 | 4.93 | 5.12 | 5.05 | 6.95 | 5.01 | 5.04 | 4.95 | 6.59 | 4.93 | 4.84 |
| the compositor, Blood | 0.99 | 0.95 | 0.87 | 1.14 | 0.87 | 1.28 | 0.92 | 0.93 | 0.90 | 0.89 | 0.87 | 0.89 |
| the shared fade, Rust | 3.31 | 3.31 | 4.76 | 3.05 | 2.92 | 3.43 | 2.94 | 5.60 | 2.97 | 3.02 | 2.89 | 2.93 |
| the shared fade, Blood | 1.31 | 1.22 | 1.24 | 1.24 | 1.15 | 1.23 | 1.21 | 2.14 | 1.14 | 1.29 | 1.14 | 1.17 |
| the apps, Rust | 1.56 | 1.44 | 1.55 | 1.51 | 1.39 | 1.52 | 1.52 | 1.46 | 1.41 | 1.39 | 1.43 | 1.41 |
| the apps, Blood | 0.75 | 0.72 | 0.78 | 0.85 | 0.73 | 1.48 | 1.17 | 0.83 | 1.04 | 0.80 | 0.69 | 0.93 |

**What the first edit of a day waited for.** Blood looks things up all over a few large files that it keeps for each program, about 1.9 GB for nine of them. When they are not in memory, it takes them
from the disk a page at a time, each when it is needed: 32,800 such waits after the edit in the shared fade, with one or two of its threads for each program waiting nearly all the time. Neither clang, the linker,
the shells before it nor `fsync` counted. `blood-build` now reads those files whole beside Blood, and 107 such waits are left. In a trial with Blood alone, five rounds in turns, seconds without and with it:
the bar 1.32 and 0.77, the shared fade 4.74 and 1.55, the apps 2.86 and 0.99. It reads more for that, about 2,050 MB and not 820 for the fade. With the files in memory the difference was within the scatter
of the rounds: 0.79 and 0.70, 1.14 and 1.20, 0.77 and 0.70.

Then once more against Rust, 12 rounds with the files in memory and 12 without (`build-rounds.sh ... edits`); now both sides also lose their compiler, their linker and their sources from memory. In brackets the processor time:

| After an edit in | Rust, in memory | Blood | Sooner in | Rust, from the disk | Blood | Sooner in |
|---|---|---|---|---|---|---|
| the bar | 1.08 (1.30) | 0.74 (0.87) | 12 of 12 | 1.38 (1.30) | 0.99 (0.87) | 12 of 12 |
| the compositor | 5.08 (7.38) | 0.93 (1.48) | 12 of 12 | 5.68 (7.28) | 1.23 (1.40) | 12 of 12 |
| the shared fade | 3.16 (9.11) | 1.37 (7.20) | 12 of 12 | 3.54 (8.72) | 1.79 (6.89) | 12 of 12 |
| what the apps share | 1.50 (4.21) | 0.82 (3.32) | 12 of 12 | 1.76 (3.99) | 1.15 (3.48) | 12 of 12 |
| the bar, Blood as it ships | 1.08 (1.30) | 1.27 (1.65) | 2 of 12, **lost** | 1.38 (1.30) | 1.49 (1.59) | 3 of 12, level |

The disk of this machine is a file on the Mac, which seems to have most of it in memory, for 91 MB came in 6 ms: on a disk of its own each wait is longer, for both. This was not measured there, nor on a Mac, where `blood-build` reads nothing ahead.

- No change, set to build fast, was won in all of 45 rounds of an earlier series (`c0141e22f`). cargo looks at the dates of
  files, `blood-build` reads what is in them and in the programs; for that the shell has a `sha256sum` that uses the processor's own instructions.
- Blood as it ships beside Rust set to build fast, which is less optimized: the edit in the bar is lost (above). The other edits are quicker there too.
- Rust set to build fast is `release` with opt-level 2, 256 parts, no LTO, and all that makes an edit quick.
  `scripts/blood-build --quick` is not optimized at all: its compositor starts in 8.5 ms and not 6.0, and takes 17.3 MB and
  not 13.8. The wallpaper scales a picture in 85 ms and not 18.
- `blood-build` leaves a program alone when its files, those of what it uses, the compiler and the settings are the same.

All tests built and run, three rounds, the bar's five, in brackets the processor time:

| After | Rust (11,293 tests) | Blood (about 2,900 tests) |
|---|---|---|
| nothing kept | 299 (1155) | 82.2 (426) |
| no change | 232 (707) | 19.3 (59.4) |
| an edit in the bar | 241 (727) | 21.9 (67.6) |
| an edit in the shared fade | 296 (1182) | 30.1 (69.1) |
| the bar's tests alone, nothing kept (one round) | 32.6 (107) | 8.03 (28.6) |
| an edit in the bar, the bar's tests alone | 16.7 (16.6) | 1.97 (3.06) |

- The two suites are not of the same size: their rows are how long one waits to hear that all is well, not the cost of a
  test. Blood runs again only what an edit reaches, and some that it always runs; nextest runs all.
- Three tests of Rust's fail on this machine (two of `scootnotify`, one of `scoot-dbus`); why was not looked into.

An edit costs a second only with a store for each program, as `scripts/blood-build` has it: ten programs built in one
store drive each other out of it, and the same edit took 27 to 49 s.

### Blood 0.0.23 and 0.0.24

Seconds by the clock on three cores, medians of 12 rounds in turns, after an edit. "Mended" is with the clang of our own package of the compiler, now blood-nix's, since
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
  the same as starts that kept nothing. In 80 such starts Rust's own index was out of date 44 times. The launcher of `e60480d28` had 240 more such starts: none differed.
- **Passwords with dead keys**: `passwords.txt` has 11, on three layouts, with Compose, damaged tables and Amharic. The lock and
  the login screen take all, though they read the table only at the first key that needs it.
- **The tests notice when it breaks**: `plants speed` plants 156 bugs in what was made faster, and a test fails for each.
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
With its picture a new look takes 350 us **of processor time** in Blood and 370 in Rust, two series of 1,000: level. That is the work, not the wait: by the clock Rust's picture comes up to a tick later (the first part of this page). It was 1,100: a plain area is now
filled 64 bytes at a time behind one check, and the frame lies on 2 MB pages, as Rust's did. That is for every frame that is drawn in memory.

Where the time of another gap goes, of about 230 us in the compositor: whether the files' disks answer 30, the look 22, the config
read and parsed 36, applied 19, windows placed and the log 27, the rest 5, and 93 in the one `send` that wakes who asked. That last is the
kernel's, for Rust too. To give way to the asker before the frame was tried (`sched_yield`): no gain in 40 rounds (25 of 40 at best),
so it was left out. That series had "the same" sooner than Rust in 27 of 40; over all five it is 76 of 140, so level. The fifth, 40 rounds on another
afternoon hour, had 21, 18 and 17 of 40 for the three rows: level again.

## Not won

Level, so not proven either way: the three reloads (their part above), and the rows marked so in the tables. All of them are named at the top.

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

Memory at the start and after 10 s is in the table, 12 rounds. The first picture, 60 rounds against Rust, ms by the clock:

| | Rust | Blood | Less in |
|---|---|---|---|
| Compositor, the first answer | 12.35 | 3.97 | 60 of 60 |
| Bar, the first picture | 2.76 | 2.02 | 60 of 60 |
| Wallpaper, the first picture | 1.77 | 1.53 | 54 of 60 |
| Launcher, the first picture | 2.59 | 1.75 | 58 of 60 |
| Notifications, until the bus knows it | 1.60 | 1.40 | 48 of 60 |

A run some hours before, with the package of `ea793223d` and Rust's programs with their dead folder, had 11.8 and 3.7 (60), 2.7 and 2.0 (59), 2.8 and 2.4 (46), 2.6 and 1.7 (57), 1.7 and 1.5 (49).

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
| `github.py` | The rows on GitHub's machines, against Rust or an older Blood, and the marks in `marks/` |
| `speed.py` | Every program against Rust's: start, memory, use. `STARTS=1` only starts, `COLD=1` from the disk |
| `app-cost.py` | Until the first picture and each step after it, for several builds at once |
| `blend.py` | What a frame costs, and whether both draw the same |
| `shots.py` | 200 screenshots in a row over one connection, at two sizes |
| `others-wait.py` | How long a program waits while another keeps the heaviest frames coming |
| `memory-parts.py` | Where the memory of the quietest programs lies |
| `build-times.py`, `build-rounds.sh` | Building and testing: from nothing, after an edit, again; all rows in turns |
| `popup-kinds.py` | Each kind of the bar's popups, its tooltip and its toast: first, second, closed, from row to row |
| `reload.py` | A reload of the same settings, of another gap and of another look, until it is answered |
| `look-shown.py` | A reload with another look, headless: until the answer, until a client that films has the picture, and the processor time |
| `first-shown.py` | From the start of the launcher and the bar, from a notification and from a bare panel until a client that films sees it |
| `blank-cost.py` | What the compositor takes while a panel rests, draws, or commits nothing new |
| `crowd-cost.py`, `rest-cost.py` | The compositor beside connections that say nothing; a commit and a motion with 1 and 8 windows |
| `order.sh` | Writes the order of functions again |
| `order-age.sh` | Whether the lists are as good as new ones |
| `order-cost.py` | Two builds that differ in it, in turns: memory, page faults, the first picture |
| `launch-index.sh`, `launch-kept.py` | The launcher with 2,000 programs; its index after random changes |
| `notify-frost.sh`, `notify-frost-cost.sh` | Cards over a wallpaper that changes: pictures, and time |
| `bg-copies.sh` | The wallpaper's pictures beside Rust's |
| `bg-kinds.py` | Every kind of picture the wallpaper reads, beside Rust: time, memory, and how far the screens differ |
| `greet-cost.sh` | The login screen, from its first sign of life |
| `plants speed` | Plants bugs in what was made faster |
