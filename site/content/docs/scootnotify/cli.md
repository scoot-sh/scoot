---
title: scootnotify CLI reference
description: "Every scootnotify command and flag: daemon, --check, --config, --font, and msg (list, history, dnd, restore, dismiss, invoke, reload, subscribe, wait, stack, version)."
url: /scootnotify/cli/
sidebar_label: "CLI reference"
order: 4
---

Every `scootnotify` command and flag. What scootnotify does is in
[Overview](./index.md); the config keys are in
[Configure](./configure.md).

## Commands

```sh
scootnotify daemon                          # own the name and serve until killed
scootnotify daemon --check                  # validate the config, exit 0 or 1
scootnotify daemon --config PATH            # read PATH instead of the default
scootnotify daemon --font PATH              # draw with PATH instead of the look's font
scootnotify msg list [--json]               # live notifications: lines, or JSON
scootnotify msg history [--json]            # the history ring: lines, or JSON
scootnotify msg dnd [on|off|toggle|status]  # read or steer do-not-disturb
scootnotify msg restore [ENTRY]             # re-show a history entry (the newest without one)
scootnotify msg clear ENTRY|--app APP|--all # remove history entries
scootnotify msg center [open|close|toggle|status] [--edge top|bottom] [--output NAME] [--bell CENTER,WIDTH] [--json]
scootnotify msg stack [--json]             # the cards' rectangles, as JSON
scootnotify msg dismiss ID|--all            # close cards, as a click would
scootnotify msg go [ID]                     # a click on a card's body (the newest without an id)
scootnotify msg invoke ID [ACTION]          # run a card's action (default: "default")
scootnotify msg invoke --entry ENTRY [ACTION]  # run an open history entry's action
scootnotify msg reload [--look]             # re-read the config and the look layer
scootnotify msg subscribe [notify] [close] [invoke] [dnd] [center]  # print events until closed
scootnotify msg wait [--app APP] [--summary-contains TEXT] [--timeout SECS]
scootnotify msg version                     # the daemon's version and protocol
scootnotify --help                          # print help
scootnotify --version                       # print the version
```

`--help` and `--version` win wherever they stand. Exit statuses: 0
done, 1 failed, 2 misused, 3 the bus name is already owned.

A taken name refuses with the owner named, and never takes the name
over:

```sh
scootnotify daemon
# org.freedesktop.Notifications is owned by mako (pid 1234);
# scootnotify will not take it over. Stop that daemon first and
# remove its D-Bus activation file, or it will come back on the
# next notification.
# exit 3
```

## Configure

`$XDG_CONFIG_HOME/scoot/notify.toml`, or `--config PATH`. A bad file at
daemon start runs on the built-in defaults, logs the error and shows one
card naming the file, the error and the `--check` command, which comes
first so a narrow card or a long error never cuts it off. The error is
cut at 80 characters; `--check` prints the rest. The card has no window
to go to, so its meta line stays as it is under the pointer, instead of
reading "Go to scootnotify". It expires and stays in history like any
other.
`--check` and `msg reload` exit 1 on a bad file; a refused reload keeps
the running config and shows no card. A bad value in the
`[effects]`, `[card]` or `[title]` tables is the exception: `--check`
prints it and still exits 0, and the daemon ignores it. Every key is in
[Configure](./configure.md).

```sh
scootnotify daemon --check --config ./notify.toml
# ./notify.toml: valid
```

## Ask the running daemon

`msg` talks to the daemon over its control socket, one request per
invocation. `dismiss`, `go`, `invoke`, `restore`, `clear` and
`center open|close|toggle` print nothing on success (`center … --json`
prints the reply); `list`, `history`, `reload`, `version`, `center` (status)
and `stack` print the reply; `subscribe` prints the `subscribed` reply and
then one JSON event per line until the daemon closes the connection.

