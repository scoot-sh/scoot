---
title: scootlaunch troubleshooting
description: "Launcher symptoms and their fixes — panel, ranking, icons, dmenu and run."
url: /scootlaunch/troubleshooting/
sidebar_label: "Troubleshooting"
order: 5
---

Each fix names the command that proves it. Keys, config and theming
are in [The panel](./panel.md); every flag is in the [CLI
reference](./cli.md).

> **Symptom:** the panel won't open.

The panel needs the keyboard library and a font. Validate the config and
rule out the font search:

```sh
scootlaunch --check
scootlaunch --font /path/to/font.ttf
```

A missing font or `libxkbcommon.so.0` is refused, naming what it tried.
The per-distro packages are in [Overview](./index.md#install). A second
`scootlaunch` while the panel is open dismisses it, so one bind toggles.

> **Symptom:** clicking outside the panel does not close it.

Only scoot closes the panel on an outside click. On another compositor,
use Escape or a second `scootlaunch`.

> **Symptom:** the panel disappears when a monitor is unplugged.

The panel exits (code 1) when its output goes away. Open it again with
your bind.

> **Symptom:** the panel opens on the wrong monitor.

It opens on the output under the pointer. Move the pointer there first.

> **Symptom:** the panel looks soft on a HiDPI screen.

The panel follows the scale the compositor asks for. Compare what it was
told with what it drew:

```sh
WAYLAND_DEBUG=1 scootlaunch 2>&1 | grep -E 'preferred|create_buffer|set_destination'
```

`preferred_scale` is in 120ths (240 is 2x). The `create_buffer` size
should be the `set_destination` size times that scale. A buffer the same
size as the destination under a scale above 1 means the compositor sent
no scale. Without `wp_viewporter` the panel follows whole scales only.

> **Symptom:** ranking surprises — the wrong app is first.

Ask what the ranker saw ([Ranking](./cli.md#ranking)):

```sh
scootlaunch --query "fire" --json | jq '.[0] | {id, name}'
scootlaunch --list --all --json | jq '.[] | select(.hidden != null) | {id, hidden}'
```

Deleting `$XDG_STATE_HOME/scootlaunch/history` clears the frecency bonus.

> **Symptom:** rows show letters instead of icons.

Check the entry's `Icon=` and the theme in `<state>/look/launch.toml`
under `[icons]` ([Icons](./panel.md#icons)):

```sh
scootlaunch --list --json | jq '.[] | select(.id == "org.mozilla.firefox.desktop") | {id, icon}'
```

> **Symptom:** a dmenu or run script fails.

Check the [dmenu bounds and flags](./cli.md#dmenu-mode): any fuzzel flag
outside the supported set exits 2 naming it.
