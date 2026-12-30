---
title: scoot overview
description: "What the compositor does, how scrolling columns work, and how to launch it."
url: /scoot/
sidebar_label: "Overview"
order: 1
section_title: "scoot"
section_order: 4
section_hint: "The compositor"
section_group: "Apps"
---

scoot is the compositor: the process that draws every window, takes
every input, and arranges windows in sideways-scrolling columns. The
bar, the wallpaper daemon and the desktop profile are separate pieces
that talk to it. This section covers the compositor itself: launching,
configuring and driving it.

## How scrolling columns work

Windows sit in **columns**; columns form a **strip** that scrolls
sideways. A new window never covers an old one: the strip grows and the
view follows:

```text
┌────────┐  ┌────────┐  ┌────────┐
│ term 1 │  │ term 2 │  │ term 3 │  ◀── you are here
└────────┘  └────────┘  └────────┘
◀────────── the strip scrolls ──────────▶
```

- Focus follows position: `Super+h` / `Super+l` walk columns,
  `Super+j` / `Super+k` walk windows stacked inside one column.
- `Super+1`…`Super+9` jump to workspaces; each workspace is its own
  strip, each output its own set of workspaces, and nothing scrolls across
  a monitor boundary.
- `Super+r` cycles the focused column's width through
  `[layout] column_widths`.
- Dialogs, transient windows and fixed-size windows float above the
  strip instead of tiling ([Windows](./windows.md)); everything else
  tiles, always.

No titlebars: the focused window gets a colored ring drawn
around it in the layout's own gap ([Appearance](./appearance.md)).

![scoot running: columns of windows with the focus ring](/images/screenshot.png)

## Launch it three ways

The backend flag chooses how scoot *presents* what it drew (the
*renderer* flag (pixman or GLES) chooses what draws it; see
[Backends and rendering](./backends.md)):

| Flag | What happens | Use it to |
|---|---|---|
| `--nested` | scoot runs as a window inside your current desktop | try everything safely; the host owns size and scale |
| `--tty` | scoot drives real DRM/KMS hardware on a console | daily-drive on hardware |
| `--headless` | no display at all; `scoot msg screenshot` reads the framebuffer | agents, tests, screenshots |

```sh
scoot --nested -- foot        # a window with a terminal in it
scoot --tty -- foot           # the whole console, from a VT
scoot --headless -- foot      # nowhere visible; screenshot it
```

