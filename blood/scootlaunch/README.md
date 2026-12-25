# scootlaunch: the launcher

`launch` decides in which order the ways to start a program are tried, and `start` does it. `ui`, `layout`, `lines` and `cards` are
the panels without a screen; `panel`, `draw` and `picture` put them on one. `switcher` and `feed` follow scoot's socket. `looks/` is
the gallery (`--looks`). `rank`, `exec`, `history` and `kept` are the core that `--list` and `--query` show.

- What was read of the desktop files is kept (`kept`) and checked against each file it came from, `TryExec` programs included,
  before any of it is shown.
- Counts are not lost when launchers start at once: the history is written under a lock.
- The keymap is read once the first picture is shown and nothing else waits; a key that comes earlier is kept and reads it.
- When a start fails, the panel and the answer say why.
- `pkg/fuzzy` is not used: it orders matches otherwise than Rust.
