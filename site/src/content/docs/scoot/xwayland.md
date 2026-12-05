---
title: XWayland
description: "Running X11 apps — the switch, and the trust model."
---

X11 apps run under XWayland, which starts only when asked: `--xwayland` or
`[xwayland] enabled = true`. Every scoot package carries XWayland support
(only a minimal `cargo build --no-default-features` leaves it out); the
`Xwayland` binary must be on the compositor's `PATH`. Without either, scoot
logs why (a build with no XWayland support, or `` `Xwayland` must be on
PATH `` with the path it searched) and runs a Wayland-only session.

On a machine where nothing has made `/tmp/.X11-unix` yet (a fresh container),
scoot creates it, as an X server would.

| Field | Type | Default | Reload | Meaning |
|---|---|---|---|---|
| `[xwayland] enabled` | bool | `false` | restart only | Run an XWayland server inside the session (flag `--xwayland` ORs with it). |
| `[xwayland] fractional` | `"sharp"` / `"light"` | `"sharp"` | live | What the X server draws at a fractional output scale: `ceil(scale)` for sharp X apps at ~4x the buffer memory, or `floor(scale)` for blurry upscaled ones at ~1/4. Integer scales draw at themselves either way. |

X windows map into the layout like any other: they tile in columns,
dialogs float, and `[[window_rule]]` `match_app_id` matches their
`WM_CLASS` class. They take focus by themselves only when nothing is
focused, when they belong to the focused X app, or when scoot started
them. The clipboard and primary selection cross between X and Wayland
both ways (X apps touch them only while an X window holds the keyboard,
and never while locked), and drag-and-drop works in every direction.
`DISPLAY` is exported to spawned programs while the server runs.

Read the trust model before turning it on: **any X client can keylog
and read other X clients.** This is X11 design, not a scoot bug. Focus,
clipboard, scaling and limits are in [Protocols](./protocols.md#xwayland-opt-in).
