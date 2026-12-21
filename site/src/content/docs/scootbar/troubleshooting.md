---
title: scootbar troubleshooting
description: "Bar symptoms and their fixes — placement, fonts, modules, the daemon."
---

## Symptoms

- *Bar missing on the second monitor.* Check `--outputs` and the file's
  `outputs` (default `all`) against `scoot msg outputs`. Then
  `scootbar msg layout`: where each module is, per output.
- *Bar won't start: font.* With modules placed the bar needs a font:
  `--font` a path, or the first well-known file found; with neither it
  refuses, saying how to give one. A bar with no modules needs none.
  See [Fonts](./configure.md#fonts).
- *Bar won't start: unknown module / unknown key.* A module id the
  build doesn't carry (a `features` list without it) is a usage error
  naming it; a config table for an unbuilt `button`/`push`/`exec` is
  refused the same way. Rebuild with the feature or drop the table.
- *Config change did nothing.* Flags win over the file, at start-up
  and on reload — a flag you forgot still overrides the file's value.
  `scootbar msg reload` re-reads the file; the NixOS/Nix unit restarts
  on a changed config automatically.
- *Two bars / second one refuses.* One daemon per display holds the
  control socket: pick the unit *or* autostart, not both. The second
  start is refused; the unit then retries every two seconds.
- *Module shows nothing / click does nothing.* `scootbar msg query`
  shows every placed module's state; `scootbar msg layout` shows where
  each is. A `push` the bar refuses names why (usually a module not
  placed yet). Pointer behavior per module is in
  [Pointer input](./modules.md#pointer-input).
- *Popup won't open / tooltip never shows.* Popups come from the
  module's own state ([Popups](./modules.md#popups)); tooltips wait
  `tooltip-delay` (default 500 ms, `0` is off — [Tooltips](./modules.md#tooltips)).
  A tooltip that can't open, or can't redraw while it shows, says why on
  stderr, as `scootbar: tooltip: not shown: <why>`, and stays hidden
  until the pointer leaves the module. Each kind of failure line is
  limited to one a second: a second failure within that second is
  counted, not named, as `(N more since)` on the next line.
- *Out of memory: the bar says `out of memory: cannot allocate N bytes`
  naming an icon image or a font, or an icon is blank.* The bar runs under
  an address-space limit (`ulimit -v`, systemd's `LimitAS=`) or strict
  overcommit (`vm.overcommit_memory=2`). A font or icon that does not fit
  is refused naming the file, a tray icon is left out, and a glyph that
  cannot be drawn is blank and tried again; a tighter limit can still end
  the bar. Give it address space rather than shrinking the config:

```sh
prlimit --as --pid "$(pidof scootbar)"   # the bar's address-space limit
cat /proc/sys/vm/overcommit_memory       # 2 means strict overcommit
```

  Raise or drop the `LimitAS=` line that starts it (or start it with
  `ulimit -v unlimited`).
- *Bar vanished after the compositor restarted.* The bar exits with
  status 1 when the compositor goes away and does not reconnect. The
  unit starts it again after two seconds; run by hand or from
  `[autostart]`, it stays gone until started again. See
  [When the bar exits](./index.md#when-the-bar-exits).
- *Crash on start before the compositor.* The unit retries every two
  seconds until `WAYLAND_DISPLAY` is imported — a failed first start is
  normal, not an error.

## Diagnose without running

```sh
scootbar daemon --check
```

Validates the config, the flags over it, the modules and the font —
as a start does them, with no compositor and nothing written. A file
with an unknown key is refused by name. (Full detail in [CLI
reference](./cli.md#--check-validate-without-running).)
