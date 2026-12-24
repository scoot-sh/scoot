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
- `bench/launch-plants.py ... launch-panel-plants.txt`: 37 bugs planted, all caught, 31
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
| Switcher: memory waiting, open, closed again | 2.3, 3.0, 2.7 MB | 2.6, 3.3, 3.1 MB |
| Release build from nothing, after an edit | 20.9 s, 3.8 s | 212 to 231 s, 111 to 184 s |
| Tests from nothing, after an edit | 12.4 s, 4.4 s | 306 s, 105 s |
| Program | 2.4 MB | 3.3 MB |

The switcher's opening is a tie: which is ahead changes from run to run. The first
key costs about 0.9 ms more than the others, for the keymap is read only then.

The trial's panel took 47 ms and 8 MB. What helped, for every app:

- Fonts: outlines stay in the file until a letter is wanted (`Text.lean`).
- The panel is painted one row at a time into one small buffer, not kept whole.
- No huge pages for a small heap (`scootkit.sys.small_pages`).
- The keymap is read at the first key, the compose table at the first dead key.
- Only the icons in sight are read, and icon folders that are not there are skipped.

## What Blood made better

- Counts are not lost: 24 launchers at once count 24, 24, 24; Rust 17, 17, 21.
- When a start fails, the panel and the answer say why.
- The allocation budgets found that every painted row copied its name, hint and
  letter.
- About 3,400 lines and 1,100 of tests, against 31,600 of Rust, which has `--looks` and
  its own tests in it.

## Still shaped like Rust or missing

- `--looks` and `--looks-msg` say so and exit 1.
- A look that asks for a shadow or motion is read without complaint but gets neither.
  No look does by default.
- SVG icons are drawn by Blood's `svg`: no clips, masks or filters, and radial
  gradients become straight ones. Most are within 3 of 255 of Rust's on average,
  the worst (GTK's ".Devel" icons) 8.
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
