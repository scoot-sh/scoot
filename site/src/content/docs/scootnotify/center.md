---
title: The notification center
description: "History grouped by app in a panel under the bar: open it, move through it, act on what was held, and drive it from a script."
---

The notification center is a panel that slides out from under the bar
and shows the history ring grouped by app. It is where notifications held
by do-not-disturb wait, and where you act on them later. It is part of the
scootnotify daemon, so there is nothing else to install; the bar's
[`bell` module](../scootbar/modules.md#the-bell) opens it.

## Open it

- Click the bar's bell. The panel opens from the bar's edge (top or
  bottom) on the output you clicked.
- From a keybinding or a script:

  ```sh
  scootnotify msg center toggle              # open, or close an open panel
  scootnotify msg center open --edge bottom  # under a bottom bar
  scootnotify msg center close
  ```

  A scoot keybinding (`~/.config/scoot/config.toml`):

  ```toml
  [binds]
  "super+alt+n" = "spawn scootnotify msg center toggle"
  ```

It closes on Escape, on a click outside it (scoot sends the panel
`closed`; another compositor that moves keyboard focus on a click does
the same through the focus leaving), and on `msg center close` or
`toggle`. A click on the bell while the panel is open closes it.

Opening the panel marks every history entry seen, so the bell's badge
empties. Entries that were unread when you opened it keep their dot until
you close it.

## What it shows

- **The title row:** the unread count, **Clear all**, and the
  do-not-disturb switch.
- **A status line** while do-not-disturb is on ("Quiet hours until
  07:00", "Do not disturb until 22:00", "Do not disturb is on") or quiet
  hours are set ("Quiet hours 22:00–07:00").
- **One group per app**, the group with the newest entry first: the app
  tile and name, the entry count, a chevron that collapses or expands the
  group, and a clear button. The header row carries the app's color
  across its left, as the app's cards do, in the same color as its tile
  and its launcher tile; `card.app-accent = false` turns both off. A collapsed group shows its newest summary
  and how many more. Collapsed groups stay collapsed across opens until
  the daemon restarts.
- **Entries**, newest first: the summary and time, two lines of body,
  and the entry's action buttons when it is still open (see below).

Past the output's height the body scrolls (wheel, or the keyboard
following the focus).

## Act on an entry

What an entry can do depends on whether the app still holds its id.

- **Open entries** are notifications do-not-disturb or a rule's `hide`
  held. The app was given an id and was never told the notification
  closed, so it still exists for the app. Its action buttons are shown,
  and a click (or Enter) sends the app `ActionInvoked` for that id, as if
  the card had shown at arrival, then closes it (`NotificationClosed`,
  reason 2) unless the app marked it `resident`. Clicking the entry's body
  invokes its `default` action when it has one. Clearing an open entry
  closes it with reason 2; an open entry pushed out of a full ring closes
  with reason 4; the app can still close it itself
  (`CloseNotification`, reason 3) or replace it (`replaces_id`).
- **Closed entries** are cards that showed and closed. Their id was
  invalidated by `NotificationClosed`, so the spec gives no way to reach
  the app about them: they show no buttons. Clicking one (or Enter)
  restores it as a new card with a new id.

Restoring an open entry brings back the notification itself, with its id
and its buttons, instead of a copy.

An action or a restore from the panel closes the panel, so the app or the
card gets the keyboard back (a key typed for the app must not clear
history). Clearing, collapsing and the do-not-disturb switch keep it
open.

Cards held past a sender's rate limit are kept closed, so a flood earns
no signals.

## Keys and the pointer

| Key | Does |
|---|---|
| Down / Up | next / previous row |
| Tab / Shift+Tab | next / previous target, row after row |
| Right / Left | next / previous target in the row |
| Home / End | first / last row |
| Page Down / Page Up | five rows down / up |
| Enter, Space | activate the focused target |
| Delete, Backspace | clear the focused entry, or the focused group |
| Escape | close the panel |

Nothing is focused when the panel opens. The keys are physical keys,
the same on every layout; an XKB remap of them (`caps:escape`) is not
followed, so use the Escape key itself, or click outside. A key held
down does not repeat; Page Down and End cover long lists. A left click
activates what it lands on; a right click clears the entry or group under
the pointer.

## Configure it

The `[center]` table in `notify.toml`:

- `width_px`: the panel's width. Type: integer, 280 to 720. Default:
  `400`. Example: `width_px = 440`. Reload: `msg reload` (an open panel
  lays out again).
- `edge`: the edge the panel opens from when the request names none (a
  keybinding; the bell always names its bar's). Type: `"top"` or
  `"bottom"`. Default: `"top"`. Example: `edge = "bottom"`. Reload:
  `msg reload`, from the next open.
- `side`: the side the panel sits on. Type: `"right"` or `"left"`.
  Default: `"right"`. Example: `side = "left"`. Reload: `msg reload`, from
  the next open.

```toml
[center]
width_px = 400
edge = "top"
side = "right"
```

The panel sits the stack's margin (`margin_px`, else scoot's layout gap) from the bar's edge and its side, like the
cards, and draws with the cards' look: their surface, ring, radius,
shadow, fonts and per-app accents. It slides in with the look's
`[effects] motion` (`motion = "none"` opens it at once); scoot has no
global reduced-motion setting yet. Quiet hours are `dnd_from` and
`dnd_to` ([Do not disturb](./configure.md#do-not-disturb)).

## Drive it from a script

`scootnotify msg center` (or `status`) prints the panel's state as JSON.
While it is open, every row and every button carries its rectangle, so an
agent can click what it means:

```sh
scootnotify msg center
```

```json
{
  "type": "center", "open": true, "shown": true, "keyboard": true,
  "edge": "top", "side": "right",
  "output": "DP-1", "margin": [16, 12, 0, 0], "size": [424, 678],
  "scroll": 0, "focus": null, "origin": [3484, 64],
  "rows": [
    {"kind": "title", "rect": [12, 8, 400, 73], "global": [3496, 72, 400, 73], "visible": true,
     "targets": [{"target": "clear-all", "rect": [278, 25, 77, 24], "global": [3762, 89, 77, 24]},
                 {"target": "dnd", "rect": [363, 27, 34, 20], "global": [3847, 91, 34, 20]}]},
    {"kind": "group", "app": "Signal", "count": 2, "collapsed": false, "rect": [27, 88, 370, 28], "visible": true,
     "targets": [{"target": "group", "app": "Signal", "rect": [27, 88, 370, 28]},
                 {"target": "group-clear", "app": "Signal", "rect": [379, 91, 22, 22]}]},
    {"kind": "entry", "app": "Signal", "entry": 12, "summary": "Maya Chen", "open": true,
     "rect": [27, 116, 370, 102], "visible": true,
     "targets": [{"target": "entry", "entry": 12, "rect": [27, 116, 370, 102]},
                 {"target": "action", "entry": 12, "action": "reply", "label": "Reply", "rect": [55, 188, 52, 24]}]}
  ]
}
```

- `rect` is `[x, y, width, height]` in logical pixels on the panel's
  surface, at the scroll in force; a row scrolled out of the body has
  `"visible": false`.
- `global` is the same rectangle in output-global logical pixels, the
  space `scoot msg pointer click` takes. The client computes it under scoot from
  the output's usable area (`scoot msg outputs`), the panel's `edge`,
  `side`, `margin` and `size`, and adds `origin` (the surface's top-left).
  Without scoot (another compositor) `global` and `origin` are absent: a
  layer surface's place is the compositor's to choose.
- `size`, `output` and the rows fill in once the panel is on screen.
  Wait for `"shown": true` before clicking a rectangle or reading the
  screen (the first frame is up, and the history is marked seen), and for
  `"keyboard": true` before sending keys: a key sent before the panel holds
  the keyboard goes to whatever had it. The `center` event says when it
  shows too: subscribe with `msg subscribe center` and wait for
  `{"type":"center","open":true}` after `msg center open`.
- The targets are what `msg` requests do too: `clear-all` is `msg clear
  --all`, `dnd` is `msg dnd toggle`, `group-clear` is `msg clear --app
  APP`, an `entry` is `msg invoke --entry KEY` (open, with `default`) or
  `msg restore KEY`, an `action` is `msg invoke --entry KEY ACTION`.

```sh
# Click Reply on entry 12, the way a user would.
xy=$(scootnotify msg center | jq -r '.rows[] | select(.entry == 12)
  | .targets[] | select(.action == "reply") | .global
  | "\(.[0] + .[2] / 2) \(.[1] + .[3] / 2)"')
scoot msg pointer click $xy
```

## Cost

Closed, the center holds nothing: no Wayland connection, no surface, no
buffer and no font. Opening it connects, binds and lays out; open and at
rest it draws nothing and wakes for nothing.

## Troubleshooting

> **Symptom:** `msg center open` says the daemon runs headless.
> The daemon found no compositor with a layer shell at start (it runs
> without popups then). Start it inside the session, with
> `WAYLAND_DISPLAY` set.

> **Symptom:** the status reply has no `global` rectangles.
> The panel is not on screen yet (wait for the `center` event), or
> scoot's socket is not reachable (`SCOOT_SOCKET`, else `scoot.sock` in
> `$XDG_RUNTIME_DIR`), or the compositor is not scoot.

> **Symptom:** an entry shows no buttons although the app sent actions.
> The entry is closed: it showed as a card and closed, so its actions can
> no longer reach the app. Restore it to see it again; only notifications
> held by do-not-disturb or a rule keep their actions.

> **Symptom:** the panel opens from the top under a bottom bar.
> A keybinding names no edge: set `[center] edge = "bottom"`, or pass
> `--edge bottom`.
