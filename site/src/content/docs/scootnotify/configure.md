---
title: Configure scootnotify
description: "Popup placement, timeouts, urgency, and the look layer."
---

How the cards look, where they land, and how long they stay. Every size
here is in logical pixels, drawn at the output's scale: `width_px = 400`
is 400 pixels on a 1x output and 800 on a 2x one. The file
is `$XDG_CONFIG_HOME/scoot/notify.toml`; every key is optional, and a
missing file is the built-in defaults. A typo'd key refuses the whole
file at start (the daemon runs on defaults and says why); `daemon
--check` refuses loudly instead:

```sh
scootnotify daemon --check --config ./notify.toml
```

```toml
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

## Placement

To move the stack, set where it anchors and how far it stands off the
edges:

- `width_px`: the card width in logical pixels. Type: integer, 10 to
  1024. Default: `400`. Example: `width_px = 440`. Reload: `msg reload`.
- `margin_px`: the stack's distance from the screen edges in logical
  pixels. Type: integer, 0 to 128. Default: unset, which follows scoot's
  `[layout] gap` (12 by default, capped at 128), so the stack's top and
  right edges line up with the windows'. Example: `margin_px = 24`.
  Reload: `msg reload`, which also asks scoot for its gap again and
  moves an open [notification center](./center.md) at once. Without
  scoot to ask (another compositor) an unset margin is 12.
- `anchor`: the screen corner. Type: `top-left`, `top-right`,
  `bottom-left` or `bottom-right`. Default: `top-right`. Example:
  `anchor = "bottom-right"`. Reload: `msg reload`.
- `output`: the output the stack shows on. Type: string (1 to 256
  printable bytes) or absent. Default: absent, the
  compositor's choice. Example: `output = "HDMI-1"`. Reload: `msg reload`.
  On hotplug the stack moves if its output left; with zero outputs the
  cards wait with their clocks stopped.

> **Symptom:** the stack sits on the wrong monitor.
> Set `output` to the name scoot reports for the monitor. A name with
> no output left falls back to the compositor's choice and warns once.

## Timeouts and urgency

To change how long cards stay, set the per-urgency defaults and the
clamp. The clock starts on the frame that first presents the card,
not at arrival, so a card held by the lock or by missing outputs
expires normally once shown. Cards already on screen keep expiring
through a manual lock.

- `timeout_low_ms`: low-urgency expiry for `expire_timeout = -1`, in
  milliseconds. Type: integer, at most `timeout_max_ms`. Default:
  `5000`. Example: `timeout_low_ms = 3000`. Reload: `msg reload`.
- `timeout_normal_ms`: normal-urgency expiry for `expire_timeout =
  -1`, in milliseconds. Type: integer, at most `timeout_max_ms`.
  Default: `10000`. Example: `timeout_normal_ms = 8000`. Reload:
  `msg reload`.
- `timeout_max_ms`: what a positive `expire_timeout` is honored up to,
  in milliseconds. Type: integer, 1 to 86400000. Default: `3600000`
  (one hour). Example: `timeout_max_ms = 600000`. Reload: `msg reload`.
- `pause_when_idle_secs`: seconds without input after which every
  expiry clock pauses (0 disables). Type: integer, 0 to 3600. Default:
  `60`. Example: `pause_when_idle_secs = 120`. Reload: `msg reload`. Only
  real input counts (a playing video does not), and an agent driving
  the session keeps cards flowing.

- `low_urgency`: where a low-urgency notification goes. Type:
  `"center"` or `"popup"`. Default: `"center"`. Example:
  `low_urgency = "popup"`. Reload: `msg reload`. With `"center"`, a
  low card never shows on screen: it goes straight to the
  [notification center](./center.md) and the unread count, the
  way do-not-disturb holds a card. A low card the center would not keep
  (`transient`, a rule's `history = false`, or `history_max = 0`) shows
  anyway rather than vanish, and a rule's `dnd-bypass` shows it too. An
  update (`replaces_id`) to a card already on screen stays on screen.

The three urgencies, as scootnotify treats them:

| Urgency | On screen | Expires |
|---|---|---|
| low | no, straight to the center (`low_urgency`) | not on screen |
| normal | yes | after `timeout_normal_ms`, into the center |
| critical | yes, also through do-not-disturb; a `!` tile and an `urgent` ring; never collapsed into the deck | never, unless the client set a positive timeout |

A card that expires is not lost: it lands in the center's history.

> **Symptom:** a low-urgency notification never shows.
> That is `low_urgency = "center"`, the default. Open the center, or set
> `low_urgency = "popup"`, or match the app with a rule that sets
> `urgency = "normal"` (or `dnd-bypass = true`).

> **Symptom:** a card never expires.
> Critical cards never expire unless the client asked with a positive
> timeout. While the pointer is anywhere on the stack every card's clock
> pauses, and input idling pauses them too; they run again when the
> pointer leaves and input returns.

## Limits

- `max_visible`: cards in the stack at once (fanned out, for a deck);
  the pill under the stack counts the rest ("3 more · Clear all"). Type:
  integer, 1 to 16. Default: `3`. Example: `max_visible = 5`. Reload:
  `msg reload`.
- `stack`: how two or more cards stack. Type: `"list"` or `"deck"`.
  Default: `"list"`. Example: `stack = "deck"`. Reload: `msg reload`.
  A list shows every visible card in full. A deck shows the newest card in full with up to two cards behind it as
  sheets peeking 8 px below, each narrower and a step dimmer; critical
  cards never collapse and show in full above the deck. The pill counts
  every card not shown in full. While the pointer is on the stack the
  deck fans out into the list (with the look's motion), and it collapses
  again when the pointer leaves.
- `body_lines`: body lines per card before the ellipsis. Type:
  integer, 1 to 16. Default: `5`. Example: `body_lines = 8`. Reload:
  `msg reload`.
- `border_px`: the card ring's width in logical pixels (0 draws
  none). Type: integer, 0 to 8. Default: `1`. Example: `border_px =
  2`. Reload: `msg reload`. Low and normal cards draw the hairline (the
  foreground at 10% over the card), critical ones `urgent`.
- `time_style`: what the meta line's time says. Type: `"relative"` or
  `"absolute"`. Default: `"relative"`. Example: `time_style =
  "absolute"`. Reload: `msg reload`. The notification center's entries
  follow it too. Relative reads `now` for the first
  minute, then `1m` to `59m`, then the arrival time. A card whose label
  matches the card above it shows no time, so a burst of cards says `now`
  once. Relative labels are rewritten only when one on screen changes:
  the daemon wakes for it (the timer, then the compositor releasing the old
  buffer after the redraw), and only while a card younger than an hour is
  shown. Labels that change within 5 seconds of each other share one wake,
  so a burst of cards ticks once a minute, with a label up to 5 s late. With no card on screen, or with `"absolute"`, nothing ticks.
- `time_format`: how the meta line writes the arrival time (relative labels
  past the hour, and every absolute one). Type: `"24h"` (`21:06`) or
  `"12h"` (`9:06 PM`). Default: `"24h"`. Example: `time_format =
  "12h"`. Reload: `msg reload`. The time is in the local zone (`TZ`,
  else `/etc/localtime`). An absolute label is written whenever the stack
  changes and never ticks on its own, so a card from an earlier day shows
  its date (`Nov 27`) once the stack next changes after midnight.
- `radius`: the card corner radius in logical pixels. Type: integer, 0
  to 64. Default: unset, which shows the look's `shape.radius` (`8` when
  no look is on). Example: `radius = 12`. Reload: `msg reload`. A value
  set here wins over the look.
- `max_live`: live notifications at most; past it the oldest
  non-critical one closes with reason 4. Type: integer, 1 to 1024.
  Default: `128`. Example: `max_live = 64`. Reload: `msg reload`.
- `rate_per_sec`, `rate_burst`: the per-sender token bucket,
  notifications per second and burst. Type: integers, 1 to 1000.
  Defaults: `20`, `40`. Example: `rate_per_sec = 10`. Reload:
  `msg reload`. Past the bucket a `Notify` still gets its id, but the card
  goes unshown.
- `history_max`: history ring entries kept, oldest first. Type: integer,
  0 to 256 (0 keeps none). Default: `64`. Example: `history_max = 100`.
  Reload: `msg reload` (truncates to the new cap, newest kept).
- `dnd_allows_critical`: critical cards show while DND holds the rest.
  Type: boolean. Default: `true`. Example:
  `dnd_allows_critical = false`. Reload: `msg reload`.
- `look`: whether the look layer themes the cards (see [The look
  layer](#the-look-layer)). Type: boolean. Default: `true`. Example:
  `look = false`. Reload: `msg reload`.

## History

Every closed card lands in the in-memory ring (newest last, at most
`history_max`), and so does every card that skips the screen (held by
DND, hidden by a rule, or past the rate bucket). `transient`
notifications never enter. Entries keep app, summary, body, urgency,
category, time and an icon name or path — never pixels. The ring
survives a reload, never a restart. Browse it in the
[notification center](./center.md), read it with
`scootnotify msg history`, bring an entry back with
`scootnotify msg restore [ENTRY]` (the newest without a key, even under
DND), and clear it with `scootnotify msg clear ENTRY | --app APP | --all`.

A card DND or a rule held keeps its id, sender and actions in the ring
(an *open* entry): the app was never told it closed, so its actions can
still be invoked (`msg invoke --entry ENTRY [ACTION]`, or its buttons in
the center), restoring it brings back the notification itself, and it
closes (`NotificationClosed`) when you invoke, clear or restore and dismiss
it, when it falls out of a full ring (reason 4), or when the app closes it.
A card that showed and closed is a *closed* entry: restoring it makes a
new card with a new id, and none of its actions can reach the app.

> **Symptom:** the unread count never drops.
> Turning DND off shows nothing retroactively. Each `restore` marks one
> entry seen; the count is live cards plus unseen history.

## Do not disturb

While DND is on, new cards skip the screen and go straight to history,
except critical ones (while `dnd_allows_critical` holds) and cards a
rule lets through (`dnd_bypass`). A held card's expiry never starts, so
it stays unread until seen. A manual choice survives a reload, never a
restart.

```sh
scootnotify msg dnd on       # hold everything but criticals
scootnotify msg dnd toggle   # the bell's right click runs this
scootnotify msg dnd status   # or with no argument: the mode, its source, quiet hours
```

**Quiet hours** turn DND on and off by the local clock every day:

```toml
dnd_from = "22:00"
dnd_to = "07:00"
```

- `dnd_from`: when DND turns on. Type: `"HH:MM"`, 24-hour, `00:00` to
  `23:59`. Default: unset (no quiet hours). Set with `dnd_to`; the two
  must differ. Example: `dnd_from = "22:00"`. Reload: `msg reload`.
- `dnd_to`: when DND turns off. A time before `dnd_from` crosses
  midnight. Type, default and reload as `dnd_from`. Example:
  `dnd_to = "07:00"`.

A manual choice (`msg dnd`, the bell, the center's switch) holds until
quiet hours' next start or end, then quiet hours take over again:
turning DND off at 23:00 inside a 22:00–07:00 window keeps it off until
07:00, and turning it on at 18:00 keeps it on through the night until
07:00. Without quiet hours a manual choice holds until the next one.

The times are local wall-clock times in the zone `TZ` names, else
`/etc/localtime`, re-read when that file changes. Across a
daylight-saving change, a start or end in the skipped hour happens when
the clock jumps past it, and one in the repeated hour happens once, at
its first occurrence. The daemon wakes once per start and end (a
`CLOCK_REALTIME` timer, so a suspend or a clock change does not delay
it), and holds no timer without quiet hours.

> **Symptom:** DND turns back on by itself.
> Quiet hours started: a manual choice lasts until their next start or
> end. `msg dnd status` shows `"source":"schedule"` and when it changes
> next (`until`, in CLOCK_REALTIME ms).

## The bar feed

On every change of DND or of the unread count (an arrival, a
dismissal, an expiry, a restore, a DND toggle), and only then, the
daemon sends `set notifications <payload>` to the bar's control
socket. The bar needs a `notifications` module placed: the
[`bell`](../scootbar/modules.md#the-bell) (`[bell.notifications]`, which also
opens the notification center) or a `push` module (see
[Button, push and exec modules](../scootbar/modules.md#button-push-and-exec-modules));
without one the daemon logs guidance once per run and leaves the bar
alone. A bar started later shows its placeholder until the owed send
lands when its socket appears.

The payload is `{text, class, tooltip, icon?, count, dnd}`: `DND n` (or
`DND`) with class `muted` while DND is on, the count `n` with class
`urgent` (any counted card is critical) or `normal` otherwise, and `{text:
""}` when idle. `count` (a whole number) and `dnd` (a boolean) say the
same for the bell; a `push` module ignores them. The count is live cards
plus unseen history, so opening the notification center (which marks the
history seen) empties it.

- `bar_icon_unread`: the icon sent beside the unread count (a
  per-update icon, so it overrides the module's static icon while
  set). Type: empty or exactly one character. Default: `` (no icon;
  the key stays out of the payload). Example: `bar_icon_unread =
  "●"`. Reload: `msg reload`.
- `bar_icon_dnd`: the icon sent while DND is on. Type: empty or
  exactly one character. Default: `` (no icon; the key stays out of
  the payload). Example: `bar_icon_dnd = "☾"`. Reload: `msg reload`.

> **Symptom:** the bar never shows a count.
> The module is not placed, or the bar is not running: the daemon
> says which on its stderr, once for the module, once per failed
> change for the bar. A running bar that still shows its placeholder
> is waiting for the next change, unless a send is owed, which lands when the bar's socket appears.

> **Symptom:** the count survives dismissing everything.
> Turning DND off shows nothing retroactively, but it reshapes the bar
> at once (`DND n` becomes `n`). Each `restore` marks one entry seen;
> the count is live cards plus unseen history.

## Rules

`[[rule]]` tables match cards and steer them, in file order. A rule
with no match key matches everything. Every matching rule applies;
for the scalar actions the later rule wins; every matching `exec`
runs, at most 4 children at once.

```toml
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

