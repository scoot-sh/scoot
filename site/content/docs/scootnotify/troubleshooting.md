---
title: scootnotify troubleshooting
description: "Notification symptoms and their fixes — popups, fullscreen, DND, history."
url: /scootnotify/troubleshooting/
sidebar_label: "Troubleshooting"
order: 5
---

Each fix below names the command that proves it. Socket and `msg`
symptoms are in the [CLI reference](./cli.md#troubleshooting); the
profile setup (units, bar module, going back to mako) is in [Desktop
notifications](../../desktop/notifications/); the cross-app list is in
the [Symptom index](../../troubleshooting/).

> **Symptom:** no popups at all.

Check the unit, then the bus name, then the queue:

```sh
systemctl --user status scootnotify
busctl --user list | grep -F Notifications
scootnotify msg list
scootnotify daemon --check
```

- Nothing on the socket means no daemon for this display
  (`WAYLAND_DISPLAY` names the socket, so a nested session and its host
  never share one).
- Exit 3 at start means the name is taken: mako (or dunst, swaync)
  still runs. Stop it (`systemctl --user stop mako`) and remove or mask
  its D-Bus activation file, or it comes back on the next notification.
- Cards that arrive while locked or with no outputs wait, with their
  clocks stopped, until they can show.
- Some cards go to history without showing: low urgency (by default),
  a sender past its rate limit (20 per second, burst 40), a `hide` rule,
  or do-not-disturb. Past 128 live cards the oldest non-critical one
  closes (`max_live`).

> **Symptom:** a card says `notify.toml refused`, or your settings are
> ignored.

The daemon could not use the file at start and is running on the built-in
defaults. The card and the log carry the error; this prints it in full:

```sh
scootnotify daemon --check
```

Add `--config PATH` if the daemon was started with one. Fix the file, then
apply it with `scootnotify msg reload`.

> **Symptom:** popups vanish under fullscreen.

With `hold_while_fullscreen = true` only critical cards show there; the
others [wait until you leave it](./configure.md#while-something-is-fullscreen).
Without it scootnotify's popups are above fullscreen windows. With mako instead, something set `layer`
back to `top`: read the generated mako config, whose first content line
is the layer. See [Desktop notifications](../../desktop/notifications/).

> **Symptom:** cards look soft on a HiDPI screen.

The cards follow the scale the compositor asks for
(`wp_fractional_scale_v1` with `wp_viewporter`, else the preferred
buffer scale, else the output's scale). Compare what the daemon was told
with what it drew:

```sh
WAYLAND_DEBUG=1 scootnotify daemon 2>&1 | grep -E 'preferred|create_buffer|set_destination'
```

`preferred_scale` is in 120ths (240 is 2x). The `create_buffer` size
should be the `set_destination` size times that scale. A buffer the same
size as the destination under a scale above 1 means the compositor sent
no scale. Without `wp_viewporter` the cards follow whole scales only,
rounded up.

> **Symptom:** do-not-disturb is stuck on, or the unread count never drops.

Ask the daemon, then steer it:

```sh
scootnotify msg dnd status
scootnotify msg dnd off
scootnotify msg history
```

A `"source":"schedule"` means quiet hours set it; a manual choice lasts
until their next start or end. While do-not-disturb is on, new cards go
to history, except critical ones (while `dnd_allows_critical` holds) and
cards a rule lets through with `dnd_bypass`. Turning it off shows
nothing retroactively, but the bar's `DND n` becomes `n` at once. The
unread count is live cards plus history entries not yet seen: a card
that timed out is put away unseen, while one you dismissed or an app
closed is seen once it was on screen. Each `restore` marks one seen, and
opening the [notification center](./center.md) marks them all.

> **Symptom:** `msg restore` says the history is empty.

The ring holds closed and held cards only (at most `history_max`, 64 by
default). `transient` cards and cards a rule keeps out with
`history = false` never enter, and a restart empties the ring.

> **Symptom:** a card never expires.

Usually correct: critical cards never expire unless the sender passed a
positive timeout, and `expire_timeout = 0` means never. The pointer on
the stack pauses every card's clock, and so does input idling
(`pause_when_idle_secs`). The configured timeouts apply only to
`expire_timeout = -1`. Check the sender's urgency and timeout before the
config:

```sh
scootnotify msg list --json | jq '.notifications[0] | {urgency, expires}'
```