```sh
scootnotify msg list
# 3 [normal] Firefox: Download complete
scootnotify msg list --json
# {"type":"notifications","notifications":[{...}]}
scootnotify msg history
# * 12 [normal open] Chat: Maya Chen
#   9 [normal] Mail: New mail
scootnotify msg history --json
# {"type":"history","history":[{...}]}
scootnotify msg dnd status
# {"type":"dnd","dnd":"off","source":"default","until":null,"schedule":null}
scootnotify msg dnd on
scootnotify msg dnd toggle
scootnotify msg restore             # the newest history entry
scootnotify msg restore 12          # history entry 12
scootnotify msg clear 12            # one entry
scootnotify msg clear --app Chat    # one app's
scootnotify msg clear --all
scootnotify msg center toggle --edge top --output DP-1
scootnotify msg center toggle --output DP-1 --bell 1594,1920   # under a bell 1594 px in
SCOOTNOTIFY_BELL=1594,1920 scootnotify msg center toggle       # the same, as the bar's bell passes it
scootnotify msg center              # its state and rectangles, as JSON
scootnotify msg stack               # the cards' rectangles, as JSON
scootnotify msg dismiss 3
scootnotify msg dismiss --all
scootnotify msg go                  # the newest card, as a click on its body
scootnotify msg go 3
scootnotify msg invoke 3            # the "default" action
scootnotify msg invoke 3 open
scootnotify msg invoke --entry 12 reply   # an open history entry's action
scootnotify msg reload              # the file and the look layer
scootnotify msg reload --look       # only the look layer
scootnotify msg subscribe notify close dnd center
scootnotify msg version
# {"type":"version","protocol":3,"version":"0.3.1"}
```

Unknown ids and unknown actions are errors, never silent successes:

```sh
scootnotify msg dismiss 999
# scootnotify: daemon: unknown notification id 999
# exit 1
```

- `msg dnd` with no argument reads the mode, what set it (`default`,
  `manual` or `schedule`), when it next changes by itself and the quiet
  hours.
- `msg history` marks unseen entries with `*` and still-open ones (held
  by do-not-disturb or a rule) with `open`; `--json` is the stable view.