- `app_name`: exact app name. Type: string, 1 to 128 bytes.
  Example: `app_name = "Mail"`. Reload: `msg reload`.
- `desktop_entry`: exact desktop entry. Type: string, 1 to 128 bytes.
  Example: `desktop_entry = "firefox"`. Reload: `msg reload`.
- `category`: exact category, or a `class.` prefix when it ends with a
  dot. Type: string, 1 to 128 bytes. Example: `category = "device."`
  matches `device.added`. Reload: `msg reload`.
- `urgency`: `low`, `normal` or `critical`. Example:
  `urgency = "critical"`. Reload: `msg reload`.
- `summary_contains`: a plain substring of the summary, never a regex.
  Type: string, 1 to 128 bytes. Example:
  `summary_contains = "Download complete"`. Reload: `msg reload`.

Action keys:

- `set_urgency`: the card's urgency, over the hint's (not named
  `urgency`, since that is the match key). Type: `low`, `normal`
  or `critical`. Example: `set_urgency = "low"`. Reload: `msg reload`.
- `timeout_ms`: expiry over the resolved one. Type: integer, 0 to
  86400000 (0 never expires). Example: `timeout_ms = 30000`. Reload:
  `msg reload`.
- `hide`: straight to history, never on screen. Type: boolean, default
  `false`. Example: `hide = true`. Reload: `msg reload`.
