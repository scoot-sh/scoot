---
title: Restore
description: "The wallpaper comes back at the next start: profiles, state files, and what survives."
url: /scootbg/restore/
sidebar_label: "Restore"
order: 5
---

## Restore

**The wallpaper is restored at the next start.** Every `set` and `clear`
is saved, per output, in a state file, `$XDG_STATE_HOME/scootbg/PROFILE`
(`~/.local/state/scootbg/PROFILE` when `XDG_STATE_HOME` is unset or not
absolute), and `scootbg daemon` shows it again when it starts. Stopping
the daemon, by `scootbg kill`, a signal such as SIGTERM, or logging out,
first waits up to 2 seconds for the last save, or up to 4 when several
profiles are still being saved; if the disk takes longer, that change can
be lost, and stderr says so.

- **A profile, not a display, names the state.** `--profile NAME` picks
  it (default `default`): 1 to 64 of `A-Z a-z 0-9 . _ -`, not starting
  with `.` and without `..`. Wayland display names are not stable across
  sessions, so give each session its own profile (a sway autostart can
  pass `--profile sway`) and they never restore each other's wallpaper.
  Two sessions sharing a profile share its state, the last change
  winning.
- **What survives:** a choice for an output that is not plugged in now
  stays saved and comes back with it; `set` without `--output` replaces
  every per-output choice. Workspace mappings are saved with their
  transitions. At most 256 per-output choices are kept; past that, the
  least recently set go first, with a warning.
- **A saved image that is gone** (moved, deleted, on a disk not mounted
  yet) is skipped with a warning, and that output shows the compositor's
  own background; it is restored once the file is back. A saved link is
  downloaded again if its cache file is gone.
- **`--no-restore`** starts with nothing shown. The state is kept, and a
  `set` or `clear` updates it as usual.
- **A state file it cannot use never stops the daemon.** A malformed line
  is skipped with a warning. A file that is not a state file restores
  nothing and is replaced at the next save. A newer scootbg's format, or
  an unreadable file, restores nothing, and **saving is off until the
  daemon restarts**: `set` still works on screen, stderr says which file
  to remove or fix, and `scootbg query` reports `"saving":false`. The
  format is documented in
  [`state.blood`](https://github.com/scoot-sh/scoot/blob/main/blood/scootbg/state.blood).
- **A state directory** that is someone else's, or writable by its group
  or others, is a warning at start-up.
