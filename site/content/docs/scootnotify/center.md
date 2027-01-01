---
title: The notification center
description: "History grouped by app in a panel under the bar: open it, move through it, act on what was held, and drive it from a script."
url: /scootnotify/center/
sidebar_label: "Notification center"
order: 3
---

The notification center is a panel that slides out from under the bar
and shows the history grouped by app. Notifications held by
do-not-disturb wait there, and you act on them later. It is part of the
scootnotify daemon, so there is nothing else to install; the bar's
[`bell` module](../scootbar/modules.md#the-bell) opens it.

## Open it

- Click the bar's bell. The panel opens under the bell you clicked.
- From a keybinding or a script:

  ```sh
  scootnotify msg center toggle              # open, or close an open panel
  scootnotify msg center open --edge bottom  # under a bottom bar
  scootnotify msg center close
  ```

  `--output NAME` opens the panel on that output. `--bell CENTER,WIDTH`
  opens it under a bell whose center is `CENTER` logical pixels from
  the left edge of an output `WIDTH` wide; without it, `open` and
  `toggle` read the same value from `SCOOTNOTIFY_BELL`, which the bar's
  bell sets on the command it runs. A script normally sets neither, and
  scootnotify asks the bar where its bell is.

  A scoot keybinding (`~/.config/scoot/config.toml`):

  ```toml title="config.toml"
  [binds]
  "super+alt+n" = "spawn scootnotify msg center toggle"
  ```

The panel opens centered under the bell, but never nearer an output's
side than the stack's margin. With no bell to open under (no bar, no
bell module, the bell on another output or on the other edge, or
another compositor) it sits in its configured corner (`side`, below).
While it is open it follows the bell when the bar moves it, and goes
back to its corner when the bar quits.

It closes on Escape, on a click outside it or on the bell, and on
`msg center close` or `toggle`.

Opening the panel marks every history entry seen, so the bell's badge
empties. Entries that were unread when you opened it keep their dot
until you close it.

## What it shows

- **The title row:** the unread count, **Clear all**, and the
  do-not-disturb switch.