- `history`: `false` keeps the card out of history, shown or not. Type:
  boolean, default `true`. Example: `history = false`. Reload:
  `msg reload`.
- `output`: pins this card's output, over the file's. Type: string (1
  to 256 printable bytes). Example: `output = "HDMI-1"`. Reload:
  `msg reload`.
- `dnd_bypass`: shows through DND, like a critical card. Type: boolean,
  default `false`. Example: `dnd_bypass = true`. Reload:
  `msg reload`.
- `exec`: an argv run on arrival, never through a shell, with the
  card's fields in `SCOOTNOTIFY_APP`, `SCOOTNOTIFY_SUMMARY`,
  `SCOOTNOTIFY_BODY`, `SCOOTNOTIFY_URGENCY`, `SCOOTNOTIFY_CATEGORY`,
  `SCOOTNOTIFY_DESKTOP_ENTRY` and `SCOOTNOTIFY_ID`. At most 16 words,
  each 1 to 4096 bytes. A rule `exec` never fires for a `replaces_id`
  update. At most 4 run at once; past that the spawn refuses with a log
  line. Example: `exec = ["play", "ding.wav"]`. Reload: `msg reload`.
  A sound hook is the expected use: the daemon plays no sound itself.

At most 32 `[[rule]]` tables; a 33rd refuses the file, like any
out-of-range value.

> **Symptom:** a rule never fires.
> Match keys are exact (except `category` past a trailing dot, and
> `summary_contains`). Check `msg list --json` for the card's real
> `app_name` and `category`: senders often name themselves differently
> than the app you see.

> **Symptom:** the sound never plays.
> Check the daemon log for `cannot run`: the program must exist and
> run (a shell line needs `sh -c`, quoted by you). Past 4 running
> children the spawn refuses until one exits.

Every key above applies live: edit the file, then `scootnotify msg
reload`. A refused file keeps the running config and cards, and says
why. `msg reload --look` re-reads only the look layer, never touching
the file, so a look swap works under a half-edited file.

## The look layer

