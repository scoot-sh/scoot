# scootlaunch in Blood

The launcher lists, starts and remembers programs, and shows Rust's panels: the
launcher itself, `--windows`, `--switcher`, `--dmenu` and `--run`. It matches
Rust from outside and costs less to open and to use. `--looks` waits for
`scoot-look`: use the Rust program for it. How apps are drawn was decided in
`UI-TRIAL.md`, which also covers the core (reading, ranking, options).

## What is there

| Where | What |
|---|---|
| `scootlaunch/launch`, `start` | the order in which ways to start are tried (pure), and doing it: D-Bus activation, scope, environment, token, terminal, history |
| `ui`, `layout`, `lines`, `cards` | pure cores: list with typing, places, a script's lines, the switcher's row |
| `panel`, `draw`, `picture` | the panel's loop and its painting, part by part |
| `switcher`, `feed` | the window switcher, fed by scoot's socket |
| `toggle`, `others`, `look` | one panel at a time, commands and windows, `look/launch.toml` |
| `scootui.draw.panel` | field, password, row with marks, tile, panel ground, for the greeter and the bar's popups too |
| `scootui.{fonts,fontconfig,icons,token,windows}` | font lookup, icon themes (PNG, SVG), activation tokens, the list of open windows |
| `scootkit.{program,shrink}` | starting a program that outlives us, making pictures smaller |

## Proven

All against the Rust program, with Rust against itself as the control.

- `bench/launch-panel.py`: 62 cases (typing, keys, pointer, starting, errors, looks,
  `--run`, `--dmenu`, `--windows`), at scales 1, 1.5 and 2: pictures, output, exit
  code, what was started, focus. All the same but one: how a look file that is not
  TOML is described. With `FONT_DIRS` and `FAMILIES`, 12 more for fonts by family
  and weight (static, variable, TrueType and CFF): none differ.
- `bench/launch-switcher.py`: 12 scenes with nine windows at the three scales: 36
  cases, none differ.
- `bench/launch-ends.py`: 40 ways to end (no display, bad paths, a second launcher,
  the compositor or only its socket going): same exit codes. Two differ in words,
  and "no compositor" is more exact on purpose, which the script allows for.
- `bench/launch-start.py`: 30 starts against a played bus and a private
  `dbus-daemon`: one differs, because Blood says why a program did not start.
- 150 launchers killed while writing: no torn history.
- `bench/launch.py`: 4,282 runs of the core on random and damaged input: no difference.
- 67 tests in `scootlaunch`, 60 in `scootui`. Random orders of events are checked for
  the list, cards, feed and layout; look files, font configuration, messages,
  pictures and fonts are read damaged. Going through rows or cards allocates nothing.
- `bench/planted/launch-panel.txt`: 37 bugs planted, all caught, 31
  by the tests and 6 by the comparisons. For nine of them a test or a case had to be
  added first.

## Measured

2026-12-24, 6-core aarch64 VM shared with others, load 3 to 9. Each figure is a
median; where there are two, of the calmest and the busiest run. CPU is the
program's own.

| | Blood | Rust |
|---|---|---|
| Open the launcher, 200 programs: CPU | 6.4 to 8.1 ms | 7.6 to 9.4 ms |
| Typed key | 0.17 to 0.29 ms | 0.57 ms |
| Step down | 0.11 to 0.21 ms | 0.48 to 0.51 ms |
| Wheel | 0.13 to 0.15 ms | 0.47 ms |
| Memory (PSS), open, used | 3.1, 3.8 MB | 3.9, 4.3 MB |
| Private dirty memory | 1.04 MB | 1.03 MB |
| Switcher: open | 1.0 to 1.2 ms | 0.8 to 1.4 ms |
| Switcher: step | 0.5 to 0.7 ms | 0.6 to 0.9 ms |
| Switcher: memory waiting, open, closed again (2026-12-25) | 1.4, 1.7, 1.5 MB | 2.7, 3.2, 3.0 MB |
| Release build from nothing, after an edit | 20.9 s, 3.8 s | 212 to 231 s, 111 to 184 s |
| Tests from nothing, after an edit | 12.4 s, 4.4 s | 306 s, 105 s |
| Program | 2.4 MB | 3.3 MB |

