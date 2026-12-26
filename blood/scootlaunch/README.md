# scootlaunch: the launcher

`launch` decides in which order the ways to start a program are tried, and `start` does it. `ui`, `layout`, `lines` and `cards` are
the panels without a screen; `panel`, `draw` and `picture` put them on one. `switcher` and `feed` follow scoot's socket. `looks/` is
the gallery (`--looks`). `rank`, `exec`, `history` and `kept` are the core that `--list` and `--query` show.

- What was read of the desktop files is kept (`kept`) and checked against each file it came from, `TryExec` programs included,
  before any of it is shown.
- Counts are not lost when launchers start at once: the history is written under a lock.
- The keymap is read once the first picture is shown and nothing else waits; a key that comes earlier is kept and reads it.
- Desktop files are anyone's. One may have 64 KB, all that are read at a start 32 MB together (what is `kept` is not read again), and
  one whose keys are made to be slow to tell apart is skipped with a note.
- Only a row's icon is drawn from an SVG, at 1.2 times the font's size, by the thread that answers keys: 31 pixels as shipped at
- An icon is looked for in at most 2,048 folders that are there, of the theme and those it builds on, and in as many of hicolor. Twelve themes of 1,000 folders each took 41 ms for each icon that is nowhere, and take 7 ms.
  scale 2. A file made to be slow costs 43 ms at most up to 48 pixels, and 0.28 s at 256, for which the font would have to be 107.
- `bench/speed/app-cost.py launcher` measures a start up to the first picture, and the keys.
- When a start fails, the panel and the answer say why.
- `pkg/fuzzy` is not used: it orders matches otherwise than Rust.