- `msg restore` shows a history entry as a card even under
  do-not-disturb (one that is not critical
  [waits behind a fullscreen window](./configure.md#while-something-is-fullscreen)
  if you set that), and refuses an empty ring or an unknown key.
- `msg clear` closes the open entries it removes (reason 2).
- `msg invoke --entry` reaches only an open entry; a closed one is
  refused, because the app was told it closed (see [the notification
  center](./center.md#act-on-an-entry)).
- `msg dismiss` takes an id or `--all`, never both.
- `msg center` is described on [its own
  page](./center.md#drive-it-from-a-script).
- `msg go` does what a click on a card's body does: under scoot it
  focuses the window the card came from, then runs the card's `default`
  action, or closes the card when it has none. The cards never take the
  keyboard, so bind it in scoot beside a bind for `msg dismiss`:

  ```toml title="config.toml"
  # scoot.toml
  [binds]
  "super+n" = "spawn scootnotify msg go"
  ```

- `msg reload` validates the whole file and keeps the last good one: a
  bad file keeps the running config and cards, and the reply says why.
  `--look` re-reads only the look layer and never the file, so a look
  swap under a half-edited file still applies.

## Aim at a card

`msg stack` prints the stack's placement and every card's rectangle as
JSON, so an agent can aim the pointer at a card's body, its close box or
one of its buttons the way `msg center` lets it aim at the panel's rows:

```sh
scootnotify msg stack
```

```json
{
  "type": "stack", "open": true, "edge": "top", "side": "right",
  "output": "DP-1", "margin": [4, 0, 0, 0], "size": [380, 246],
  "origin": [1540, 40],
  "cards": [{
    "id": 7, "rect": [12, 12, 356, 100], "global": [1552, 52, 356, 100],
    "close": {"rect": [332, 20, 26, 26], "global": [1872, 60, 26, 26]},
    "buttons": [{"key": "reply", "label": "Reply",
                 "rect": [20, 82, 70, 26], "global": [1560, 122, 70, 26]}]
  }]
}
```

- `rect` is `[x, y, width, height]` in logical pixels on the stack's
  surface, the shadow's room included; `global` is the same rectangle in
  output-global logical pixels, the space `scoot msg pointer click`
  takes. `origin` is the surface's top-left there. Both are absent under
  another compositor, and `global` waits until the surface is configured
  (`size` is not null).
- Only cards (and the pill) wholly inside the configured surface are
  listed. A stack taller than its output is clamped by the compositor, and
  a clipped rectangle would be a coordinate the pointer cannot land on.
  A clipped card is still reachable by its id (`msg go`, `msg dismiss`,
  `msg invoke`), just not by a pointer.
- `open` is whether the surface is up. It can be `open: true` with
  `"cards": []` during the last card's exit animation; no surface is
  `open: false`.
- `edge` and `side` are the corner the stack is anchored to; `margin`,
  `size` and `output` are what place the surface, as in `msg center`.
- Every card carries its close box and up to four action buttons (the
  layout draws at most four; `default` is the card body, not a button),
  whether or not the glyph or the buttons are drawn. A card in an
  entrance animation is reported where the layout puts it and is a target
  when it settles; an exiting card is already closing and is not a
  target. A card mid-drag is reported at its rest place, not at the
  offset it is drawn at.
- The target matches a `msg` request: the body is `msg go ID`, the close
  box is `msg dismiss ID`, a button is `msg invoke ID KEY`, and the
  `pill` (under two or more cards) is `msg dismiss --all`, but leaves cards that
  [wait behind a fullscreen window](./configure.md#while-something-is-fullscreen).
- A touch seat gets the close glyph on every card (a finger cannot
  hover), and a tap is a left click: on the close box it dismisses that
  card, on a button it invokes it, on the body it goes.
- Drag a card horizontally and release past about 35% of its width, or
  with a flick, to dismiss it; release under that and it springs back.
  The drag never starts from a button or the close box.

```sh
# Click card 7's close box, the way a user would.
xy=$(scootnotify msg stack | jq -r '.cards[] | select(.id == 7)
  | .close.global | "\(.[0] + .[2] / 2) \(.[1] + .[3] / 2)"')
scoot msg pointer click $xy
```

A daemon without a compositor runs headless and answers `msg stack` with
an error, never an empty stack.

## Wait for one

`msg wait` blocks until a notification matches every filter given and
prints its JSON, or until `--timeout` (30 s by default, at most 31536000 s, a year) and exits 1.
A longer value is refused with exit 2.
`--app` names the app exactly; `--summary-contains` is a substring of
the plain-text summary. Cards already live match at once, and nothing
that arrives while it starts is missed. A notification held back (low
urgency by default, do-not-disturb, a rule with `hide`, the rate limit)
is never matched; it may still be in [`msg history`](./configure.md#history).

```sh
scootnotify msg wait --app Thunderbird --summary-contains "New mail" --timeout 60
# {"id":4,"app_name":"Thunderbird",...}
```

## The control socket

One daemon per Wayland display:
`$XDG_RUNTIME_DIR/scootnotify-<display>.sock`, owner-only, with a
`.lock` beside it. At most 16 connections (a 17th closes the oldest
non-subscriber) and 4 subscribers (a 5th is refused); a peer that stops
reading is dropped after 30 s. Requests are one JSON object per line,
carrying the protocol they speak:

```sh
printf '{"protocol":3,"type":"list"}\n' | socat - UNIX-CONNECT:"$XDG_RUNTIME_DIR/scootnotify-$WAYLAND_DISPLAY.sock"
```

A request whose `protocol` is not `3` is refused. Compare that number,
not the release version. Over the raw socket a `dismiss` carrying both
an id and `--all` dismisses that id.

## The JSON view

`list` and `notify` events carry this object per live card:

```json
{
  "id": 3,
  "app_name": "Firefox",
  "desktop_entry": "firefox",
  "summary": "Download complete",
  "body": "plain text, markup stripped",
  "urgency": "normal",
  "category": "transfer.complete",
  "actions": [{"key": "open", "label": "Open"}],
  "icon": {"kind": "name", "value": "firefox"},
  "created": 1720000000000,
  "shown": 1720000000123,
  "expires": 1720000010123,
  "output": null
}
```

- `urgency` is `low`, `normal` or `critical`.
- `icon` is absent where the card shows none; its `kind` is `name`,
  `path` or `data`. Pixels never cross the socket: for `data` the value
  is the size, such as `"48x48"`.
- `shown` is null until the card first appears, and again if it is
  replaced while it waits behind a fullscreen window. `expires` is null
  where the card never expires, and is computed at each read, so a hover
  or idle pause pushes the real deadline past it.
- `output` is the pinned output, or null where the compositor chooses.
- `list` also carries `source`, the window a click would go to.

New keys may be added; none is removed or changes meaning within a
protocol version.

Events on a subscribed connection:

```json
{"type": "notify", "notification": {"id": 3, "...": "..."}}
{"type": "close", "id": 3, "reason": "dismissed"}
{"type": "invoke", "id": 3, "action": "open"}
{"type": "dnd", "dnd": "on", "source": "schedule", "until": 1720030000000}
{"type": "center", "open": true}
```

The close reasons are `expired`, `dismissed`, `closed`
(`CloseNotification`) and `evicted` (the live cap, or an open history
entry pushed out of a full ring). The `dnd` event carries the mode after
the change, what set it, and when it next changes by itself
(CLOCK_REALTIME ms, or null). The `center` event says the panel's first
frame is on screen (`open: true`) or that it closed.

## History entries

`msg history --json` carries this object per entry, oldest first:

```json
{
  "key": 9,
  "id": 41,
  "open": false,
  "actions": [],
  "app_name": "Mail",
  "desktop_entry": "",
  "summary": "New mail",
  "body": "plain text, markup stripped",
  "urgency": "normal",
  "category": "email.arrived",
  "icon": {"kind": "name", "value": "Mail"},
  "created": 1720000000000,
  "seen": false
}
```

- `key` names the entry to `restore`, `clear` and `invoke --entry`;
  keys are never reused while the daemon runs.
- `id` is the id the app was given.
- `open` says whether that id is still the app's (held by
  do-not-disturb or a rule, never closed): only an open entry lists its
  `actions` and can have them invoked.
- `seen` says whether you have seen the entry: it was shown in the open
  center, or its card was on screen and closed for a reason other than
  expiry. An expired card is put away unseen, so its entry stays counted
  until the center shows it. The unread count is the entries with
  `seen: false`.

New keys may be added; none is removed or changes meaning within a
protocol version.

## Troubleshooting

For popups, do-not-disturb and expiry, see
[scootnotify troubleshooting](./troubleshooting.md).

> **Symptom:** `msg` says no daemon is running.

Nothing listens on the socket: start one with `scootnotify daemon`, and
check the display matches (`WAYLAND_DISPLAY` names the socket, so a
nested session and its host never share one).

> **Symptom:** a second daemon refuses, saying one is already running.

One daemon owns each display's socket and lock. Stop the running one
first; a crashed one's stale socket is replaced. A crash at start-up can
leave an empty `.scootui-*` directory beside the socket, safe to delete.

> **Symptom:** `msg reload` refuses the file.

The running config and cards stand; the reply names the bad key.
Validate with `daemon --check --config PATH`, fix, and reload again.

> **Symptom:** `msg subscribe` ends with no error.

The daemon drops a subscriber it cannot write to (a full socket).
Resubscribe, then `list` to catch up on what the stream missed. The
same holds after a `dropped` line, which is always last.

> **Symptom:** `msg wait` times out although the card is on screen.

Every filter must match: `--app` is exact (check `list` for the sender's
real app name), and `--summary-contains` matches the plain-text summary.

> **Symptom:** an app's cards stop appearing under load.

The sender passed its rate limit (20 per second, burst 40): its
`Notify` calls still get ids, but the cards go to history unshown. Wait
a second, or pace the sender.

> **Symptom:** no icon on the card.

`image-data` must be 8-bit, 3 or 4 channels agreeing with its alpha
flag, sides 1 to 2048, with pixels covering every row. `image-path` and
`app_icon` take a `file://` URI, an absolute path, or a theme name; any
other scheme means no image. A theme name that has no PNG in the icon
theme, its parents or `hicolor` draws the app's initial as a letter tile:
SVG-only icons are not drawn. See [Icons](./configure.md#icons).