Colors, font, opacity and corners come from the active look, not from
this file. Depth, motion, card styles and title weight
come from the look too, unless this file sets them: see
[Effects over any look](#effects-over-any-look). The daemon reads
`<state>/look/notify.toml` at start (a dangling or missing link means
no layer, plus a warning), with the user's file winning per key over
the look over the built-ins. The thirteen color roles map to the
cards.

To keep the built-in colors whatever look is active, set `look =
false` in the file. The layer is then not read at start, a plain `msg
reload` applies the built-ins, and `msg reload --look` answers ok and
changes nothing, so a look swap does not report a failure. Set it
back to `true` and `msg reload` to re-read the layer. The switch is
all or nothing: the layer carries colors, font size, opacity and
the icon theme, the file carries geometry, timeouts and rules, and
to change one value of the look, override it in the look's
`[apps.scootnotify]` table. With the Nix profile, `look = false` is
what [`theme.targets.notifications.enable =
false`](../../desktop/notifications/) writes.

| Element | Role |
|---|---|
| Card fill | `surface` (default `background`), at `opacity.popups` |
| Summary | `foreground` |
| Body, app name | `dim`; `foreground` when `dim` is under 4.5:1 on the card |
| Time, close glyph, "N more" | `dim` |
| Ring (low, normal) | the hairline: `foreground` at 10% over the card |
| Ring, critical | `urgent` |
| App tile and first button | the app's own color (below), or `accent` with `card.app-accent = false`; `urgent` on a critical card |
| Hovered button, close and pill | `foreground` at 8% over the card |
| Glow (`shadow = "glow"`) | `border` on low cards, `focus` on normal ones, `urgent` on critical |
| Progress bar | `accent` over a `dim` track; when `accent` is under 3:1 on `dim`, a track an eighth of the way from `surface` to `foreground` |
| Link text (underlined, never clickable in v1) | `accent` |
| Font | `fonts.ui`, found by name (see [Fonts](#fonts)), at `fonts.popup-size` |
| Corners | the file's `radius` if set, else `shape.radius`; or `card.shape` |
| Shadow, fill | `effects.shadow`, `effects.fill` (see [Depth](#depth)) |
| Frosted backdrop | `effects.backdrop`, `effects.backdrop-tint`, `effects.backdrop-blur` (see [Frosted backdrop](#frosted-backdrop)) |
| Motion | `effects.motion`, `effects.motion-duration-ms`, `effects.motion-bounce`, and `card.enter`, `card.exit` (see [Motion](#motion)) |
| Accent marker, outline, per-app color | `card.mark`, `card.shape`, `card.app-accent` (see [Card styles](#card-styles)) |
| Summary weight and spacing | `title.weight`, `title.spacing` (see [Title weight and spacing](#title-weight-and-spacing)) |

`colors.focus` and `colors.border` tint only the glow: they no longer draw
the ring or outline the buttons. `colors.hover`, `colors.match`,
`colors.selection`, `colors.selection-text` and `colors.accent-fg` are
accepted and draw nothing on a card; the hover fills come from the
foreground, as in the table.

The corner radius is the look's `shape.radius`, unless the file sets
`radius` (see [Limits](#limits)), which wins. A look that sets no
`shape.radius` has radius 0, so its cards are square, as its bar and
launcher are.

### Effects over any look

Depth, motion, card styles and title weight can also be set in
`notify.toml`, in `[effects]`, `[card]` and `[title]` tables. They win per
key over whatever look is active, so one setting turns a shadow or a spring
on for every look without copying a look. A key the file does not set stays
the look's, and a key the look does not set stays the built-in default.

```toml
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

All keys are optional and unset by default. They use the look's own token
names (with hyphens), unlike the snake_case keys elsewhere in this file.
Only these keys are accepted in these tables: anything else, including
`font-size` or a color, refuses the file like any other typo, and so does
a top-level `shadow` or `motion`.

A value outside its list or range does not refuse the file. The daemon
logs `notify.toml: ... refused ...: value ignored` and the key keeps the
look's value (or the built-in default when the look sets none). `daemon
--check` prints the same line and still exits 0.

These keys apply with `look = false` too: they are yours, over the
built-ins. A plain `msg reload` re-reads them. `msg reload --look` and
`scoot look apply` do not re-read the file, but the values the daemon is
running with still win over the new look.

With the Nix profile, `programs.scoot.desktop.theme.overrides` writes these
tables for you (see [Look and theme](../../desktop/look/#look-independent-effects)).

> **Symptom:** `daemon --check` says `config refused: [effects] has no key`.
> The key is not one of the eight effect tokens. `[effects]` takes
> `shadow`, `fill`, `motion`, `motion-duration-ms`, `motion-bounce`,
> `backdrop`, `backdrop-tint` and `backdrop-blur`;
> `enter`, `exit`, `mark`, `shape` and `app-accent` go in `[card]`, and
> `weight` and `spacing` in `[title]`.

> **Symptom:** a key is set here and the cards do not change.
> Run `scootnotify msg reload`. If the daemon logs `refused ...: value
> ignored`, the value is outside its list or range. The tables live in the
> user's file, not in `<state>/look/notify.toml`, which a look swap
> rewrites.

### Depth

A look can give the cards a shadow and a gradient fill. Both are off by
default. Set them in `look.toml`:

```toml
[effects]
shadow = "soft"      # none | soft | deep | glow
fill = "gradient"    # solid | gradient
```

To override one for the notifier alone, put the key in the look's
`[apps.scootnotify]` table (`shadow = "glow"`). The look renders them as
top-level `shadow` and `fill` keys in `notify.toml`. A value outside the
lists is refused by `scoot look validate`; a hand-edited
`notify.toml` with one is reported in the daemon log and ignored, and the
card keeps its default.

| `shadow` | What it draws | Room it needs |
|---|---|---|
| `none` | Nothing. The default; builds and paints nothing. | none |
| `soft` | A low shadow: 4 px down, 12 px blur, 36% black. | 8 px above, 12 px at the sides, 16 px below |
| `deep` | A heavy shadow: 10 px down, 28 px blur, 55% black. | 18 px above, 28 px at the sides, 38 px below |
| `glow` | A 16 px halo, centered, in the card's urgency color (`border` low, `focus` normal, `urgent` critical), at 51%. | 16 px on every side |

| `fill` | What it draws |
|---|---|
| `solid` | The `surface` color, flat. The default. |
| `gradient` | Light at the top. On a dark `surface` the top edge is lightened about 10% toward white and fades to `surface` at the bottom; on a light one the bottom is darkened about 8%. The card keeps the look's `opacity.popups`. |

The shadow's room comes out of the margin: with a 12 px margin (scoot's
default gap) and `soft`, a top-right stack sits 12 px from the screen edge, as
it does without a shadow (a stack anchored to the bottom needs 16 px). A margin smaller than the room moves the cards that
much further in, since a surface cannot start off screen. The shadow
falls outside the cards only (a translucent card does not show its own
shadow through its body), is never clickable (the gaps and the room
around the stack click through), and is painted when the stack repaints,
not while it is idle.

`soft` and `deep` are black, so they show over light and mid-tone
backgrounds and nearly vanish over a near-black wallpaper; `glow` reads on
any background.

`scootnotify` and `scootlaunch` read these tokens (see the launcher's
[depth](../scootlaunch/panel.md#depth)); `scootbar` ignores `[effects]`,
and an `[apps.scootbar]` `shadow` key refuses at validation.

> **Symptom:** a look sets `shadow` and the cards have none.
> The daemon logs `shadow refused ... value ignored` or `shadow is not
> a shadow style` for a value outside `none`, `soft`, `deep` and `glow`.
> Check `<state>/look/notify.toml` for a `shadow` line, and that the
> config has no `look = false`.

> **Symptom:** the cards sit further from the screen edge than
> `margin_px`.
> The shadow needs room that comes out of the margin. With `margin_px`
> below the room (for a top-right stack, 12 px for `soft` and 28 px for
> `deep`), the cards sit that much further in. Raise `margin_px`, or pick a lighter `shadow`.

### Frosted backdrop

A look can frost the cards, their deck, the "Clear all" pill and the
notification center: each shows the wallpaper behind it, blurred, under
its own fill. Six of the eight shipped looks turn it on (Graphite and Matte
Ink stay flat). Set it in `look.toml`, or for every look in
`notify.toml`'s `[effects]` table ([Effects over any look](#effects-over-any-look)):

```toml
[effects]
backdrop = "frosted"   # none | frosted
backdrop-tint = 0.82   # the fill's alpha over the blur, 0 to 1
backdrop-blur = 30     # logical pixels, 0 to 64
```

| Key | Type | Default | What it does |
|---|---|---|---|
| `backdrop` | `none` or `frosted` | `none` | `frosted` paints the blurred wallpaper under every card, the pill and the center, and the fill over it at `backdrop-tint`. |
| `backdrop-tint` | number, 0 to 1 | `0.8` | How much of the fill covers the blur: 1 is the plain fill, 0 the bare blur. |
| `backdrop-blur` | whole number, 0 to 64 | `30` | The blur's strength (a Gaussian's deviation), in logical pixels. |

Reload: `scootnotify msg reload` (the user's `[effects]`) or `msg reload
--look` and `scoot look apply` (the look's) apply them to the cards on
screen.

**It is the wallpaper, not the windows.** The CPU renderer cannot blur
what changes every frame, so scootbg blurs only the wallpaper, once per
wallpaper change. A card over a terminal shows the frosted wallpaper
behind that terminal, as if the windows were not there. Over bare
wallpaper (where cards and the center usually sit) it is exact.

**Frosted cards are opaque.** With a backdrop under it the fill covers
the screen, so `opacity` (the look's `opacity.popups`) no longer applies,
and the compositor draws nothing under the cards.

**What it needs.** scootbg running for this display: it publishes the
backdrop (see [scootbg's backdrop](../scootbg/index.md#a-backdrop-for-frosted-surfaces)).
Without one, the cards keep the flat fill at `opacity`, never a blank
card: scootbg not running, an output scootbg shows nothing on, or a
backdrop file that cannot be read. (A solid-color wallpaper is frosted
too: its blur is that color.) A new wallpaper, a hotplugged output or a scale change
reaches the cards at their next paint, without a reload.

**Cost.** The backdrop is read and blurred once per wallpaper change,
about 3 ms, only while a card or the center shows (the picture is dropped
when the last one goes, about 1 MB). A repaint of five frosted cards
takes about 0.5 ms longer than flat ones at scale 1 and 1 ms at scale 2;
a card in motion carries the backdrop it was painted with, so frames cost
what they did. Idle, nothing wakes.

**Reduced transparency.** `[accessibility] reduce-transparency = true` in
scoot's config makes every card, the pill and the center opaque, frosted
or not (see [Accessibility](../scoot/configure.md#accessibility)).

> **Symptom:** a frosted look shows flat cards.
> Check that scootbg runs for this display (`scootbg query`) and that
> `$XDG_RUNTIME_DIR/scootbg-NAME.backdrop/index` lists the output the
> cards are on. Check `scoot msg subscribe accessibility` for
> `"reduce_transparency":true`, which turns frosting off.

> **Symptom:** the frosted part does not match the wallpaper around the
> card.
> The cards and the center place the backdrop by the bar's reserved space,
> which they ask scoot for each time the stack appears, each time the
> center opens, and on a reload. Under another compositor they assume no
> bar. A bar that appears or changes height while cards are shown
> corrects itself the next time the stack appears.

### The card

Every card has the same anatomy, whatever the look:

- **App tile** at the left, 36 px with rounded corners: the app's icon
  (`app_icon`), or its initial on the app's own color. A soft halo of the
  app's color sits around it (quieter on light looks). A critical card's
  tile is `!` on `urgent`.
- **Summary** at a medium weight (two lines at most), then the **body**
  (`body_lines`), beside the tile.
- **Image**, when the notification carries one (`image-data`, else
  `image-path`): a 44 px square with rounded corners at the right. An
  `image-path` naming the same file as `app_icon` is not drawn twice; an
  image that cannot be decoded keeps its place as an empty square.
- **Progress bar** from the `value` hint, round-ended. A card updated in
  place (`replaces_id`) keeps its place in the stack: a build's progress
  turns into its result where it was.
- **Buttons**, up to four, each as wide as its label (an equal share each,
  ellipsized, when they do not fit one row). The first is tinted with the
  app's color.
- **Meta line** last, in the small size: the app name and how long ago
  ([`time_style`](#limits)), "foot · now". A card whose time matches the
  card above it shows only the app.

With app accents on (`card.app-accent`, the default), the app's color is
also washed faintly across the card from its left edge (22% at the
edge, gone 58% of the way across), and every text color is checked
against the washed fill in every shipped look. An image sits in its own
column at the right, beside the text, so it never makes the card taller
than the taller of the two. A dark look draws a one-pixel lit edge along the top; `shadow =
"soft"` and `"deep"` add a tight contact shadow under the wide one. A
critical card keeps the `urgent` ring.

**Under the pointer** the card lifts (its fill a step lighter), the meta
line changes to "Go to foot →" (with `›` or `>` if the font has no arrow), and a close button (×, a 26 px click box
with its own hover) appears in the top-right corner. The pointer anywhere on
the stack pauses every card's expiry.

**A click on the card's body** (anywhere outside its buttons and the close
button) goes to the app: under scoot, the window the notification came from
is focused and its column scrolls into view, then the notification's
`default` action runs if it has one, or the card closes. When the window is
gone, the default action still runs (or the card closes). A button runs its
action; the close button and a right click dismiss; a middle click
dismisses all. The keyboard equivalents are `scootnotify msg go [ID]` and
`msg dismiss ID` (see [the CLI](./cli.md)), for binds: the cards never take
the keyboard.

scootnotify finds the source window this way:

1. When the card arrives, the daemon asks the bus for the sender's process
   id and walks up its parent processes (`/proc`), up to eight. A window
   whose client is one of those processes is the source, the nearest
   winning: `notify-send` run by a build in a terminal finds that
   terminal. An update (`replaces_id`) from another process keeps the
   first sender's chain behind its own.
2. Otherwise, a window whose app id matches the notification's
   `desktop-entry` or app name (case-insensitive; `org.gnome.Nautilus`
   matches `nautilus`).

Among several matches the focused window wins, else the oldest. The window
list and each window's process id come from scoot (`scoot msg windows`,
`pid`), asked at the click, so a window opened or closed since the card
arrived counts. `msg list` shows the match as `source` (`window`,
`column`), asked of scoot once per `list`; the `notify` events of
`msg subscribe` carry no `source`, since an arrival never waits on scoot.

> **Symptom:** a click on a card focuses the wrong terminal.
> One process with several windows (a terminal server such as `foot
> --server`) cannot say which window ran the command, so the oldest (or
> the focused one) wins. Run the command in a standalone terminal, or have
> it send a `default` action of its own.

**How cards leave**, under a look with motion: a dismissed card slides out
toward the screen edge the stack sits on, and an expired one is put away
toward the bar's [bell](../scootbar/modules.md#the-bell): it shrinks and
fades as it moves under the bell's position at the stack's edge nearest
the bar (the cards cannot be drawn past that edge, so it never reaches the
bar itself), since it is kept in the [center](./center.md) the bell opens. The cards below close the gap. With
`motion = "none"` cards simply go.

The daemon learns where the bell is from the bar: after each update it
pushes, it asks scootbar's `layout` on the same connection. The card heads
for the bell when the bar is on the edge the stack is anchored to (both at
the top or both at the bottom) and the bell is on the stack's output: the
output set by `output`, or the only one. Otherwise (several outputs with
no `output` set, a bar on the other edge, no bell placed, or a bar too old
to report the output's size) an expired card glides up toward the bar's
edge instead.

Under a stack of two or more cards, a pill on the anchored side reads
"Clear all", with the count of cards past `max_visible` before it ("3 more
· Clear all"). A click on it dismisses every card (reason 2).

### Card styles

A look can mark each card with an accent, give the cards a pill outline,
and choose between each app's own color and the look's `accent`. They are
notifier keys, in the look's `[apps.scootnotify]` table, quoted:

```toml
[apps.scootnotify]
"card.mark" = "stripe"      # none | stripe | dot | badge
"card.shape" = "pill"       # rounded | pill
"card.app-accent" = false   # true (default) | false
```

The look renders them into `notify.toml` as a `[card]` table with
`mark`, `shape` and `app-accent`, only when the look sets them. A value
outside its list is refused by `scoot look validate`; a hand-edited
`notify.toml` with one is reported in the daemon log and ignored, and the
key keeps its default.

| `card.mark` | What it draws |
|---|---|
| `none` | No marker. The default. |
| `stripe` | A 3 px bar down the card's leading (left) edge, just inside the ring, cut by the card's rounded corners. Takes no room. |
| `dot` | An 8 px dot at the start of the meta line, before the app name. The name moves 14 px right to make room; the card does not grow. |
| `badge` | Nothing more: every card already has the tile. Accepted so older looks keep validating. |

The marker's color is the card's accent: the app's own color, or the
look's `accent` with `card.app-accent = false`, or `urgent` on a
critical card.

`card.app-accent` (on by default) gives every app a color from its
identity: the notification's `desktop-entry` hint, else its app name. A
reverse-DNS id (no spaces, three or more dot-separated parts, the last
starting with a letter) keys on its last part (`org.gnome.Nautilus` is
`nautilus`, the same key the launcher reads from
`org.gnome.Nautilus.desktop`); any other name keys on the whole name. The same app is the
same color on every run and every machine, in the launcher, on its window rows
and on its cards, and `Firefox` and `firefox` share one. Common apps have
hand-picked hues so neighbors in a stack read apart (terminals such as
`foot` pink, `scoot` violet, `claude` orange, `firefox` red,
`thunderbird` blue, `spotify` green). Any other app gets one of the same
twelve hues (30° apart), picked by a hash of that key, so it either shares
a listed app's color or differs from it clearly. The color is that OKLCH hue at
chroma 0.14; its lightness starts at 0.60 and moves the least it must
for the tile to reach 3:1 on the card and the letter (the look's
`foreground`, or the card's `surface` color, whichever reads better) to
reach 4.5:1 on the tile. Every shipped look meets both for every hue. An app with no name
uses the look's `accent`.

| `card.shape` | What it draws |
|---|---|
| `rounded` | The corner radius from the config file, else the look's. The default. |
| `pill` | Ends rounded to half the card's height, to at most a 36 px radius: a short card is a true pill, a tall one keeps round ends of that size. The content moves 8 px further in on each side so it stays clear of the curve. The shadow follows the shape. |

A `stripe` on a `pill` shows only where the curved end is nearly
straight, a short sliver at its middle; `dot` suits a pill better.

A card that is moving carries its marker with it, and the marker, the
tile and the pill are all inside the card's shadow and clipped by its
shape.

A card takes clicks only where it is drawn: a click in the cut corner of a
pill, or of a rounded card, reaches the window behind it instead of invoking
or dismissing the card. The card's shadow takes none either.

> **Symptom:** a look sets `card.mark` and the cards have none.
> The daemon logs `card.mark refused ... value ignored` or
> `card.mark is not a card mark` for a value outside `none`, `stripe`,
> `dot` and `badge`. Check `<state>/look/notify.toml` for a `[card]`
> table, and that the config has no `look = false`.

> **Symptom:** every app's tile is the same color.
> The look or `notify.toml` sets `card.app-accent = false`, or the app's
> name is empty (`msg list --json` shows the `app_name` the sender gave).

> **Symptom:** the meta line shows the wrong time.
> The time is in the zone `TZ` names, else `/etc/localtime`'s, read when
> the daemon starts and again when that file changes. Check `TZ` in the
> daemon's environment (`systemctl --user show-environment`).

### Fonts

scootnotify has no fontconfig. It picks the card font in this order:

1. `--font PATH`.
2. The look's `font-file`: the file `scoot look apply` resolved the
   look's UI family to (with `fc-match`, or the look's own
   `[fonts.files]` entry), written into `notify.toml`. When the family is
   not installed it is the fallback file the apply note names. It is read
   as given: no directory is walked, so it works for a font installed in a
   directory only fontconfig was configured with, and for a font carried
   in the look. A `[apps.scootnotify] font` override drops the key, since
   it names a different family.
3. The look's `font` family (`fonts.ui`), found by file name in
   `$XDG_DATA_HOME/fonts` (`~/.local/share/fonts`), `~/.fonts`,
   `$XDG_DATA_DIRS/fonts`, `~/.nix-profile/share/fonts`,
   `/etc/profiles/per-user/$USER/share/fonts`, `/usr/share/fonts`,
   `/usr/local/share/fonts` and NixOS's
   `/run/current-system/sw/share/X11/fonts` and `.../share/fonts`, up to
   six directories deep. `DroidSansM Nerd Font Propo` finds
   `DroidSansMNerdFontPropo-Regular.otf`; case, spaces, hyphens and
   underscores do not matter, and only `.ttf` and `.otf` files named
   exactly the family, the family plus `Regular` or `Variable`
   (`InterVariable.ttf`), or the family plus `Bold` count. A variable
   font's axes in brackets (`Inter[opsz,wght].ttf`) are not part of the
   name.
4. The first well-known file (DejaVu Sans, then Noto Sans).

Steps 3 and 4 are the fallbacks for a `notify.toml` with no `font-file`
(one you wrote by hand, or a look applied by an older `scoot`), and for a
`font-file` that cannot be used; the log says which.

Beside the regular face the cards load the summary's weight
(`title.weight`, 600 by default) and bold for `<b>` runs, and, at the
first card with an `<i>` run, the italic (until then nothing holds it).
The notification center loads the summary's weight and bold (for its
header and group tiles), never the italic. Each is the family's nearest
face, picked the way a browser picks one:

- **A font collection** (`.ttc`, such as the `Inter.ttc` NixOS's `inter`
  package installs, which `fc-match Inter` answers) gives its own faces of
  the family, by the weight and slant each one states. Only from a
  read-only store such as `/nix/store`: elsewhere each face would copy the
  whole collection (13 MB for Inter's), so it gives none.
- **A variable font** (one file with a weight axis, such as
  `InterVariable.ttf`) is set to the exact weight. Its italic is the
  `-Italic` file beside it (`InterVariable-Italic.ttf`,
  `Inter-Italic[opsz,wght].ttf`), set to the body's weight.
- **Static files** are found beside the regular one by name:
  `Inter-Regular.otf` takes `Inter-SemiBold.otf` for 600, `Inter-Bold.otf`
  for 700 and `Inter-Italic.otf` for italic, and `DejaVuSans.ttf` takes
  `DejaVuSans-Bold.ttf`. The names are `Thin`, `ExtraLight`, `Light`,
  `Medium`, `SemiBold`, `Bold`, `ExtraBold` and `Black` (also `Hairline`,
  `UltraLight`, `DemiBold`, `UltraBold`, `Heavy`), with `Italic` after them
  for the italics. For a family found in the font directories (step 3),
  a `Bold` file anywhere under the same font directory root also counts.
- **A weight with no face** draws the nearest face there is, never an
  error: 600 with only regular and bold files draws bold.

A face read into memory (any font outside a read-only store such as
`/nix/store`) costs its file's size, so at most two weights are read
that way, the summary's first; the third draws the nearest of those. A
mapped face on a read-only store costs almost nothing, and up to three are
loaded.

The faces measure and draw their own runs, so a wrap or an ellipsis
lands where the ink does. A family with no face heavier than regular
draws a bold run as the regular face twice, 1 px apart. A family with no
italic draws an italic run as the upright face slanted, as a browser
does.

The files are read at start and when a `msg reload --look` changes the
family, the file or `title.weight` (the italic at the first `<i>` card),
never when a card draws. A `--font` file keeps its font through a look
reload; a new `title.weight` loads its face beside it.

> **Symptom:** the cards ignore the look's font.
> The daemon logs `the look's font ... has no .ttf or .otf file in the font
> directories` and draws with the default font, so `notify.toml` has no
> `font-file`. Run `scoot look apply` again (it resolves the family with
> `fc-match` and writes `font-file`), or install the family as a `.ttf` or
> `.otf` file in one of the directories above, or point `--font` at the
> file. With no default font on the machine either, the daemon runs
> headless and the log names the family.

### Title weight and spacing

The summary (the first line beside the tile) can be set apart from the
body. `title.weight` and `title.spacing` apply to the summary only; the
meta line and the body keep their weight, and bold inside a body keeps
drawing bold.

```toml
[apps.scootnotify]
"title.weight" = 800    # 100 to 900
"title.spacing" = 1     # -2 to 8, pixels after each character
```

The look renders them into `notify.toml` as a `[title]` table with
`weight` and `spacing`, only when the look sets them.

- **Type:** a whole number from 100 to 900. **Default:** 600 (semibold).
- **What it draws:** the family's face nearest that weight (see
  [Fonts](#fonts)): a variable font at the exact weight, else the static
  file the browser's rule picks (550 draws `SemiBold`, 650 draws `Bold`).
- **Strikes:** the summary is drawn once in a face at least as heavy as
  `title.weight`. In a lighter face that is still heavier than regular (a
  900 title with only a Bold file) it is drawn once for 501 to 700 and
  twice, 1 px apart, for 701 to 900. With only the regular face it is drawn
  once up to 500, twice for 501 to 700 and three times for 701 to 900.
- **Reload:** `scootnotify msg reload --look`.

`title.spacing` adds that many logical pixels after every character of the
summary (negative tightens). The summary wraps and ellipsizes with the
spacing included, so a wider summary breaks earlier instead of running out
of the card.

> **Symptom:** `title.weight` makes no visible change between 550 and 700.
> The family has no `SemiBold` face, so both draw the bold one. Install
> the family's `SemiBold` file beside the regular one, or a variable font
> of the family.

### Motion

By default cards appear and disappear at once and the stack jumps when a
card closes. A look can make them move: a new card slides, fades, grows
or drops in, a closed card fades out, and the cards beside it spring into
the space it left. Motion is off by default.

```toml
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
| `motion` | `none`, `ease-out` or `spring` | `none` | The curve every move follows. `none` moves nothing and costs nothing. |
| `motion-duration-ms` | whole number, 0 to 1000 | `250` | How long one move takes. `0` is the same as `none`. |
| `motion-bounce` | number, 0 to 1 | `1` | How far a `spring` overshoots its target: `0` is the `ease-out` curve, `1` is the compositor's own spring (about 9% past the target before it settles). Ignored by `ease-out`. |
| `card.enter` | `slide`, `fade`, `scale` or `drop` | `slide` | How a new card arrives. |
| `card.exit` | `slide`, `fade`, `scale` or `drop` | `fade` | How a closed or expired card leaves. |

Every style fades the card; the style adds a move. `slide` comes in from
the edge the stack is anchored to (40 px), `scale` grows from 88% of its
size, `drop` falls 24 px from above. A card leaving runs its style
backwards, always without overshoot, whatever `motion` is.

`motion`, `motion-duration-ms` and `motion-bounce` go in `[effects]` to
apply to every app that reads them, or in `[apps.scootnotify]` to
override them for the notifier alone. `card.enter` and `card.exit` are
notifier keys: they go in `[apps.scootnotify]`, quoted. The look renders
them into `notify.toml` as `motion`, `motion-duration-ms` and
`motion-bounce` at the top level and `enter` and `exit` in a `[card]`
table, only when the look sets them. A value outside its list or range is
refused by `scoot look validate`; a hand-edited `notify.toml` with one is
reported in the daemon log and ignored, and that key keeps its default.

Cards move on the compositor's frame callbacks, so the motion is as
smooth as the display and costs nothing while the stack sits still: no
timer runs and no frame is requested once the last card lands. A close
only changes what is drawn: the notification is closed, and its
`NotificationClosed` signal sent, at the moment of the close, not when the
card has faded out. A card that is leaving cannot be clicked. A card that
is moving is clicked where it is drawn, not where it is going.

While a card travels, the surface stays as tall as the motion needs
(up to the distance a card moves, plus a little for a spring's overshoot)
and returns to the stack's height when it lands. A spring settling toward
the screen edge the stack is anchored to stops at the edge instead of
overshooting off it.

`afterglow`, the default look, sets a soft shadow, a 240 ms spring with
a little bounce, and cards that slide in and fade out (so do `hearth`,
`linen` and `nocturne`; `nocturne` has no shadow). `frostline` moves
with a 260 ms spring; `graphite` and `sumi` keep the shadow and no motion;
`matte-ink` has neither.

There is no reduced-motion setting to follow: scoot has none yet, and the
compositor's `[animation] enabled` is a separate opt-in for window
slides. To turn card motion off, set `motion = "none"` in the look or in
`[apps.scootnotify]`, then `scoot look apply` (or `scootnotify msg reload
--look`).

> **Symptom:** a look sets `motion` and the cards still jump.
> The daemon logs `motion refused ... value ignored` or `motion is not
> a motion` for a value outside `none`, `ease-out` and `spring`.
> Check `<state>/look/notify.toml` for a `motion` line, that
> `motion-duration-ms` is not `0`, and that the config has no `look =
> false`.

> **Symptom:** a card slides in with no overshoot.
> `motion-bounce` only shapes a `spring`. With `ease-out`, or a bounce of
> `0`, the card lands without passing its place.

> **Symptom:** the stack stutters while cards move.
> Motion repaints at the compositor's frame rate, so a compositor that
> serves few frames (a software-rendered session over a slow link) shows
> few. A shorter `motion-duration-ms` or `motion = "ease-out"` finishes
> sooner; `motion = "none"` moves nothing.

> **Symptom:** the cards ignore a look swap.
> `scoot look apply` reloads the running daemon live (plain `msg
> reload` re-reads the file too). If the look changed but
> the cards did not, the fragment refused: the daemon warns per key and
> keeps the last good look.

> **Symptom:** the cards keep the built-in colors under a look.
> Check the file for `look = false`, which the Nix option
> `theme.targets.notifications.enable = false` writes. With it set
> the daemon logs `look = false in the config: the look layer is not
> applied` on each `scoot look apply`.

> **Symptom:** no icon on the card.
> PNG `image-data` and reachable PNG paths draw; a theme name draws
> the app's initial as a letter tile in v1, and anything refused (a
> FIFO, an absurd size, a missing file) is a tile too, never an error.
