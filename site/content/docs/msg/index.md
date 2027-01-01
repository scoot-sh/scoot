---
title: Drive scoot over IPC
description: "The IPC socket, the rules agents need, and the map to requests, actions, events and screenshots."
url: /msg/
sidebar_label: "Overview"
order: 1
section_title: "scoot msg / IPC"
section_order: 5
section_hint: "Drive it from scripts and agents"
---

Every keybinding action, and typing and clicking, is also a request on a
Unix socket. `scoot msg` sends them; it is part of the compositor
binary, with nothing else to install. This section is the reference for
scripts and for agents doing computer-use tasks:

- [Requests and replies](./requests.md): every request, `type` vs `key`,
  and every reply field.
- [Actions](./actions.md): every layout action and its arguments.
- [Events](./events.md): subscribe instead of polling.
- [Screenshots](./screenshots.md): capture outputs reproducibly.
- [IPC troubleshooting](./troubleshooting.md): what the socket refuses.

The binary documents itself too: `scoot msg --help` (topics `requests`,
`actions`, `exit-codes`, `environment`; `help <verb>` for one verb) and
`scoot msg --help --json` for the machine-readable form (see [Generated
CLI pages](../reference/cli.md)). The socket takes verbs literally.

## The socket

The socket can inject any keystroke, so it is privileged. It lives at
`$XDG_RUNTIME_DIR/scoot.sock`, is created `0600` and serves only
connections from the compositor's own user. A missing
`$XDG_RUNTIME_DIR` is a startup error.

Override the path with `$SCOOT_SOCKET` (read by the compositor and
`scoot msg`) or `--socket PATH` on the compositor. Two compositors at
once need a socket each.

`scoot msg` opens one connection per invocation and prints an `error`
reply with a non-zero exit. To send many requests, pipeline them on
*one* connection. `scoot msg` also builds on a Mac (client-only there),
so a Mac can drive a compositor running in a VM.

## Rules an agent needs

**Window focus and keyboard focus are separate.** The `focused` flag in
`scoot msg windows`, the focus ring and `scoot msg action focus-*` all
mean the *window*. A layer surface holding the keyboard (the
scootlaunch panel, a `fuzzel` or `wofi` menu, a bar's search field)
never appears there, and no request reports one: `windows` reports
where focus returns once it goes away. While a launcher is up,
`type` and `key` go to the launcher, while `windows` still names the
window behind it. To reach one window whatever has the keyboard, use
[`to-window`](./requests.md#input-for-one-window).

The focus actions take the keyboard back from a *click-focused*
(`on_demand`) layer surface, so afterwards keystrokes go to the window
`windows` reports as focused. They are `focus-column`,
`scroll-view-to-column`, `focus-window`, `focus-window-id`,
`focus-workspace`, `focus-workspace-index` (with or without
`--output ID`), `focus-output`, `focus-output-index`,
`focus-output-left`, `focus-output-right` and `toggle-floating-focus`. A
`focus-window-id` naming no window is a miss: it answers `ok` and
changes nothing, keyboard included. One naming a window covered by its own
fullscreen or maximized dialog lands on the dialog, which `windows` then
reports as focused ([covering dialogs](../scoot/protocols.md#floating-windows)).
Every other action (`move-*`, `close`, `spawn`, the width, fullscreen,
maximize and floating actions, `quit`) leaves the keyboard where it is, as a
keybinding does, except when it makes a dialog cover its focused parent:
then the keyboard moves to the dialog, whatever the action did, be it
fullscreening or maximizing the dialog, or taking the parent out of
fullscreen (`toggle-fullscreen`, `set-fullscreen ID off`) or floating it
under a maximized dialog ([covering dialogs](../scoot/protocols.md#floating-windows)).

An `exclusive` layer surface keeps the keyboard through all of them
until it unmaps. The one exception is the `top` layer under a fullscreen
window: while a fullscreen window covers an output, that output's
`top`-layer surfaces are not drawn and hold no keyboard (`overlay`
surfaces are unaffected).

**If any window reports `"popup_grab": true`, keystrokes go to that
window's menu, not to the focused window.** An open menu takes every
keystroke until dismissed, while focus keybindings still move window
focus underneath it, so `windows` can report window B as focused while
every key reaches window A's menu, possibly off-screen. Wait for the
menu to close (Escape or a click dismisses it) before typing at anything
else:

```json
{ "id": 1, "focused": false, "popup_grab": true }
```

`false` means no grab, or a server predating the field. A grab rooted at
a layer surface (a bar's own dropdown) belongs to no window and leaves
every window `false`. While the session is locked there is never a grab:
locking dismisses any open menu.

**Screenshots are physical pixels; layout coordinates are logical.**
`screenshot` captures at full physical resolution, while `windows` and
`outputs` report logical rectangles. Convert with
`physical = logical * scale`, rounded down where an edge lands
mid-pixel (a full output's logical size is `ceil(physical / scale)`, so
it can overshoot by under a pixel), using the scale of the output the window is on (its
`output`): with [`[[outputs]]`](../scoot/outputs.md) entries, two
screens can run at different scales. X windows (`--xwayland`) follow the
same rule: their `rect` is logical, and a click at a logical point lands
on the X widget drawn there, whatever the scale.

**A pointer lock freezes injected motion, and still answers `ok`.**
While a game or 3D app holds a pointer lock, `pointer move` and `click`
answer `ok` but move nothing; clicks still reach the surface under the
pointer. Locking the session releases the pointer lock, and unlocking
re-arms it.

**`wait-idle` waits for nothing on screen to redraw.** With a bar clock
ticking once a second, a `--quiet-ms` longer than a second never
settles and times out. Keep `--quiet-ms` below your bar's redraw
interval, and likewise for an animated cursor.