Everything after `--` is one program and its arguments, run once the
session is up ([Starting a session](#starting-a-session)). `scoot
--print-default-config` prints a starting config file
([Configure](./configure.md#the-config-file)).

| Flag | Type | Default | Meaning |
|---|---|---|---|
| `--width N`, `--height N` | int | `1600x1000` | the `--headless`/`--nested` output size, 1–65535 per axis. Out of range is a startup error naming the range. Under `--headless`, an `[[outputs]]` entry's `mode` overrides it for the output it names (`--nested` ignores every entry: the host owns the size). |
| `--outputs N` | int | `1` | how many outputs `--headless` creates, 1–8, laid left to right. Outside `--headless` it is ignored, with a warning when `N` is not 1. |
| `--renderer cpu\|gpu\|auto` | enum | `auto` | which renderer composites each frame: `auto` picks the GPU renderer on real hardware and the CPU renderer everywhere else (config: `[renderer] backend`). An explicit `cpu` or `gpu` always wins. |
| `--gpu PATH` | path | automatic search | which DRM device `--tty` drives (config: `[tty] gpu`). Ignored with a warning outside `--tty`. |
| `--mode WxH` | mode | connector preferred | which connector mode `--tty` picks. Ignored with a warning outside `--tty`. An `[[outputs]]` entry's `mode` overrides it per connector. |
| `--xwayland` | switch | off | run an XWayland server so X11 apps get a `DISPLAY` (config: `[xwayland] enabled`; either turns it on). Needs an `xwayland` build; without one it warns and runs Wayland-only. |
| `--socket PATH` | path | `$SCOOT_SOCKET`, else `$XDG_RUNTIME_DIR/scoot.sock` | where the IPC control socket lives. |
| `--config PATH` | path | `$XDG_CONFIG_HOME/scoot/config.toml` | load this TOML file instead of searching. |
| `--version` | switch | — | print `scoot <version> (ipc protocol <N>)` and exit; needs no compositor. |
| `--help` | switch | — | usage, every request and every action, plus examples, exit codes, environment and see-also (with `help <topic>` per topic and `--help --json` for the machine-readable form). |

`scoot msg REQUEST` is the remote-control client. Everything under
`REQUEST` is documented in [scoot msg](../msg/index.md), not duplicated here.
`scoot record [--output NAME]` records an output of the running session
as 60 fps video on stdout ([Recording a headless
session](./backends.md#recording-a-headless-session)).

### Starting a session

Two routes start programs inside the session, and they combine:

**The session script** is the `-- COMMAND...` flag: everything after
`--` is one program and its arguments, run once the session is up with
`WAYLAND_DISPLAY`, `SCOOT_SOCKET` and the session environment already
set. Use it when you need ordering, conditionals or `wait`:

```sh
#!/bin/sh
# ~/bin/session.sh
scootbg daemon &      # a wallpaper, on the background layer
scootbar daemon &     # a bar, on the top layer
mako &                # a notification daemon
exec foot             # the terminal the session starts with
```

```sh
scoot --tty -- ~/bin/session.sh
```

scoot does not wait on the script or exit when it exits, and it restarts
nothing that dies; restarting a crashed bar is a service manager's job.

**`[autostart]`** is for programs with no ordering or conditionals, as
action strings in the config file. Entries run first, in file order,
then the `--` command. Spawning the same bar in both places yields two
bars, so pick one route per program.

**Logging in through a greeter** runs `scoot-session` (shipped beside the
binary, started by the login screen's session entry) instead of `scoot
--tty` directly. It refuses a second login while a session is live, cleans
up after a crashed one, imports the login environment into the user manager
and D-Bus activation, and reaches `graphical-session.target` only once the
compositor answers, so units that need the display start with it set.
Logging out ends the session at once. A NixOS switch mid-session does not
end it: a new compositor build takes over at the next login. When scoot
exits, the session's units stop with it.

> **Symptom:** the login screen comes back about a second after you log in.
> The launcher refused the login; read why with `journalctl -b -t
> scoot-session`. Two new `wayland-<number>` sockets under
> `$XDG_RUNTIME_DIR` mean a second compositor started in the same login.

> **Symptom:** a login is refused as already running, but no session is up.
> A crashed session's units can outlive it; log in again and the launcher
> clears them. If it keeps refusing, clear them from a console with
> `systemctl --user stop scoot.service scoot-session.target`.

Without a user manager the launcher runs a bare `scoot --tty`: a session
with no session integration, not a failure. For TTY autologin, which never
starts the user manager, the journal (`journalctl -b -t scoot-session`)
names the fix (`users.users."you".linger = true`, or a greeter). See
[Without a greeter (TTY
autologin)](../desktop/login.md#without-a-greeter-tty-autologin).

Environment scoot reads: `$XDG_RUNTIME_DIR` (required; a missing one
is a one-line startup error), `$SCOOT_SOCKET`, `$XDG_CONFIG_HOME`,
`$XCURSOR_THEME`, and the session locale for typing. Environment scoot
exports to what it spawns: `$WAYLAND_DISPLAY`, `$SCOOT_SOCKET`,
`$XCURSOR_THEME`, `$XCURSOR_SIZE`, `$XDG_CURRENT_DESKTOP=scoot`
(always), `$XDG_SESSION_TYPE=wayland` and `$XDG_SESSION_DESKTOP=scoot`
(where unset; on a logind seat logind sets both and the compositor
keeps its values), a fresh
`$XDG_ACTIVATION_TOKEN`, and `$DISPLAY` while XWayland runs.
`scoot-session` always exports `XDG_SESSION_TYPE=wayland` to the user
manager and every app; Chrome needs it to share your screen through the
portal.

Portals need the display exported into D-Bus activation's environment.
`scoot-session` and the home-manager module do this; a session you start
by hand needs:

```sh
# systemd session started by hand (a session script, not the launcher):
dbus-update-activation-environment --systemd WAYLAND_DISPLAY XDG_CURRENT_DESKTOP XDG_SESSION_TYPE
# s6 / seat without a user manager (the webtop target):
dbus-update-activation-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP XDG_SESSION_TYPE
```

`resources/scoot-portals.conf` sends `ScreenCast` and `Screenshot` to the
`wlr` portal and everything else to `gtk`. Install it as
`scoot-portals.conf` in `~/.config/xdg-desktop-portal/`,
`/etc/xdg-desktop-portal/` or `/usr/share/xdg-desktop-portal/`
(xdg-desktop-portal 1.17+).

### More than one output

`--headless --outputs N` gives a session N virtual outputs, so you can test
per-output behavior without a second monitor. Each output, virtual or a
`--tty` monitor, has its own workspaces and strip, its own bars' exclusive
zones, its own scale, and its own screenshot (`scoot msg screenshot
--output 2`). New windows open on the output under the pointer. Scales,
positions and moving between outputs are on [Outputs](./outputs.md).

Next: [Configure](./configure.md) covers the config file, reload, and what happens when the file is wrong.