- **A status line** while do-not-disturb is on ("Quiet hours until
  07:00", "Do not disturb until 22:00", "Do not disturb is on") or quiet
  hours are set ("Quiet hours 22:00–07:00").
- **One block per app**, the group with the newest entry first, drawn
  like the app's cards: its tile (the app's [icon](./configure.md#icons),
  or its initial where there is none), its name, the entry count, a chevron
  that collapses or expands the group, and, under the pointer, a clear
  button for the whole group. A collapsed group shows its newest summary
  and how many more, and stays collapsed until the daemon restarts.
  `card.app-accent = false` turns the app colors off.
- **Entries**, newest first: the summary, two lines of body (broken at its
  newlines, [as on a card](./configure.md#the-card)), a progress
  bar (the `value` hint), the action buttons of an open entry (below),
  and how long ago it arrived, in the cards'
  [`time_style`](./configure.md#limits). An unread entry has a dot
  before the time; a critical entry has an `urgent` tint and a "!" badge.

While the panel is open, groups keep their places, so nothing moves
under the pointer; a new app's group comes in at the top. Past the
output's height the body scrolls.

## Act on an entry

Under the pointer an entry's meta line reads "Go to foot →" and a
dismiss button (×) appears at its top right.

- **Click the entry** (or Enter) to go to it: the window it came from is
  focused, the way a click on its card does, then its `default` action
  runs if it is an open entry that has one. When no window is found and
  there is no `default` action, it is restored as a card instead.
- **Click its ×** (or right-click the entry, or Delete) to clear it.

What else an entry can do depends on whether the app still holds its id:

- **Open entries** are notifications that do-not-disturb or a rule's
  `hide` held: the app was never told they closed. Their action buttons
  show, and a click sends the app `ActionInvoked`, then closes the
  notification (reason 2) unless the app marked it `resident`. Clearing
  an open entry closes it with reason 2. Restoring one brings back the
  notification itself, with its id and buttons.
- **Closed entries** are cards that showed and closed, so the app can no
  longer be reached about them: they show no buttons. Restoring one
  makes a new card with a new id.

Going to an entry, an action or a restore closes the panel and gives the
keyboard back. Clearing, collapsing and the do-not-disturb switch keep
it open.

## Keys and the pointer

| Key | Does |
|---|---|
| Down / Up | next / previous row |
| Tab / Shift+Tab | next / previous target, row after row (an entry, its buttons, its dismiss button) |
| Right / Left | next / previous target in the row |
| Home / End | first / last row |
| Page Down / Page Up | five rows down / up |
| Enter, Space | activate the focused target (on an entry: go to it) |
| Delete, Backspace | clear the focused entry, or the focused group |
| Escape | close the panel |

Nothing is focused when the panel opens. The keys are physical keys: an
XKB remap of them (`caps:escape`) is not followed, so use the Escape key
itself, or click outside. A held key does not repeat. A left click
activates what it lands on; a right click clears the entry or group
under the pointer.

## Configure it

The `[center]` table in `notify.toml`:

- `width_px`: the panel's width. Type: integer, 280 to 720. Default:
  `400`. Example: `width_px = 440`. Reload: `msg reload` (an open panel
  lays out again).
- `edge`: the edge the panel opens from when the request names none (a
  keybinding; the bell always names its bar's). Type: `"top"` or
  `"bottom"`. Default: `"top"`. Example: `edge = "bottom"`. Reload:
  `msg reload`, from the next open.
- `side`: the side the panel is anchored to, and the corner it sits in
  with no bell to open under. Type: `"right"` or `"left"`. Default:
  `"right"`. Example: `side = "left"`. Reload: `msg reload`, from the
  next open.

```toml title="notify.toml"
[center]
width_px = 400
edge = "top"
side = "right"
```

The panel sits the stack's margin (`margin_px`, else scoot's layout
gap) below the bar and from the output's sides. It draws with the cards'
look and slides with the look's `[effects] motion` (`motion = "none"`, or
[`reduce-motion`](../scoot/configure.md#reduced-motion) in scoot's config,
opens it and clears entries at once). Quiet hours are `dnd_from` and
`dnd_to` ([Do not disturb](./configure.md#do-not-disturb)).

## Drive it from a script

`scootnotify msg center` (or `status`) prints the panel's state as JSON.
While it is open, every row and every button carries its rectangle, so
an agent can click what it means:

```sh
scootnotify msg center
```

```json
{
  "type": "center", "open": true, "shown": true, "keyboard": true,
  "edge": "top", "side": "right",
  "output": "DP-1", "margin": [4, 0, 0, 0], "size": [424, 786],
  "scroll": 0, "focus": null, "origin": [1496, 44],
  "rows": [
    {"kind": "title", "rect": [12, 8, 400, 45], "global": [1508, 52, 400, 45], "visible": true,
     "targets": [{"target": "clear-all", "rect": [268, 27, 77, 24], "global": [1764, 71, 77, 24]},
                 {"target": "dnd", "rect": [353, 29, 34, 20], "global": [1849, 73, 34, 20]}]},
    {"kind": "group", "app": "foot", "count": 3, "collapsed": false, "rect": [81, 71, 312, 26], "global": [1577, 115, 312, 26], "visible": true,
     "targets": [{"target": "group", "app": "foot", "rect": [81, 71, 312, 26], "global": [1577, 115, 312, 26]},
                 {"target": "group-clear", "app": "foot", "rect": [369, 76, 22, 22], "global": [1865, 120, 22, 22]}]},
    {"kind": "entry", "app": "foot", "entry": 6, "summary": "cargo clippy", "open": false,
     "rect": [81, 97, 312, 82], "global": [1577, 141, 312, 82], "visible": true,
     "targets": [{"target": "entry", "entry": 6, "rect": [81, 97, 312, 82], "global": [1577, 141, 312, 82]},
                 {"target": "dismiss", "entry": 6, "rect": [369, 103, 22, 22], "global": [1865, 147, 22, 22]}]}
  ]
}
```

- `rect` is `[x, y, width, height]` in logical pixels on the panel's
  surface, at the current scroll; a row scrolled out of view has
  `"visible": false`.
- `global` is the same rectangle in output-global logical pixels, the
  space `scoot msg pointer click` takes, and `origin` is the surface's
  top-left there. Both are absent under another compositor.
- `margin` is the surface's layer-shell margins, `[top, right, bottom,
  left]`. The surface includes room for the shadow, so the panel itself
  sits further in by that room.
- `size`, `output` and the rows fill in once the panel is on screen.
  Wait for `"shown": true` before clicking a rectangle or reading the
  screen, and for `"keyboard": true` before sending keys: a key sent
  earlier goes to whatever had the keyboard. Or subscribe with
  `msg subscribe center` and wait for `{"type":"center","open":true}`
  after `msg center open`.
- The targets match `msg` requests: `clear-all` is `msg clear --all`,
  `dnd` is `msg dnd toggle`, `group-clear` is `msg clear --app APP`,
  `dismiss` is `msg clear KEY`, an `action` is
  `msg invoke --entry KEY ACTION`. An `entry` goes to the entry, which no
  single `msg` request does.
- A `dismiss` target's rectangle is there whether or not the button is
  drawn, so a click on it always lands.

```sh
# Dismiss entry 6 with its button, the way a user would.
xy=$(scootnotify msg center | jq -r '.rows[] | select(.entry == 6)
  | .targets[] | select(.target == "dismiss") | .global
  | "\(.[0] + .[2] / 2) \(.[1] + .[3] / 2)"')
scoot msg pointer click $xy
```

Closed, the center holds no Wayland connection, surface or font.

## Troubleshooting

> **Symptom:** `msg center open` says the daemon runs headless.
> The daemon found no compositor with a layer shell at start. Start it
> inside the session, with `WAYLAND_DISPLAY` set.

> **Symptom:** the status reply has no `global` rectangles.
> The panel is not on screen yet (wait for the `center` event), scoot's
> socket is not reachable (`SCOOT_SOCKET`, else `scoot.sock` in
> `$XDG_RUNTIME_DIR`), or the compositor is not scoot.

> **Symptom:** an entry shows no buttons although the app sent actions.
> The entry is closed: it showed as a card and closed, so its actions
> can no longer reach the app. Only notifications held by
> do-not-disturb or a rule keep their actions.

> **Symptom:** a click on an entry restored it as a card instead of
> going to its window.
> No window matched (see [how the source window is
> found](./configure.md#the-card)): the window closed since, the app is
> sandboxed (Flatpak), or the compositor is not scoot.

> **Symptom:** the panel opens in the corner, not under the bell.
> No bar is running, the bar has no `bell` module on that output, the
> bar is on the other edge from the panel, or the output is too narrow
> for the panel to move from its corner.

> **Symptom:** the panel opens from the top under a bottom bar.
> A keybinding names no edge: set `[center] edge = "bottom"`, or pass
> `--edge bottom`.
