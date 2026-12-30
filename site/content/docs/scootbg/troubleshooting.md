---
title: scootbg troubleshooting
description: "Wallpaper symptoms and their fixes — images, links, outputs, restore."
url: /scootbg/troubleshooting/
sidebar_label: "Troubleshooting"
order: 9
---

## Symptoms

- *`set` says no such file / not an image / too large.* The file must
  exist, be a regular file, and start as PNG, JPEG, GIF or WebP (told apart
  by content, not name); images over 16384×16384 pixels are refused.
  Every output keeps what it showed.
- *`set` refuses an animation past the size cap.* At most 64 frames and
  64 MiB of frames; pass `--no-animate` to show the first frame as a
  still. After a restart the caps are checked again, so the output loses
  that wallpaper until the next `set`.
- *A link won't show.* `set` prints the reason; the messages and fixes
  are in [Wallpaper from a link](./from-url.md#a-wallpaper-from-a-link).
- *Image not filling the screen.* Check `--mode`: `fill` covers and
  crops (the default), `fit` letterboxes with `--fill`, `stretch`
  distorts, `center` draws unscaled, `tile` repeats. A 20,000,000×1
  strip with `fit`/`stretch` is a drawing error — `fill`, `center` or
  `tile` show it.
- *Wrong output / unknown output.* `set --output NAME` names a
  connector `query` lists; a name no output has right now is an error
  (exit 1) changing nothing.
- *Restore lost it.* `query` reports `"saving":false` while saving is
  off (unreadable state file, or a newer version's format — stderr
  names which file to remove or fix). A saved image that moved is
  skipped with a warning until the file is back; a saved *link*
  re-downloads instead. See [Restore](./restore.md).
- *A second daemon / stale socket.* One daemon per display; a second
  `scootbg daemon` refuses while one runs, and a socket left by a dead
  one is replaced.
- *A transition lands at once, is refused, or has a soft edge.* See the
  symptoms at the end of [Transitions](./transitions.md).

- *Out of memory: `scootbg` exits with `memory allocation of ... bytes
  failed`, or a draw fails with `Cannot allocate memory`.* The daemon
  runs under an address-space limit (`ulimit -v`, systemd's `LimitAS=`)
  or strict overcommit (`vm.overcommit_memory=2`). A draw that scales the
  image checks for memory first: `set` exits 1, `query` reports
  `draw_failed: true` with `draw_error: "out of memory: cannot allocate
  ... bytes for scaling"`, and the output keeps what it showed. Decoding a
  huge image can still end the daemon. Check the failed draw, then the
  limit:

```sh
scootbg query        # draw_failed, draw_error: what the draw needed
prlimit --as --pid "$(pidof scootbg)"   # the daemon's address-space limit
ulimit -v            # your shell's (a daemon started here inherits it)
cat /proc/sys/vm/overcommit_memory   # 2 means strict overcommit
```

  Give the daemon address space: raise or drop the `LimitAS=` line that
  starts it (or start it with `ulimit -v unlimited`), rather than
  switching the machine to strict overcommit.
- *Nothing applied from scoot.* Check the `[wallpaper]` section
  ([The `[wallpaper]` section](./index.md#the-wallpaper-section)): an
  unknown key or wrong-typed value refuses the section (the rest of the
  file still applies); `command` naming nothing warns and retries next
  reload. And leave `scootbg daemon` out of `[autostart]` —
  `apply-config` starts it.

## Diagnose with query

```sh
scootbg query
```

`draw_failed: true` tells a failed draw apart from a `clear`;
`draw_error` says why; `shows` names what's on screen (with `url`
beside `image` for a download); `saving` and `profile` name the state
behind [Restore](./restore.md). Exit statuses: `0` done; `1` no
daemon, unknown output, unshowable image, or drawing failed; `2`
usage error.