The switcher's opening is a tie: which is ahead changes from run to run.

Again on 2026-12-25, in turns with Rust on quiet cores: the start took 1.75 ms against
2.08 (less in 38 of 40 rounds; 27 of 40 in a noisier run), the first key 0.26 to 0.35 ms
against 0.38 to 0.47. **The keys after it are behind Rust**: the mean of the first 16 was
less in only 11 of 40 rounds, 0.26 to 0.30 ms against 0.21 to 0.29. In that same test,
which starts the launcher a second time, the start was less in only 12 of 40.

The trial's panel took 47 ms and 8 MB. What helped, for every app:

- Fonts: outlines stay in the file until a letter is wanted (`Text.lean`).
- The panel is painted one row at a time into one small buffer, not kept whole.
- No huge pages for a small heap (`scootkit.sys.small_pages`).
- The keymap is read once the first picture is shown and nothing else waits, so neither
  the start nor the first key pays for it. A key that comes earlier is kept and reads it.
  The compose table is read at the first dead key.
- Only the icons in sight are read, and icon folders that are not there are skipped.

## SVG icons

`scoot-svg` draws them. It is our own, written from the SVG specification, because
Blood's `svg` has no clips, masks, filters or round gradients. `scootsvg.draw(file, side)`
gives pixels or says why not.

What icon themes use was counted first, in files of Adwaita (716), breeze (7,859) and
Papirus (44,149):

| Used by | Files |
|---|---:|
| `style` attributes; CSS (only `.class`) | 47,416; 14,928 |
| opacity of a group or shape; of a fill | 34,760; 5,218 |
| `currentColor`; transforms | 14,782; 13,716 |
| strokes; round or square caps; joins; dashes | 8,643; 3,734; 3,336; 438 |
| straight gradients; round ones; reflected | 1,516; 92; 10 |
| `use`; clips; masks | 257; 59; 20 |
| filters: color matrix, blur, offset, flood, composite, blend | 45: 21, 28, 2, 2, 1, 1 |
| a PNG inside | 5 |

All of these are drawn, and merge and drop shadow. So are patterns, markers and an SVG
in an `<image>`, which no theme uses but a program's own icon may. Text (6 files) is not:
the Rust launcher loads no fonts for icons and shows none either. Left out:
`vector-effect` (6), other filters, other CSS selectors than `*`, a name, a class and an
id, and JPEG inside.

**Icons are foreign files.** Nothing outside the file is read, and a file may have 512 KB
in the launcher. One `Budget` per drawing counts work and memory. Every list that grows and
every walk over one asks it first, and what is drawn in a pattern, a marker or an inner
SVG spends the same budget. A file that asks for more is refused: the launcher shows the
letter and writes one line, `icon PATH: too much work`, to its log.

`bench/svg-hostile.py` draws 137 small files made to take long or much memory. At 16 and
48 pixels none took more than 40 ms or 22 MB; at 256 pixels the slowest took 0.22 s,
since Adwaita's `user-trash-full` takes 0.06 to 0.17 s there and has to be drawn. The heaviest real icon,
Adwaita's `preferences-desktop-appearance-symbolic` (PNGs of 1024 by 800), takes 27 to 33 ms.
Of 52,724 icons none is refused at any of nine sizes from 16 to 512. Tests feed it loops,
bombs of `use` and entities, huge numbers and 4,000 damaged files.

**Against Rust's drawing** (`bench/svg-icons.py`, resvg 0.50; the Rust launcher has
0.48), every icon of the three themes, at 16, 24, 32, 36, 48, 64, 72, 96 and 128 pixels.
An icon counts as different with one pixel off by more than 48 of 255 away from an edge.

- 52,385 files. At most 131 of them differ at any one size (96), and 13 to 20 at sizes up to 48.
- All but 15 of those are the same as Rust's own picture drawn eight times as large and
  made small: Rust looks at four lines in a pixel and loses what is thinner. Blood looks at eight.
