---
title: Configure scootnotify
description: "Popup placement, timeouts, urgency, and the look layer."
url: /scootnotify/configure/
sidebar_label: "Configure"
order: 2
---

How the cards look, where they land, and how long they stay. The file
is `$XDG_CONFIG_HOME/scoot/notify.toml` (at most 64 KiB); every key is
optional, and a missing file is the built-in defaults. Every size is in
logical pixels, drawn at the output's scale: `width_px = 400` is 800
pixels on a 2x output.

A typo'd key or an out-of-range value refuses the whole file. At start
the daemon then runs on the defaults, logs why and shows a card naming
the error; `daemon --check` refuses loudly instead:

```sh
scootnotify daemon --check --config ./notify.toml
```

Every key applies live: edit the file, then run `scootnotify msg
reload`. A refused file keeps the running config and cards, and the
reply says why.

The defaults:

```toml title="notify.toml"
width_px = 400
max_visible = 3
stack = "list"
# margin_px = 12   (unset: scoot's layout gap)
anchor = "top-right"
# output = "HDMI-1"
body_lines = 5
time_style = "relative"
time_format = "24h"
low_urgency = "center"
border_px = 1
# radius = 8
pause_when_idle_secs = 60
hold_while_fullscreen = false
timeout_low_ms = 5000
timeout_normal_ms = 10000
timeout_max_ms = 3600000
max_live = 128
rate_per_sec = 20
rate_burst = 40
history_max = 64
dnd_allows_critical = true
# dnd_from = "22:00"
# dnd_to = "07:00"
look = true

[center]
width_px = 400
edge = "top"
side = "right"
```