- Of the 15, thirteen have a hole or notch in Rust's picture where a line bends tighter
  than it is wide. On 250 made up curves held against exact ones no pixel of Blood's was
  wrong; Rust had 0 and, on 250 others, 19.
- The other two begin a style with `;`, and Rust leaves out what follows (`ibus-anthy` is black).
- Up to 19 icons that are not square were not compared: resvg's program stretches them.
- On average pixels differ by 0.2 of 255 (128 pixels) to 3.4 (16 pixels), all at edges.

- The 17 icons that programs on the test machine bring themselves: only `htop` differs, and
  is the same as Rust's drawn large. Those showed what the themes did not: a filter that
  only just covers its shape lost the shape's edges, and thirty of them were too much work
  at 1024 pixels. Now a filter takes in whole pixels and works on nothing else.

- Patterns, markers and drawings in drawings: 144 files made for it (`bench/svg-cases.py`),
  at 48 and 96 pixels. Two rules differ, in 15 of them, where ours are the specification's: beside
  a piece without length, and where a curve's first handle lies on its start, a marker
  takes the direction of the line that is seen. The others differ by up to 8 pixels, at
  edges, but for one half clear picture that Rust cuts off on one side.

In the launcher itself (`bench/launch-icons.py`, 39 icons at three scales) the worst icon
is 2.1 of 255 off on average; it was 8 before.

**Cost** (`bench/svg-cost.py`), 351 icons, each in a process of its own, best of five:

| Side | Rust, median and slowest | Blood | Memory over an empty drawing, Rust | Blood |
|---|---|---|---:|---:|
| 16 | 120, 460 µs | 32, 190 µs | 688 KB | 48 KB |
| 24 | 130, 420 | 37, 227 | 560 | 60 |
| 32 | 140, 500 | 42, 237 | 560 | 64 |
| 48 | 150, 670 | 49, 252 | 688 | 128 |
| 64 | 160, 550 | 57, 264 | 560 | 128 |
| 96 | 210, 790 | 86, 361 | 560 | 64 |
| 128 | 220, 940 | 109, 427 | 688 | 256 |

No icon is slower at any size. In 48 of the 2,457 cases Blood takes up to 136 KB more
over its empty drawing than Rust; the whole process is always smaller (an empty drawing
is 1.9 MB against 4 to 4.2 MB). Rust is resvg's program here, not the launcher.

## What Blood made better

- Counts are not lost: 24 launchers at once count 24, 24, 24; Rust 17, 17, 21.
- When a start fails, the panel and the answer say why.
- The allocation budgets found that every painted row copied its name, hint and
  letter.
- About 3,400 lines and 1,100 of tests, against 31,600 of Rust, which has `--looks` and
  its own tests in it.

## Still shaped like Rust or missing

- `--looks`, `--looks-msg`, shadows and motion are in `WEAR.md`.
- Starting through a systemd scope was checked against a played bus, never a real
  systemd. Not run on real hardware or in the user's session.
- Fonts: no CFF2 (variable CFF), and no letters put together of two, which only old CFF
  fonts have. Large CFF fonts made of several parts (Noto CJK) are read but none was at
  hand to try.
- Buttons are not in `scootui` yet: the launcher has none.
- Limits, wording and measures are Rust's, since they can be seen.

## Bugs found in Rust

Those of the core are in `UI-TRIAL.md`. Seen happening:

1. Launchers that start at once lose counts in the history.
2. One that is killed while writing leaves `history.tmp.PID` behind.
3. A failed start says "see stderr" instead of the reason.
4. An error that is shown for 2 s stays until something else happens.
5. When the panel gets shorter, old pixels stay outside its lower corners.
6. A second launcher, or one started without a compositor, is told little: "Could not
   find wayland compositor", without where it looked.

From the code only: the switcher works out how many cards fit with the output's
scale rounded up, so at 1.5 it shows fewer than there is room for.