The `[center]` table is on [the notification center's
page](./center.md#configure-it).

## Placement

- `width_px`: the card width. Type: integer, 10 to 1024. Default:
  `400`. Example: `width_px = 440`.
- `margin_px`: the stack's and the toast's distance from the screen
  edges. Type:
  integer, 0 to 128. Default: unset, which follows scoot's
  `[layout] gap` (12 by default), so the stack lines up with the
  windows; 12 under another compositor. Example: `margin_px = 24`.
  `msg reload` also asks scoot for its gap again.
- `anchor`: the screen corner. Type: `top-left`, `top-right`,
  `bottom-left` or `bottom-right`. Default: `top-right`. Example:
  `anchor = "bottom-right"`.
- `output`: the output the stack shows on. Type: string (1 to 256
  printable bytes) or absent. Default: absent, the compositor's choice.
  Example: `output = "HDMI-1"`. When that output leaves, the stack falls
  back to the compositor's choice and warns once; with no outputs at all
  the cards wait with their clocks stopped.

> **Symptom:** the stack sits on the wrong monitor.
> Set `output` to the name `scoot msg outputs` reports for the monitor.

## Timeouts and urgency

A card's expiry clock starts when the card first appears on screen, not
when it arrives, so a card that arrived while the session was locked or
had no outputs gets its full time once shown. Cards already on screen
keep expiring through a lock. The pointer anywhere on the stack pauses
every card's clock.

- `timeout_low_ms`: low-urgency expiry for `expire_timeout = -1`, in
  milliseconds. Type: integer, at most `timeout_max_ms`. Default:
  `5000`. Example: `timeout_low_ms = 3000`.
- `timeout_normal_ms`: normal-urgency expiry for `expire_timeout = -1`,
  in milliseconds. Type: integer, at most `timeout_max_ms`. Default:
  `10000`. Example: `timeout_normal_ms = 8000`.
- `timeout_max_ms`: the cap on a positive `expire_timeout`, in
  milliseconds. Type: integer, 1 to 86400000. Default: `3600000` (one
  hour). Example: `timeout_max_ms = 600000`.
- `pause_when_idle_secs`: seconds without input after which every
  expiry clock pauses (0 disables). Type: integer, 0 to 3600. Default:
  `60`. Example: `pause_when_idle_secs = 120`. Only real input counts:
  a playing video does not keep the clocks running.
- `low_urgency`: where a low-urgency notification goes. Type:
  `"center"` or `"popup"`. Default: `"center"`. Example:
  `low_urgency = "popup"`. With `"center"`, a low card never shows: it
  goes straight to the [notification center](./center.md) and the unread
  count, the way do-not-disturb holds a card. A low card the center
  would not keep (`transient`, a rule's `history = false`, or
  `history_max = 0`) shows anyway, and so does one a rule lets through
  with `dnd_bypass`. An update (`replaces_id`) to a card already on
  screen stays on screen. One with progress is a
  [ring in the bar](#progress-in-the-bar) until it is done.

| Urgency | On screen | Expires |
|---|---|---|
| low | no, straight to the center (`low_urgency`) | not on screen |
| normal | yes | after `timeout_normal_ms`, into the center |
| critical | yes, also through do-not-disturb; a `!` tile and an `urgent` ring; never collapsed into the deck | never, unless the app set a positive timeout |

> **Symptom:** a low-urgency notification never shows.
> That is `low_urgency = "center"`, the default. Open the center, set
> `low_urgency = "popup"`, or match the app with a rule that sets
> `set_urgency = "normal"` (or `dnd_bypass = true`).

## While something is fullscreen

Cards show over a fullscreen window by default. To have them wait until
you leave it:

```toml title="notify.toml"
hold_while_fullscreen = true
```

- `hold_while_fullscreen`: cards wait while the focused window is
  fullscreen. With [`output`](#placement) set, only a window on that
  output counts; without it, one on any. Type: boolean. Default: `false`.
  Example: `hold_while_fullscreen = true`. Applies on `msg reload`.

Critical cards still show. A card that was up when the window went
fullscreen is taken down and waits too. When you leave fullscreen, or
switch to another window or workspace, the cards come up and each has
its full time again. Until then they count as unread, `msg list` lists
them, and the stack's "Clear all" leaves them alone. A card from
`msg restore` waits too. To let an app through, give it a
[rule](#rules) with `set_urgency = "critical"`.

With two monitors, a film that stays fullscreen on one while you work on
the other holds nothing back: the cards show where they always do, which
may be over the film.

Under another compositor this needs `zwlr_foreign_toplevel_manager_v1`.
Without it the setting does nothing, and the daemon's log says so.

> **Symptom:** a card was gone when I left fullscreen.
> Its app closed it, or more than `max_live` cards were waiting and the
> oldest made room. Look in the [notification center](./center.md) or
> `scootnotify msg history`. If no card ever waits, check that
> `hold_while_fullscreen = true` is in the file the daemon reads, and run
> `scootnotify msg reload`.

## Limits

- `max_visible`: cards in the stack at once; the pill under the stack
  counts the rest ("3 more · Clear all"). Type: integer, 1 to 16.
  Default: `3`. Example: `max_visible = 5`.
- `stack`: how two or more cards stack. Type: `"list"` or `"deck"`.
  Default: `"list"`. Example: `stack = "deck"`. A list shows every
  visible card in full. A deck shows the newest card in full with up to
  two cards peeking 8 px below it; critical cards never collapse and
  show in full above the deck. While the pointer is on the stack the
  deck fans out into a list.
- `body_lines`: body lines per card before the ellipsis. Type:
  integer, 1 to 16. Default: `5`. Example: `body_lines = 8`.
- `border_px`: the card ring's width (0 draws none). Type: integer, 0
  to 8. Default: `1`. Example: `border_px = 2`.
- `time_style`: what the meta line's time says. Type: `"relative"` or
  `"absolute"`. Default: `"relative"`. Example:
  `time_style = "absolute"`. Relative reads `now` for the first minute,
  then `1m` to `59m`, then the arrival time, and can be up to 5 s late.
  A card whose label matches the card above it shows no time, so a
  burst says `now` once. The notification center follows it too.
- `time_format`: how the arrival time is written. Type: `"24h"`
  (`21:06`) or `"12h"` (`9:06 PM`). Default: `"24h"`. Example:
  `time_format = "12h"`. The time is in the local zone (`TZ`, else
  `/etc/localtime`). A card from an earlier day shows its date
  (`Nov 27`) once the stack next changes.
- `radius`: the card corner radius. Type: integer, 0 to 64. Default:
  unset, which takes the look's `shape.radius` (`8` with no look).
  Example: `radius = 12`. A value set here wins over the look.
- `max_live`: live notifications at most; past it the oldest
  non-critical one (the oldest one if all are critical) closes with
  reason 4. Type: integer, 1 to 1024. Default: `128`. Example:
  `max_live = 64`.
- `rate_per_sec`, `rate_burst`: the per-sender rate limit,
  notifications per second and burst. Type: integers, 1 to 1000.
  Defaults: `20`, `40`. Example: `rate_per_sec = 10`. Past it a
  `Notify` still gets its id, but the card goes to history unshown. A
  `replaces_id` update never trips it.
- `history_max`: history entries kept. Type: integer, 0 to 256 (0
  keeps none). Default: `64`. Example: `history_max = 100`. A reload
  that lowers it drops the oldest entries.
- `dnd_allows_critical`: critical cards show while do-not-disturb holds
  the rest. Type: boolean. Default: `true`. Example:
  `dnd_allows_critical = false`.
- `look`: whether the look layer themes the cards (see [The look
  layer](#the-look-layer)). Type: boolean. Default: `true`. Example:
  `look = false`.

## History

Every closed card lands in the history ring (newest last, at most
`history_max`), and so does every card that skips the screen: held by
do-not-disturb, hidden by a rule, low urgency, or past the rate limit.
`transient` notifications never enter. Entries keep the app, summary,
body, urgency, category, time and an icon name or path, and the app's own
icon apart from a picture the card carried. The ring is in
memory: it survives a reload, never a restart.

Browse it in the [notification center](./center.md), list it with
`scootnotify msg history`, bring an entry back with
`scootnotify msg restore [ENTRY]` (the newest without a key, even under
do-not-disturb), and clear it with
`scootnotify msg clear ENTRY | --app APP | --all`.

A card that do-not-disturb or a rule held is an *open* entry: the app
was never told it closed, so its actions still work
(`msg invoke --entry ENTRY [ACTION]`, or its buttons in the center), and
restoring it brings back the notification itself. It closes when you
invoke, clear or dismiss it, when it falls out of a full ring (reason
4), or when the app closes it. A card that showed and closed is a
*closed* entry: restoring it makes a new card with a new id, and none of
its actions can reach the app.

The unread count is live cards plus history entries not yet seen in the
center. An expired card was put away rather than read, so it stays
counted until the center shows it: the bell's badge does not drop while
the card flies to it. A card you dismiss or an app closes keeps the
seen rule (seen when it was on screen). Each `restore` marks one entry
seen, and opening the center marks them all.

## Do not disturb

While do-not-disturb is on, new cards skip the screen and go straight to
history, except critical ones (while `dnd_allows_critical` holds) and
cards a rule lets through (`dnd_bypass`). Turning it off shows nothing
retroactively; `restore` brings an entry back.

```sh
scootnotify msg dnd on       # hold everything but criticals
scootnotify msg dnd toggle   # the bell's right click runs this
scootnotify msg dnd status   # or with no argument: the mode, its source, quiet hours
```

**Quiet hours** turn do-not-disturb on and off by the local clock every
day:

```toml title="notify.toml"
dnd_from = "22:00"
dnd_to = "07:00"
```

- `dnd_from`: when do-not-disturb turns on. Type: `"HH:MM"`, 24-hour,
  `00:00` to `23:59`. Default: unset (no quiet hours). Set it with
  `dnd_to`; the two must differ. Example: `dnd_from = "22:00"`.
- `dnd_to`: when it turns off. A time before `dnd_from` crosses
  midnight. Type and default as `dnd_from`. Example: `dnd_to = "07:00"`.

A manual choice (`msg dnd`, the bell, the center's switch) holds until
quiet hours next start or end: turning it off at 23:00 inside a
22:00–07:00 window keeps it off until 07:00. Without quiet hours a
manual choice holds until the next one. It survives a reload, never a
restart.

The times are in the zone `TZ` names, else `/etc/localtime`; a new zone
counts within ten seconds of use: a notification or a request has it looked
for, and nothing does while the daemon is idle. Across a
daylight-saving change, a start or end in the skipped hour happens when
the clock jumps past it, and one in the repeated hour happens once.
Suspend and clock changes do not delay a start or end.

> **Symptom:** do-not-disturb turns back on by itself.
> Quiet hours started: a manual choice lasts until their next start or
> end. `msg dnd status` shows `"source":"schedule"` and when it next
> changes (`until`, in CLOCK_REALTIME ms).

## The bar feed

On every change of do-not-disturb or of the unread count, and only then,
the daemon sends `set notifications <payload>` to the bar's control
socket. The bar needs a `notifications` module placed: the
[`bell`](../scootbar/modules.md#the-bell) (`[bell.notifications]`, which
also opens the notification center) or a `push` module (see
[Button, push and exec modules](../scootbar/modules.md#button-push-and-exec-modules)).
Without one the daemon logs once and leaves the bar alone. A bar started
later catches up when its socket appears.

The payload is `{text, class, tooltip, icon?, count, dnd, latest-hue?,
received?, received-hue?}`: `DND n` (or `DND`) with class `muted` while
do-not-disturb is on, the count `n` with class `urgent` (any counted card
is critical) or `normal` otherwise, and `{text: ""}` when idle. `count` (a
whole number) and `dnd` (a boolean) are for the bell, as are the flash
keys: `latest-hue` is the newest arrival's app color, and a card landing
in the bell adds `received` (a sequence that changes with every landing)
with `received-hue` (that app's color). A `push` module ignores them.

A card hovered on the stack, or a row focused in the notification
center, sends one more line besides the count:
`{"protocol":1,"type":"highlight-window","window":12,"hue":280}` (no
`window`, `null`, or `0` clears it). It asks the bar's
[`minimap`](../scootbar/modules.md#column-minimap) to fill the column
whose focused window is `window` in the card's app hue. When the center
is open with a row focused, that row wins over a card hovered under the
panel. The look's `card.app-accent = false` and a critical card's
`urgent` tile do not change the app hue; the bar's own `app-colors`
decides whether the mark uses the hue or the accent, and a focused
column keeps its focused fill (`active-color` included).

The bar write is non-blocking on the daemon's loop: one short line on
its own connection, closed without waiting for the reply. The scoot
`windows` query is off the loop on one worker thread with a bounded
connect and read, so a slow or wedged scoot cannot hold up cards,
expiry, signals or input; a missing or wedged bar costs the loop no
wait either. A source on another workspace draws nothing on the current
strip; the held window id stays, so switching to that workspace lets the
mark appear. A source on another output is marked on that output's bar
at once: one scootbar process draws every output's strip, and the strip
that holds the window matches. A source in a clipped minimap column, a
floating window, or a stacked window that is not its column's focused
window marks nothing.
The daemon sends one clear at startup, so a mark left by a previous run
cannot outlive it while the bar is running; a clear attempted while no
bar answers is dropped, and a bar started later has no mark to clear.

### Progress in the bar

A notification whose latest update carries a progress hint (`value`) is not
a card while the work goes on, but a ring in the bar's
[`activities`](../scootbar/modules.md#activities) module. The update without
the hint, or with `value` at 100, is the result: the ring goes and the result
comes up as a card, on top of the stack.

There is nothing to set. To have progress on cards as before, leave
`activities` out of your `bar.toml`.

These stay cards:

- a critical notification,
- one that is to stay 10 seconds or less (`notify-send -t 2000`), and a
  volume or brightness level (`x-canonical-private-synchronous` or
  `x-dunst-stack-tag`),
- one the center would not keep (`transient`, or a rule's `history = false`),
- all of them while the bar is not running, is hidden or has no
  `activities` module, or has no room for all its rings. If the bar goes
  while work is in progress, the rings come up as cards within a second.

An app that stops without a result does not keep its ring: it goes into the
[center](./center.md) 5 minutes after its last update, or 30 seconds after a
first one that none followed. An `expire_timeout` the app sets counts
instead, and with `0` the ring stays until the app closes it.

Do-not-disturb does not hold rings back, as they interrupt nothing, but the
result waits in the center. Progress of low urgency is the same, unless
`low_urgency = "popup"`. Without a bar to show the ring, both wait in the
center from the start.

With `hold_while_fullscreen`, a ring stays in the bar and its result comes up
when you leave the fullscreen window. Until then a click on a ring does
nothing.

- `bar_icon_unread`: the icon sent beside the unread count, overriding
  the module's static icon while set. Type: empty or exactly one
  character. Default: empty (no icon sent). Example:
  `bar_icon_unread = "●"`.
- `bar_icon_dnd`: the icon sent while do-not-disturb is on. Type: empty
  or exactly one character. Default: empty (no icon sent). Example:
  `bar_icon_dnd = "☾"`.

> **Symptom:** the bar never shows a count.
> The module is not placed, or the bar is not running: the daemon's
> stderr says which. A running bar that still shows its placeholder is
> waiting for the next change.

## Rules

`[[rule]]` tables match cards and steer them, in file order. A rule
with no match key matches everything. Every matching rule applies; for
the single-value actions the later rule wins; every matching `exec`
runs. At most 32 rules.

```toml title="notify.toml"
[[rule]]
app_name = "Mail"
category = "email."
set_urgency = "normal"
timeout_ms = 8000

[[rule]]
app_name = "Volume"
hide = true

[[rule]]
app_name = "Thunderbird"
exec = ["play", "/usr/share/sounds/new-mail.wav"]
```

Match keys (all optional, all must hold):

- `app_name`: exact app name. Type: string, 1 to 128 bytes. Example:
  `app_name = "Mail"`.
- `desktop_entry`: exact desktop entry. Type: string, 1 to 128 bytes.
  Example: `desktop_entry = "firefox"`.
- `category`: exact category, or a prefix when it ends with a dot.
  Type: string, 1 to 128 bytes. Example: `category = "device."` matches
  `device.added`.
- `urgency`: `low`, `normal` or `critical`. Example:
  `urgency = "critical"`.
- `summary_contains`: a plain substring of the summary, not a regex.
  Type: string, 1 to 128 bytes. Example:
  `summary_contains = "Download complete"`.

Action keys:

- `set_urgency`: the card's urgency, over the app's. Type: `low`,
  `normal` or `critical`. Example: `set_urgency = "low"`.
- `timeout_ms`: the expiry, over the resolved one. Type: integer, 0 to
  86400000 (0 never expires). Example: `timeout_ms = 30000`.
- `hide`: straight to history, never on screen. Type: boolean, default
  `false`. Example: `hide = true`.
- `history`: `false` keeps the card out of history, shown or not. Type:
  boolean, default `true`. Example: `history = false`.
- `output`: this card's output, over the file's. Type: string (1 to 256
  printable bytes). Example: `output = "HDMI-1"`.
- `dnd_bypass`: shows through do-not-disturb, like a critical card.
  Type: boolean, default `false`. Example: `dnd_bypass = true`.
- `exec`: a command run on arrival, as an argv list, never through a
  shell (use `["sh", "-c", "..."]` for a shell line). The card's fields
  are in `SCOOTNOTIFY_APP`, `SCOOTNOTIFY_SUMMARY`, `SCOOTNOTIFY_BODY`,
  `SCOOTNOTIFY_URGENCY`, `SCOOTNOTIFY_CATEGORY`,
  `SCOOTNOTIFY_DESKTOP_ENTRY` and `SCOOTNOTIFY_ID`. At most 16 words,
  each 1 to 4096 bytes. It never fires for a `replaces_id` update, and at
  most 4 run at once (past that the spawn is refused with a log line).
  Example: `exec = ["play", "ding.wav"]`. This is how to play a sound:
  the daemon plays none itself.

> **Symptom:** a rule never fires.
> Match keys are exact (except `category` ending in a dot, and
> `summary_contains`). Check `msg list --json` for the card's real
> `app_name` and `category`: senders often name themselves differently
> from the app you see.

> **Symptom:** the sound never plays.
> Check the daemon log for `cannot run`: the program must exist and
> run. Past 4 running commands the spawn is refused until one exits.

## The look layer

Colors, font, opacity and corners come from the active look, not from
this file. Depth, motion, card styles and title weight come from the
look too, unless this file sets them (see [Effects over any
look](#effects-over-any-look)). The daemon reads
`<state>/look/notify.toml` at start; a missing layer is a warning. The
user's file wins per key over the look, and the look over the built-ins.
`msg reload --look` re-reads only the look layer, never the file, so a
look swap works under a half-edited file.

To keep the built-in colors whatever look is active, set
`look = false`. A plain `msg reload` then applies the built-ins, and
`msg reload --look` answers ok and changes nothing. The switch is all or
nothing: to change one value of the look, override it in the look's
`[apps.scootnotify]` table instead. With the Nix profile, `look = false`
is what [`theme.targets.notifications.enable =
false`](../../desktop/notifications/) writes.

| Element | Role |
|---|---|
| Card fill | `surface` (default `background`), at `opacity.popups` |
| Summary | `foreground` |
| Body, app name | `dim`; `foreground` when `dim` is under 4.5:1 on the card |
| Time, close glyph, "N more" | `dim` |
| Ring (low, normal) | the ladder's `hairline` over the card (default `foreground` at 10%) |
| Ring, critical | `urgent` |
| App tile | the app's own color (see [Card styles](#card-styles)), or `accent` with `card.app-accent = false`; `urgent` on a critical card |
| First button | the app's own color at the ladder's `selected` alpha (default 18%), or `accent` with `card.app-accent = false`; `urgent` on a critical card |
| Hovered quiet button, close and pill | the ladder's `hover` over the card (default `foreground` at 8%) |
| Glow (`shadow = "glow"`) | `border` on low cards, `focus` on normal ones, `urgent` on critical |
| Progress bar (a critical card, the center) | `accent` over a `dim` track |
| Capsule progress ring | `accent` over a track of `foreground` at 22% |
| Link text (not clickable) | `accent` |
| Font | `fonts.ui` (see [Fonts](#fonts)), at `fonts.popup-size` |
| Corners | the file's `radius` if set, else `shape.radius` (0 when the look sets none); or `card.shape` |
| Shadow, fill | `effects.shadow`, `effects.fill` (see [Depth](#depth)) |
| Frosted backdrop | `effects.backdrop`, `effects.backdrop-tint`, `effects.backdrop-blur` (see [Frosted backdrop](#frosted-backdrop)) |
| Motion | `effects.motion`, `effects.motion-duration-ms`, `effects.motion-bounce`, `card.enter`, `card.exit` (see [Motion](#motion)) |
| Accent marker, outline, per-app color | `card.mark`, `card.shape`, `card.app-accent` (see [Card styles](#card-styles)) |
| Summary weight and spacing | `title.weight`, `title.spacing` (see [Title weight and spacing](#title-weight-and-spacing)) |

A look with a [`[state]`
table](../reference/look-format.md#state-ladder) themes the cards and the
notification center. On a card, the ring is the ladder's `hairline` over
the surface, a hovered quiet button, close or pill is its `hover`, and the
first button is the app color at its `selected` alpha (`urgent` on a
critical card). In the center, the panel ring is `hairline` over the
surface, the Clear all button and the switch's ring use `hover` and
`selected`, and the switch's off track is `selected`; the center's rows
(group heads and entries), dismiss buttons and quiet button fills take the
step's **alpha over `foreground`**, not its role color. Without `[state]`
the defaults in the table are the foreground ladder, so nothing changes.

`colors.hover`, `colors.match`, `colors.selection`,
`colors.selection-text` and `colors.accent-fg` are accepted and draw
nothing on a card.

### Effects over any look

Depth, motion, card styles and title weight can also be set in
`notify.toml`, in `[effects]`, `[card]` and `[title]` tables. They win
per key over whatever look is active, so one setting turns a shadow or a
spring on for every look. A key the file does not set stays the look's.

```toml title="notify.toml"
[effects]
shadow = "soft"
motion = "spring"
motion-duration-ms = 240

[card]
mark = "stripe"

[title]
weight = 600
```

| Table and key | Value | Same as the look's |
|---|---|---|
| `[effects]` `shadow` | `none`, `soft`, `deep` or `glow` | `effects.shadow` ([Depth](#depth)) |
| `[effects]` `fill` | `solid` or `gradient` | `effects.fill` ([Depth](#depth)) |
| `[effects]` `motion` | `none`, `ease-out` or `spring` | `effects.motion` ([Motion](#motion)) |
| `[effects]` `motion-duration-ms` | whole number, 0 to 1000 | `effects.motion-duration-ms` |
| `[effects]` `motion-bounce` | number, 0 to 1 | `effects.motion-bounce` |
| `[effects]` `backdrop` | `none` or `frosted` | `effects.backdrop` ([Frosted backdrop](#frosted-backdrop)) |
| `[effects]` `backdrop-tint` | number, 0 to 1 | `effects.backdrop-tint` |
| `[effects]` `backdrop-blur` | whole number, 0 to 64 | `effects.backdrop-blur` |
| `[card]` `enter`, `exit` | `slide`, `fade`, `scale` or `drop` | `card.enter`, `card.exit` |
| `[card]` `mark` | `none`, `stripe`, `dot` or `badge` | `card.mark` ([Card styles](#card-styles)) |
| `[card]` `shape` | `rounded` or `pill` | `card.shape` |
| `[card]` `app-accent` | `true` or `false` | `card.app-accent` |
| `[title]` `weight` | whole number, 100 to 900 | `title.weight` ([Title weight and spacing](#title-weight-and-spacing)) |
| `[title]` `spacing` | whole number, -2 to 8 | `title.spacing` |

All keys are optional and unset by default. They use the look's token
names, with hyphens, unlike the snake_case keys elsewhere in this file.
Any other key in these tables (`font-size`, a color) refuses the file,
and so does a top-level `shadow` or `motion`. A value outside its list
or range does not refuse the file: the daemon logs
`notify.toml: ... refused ...: value ignored`, the key keeps the look's
value, and `daemon --check` prints the same line and still exits 0.

These keys apply with `look = false` too. A plain `msg reload` re-reads
them; after `msg reload --look` or `scoot look apply` they still win over
the new look. With the Nix profile,
`programs.scoot.desktop.theme.overrides` writes these tables (see [Look
and theme](../../desktop/look/#look-independent-effects)).

> **Symptom:** `daemon --check` says `config refused: [effects] has no key`.
> `[effects]` takes only `shadow`, `fill`, `motion`,
> `motion-duration-ms`, `motion-bounce`, `backdrop`, `backdrop-tint` and
> `backdrop-blur`. `enter`, `exit`, `mark`, `shape` and `app-accent` go
> in `[card]`, and `weight` and `spacing` in `[title]`.

### Depth

A look can give the cards a shadow and a gradient fill. Both are off by
default. Set them in `look.toml`:

```toml title="look.toml"
[effects]
shadow = "soft"      # none | soft | deep | glow
fill = "gradient"    # solid | gradient
```

To override one for the notifier alone, put the key in the look's
`[apps.scootnotify]` table (`shadow = "glow"`). `scoot look validate`
refuses a value outside the lists.

| `shadow` | What it draws | Room it needs |
|---|---|---|
| `none` | Nothing. The default. | none |
| `soft` | A low shadow: 4 px down, 12 px blur, 36% black. | 8 px above, 12 px at the sides, 16 px below |
| `deep` | A heavy shadow: 10 px down, 28 px blur, 55% black. | 18 px above, 28 px at the sides, 38 px below |
| `glow` | A 16 px halo in the card's urgency color (`border` low, `focus` normal, `urgent` critical), at 51%. | 16 px on every side |

| `fill` | What it draws |
|---|---|
| `solid` | The `surface` color, flat. The default. |
| `gradient` | Light at the top: on a dark `surface` the top is about 10% lighter, fading to `surface`; on a light one the bottom is about 8% darker. |

The shadow's room comes out of the margin: with scoot's default 12 px
gap and `soft`, a top-right stack still sits 12 px from the screen edge
(a bottom-anchored one needs 16 px). A margin smaller than the room
moves the cards that much further in. The shadow is never clickable.
`soft` and `deep` are black, so they nearly vanish over a near-black
wallpaper; `glow` reads on any background.

> **Symptom:** a look sets `shadow` and the cards have none.
> The daemon logs `shadow refused ... value ignored` for a value outside
> `none`, `soft`, `deep` and `glow`. Check `<state>/look/notify.toml` for
> a `shadow` line, and that the config has no `look = false`.

> **Symptom:** the cards sit further from the screen edge than
> `margin_px`.
> The shadow's room is larger than the margin (for a top-right stack,
> 12 px for `soft` and 28 px for `deep`). Raise `margin_px`, or pick a
> lighter `shadow`.

### Frosted backdrop

A look can frost the cards, the "Clear all" pill and the notification
center: each shows the wallpaper behind it, blurred, under its own fill.
Set it in `look.toml`, or for every look in `notify.toml`'s `[effects]`
table ([Effects over any look](#effects-over-any-look)):

```toml title="look.toml"
[effects]
backdrop = "frosted"   # none | frosted
backdrop-tint = 0.82   # the fill's alpha over the blur, 0 to 1
backdrop-blur = 30     # logical pixels, 0 to 64
```

| Key | Type | Default | What it does |
|---|---|---|---|
| `backdrop` | `none` or `frosted` | `none` | `frosted` paints the blurred wallpaper under every card, the pill and the center, with the fill over it at `backdrop-tint`. |
| `backdrop-tint` | number, 0 to 1 | `0.8` | How much the fill covers the blur: 1 is the plain fill, 0 the bare blur. |
| `backdrop-blur` | whole number, 0 to 64 | `30` | The blur's strength, in logical pixels. |

`msg reload` applies the user's `[effects]`; `msg reload --look` and
`scoot look apply` apply the look's.

- **It is the wallpaper, not the windows.** A card over a terminal shows
  the frosted wallpaper behind that terminal, as if the windows were not
  there.
- **Frosted cards are opaque.** The look's `opacity.popups` no longer
  applies.
- **It needs scootbg** running for this display (see [scootbg's
  backdrop](../scootbg/index.md#a-backdrop-for-frosted-surfaces)).
  Without it, or on an output scootbg shows nothing on, the cards keep
  the flat fill at `opacity`. A new wallpaper, output or scale reaches
  the cards at their next paint.
- **Reduced transparency** (`[accessibility] reduce-transparency = true`
  in scoot's config) makes every card, the pill and the center opaque,
  frosted or not (see [Accessibility](../scoot/configure.md#accessibility)).

> **Symptom:** a frosted look shows flat cards.
> Check that scootbg runs for this display (`scootbg query`) and that
> `$XDG_RUNTIME_DIR/scootbg-NAME.backdrop/index` lists the output the
> cards are on. Check `scoot msg subscribe accessibility` for
> `"reduce_transparency":true`, which turns frosting off.

> **Symptom:** the frosted part does not match the wallpaper around the
> card.
> The cards place the backdrop by the bar's reserved space, read when
> the stack appears, when the center opens, and on a reload. A bar that
> changes height while cards are shown corrects itself the next time the
> stack appears. Under another compositor they assume no bar.

### The card

Every card has the same anatomy, whatever the look:

- **App tile** at the left, 36 px: the app's [icon](#icons), or its
  initial on the app's own color, in a soft halo of that color. A
  critical card's tile is `!` on `urgent` when there is no icon, and an
  icon carries `!` on its corner.
- **Summary** (two lines at most), then the **body** (`body_lines`). A
  line break in the body (a newline, or a lone CR, VT, FF or NEL) starts a
  new line, and blank lines are skipped. A line break in the summary
  reads as a space. A body that starts with spaces and then a word wider
  than the card still draws that word, cut at the card's edge.
- **Image** (`image-data`, else `image-path`): a 44 px rounded square
  at the right. An image the same file as `app_icon` is not drawn twice,
  and a theme name in `image-path` with no `app_icon` is the tile's
  [icon](#icons), not an image. One that cannot be decoded leaves an empty
  square.
- **Progress**. A card whose latest update carries the `value` hint is a
  [ring in the bar](#progress-in-the-bar) while the work runs. Where no bar
  shows it, it is a
  compact **capsule** while the work runs: one line (a 24 px app tile and
  the summary) and a progress ring, with any action buttons, the close
  button and the source map still where they are on a card. The body and
  the meta line wait; with an empty summary the line is the body's first
  line, else the app's name. The update that drops `value` (the result)
  grows the capsule into the full card on the look's motion: same width,
  growing downward (upward with a bottom `anchor`). Without motion it
  snaps. A burst of `value` updates keeps the capsule's place;
  the ring redraws in place. A
  critical card keeps its full shape and its progress bar, so its message
  and "!" are never hidden. A card updated in place (`replaces_id`) keeps
  its place in the stack.
- **Buttons**, up to four. The first is filled with the app's color at the
  ladder's `selected` alpha (`urgent` on a critical card, one more `hover`
  step while hovered); the rest stay quiet until hovered, then take the
  ladder's `hover` over the card.
- **Meta line**: the app name and how long ago
  ([`time_style`](#limits)), "foot · now".

With app accents on (the default), the app's color is also washed
faintly across the card from its left edge. A critical card keeps the
`urgent` ring.

**Under the pointer** the card lifts, the meta line changes to "Go to
foot →", and a close button (×) appears in the top-right corner. The
pointer anywhere on the stack pauses every card's expiry.

While the pointer is on a card, a small map of its source window's
workspace appears under the card: one cell per tiled column. The source
column is lit in the card's accent — the app's own color by default,
the look's accent with `card.app-accent = false`, and `urgent` on a
critical card. The other cells use the look's `pressed` step over the
card surface, the same tint the bar's minimap uses when its
`app-colors` is off; with `app-colors` on (the bar's default) the bar
paints unmarked columns in each app's own hue, so the two surfaces can
differ there. It says where the click will land before the click,
including for a source on another workspace (the bar's minimap marks
only the current strip). Up to 24 cells are drawn: past that the map
clips around the source and a small dot at each clipped side says so.
A click on the map is a click on the card's body, so it goes to the
same window. There is no map for a floating window (it sits in no
column), for no match, or with origins off.

**Clicks:** a click on the card's body goes to the app: under scoot the
window the notification came from is focused and scrolled into view,
then the notification's `default` action runs, or the card closes when
it has none. A button runs its action; the close button and a right
click dismiss; a middle click, or the "Clear all" pill, dismisses all
(reason 2). The cards never take the keyboard; bind
`scootnotify msg go [ID]` and `msg dismiss ID` instead (see
[the CLI](./cli.md)). A card takes clicks only where it is drawn: its
cut corners and its shadow click through.

scootnotify finds the source window this way:

1. A window whose client is the process that sent the notification, or
   one of its parents (up to eight), the nearest winning: `notify-send`
   run by a build in a terminal finds that terminal.
2. Otherwise, a window whose app id matches the notification's
   `desktop-entry` or app name (case-insensitive; `org.gnome.Nautilus`
   matches `nautilus`).

Among several matches the focused window wins, else the oldest. The
match is made at the click, so windows opened or closed since the card
arrived count. `msg list` shows it as `source` (the `notify` events of
`msg subscribe` do not). A sandboxed (Flatpak)
sender has no process to match.

> **Symptom:** a click on a card focuses the wrong terminal.
> One process with several windows (a terminal server such as
> `foot --server`) cannot say which window ran the command, so the
> focused or the oldest one wins. Run the command in a standalone
> terminal, or have it send a `default` action of its own.

**How cards arrive and leave**, under a look with motion: a new card
grows out of the bar's [bell](../scootbar/modules.md#the-bell), and an
expired one shrinks and fades back into it, since it is kept in the
[center](./center.md) the bell opens. Both need the bar on the same edge
as the stack and the bell on the stack's output (the one `output` names,
or the only one); otherwise a new card enters by its `card.enter` style
and an expired one glides up toward the bar, with no landing flash (there
is no bell to receive it). The first card after the
daemon starts needs the bar's bell to have been reported already; a bar
that starts later is known from the next card. The bell's badge holds
the count while the card flies, then flashes the app's color as it
lands. A counted critical keeps the `urgent` badge, so its landing flash
is there but the urgent badge is what shows. With `motion = "none"`
cards appear and go at rest, with no receipt flash: the count was
already on the badge. A `transient` card, or one a rule keeps out of
history, has nowhere to be put away: with a bell it still shrinks into
it, but its count drops at expiry and there is no receipt.

### Icons

The tile draws the first of these that applies:

1. `app_icon`: a PNG file (a path or `file://` URI), or a theme name such
   as `firefox`.
2. With no `app_icon`, a theme name in the `image-path` hint. This is how
   `notify-send -i NAME` and GLib apps send a named icon.
3. The `desktop-entry` hint, when neither of those gives an icon: the
   `Icon=` of `applications/<id>.desktop` in `$XDG_DATA_HOME` or
   `$XDG_DATA_DIRS`, or the id itself as a theme name when there is no such
   file or line.
4. The app's initial.

An `app_icon` that is a file which cannot be read goes straight to the
initial.

The [notification center](./center.md) draws the same icon on each app's
tile, looked up the same way from the app's newest entry that names an
icon or a desktop entry. `image-data` is never kept in history, so an app
that sends only pixels has its initial there, and a picture a card carried
is never the app's icon.

Any other `image-path`, and `image-data`, is the image at the right.

A theme name is looked up in the look's icon theme (`[icons] theme`,
default `Adwaita`), the themes it inherits, `hicolor`, then
`/usr/share/pixmaps`. Only PNG files are drawn.

The themes are read in the background, never while a notification is
arriving. The first card that names a theme icon, after start or after
the look's icon theme changes, shows its initial, and the icon replaces
it when the read ends: a few milliseconds on a local disk, up to a few
hundred on a network or virtual file system. A path is drawn at once. The
center shares that read: a panel opened after a card has shown an icon
draws it at once, and one opened on a cold start shows initials until the
read ends.

```bash
notify-send -i firefox 'Download finished'
notify-send -h string:desktop-entry:org.gnome.Nautilus 'Copy finished'
```

> **Symptom:** an app shows its initial although it has an icon.
>
> The theme only has it as SVG, which scootnotify does not draw. Check
> with `find /usr/share/icons ~/.local/share/icons -name '<name>.*'` (on
> NixOS, `/run/current-system/sw/share/icons`). A PNG at any size is
> enough: put one in `~/.local/share/icons/hicolor/48x48/apps/`. A newly
> installed icon is picked up within a minute: the next notification that
> misses it shows its initial, and the icon replaces it once the themes
> are read again in the background.

### Card styles

A look can mark each card with an accent, give the cards a pill outline,
and choose between each app's own color and the look's `accent`. These
are notifier keys, in the look's `[apps.scootnotify]` table, quoted:

```toml title="look.toml"
[apps.scootnotify]
"card.mark" = "stripe"      # none | stripe | dot | badge
"card.shape" = "pill"       # rounded | pill
"card.app-accent" = false   # true (default) | false
```

`scoot look validate` refuses a value outside its list.

| `card.mark` | What it draws |
|---|---|
| `none` | No marker. The default. |
| `stripe` | A 3 px bar down the card's left edge, inside the ring. |
| `dot` | An 8 px dot at the start of the meta line. |
| `badge` | Nothing more: every card already has the tile. Accepted so older looks keep validating. |

The marker takes the card's accent: the app's own color, the look's
`accent` with `card.app-accent = false`, or `urgent` on a critical card.

`card.app-accent` (on by default) gives every app a color from its
`desktop-entry` hint, else its app name. A reverse-DNS id keys on its
last part (`org.gnome.Nautilus` is `nautilus`), and case does not
matter. A few Flatpak ids that end in a generic word are known whole:
`com.spotify.Client` is `spotify`. The same app gets the same color on every run and machine, in
the launcher, on its window rows and on its cards. Common apps have
hand-picked hues so neighbors in a stack read apart (`foot` pink,
`scoot` violet, `claude` orange, `firefox` red, `thunderbird` blue,
`spotify` green, `telegram` cyan); any other app gets one of the same twelve hues, picked
from its name. An app with no name uses the look's `accent`.

| `card.shape` | What it draws |
|---|---|
| `rounded` | The corner radius from the config file, else the look's. The default. |
| `pill` | Ends rounded to half the card's height, at most a 36 px radius. The content moves 8 px further in on each side. |

A `stripe` on a `pill` shows only as a short sliver; `dot` suits a pill
better.

> **Symptom:** a look sets `card.mark` and the cards have none.
> The daemon logs `card.mark refused ... value ignored` for a value
> outside `none`, `stripe`, `dot` and `badge`. Check
> `<state>/look/notify.toml` for a `[card]` table, and that the config
> has no `look = false`.

> **Symptom:** every app's tile is the same color.
> The look or `notify.toml` sets `card.app-accent = false`, or the app's
> name is empty (`msg list --json` shows the `app_name` the sender gave).

> **Symptom:** the meta line shows the wrong time.
> The time is in the zone `TZ` names, else `/etc/localtime`'s. Check
> `TZ` in the daemon's environment (`systemctl --user show-environment`).

### Fonts

scootnotify has no fontconfig. It picks the card font in this order:

1. `--font PATH`.
2. The look's `font-file`: the file `scoot look apply` resolved the
   look's UI family to (with `fc-match`, or the look's own
   `[fonts.files]` entry). A `[apps.scootnotify] font` override drops
   it, since it names a different family.
3. The look's `font` family (`fonts.ui`), found by file name in
   `$XDG_DATA_HOME/fonts` (`~/.local/share/fonts`), `~/.fonts`,
   `$XDG_DATA_DIRS/fonts`, `~/.nix-profile/share/fonts`,
   `/etc/profiles/per-user/$USER/share/fonts`, `/usr/share/fonts`,
   `/usr/local/share/fonts`, NixOS's
   `/run/current-system/sw/share/X11/fonts` and `.../share/fonts`, up to
   six directories deep. Only when none of these has the family, each
   `<dir>` in fontconfig's configuration is searched too
   (`/etc/fonts/fonts.conf`, or `$FONTCONFIG_FILE`, and the files it
   includes: on NixOS, every `fonts.packages` entry). A relative name is
   looked up as fontconfig does, in `$FONTCONFIG_PATH`'s folders and then
   `/etc/fonts`, and an included folder gives only its `[0-9]*.conf`
   files. Only those lists are read, never fontconfig's matching rules. Case, spaces, hyphens and
   underscores do not matter: `DroidSansM Nerd Font Propo` finds
   `DroidSansMNerdFontPropo-Regular.otf`. Only `.ttf` and `.otf` files
   named the family, or the family plus `Regular`, `Variable` or `Bold`,
   count; a variable font's axes in brackets (`Inter[opsz,wght].ttf`)
   are not part of the name.
4. The first well-known file (DejaVu Sans, then Noto Sans), else DejaVu
   Sans and then Noto Sans found by file name in the directories above.

Beside the regular face the cards load the summary's weight
(`title.weight`, 600 by default), bold for `<b>`, and italic for `<i>`,
each the family's nearest face:

- **A variable font** (one file with a weight axis, such as
  `InterVariable.ttf`) is set to the exact weight. Its italic is the
  `-Italic` file beside it.
- **Static files** are found beside the regular one by name:
  `Inter-Regular.otf` takes `Inter-SemiBold.otf` for 600,
  `Inter-Bold.otf` for 700 and `Inter-Italic.otf` for italic. The weight
  names are `Thin`, `ExtraLight`, `Light`, `Medium`, `SemiBold`, `Bold`,
  `ExtraBold` and `Black` (also `Hairline`, `UltraLight`, `DemiBold`,
  `UltraBold`, `Heavy`), with `Italic` after them for italics.
- **A font collection** (`.ttc`, such as the `Inter.ttc` NixOS's `inter`
  package installs) gives its own faces, but only from a read-only store
  such as `/nix/store`; elsewhere it gives only the regular face.
- **A weight with no face** draws the nearest face there is: 600 with
  only regular and bold files draws bold. A family with no bold draws
  bold runs as the regular face twice, 1 px apart; one with no italic
  slants the upright face.

The font is checked at start, then read each time a card appears with
none showing, and let go once the last card has left: an idle daemon
holds no font. So a font file replaced on disk draws from the next
card that appears with none showing. A `msg reload --look` that changes
the family, the file or `title.weight` looks the new font up at once,
cards on screen or not, and redraws the cards on screen with it. A `--font` file stays through a look reload. If no font can
be read when a card arrives (its package was removed), the card waits
unshown, the log says why once, and the next card tries again.

> **Symptom:** the cards ignore the look's font.
> The daemon logs `the look's font ... has no .ttf or .otf file in the
> font directories` and draws with the default font. Run
> `scoot look apply` again (it writes `font-file`), install the family
> as a `.ttf` or `.otf` file in one of the directories above, or point
> `--font` at the file. With no default font on the machine either, the
> daemon runs headless and the log names the family.

### Title weight and spacing

`title.weight` and `title.spacing` set the summary apart from the body;
the meta line and the body keep their weight.

```toml title="look.toml"
[apps.scootnotify]
"title.weight" = 800    # 100 to 900
"title.spacing" = 1     # -2 to 8, pixels after each character
```

- `title.weight`: a whole number from 100 to 900. Default: 600
  (semibold). Draws the family's face nearest that weight (see
  [Fonts](#fonts)): a variable font at the exact weight, else the nearest
  static file (550 draws `SemiBold`, 650 draws `Bold`). With no face that
  heavy, the summary is drawn twice or three times, 1 px apart. Reload:
  `scootnotify msg reload --look`.
- `title.spacing`: logical pixels added after every character of the
  summary (negative tightens); unset adds none. The summary wraps with
  the spacing included.

> **Symptom:** `title.weight` makes no visible change between 550 and 700.
> The family has no `SemiBold` face, so both draw the bold one. Install
> the family's `SemiBold` file beside the regular one, or a variable font
> of the family.

### Motion

A look can make cards move: a new card slides, fades, grows or drops in,
a closed card fades out, and the cards beside it spring into the space
it left. Motion is off by default, and
[`[accessibility] reduce-motion`](../scoot/configure.md#reduced-motion) in
scoot's config turns it off whatever the look says.

```toml title="look.toml"
[effects]
motion = "spring"          # none | ease-out | spring
motion-duration-ms = 380   # 0 to 1000
motion-bounce = 0.6        # 0 to 1, spring only

[apps.scootnotify]
"card.enter" = "slide"     # slide | fade | scale | drop
"card.exit" = "fade"       # slide | fade | scale | drop
```

| Key | Value | Default | What it does |
|---|---|---|---|
| `motion` | `none`, `ease-out` or `spring` | `none` | The curve every move follows. `none` moves nothing. |
| `motion-duration-ms` | whole number, 0 to 1000 | `250` | How long one move takes. `0` is the same as `none`. |
| `motion-bounce` | number, 0 to 1 | `1` | How far a `spring` overshoots: `0` is the `ease-out` curve, `1` the compositor's own spring (about 9% past the target). Ignored by `ease-out`. |
| `card.enter` | `slide`, `fade`, `scale` or `drop` | `slide` | How a new card arrives when no bell is known (see [The card](#the-card)). |
| `card.exit` | `slide`, `fade`, `scale` or `drop` | `fade` | How a card its app closed, or a live-cap eviction, leaves. A dismissal always slides out; an expiry is stowed into the bell (up toward the bar without one). |

Every style fades the card and adds a move: `slide` comes in 40 px from
the stack's edge, `scale` grows from 88%, `drop` falls 24 px from above.
A leaving card runs its style backwards, without overshoot.

`motion`, `motion-duration-ms` and `motion-bounce` go in `[effects]` for
every app that reads them, or in `[apps.scootnotify]` for the notifier
alone. `card.enter` and `card.exit` are notifier keys: they go in
`[apps.scootnotify]`, quoted.

A card's `NotificationClosed` is sent when it closes, not when it has
faded out. A leaving card cannot be clicked; a moving card is clicked
where it is drawn.

The default look, `afterglow`, sets a soft shadow, a 240 ms spring with
a little bounce, and cards that slide in and fade out.
