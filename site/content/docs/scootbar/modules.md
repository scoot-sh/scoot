---
title: Modules
description: "Every module — clock, workspaces, minimap, title, volume, network, brightness, battery, tray, media, bluetooth, power, agent, activities — plus pointer, popups, tooltips, button, push and exec."
url: /scootbar/modules/
sidebar_label: "Modules"
order: 3
---

Each module has its own section here. Place a module by id in `--left`/`--center`/`--right` or the file's `left`/`center`/`right` lists.

## Modules

| Id | Shows |
| --- | --- |
| `clock` | The local time ([below](./modules.md#the-clock)) |
| `workspaces` | Each output's workspace numbers, the active one marked ([below](./modules.md#workspaces)) |
| `window-title` | The focused window's title on the bar's own output ([below](./modules.md#window-title)) |
| `minimap` | The current workspace's columns as blocks, the focused one in the accent (scoot only, [below](./modules.md#column-minimap)) |
| `volume` | The default sink's level and mute ([below](./modules.md#volume)) |
| `microphone` | The default source's level and mute ([below](./modules.md#volume)) |
| `battery` | The batteries' charge and state ([below](./modules.md#battery)) |
| `network` | The shown interface's state: name, SSID, VPN or offline ([below](./modules.md#network)) |
| `brightness` | The panel backlight's level ([below](./modules.md#brightness)) |
| `tray` | The applications' tray icons, StatusNotifierItem ([below](./modules.md#tray)) |
| `media` | What the players on the session bus are playing, and their controls, over MPRIS ([below](./modules.md#media)) |
| `bluetooth` | The adapter's power and the connected devices over BlueZ ([below](./modules.md#bluetooth)) |
| `power` | Lock, log out, suspend, restart and shut down from a popup menu with a confirm step ([below](./modules.md#power)) |
| `looks` | The active look, and the catalog as a picker ([below](./modules.md#looks)) |
| `agent` | What an agent working on this desktop says it does (scoot only, [below](./modules.md#agent)) |
| `activities` | A ring for each download, build or upload that notifications tell the progress of ([below](./modules.md#activities)) |

Every module takes the five [interaction keys](./modules.md#pointer-input).
The config can also define modules of its own by name: a [`button`, a `push`
and an `exec` module](./modules.md#button-push-and-exec-modules), and the
notification [bell](./modules.md#the-bell). No module polls: each redraws
when its source reports a change, and a module with nothing to show takes
no space.

Every module is in every build. Naming one that does not exist is a usage
error that lists those that do.

## The clock

The local time, in the format `--clock-format` gives, a small `strftime`
subset. The default, `%-I:%M %P`, is a 12-hour clock with no leading zero:
`3:07 pm`. `%H:%M` is the 24-hour one: `15:07`.

| Specifier | Shows | Specifier | Shows |
| --- | --- | --- | --- |
| `%H` | hour, `00`-`23` | `%I` | hour, `01`-`12` |
| `%k` | hour, ` 0`-`23` (space-padded) | `%l` | hour, ` 1`-`12` (space-padded) |
| `%M` | minute, `00`-`59` | `%S` | second, `00`-`59` |
| `%p` | `AM` or `PM` | `%P` | `am` or `pm` |
| `%a` | `Mon` | `%A` | `Monday` |
| `%b`, `%h` | `Sep` | `%B` | `September` |
| `%d` | day, `01`-`31` | `%e` | day, ` 1`-`31` (space-padded) |
| `%m` | month, `01`-`12` | `%j` | day of the year, `001`-`366` |
| `%y` | year, two digits | `%Y` | year |
| `%u` | weekday, `1`-`7` from Monday | `%w` | weekday, `0`-`6` from Sunday |
| `%Z` | zone abbreviation (`EDT`, `+0530`) | `%z` | offset from UTC, `+hhmm` |
| `%R` | `%H:%M` | `%T` | `%H:%M:%S` |
| `%F` | `%Y-%m-%d` | `%D` | `%m/%d/%y` |
| `%%` | a `%` | | |

- **Padding flags**, as GNU `date`: between the `%` and the letter, `-`
  drops a number's padding (`%-d` is `5`), `_` pads it with spaces and `0`
  with zeros (`%_H` is ` 7`).
- **A space pad never opens the label.** `%k`, `%l` and `%e` keep their
  space mid-format (`%a %e %b` is `Mon  5 Jan`) but drop it when they come
  first: `%l:%M` shows `9:05`. To keep a leading space, write `%_l`.
- **English names, no locale lookup**: day and month names and `AM`/`PM`
  are the C locale's, whatever `LANG` says. Everything else in the format
  is shown as it is, any Unicode included (as long as the font has it).
- **It ticks once a minute**, or once a second when the format shows
  seconds (`%S`, `%T`).
- **The time zone** is read as glibc reads it: `$TZ` if set (a zone name
  such as `Europe/London`, looked up under `$TZDIR` or
  `/usr/share/zoneinfo`; an absolute path, with or without a leading `:`;
  or a POSIX rule such as `EST5EDT,M3.2.0,M11.1.0`), else `/etc/localtime`.
  An empty `$TZ` is UTC. A zone that cannot be read is shown as UTC, with
  one line on stderr saying why.
- **A new zone shows at the next tick**, so `timedatectl set-timezone`
  takes effect within the minute. A clock step (NTP, `date -s`, a resume
  from suspend) redraws at once.

## Workspaces

Each output's workspace numbers, over `ext-workspace-v1`, with the active
one marked by a pill in the accent color. The bar shows one number per
workspace the compositor reports for its output, sorted by position. A
workspace adopted from an unplugged monitor shows its number (`"2 DP-1"`
shows `2`); a name with no leading number shows its 1-based position.

**Click a number to show that workspace.** A click on a non-focused
output's bar is dropped by scoot today, so on a second monitor's bar use
`focus-output` first, then click.

- **Without `ext-workspace-v1`** the module shows nothing (one stderr
  note at start-up). **Without `wl_seat`** clicks do nothing. The bar
  still starts.
- **The list grows and shrinks with the trailing empty workspace.** Only
  the `active` state is shown; urgent and occupied are not.
- **Actions**: `activate N` (the workspace showing number `N` on that
  bar's output, the first if two show it), `activate-position N` (the
  `N`th as drawn, 1 first: what a click means), `previous` and `next`
  (stopping at the ends; a scroll of several notches moves that many).

### The active workspace's pill

`[workspaces]` shapes the pill behind the active number (file only,
logical pixels):

| Key | Values | Meaning |
| --- | --- | --- |
| `pill-shape` | `"square"` (default), `"rect"`, `"pill"`, `"circle"`, `"underline"` | `square`: at least as wide as tall where the numbers beside it leave room, centered on the number, corners per `pill-radius`. `rect`: the item's extent, corners per `pill-radius`. `pill`: the same extent with fully round ends. `circle`: as wide as a `square`, with round ends. `underline`: no fill; the active number in the text color over a 2 px bar in `active-color` (else `accent`) along the bottom of the pill's rows. |
| `pill-radius` | 0 to 1024 (default 3) | a `rect`'s or `square`'s corner radius, cut back to half its shorter side. Refused with `pill`, `circle` and `underline`. |
| `pill-inset` | 0 to 1024 (default 6) | the gap from the bar's top and bottom edges. Cut back so the pill is never shorter than the text's line. With `underline`, it lifts the underline off the bar's bottom edge. |
| `item-gap` | 1 to 8 (default 3) | spaces between two numbers (one space is about a third of the font size). The active pill reaches half of `[bar] padding` past its number, but always stops just short of the next one, so a small gap makes it narrower: looks with padding 14 set 4. The module's text is cut at 256 bytes, so a bigger gap fits fewer workspaces: 53 at 3, about 26 at 8. |
| `display` | `"numbers"` (default), `"dots"` | `dots`: a dot per workspace, the active one filled like the pill, the rest dim. Clicks land by the dots' places. `query` still reports the numbers. |
| `disc` | on by default | with a `circle` or `square` pill: grow the module's span to the shape's side, so a single digit is a disc or tile at any `padding`. `disc = false` keeps the span to the numbers plus `padding`, so a crowded bar can squeeze a circle into an oval. Refused with any other shape and with dots. |
| `active-color` | a color, unset by default | the active pill's fill instead of `accent`. The `hover` color still wins under the pointer. |
| `inactive-color` | a color, unset by default | inactive numbers' ink instead of `fg` (inactive dots are `dim` unless set). |

```toml title="bar.toml"
# A rounded pill, lifted 4 off the bar's edges
[workspaces]
pill-shape = "pill"
pill-inset = 4
```

```toml title="bar.toml"
# The active number underlined instead of filled; the others dimmed
[workspaces]
pill-shape = "underline"
pill-inset = 5         # lifts the underline 5 off the bar's bottom edge
inactive-color = "#8e918d"
```

```toml title="bar.toml"
# More room between the numbers (each number's pill and click target follow)
[workspaces]
item-gap = 4
```

```toml title="bar.toml"
# A circle around a one-digit number
[bar]
padding = 10
[workspaces]
pill-shape = "circle"
pill-inset = 3
```

```toml title="bar.toml"
# A square tile around a one-digit number (the default look, spelled out)
[workspaces]
pill-shape = "square"
pill-radius = 3
pill-inset = 6
disc = true            # grow the span to the tile, so it stays square
```

A circle's or square's side is the pill's height; a two-digit number
widens it into a pill or wider tile rather than clipping. A press on the
active number's pill does nothing, even where a grown pill overlaps a
neighbor's click area.

## Window title

The focused window's title on the output the bar is on, over
`wlr-foreign-toplevel-management-v1`. With no window focused the module
shows its `placeholder` (empty by default, taking no space).

- **Title and app id.** The title alone, or `title - app` with
  `window-title.show-app-id`; a window with an empty title shows its app
  id. A static `window-title.icon` stands before the title whenever a
  window is focused; `window-title.show-text = false` draws only the icon
  (see [Per-state and per-level
  icons](./modules.md#per-state-and-per-level-icons)). The full title is
  the tooltip and the `query` value's `title`.
- **The app's color dot.** Where no icon is set, a small disc in the
  window's app color (the color its launcher tile and notification cards
  carry) leads the title. `window-title.app-dot = false` turns it off.
- **Width.** `window-title.max-width` (default 480 logical pixels, 1 to
  4096); a longer title is cut with an ellipsis.
- **Click to focus.** A left click activates the window. A middle click
  closes it only with `window-title.allow-close = true` (off by default,
  so a stray click never loses work); naming `close` in a binding with
  closing off is refused. Actions: `activate` and `close`.
- Titles are cut at 256 bytes, control characters stripped. The newer
  `ext-foreign-toplevel-list-v1` is not used: it has no activation state.

## Column minimap

The current workspace's columns as a row of small blocks in a capsule:
each block as wide as its column, the focused column in the accent, the
part of the strip on screen outlined. Each bar shows its own output's
strip.

```toml title="bar.toml"
left = ["workspaces", "minimap", "window-title"]
```

- **Click a block to focus that column**; scroll over the minimap to move
  focus one column left or right. Actions: `focus N` (the `N`th block, 1
  first), `previous` and `next`: `scootbar msg invoke minimap focus 2
  --output DP-1`.
- **What it shows.** A strip wider than the screen is squeezed in whole,
  the outline marking what is on screen. Every block stays at least 3
  pixels wide; when that does not fit, the blocks around the focused
  column are shown, with a dot at each side that has more. A column
  stacking several windows is split into up to four segments.
- **An empty workspace draws nothing.** With no windows there is no
  outline and no blocks, but the capsule keeps its width, so the modules
  beside it stay put. The outline comes back with the first window.
  Clicking the empty capsule does nothing.
- **Colors are the apps'.** Each block takes its column's app color, the
  focused block whole and the others at half strength. A column with no
  app, and every block with `app-colors = false`, falls back to `accent`
  for the focused block and the foreground at the `pressed` state step
  for the others; the outline and overflow dots are `dim`.
- **The source column is marked.** While a notification card is hovered,
  or a row in the notification center is focused, scootnotify sends the
  bar `highlight-window` with the card's source window and app hue. The
  column whose focused window is that window is filled in the card's app
  color at full strength, so a click's destination shows before the
  click. This is the app's hue, not a critical card's `urgent` tile and
  not the look's accent when the notifier's `card.app-accent` is off;
  the bar's own `app-colors` setting decides whether the mark uses the
  hue (`true`) or the accent (`false`). A focused column keeps its
  focused fill, including a configured `active-color`; the mark is for
  the other columns, and a source in the focused column is already
  visible. When the notification center is open with a row focused, that
  row wins over a card hovered under the panel.
- **What is not marked.** A source on another workspace is not on the
  current workspace's strip, so that strip marks nothing; switching to
  the workspace lets the held window id match and the mark appears. A
  source on another **output** is different: scootbar draws one bar
  process with a strip per output, so that output's minimap is marked at
  once, while this output's strip still marks nothing. A column stacking
  several windows marks only when the card's window is the column's
  focused one (what scoot's `columns` event carries), and a floating
  window has no column. When the strip is wider than the capsule, the
  blocks shown are the ones around the focused column; a source in a
  clipped column marks nothing (the `more` dots say where it is).
- **Clearing.** The mark clears when the pointer leaves the card, the
  card closes, the source is gone, the bar's scoot subscription drops, or
  the bar restarts; when the center closes (or its focus moves to a
  header) a card still hovered under it takes the mark. A restarted
  scootnotify sends
  one clear at startup, so a mark cannot outlive it while the bar is
  running; a bar that appears after that clear has no mark to clear.
- **Needs scoot.** The module subscribes to scoot's `columns` event on
  its control socket (`$SCOOT_SOCKET`, else `scoot.sock` in
  `$XDG_RUNTIME_DIR`; see [events](../msg/events.md)). Under another
  compositor it is left out with one line on stderr. A dropped
  subscription hides the minimap and subscribes again.

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `app-colors` | bool | `true` | Draw each column in its window's app color. `false` uses `accent` and the foreground. |
| `max-width` | logical pixels, 16 to 512 | `56` | The capsule's width, fixed so the bar never re-lays out as windows come and go. |
| `show-empty` | bool | `true` | On an empty workspace, keep the capsule's room with nothing drawn in it (`true`) or hide the module (`false`). |
| `stack` | bool | `true` | Split a column with several windows into segments. |
| `active-color` | color | `accent` | The focused block's fill. |
| `pill-inset` | logical pixels, 0 to 1024 | the workspaces `pill-inset` (6) | The capsule's gap from the bar's top and bottom, cut back so it stays as tall as the text line. |
| `margin` | logical pixels | `0` | Extra room each side, as for every module. |

Every key applies on `scootbar msg reload`.

```toml title="bar.toml"
# A wider minimap with no empty capsule
[minimap]
max-width = 80
show-empty = false
```

> **Symptom:** the bar's log says `minimap: cannot subscribe to scoot's
> columns at .../scoot.sock: No such file or directory` and the module is
> missing. The bar is not running under scoot, or its environment points
> at another session: check `SCOOT_SOCKET` and `XDG_RUNTIME_DIR` in the
> bar's environment.

> **Symptom:** the log says `minimap: scoot refused the columns
> subscription`. The running scoot is older than the bar: update scoot
> (the two are released together).

## Agent

A chip that says what an agent does, while one works on this desktop:
`Agent · running the tests`, in the agent's color. It is there from
`scoot msg agent status` until `agent end`, or until the agent goes idle, and
takes no space otherwise ([Show what an agent
does](../agents/index.md#show-what-an-agent-does)).

```toml title="bar.toml"
right = ["agent", "network", "volume", "clock"]

[agent]
max-width = 280   # the chip's, 32 to 1024 logical pixels
```

- **The text** is cut with an ellipsis past `max-width`; the tooltip has all
  of it. Without a status the chip says `Agent`.
- **The color** is scoot's [`agent_color`](../scoot/appearance.md), which a look sets.
- **No actions of its own.** Bind a click like any module's
  ([Pointer input](./modules.md#pointer-input)). It takes no icon.
- **It needs scoot**: it subscribes to scoot's `agent`
  [event](../msg/events.md). Elsewhere it is left out with a note in the log;
  with an older scoot it stays empty.
- `agent` is a built-in name now: a `button`, `push`, `exec` or `bell` module
  of your own called `agent` needs another.

## Activities

A small ring for each thing in progress: a download, a build, an upload. It
is in the app's color, fills clockwise as the work goes on and has the app's
first letter in it. When the work is done the ring goes, and the result comes
up as an ordinary notification card.

```toml title="bar.toml"
center = ["activities"]   # where the built-in default has it
```

The rings are the notifications with a progress hint (`value`) that
[scootnotify](../scootnotify/configure.md#progress-in-the-bar) holds. Try one:

```sh
notify-send -a builds -r 77 -h int:value:40 "Building scoot"
notify-send -a builds -r 77 "Build finished"
```

- **Hover a ring** for what the app says it does and the percent.
- **Click a ring** to have its card come up, with its buttons and its close
  button. It goes back into the bar after the time a card stays.
- **Four rings at most**, oldest first; `+2` after them stands for two more.
  Its tooltip lists them, and a click brings their cards up.
- **Nothing in progress** takes no space.
- **Actions**: `open N`, where `N` is the notification's id, as
  `scootbar msg query activities` lists them.
- **Without the module**, or while the bar is hidden or has no room for all
  the rings and the number after them, the work shows as cards.
- `activities` is a built-in name now: a `button`, `push`, `exec` or `bell`
  module of your own called `activities` needs another.

## Volume

The default sink's level and mute, over the PulseAudio native protocol
(PipeWire's `pipewire-pulse` answers it, as does PulseAudio). The
`microphone` module is the same for the default source (the `source` key
in `query`), configured under `[microphone]`.

- **What it shows** is `49%` with the level's icon (muted, low, medium,
  high; a static `icon`, `icon-path` or `icon-image` replaces all four —
  see [Icons](./modules.md#icons)), in the `muted` class while muted. The
  tooltip names the device: `Built-in Audio: 49%`, with `(muted)` after
  it. While no sound server answers it shows nothing.
- **A click toggles mute, a scroll raises or lowers**, with no binding.
  Actions: `raise`, `lower`, `toggle-mute`, `set N` (the level in percent,
  held to 0 and `max-volume`) and `popup`, which opens the [slider
  popup](./modules.md#popups) (`on-click = "popup"`). There is no default
  for a right click: point `on-right-click` at a mixer (`pavucontrol`, or
  `wpctl`).
- **`step`** (default 5, 1 to 50) is the percent per scroll notch and per
  raise. **`max-volume`** (default 100, 100 to 150) is the cap a raise
  stops at; past 100 is over-amplification.
- The server is `$PULSE_SERVER` when that names a unix socket, else
  `$XDG_RUNTIME_DIR/pulse/native`. A server that restarts is found again
  on its own.

## Network

Link state, WiFi name and signal, over rtnetlink and nl80211.

- **What it shows** is one interface's state: the default route's, or
  `network.interface` by name. Ethernet shows the name (`eth0`); WiFi
  shows the SSID (`Wimbly`); a tunnel shows `VPN`; anything without an
  address shows `offline`, in the `warn` class. A second VPN beside the
  shown interface appends `· VPN`. The tooltip adds the signal (`Wimbly ·
  −54 dBm on wlan0`), re-read every 10 seconds while WiFi is shown.
- **Icons.** `icon`, `icon-path` with `icon-viewbox`, or `icon-image` (at
  most one, as the [clock's](./modules.md#icons)) for every state, or one
  glyph each in `icon-ethernet`, `icon-wifi`, `icon-vpn` and
  `icon-offline`. The wired, tunnel and offline states also take SVG path
  data (24 by 24) in `icon-ethernet-path`, `icon-vpn-path` and
  `icon-offline-path`; see [Per-state and per-level
  icons](./modules.md#per-state-and-per-level-icons). The WiFi level is
  four bars at −55 dBm and better, one at −78 and worse, as `query`'s
  `bars` counts it.
- **A click opens the picker**: `network.menu-command` is spawned with the
  scan's SSIDs on stdin, one per line, for a dmenu-style launcher.
  Connecting is up to the command, for example
  `menu-command = ["sh", "-c", "fuzzel --dmenu | xargs -d '\\n' -r -n1 nmcli device wifi connect"]`
  (the SSID travels by pipe, so no shell parses it). The action is `menu`
  (`scootbar msg invoke network menu`), refused with the reason when no
  command is configured or no networks were seen. A second `menu` ends a
  picker still open and opens a fresh one.
- **A native list**: `on-click = "popup"` opens the scan as a
  [popup](./modules.md#popups) list instead. Each row names a network,
  starting with its strength glyph where `icon-wifi` names four glyphs,
  the associated one selected; at most 16 rows. Selecting a row closes the
  popup and runs `connect N` (`scootbar msg invoke network connect 1`):
  `network.connect-command` is spawned with the SSID as its last argument,
  never through a shell (control characters and invalid UTF-8 become
  U+FFFD, so a bad name fails rather than landing on another network).
  `connect` is refused with no command configured, or for a row past the
  list or gone from the scan, so it never connects to the wrong network.
  A second `connect` ends a command still running and starts the new one.
- **`interface`** (1 to 15 bytes, a kernel interface name) pins what is
  shown; absent is the default route's. **`show-ssid`** (default true),
  when false, shows `WiFi` in place of the SSID and leaves it out of
  `query`, for screenshots and agents; the picker and the list then refuse
  to open.
- **Which scan is listed.** The shown interface's, where it is a WiFi
  station; otherwise the associated station's, or with none associated,
  the first idle station's, so the picker works off-network. Access-point
  interfaces are never listed.
- **`query`** reports `{"state": "wifi", "ssid": "Wimbly", "signal": -54,
  "bars": 4, "interface": "wlan0", "vpn": false}`, `"ethernet"` and
  `"vpn"` with the interface, or `{"state": "disconnected"}`.
- Interfaces that appear later (a plugged-in dongle) are picked up by
  `scootbar msg reload`.

## Brightness

The panel backlight's level in percent, read from `/sys/class/backlight`.

- **What it shows** is `49%`, with an icon per level when configured
  (`brightness.icon` takes one glyph, or 4 for the levels;
  `brightness.show-text = false` draws only the icon — see [Per-state and
  per-level icons](./modules.md#per-state-and-per-level-icons)). The
  tooltip names the device: `apple-panel-bl: 49%`. With no backlight (a
  desktop, a VM) it shows nothing.
- **A scroll raises or lowers**, with no binding; a click has no default.
  Actions: `raise`, `lower` and `set N` (`scootbar msg invoke brightness
  set 50`).
- **`device`** names the backlight where the machine has several
  (`intel_backlight` beside `acpi_video0`); absent is the first in sorted
  name order. **`step`** (default 5, 1 to 50) is the percent per scroll
  notch and per raise.
- **Writes need permission**: the bar writes the device's `brightness`
  file directly, so a udev rule for the backlight class or the `video`
  group must grant it. Without it the action is refused and says so. The
  bar never writes raw 0, which blanks the panel on some drivers.

## Battery

The batteries' charge in percent, read from `/sys/class/power_supply`.

- **What it shows** is `72%`, in the `warn` class at or below `warn-below`
  (default 20) and `urgent` at or below `urgent-below` (default 10), each
  0 to 100; `warn-below` must be at least `urgent-below`. The tooltip
  names the state: `Discharging 72%` (`Charging`, `Full`, `Not charging`
  or `Unknown`). An icon stands before the percent when configured
  (`battery.icon` takes one glyph, or 5 for the charge levels, with
  `battery.icon-charging` and `battery.icon-full`; `battery.show-text =
  false` draws only the icon — see [Per-state and per-level
  icons](./modules.md#per-state-and-per-level-icons)). With no battery (a
  desktop, a VM) it shows nothing.
- **Several batteries** are combined by default (`batteries = "combine"`:
  the mean capacity, discharging winning the state), or the first in
  sorted name order with `batteries = "first"`. The percentage comes from
  the kernel's `capacity`. No time remaining is shown.
- **`on-low = { exec = [...] }`** runs once each time the level falls
  below `urgent-below` (starting below it does not count), run like a
  click binding ([Pointer input](./modules.md#pointer-input)). The module
  has no actions of its own, so its interaction keys take commands only.

## Tray

The applications' tray icons (StatusNotifierItem over the session bus),
one icon per item, drawn at the output's real device pixels.

- **The bar is the watcher.** It owns `org.kde.StatusNotifierWatcher`
  (and the `org.freedesktop` twin) when they are free. Where another
  process already owns it (a desktop's own tray), the bar hosts against
  that watcher instead, and takes over when that owner goes. A policy
  denying the bar the name is said once on stderr. The bus is
  `DBUS_SESSION_BUS_ADDRESS` when it names a `unix:` socket, else
  `$XDG_RUNTIME_DIR/bus`; any other address (`tcp:`, `autolaunch:`) is
  refused with a line on stderr and no tray. With no bus the module waits
  for one.
- **What is drawn.** An item's pixmap, or the icon *name* it sends,
  resolved through the `hicolor` icon theme (`$XDG_DATA_DIRS`, the item's
  `IconThemePath` first). Only PNG theme icons are drawn: an item whose
  icon is SVG-only, missing from the theme, or `Passive` (the spec's
  "hide me") is tracked but takes no room, so it cannot be clicked. Overlay
  and tooltip icons are not drawn. A theme installed later is picked up on
  the item's next update, or on restart. The tooltip lists the shown items'
  titles.
- **Clicks, with no binding**: a left click is `activate`, a middle click
  `secondary`, a scroll `wheel-up` or `wheel-down`, each on the item under
  the pointer. A right click opens the item's menu, and so does a left
  click on an item that is its own menu (`ItemIsMenu`). Ayatana items have
  no left-click action; their menu opens with a right click. Actions:
  `activate`, `secondary`, `wheel-up`, `wheel-down` and `menu`, each
  taking the item's index in `query`'s order (`scootbar msg invoke tray
  activate 0`), and the menu rows' `menu-select`, `menu-drill` (a row's
  id) and `menu-back`.
- **Scroll direction.** GTK and KDE items read the scroll's sign
  oppositely, so one setting covers the whole tray:

  ```toml title="bar.toml"
  [tray]
  scroll-convention = "qt"   # KDE items like kmix; default "gtk" for GTK/Ayatana items
  ```

  `"gtk"` (the default) sends notch counts with up negative; `"qt"` sends
  120 units a notch with up positive. It applies on `scootbar msg
  reload`. To see what the bar sends, watch the bus while scrolling:

  ```sh
  dbus-monitor "interface='org.kde.StatusNotifierItem',member='Scroll'"
  ```

  > **Symptom:** the KDE volume item (kmix) goes quieter on scroll-up, or
  > does not move at all.
  > Set `scroll-convention = "qt"` under `[tray]` and reload the bar.
  >
  > **Symptom:** after switching, a GTK item (pasystray) scrolls the wrong
  > way.
  > One sign cannot serve both stacks. Keep `"gtk"` where the GTK items
  > matter and `"qt"` where the KDE ones do.

- **Menus** (DBusMenu) open in a [popup](./modules.md#popups), one row per
  item. A row click sends the item's `clicked` event and closes the menu;
  a submenu row drills a level deeper (a `< Back` row walks back out).
  The menu follows layout updates and closes if the item vanishes. A level
  longer than the popup holds (16 rows, less the back row) is cut.
  Accelerator underscores are stripped, toggles show as `[x] `/`[ ] ` and
  radios as `(o) `/`( ) `, separators are blank rows, and menu icons are
  not drawn. An item with no menu to read is sent `ContextMenu(0, 0)`.
- **`query`** reports `{ "watcher": "owner" | "host", "items": [{ "id",
  "title", "status", "shown" }] }` while any item is tracked, and nothing
  while none is.
- **Options.** `[tray]` takes `margin`, `scroll-convention` and the five
  [interaction keys](./modules.md#pointer-input).
- **Limits.** At most 32 items, 8 from one app. Titles are cut at 128
  bytes. A misbehaving item cannot crash, hang or grow the bar: oversized
  or malformed data is skipped and the item keeps its last state.

## Media

What the players on the session bus are playing, with play/pause, next
and previous, over MPRIS (mpv, VLC, Spotify, Firefox, Chromium and most
others).

- **What it shows** is `artist - title` (or whichever the player sent, or
  the player's name) with a play or pause icon — the built-ins, or
  `media.icon-playing` and `media.icon-paused` (falling back to
  `media.icon`; `media.show-text = false` draws only the icon — see
  [Per-state and per-level
  icons](./modules.md#per-state-and-per-level-icons)) — cut to `max-width`
  with an ellipsis, in the `muted` class while paused. The
  [tooltip](./modules.md#tooltips) is the uncut line with the player's
  name: `mpv (playing): Ada - Song`. **A stopped player shows nothing**;
  start playback from the player.
- **Which player.** Of those playing or paused, `player` (a short name:
  `spotify` for `org.mpris.MediaPlayer2.spotify`, also matching its
  `.instance…` copies) if it is among them; else the one that most
  recently started playing; else the one that played last; ties are broken
  by name. The controls go to the player shown. At most 8 players are held.
- **Controls, with no binding**: a click is `play-pause`, a right click or
  scroll down `next`, a middle click or scroll up `previous`. Actions:
  `play-pause`, `next` and `previous` (`scootbar msg invoke media next`),
  refused saying why when there is no bus, no player, or the player says
  it cannot. **A skip within 250 ms of the last is refused**, so a
  scroll flood is one skip: an agent that wants two skips waits for the
  first to show in `query`.
- **`query`** reports `{ "player", "bus_name", "status", "title", "artist",
  "players": [{ "bus_name", "status" }] }` for the player shown (`status`
  is `playing` or `paused`; `players` lists every one held, stopped
  included), and nothing while none is.
- **Options.** `[media]` takes `player` (letters, digits, `_`, `-` and
  `.`), `max-width` (default 320 logical pixels, 1 to 4096), `margin` and
  the five [interaction keys](./modules.md#pointer-input). The playback
  position and volume are never shown, and cover art is never fetched.
  Titles and artists are cut to 120 bytes, control characters stripped.

## Bluetooth

The adapter's power and the connected devices, over BlueZ (`org.bluez`)
on the **system bus** (`DBUS_SYSTEM_BUS_ADDRESS` when it names a path,
else `/run/dbus/system_bus_socket`).

- **What it shows** is the first connected device's name (with its charge
  when BlueZ reports one: `Headset 72%`), `on` while an adapter is
  powered with nothing connected, and `off`, in the `muted` class, while
  every adapter is off, with an icon per state when configured
  (`bluetooth.icon-off`, `bluetooth.icon-on` and
  `bluetooth.icon-connected`, falling back to `bluetooth.icon`;
  `bluetooth.show-text = false` draws only the icon — see [Per-state and
  per-level icons](./modules.md#per-state-and-per-level-icons)). With no
  adapter, or no BlueZ, it shows nothing. The tooltip lists every
  connected device with its charge.
- **Which device.** The first connected in BlueZ's path order, so the
  choice is the same every run. The toggle goes to the first adapter.
- **A click toggles the first adapter's power**, with no binding.
  Actions: `toggle` and `menu` (`scootbar msg invoke bluetooth toggle`).
  `menu` is refused naming why with no command configured, no system bus,
  no adapter, or no devices seen yet.
- **Picking a device** is `bluetooth.menu-command`, spawned with the
  device list on stdin (one per line, a connected device marked
  `(connected)`), e.g. `menu-command = ["sh", "-c", "fuzzel --dmenu |
  ..."]`. Connecting is up to the command.
- **`query`** reports `{"state": "connected", "adapters": 1, "powered":
  true, "connected": 1, "device": "Headset", "battery": 72}` (`state` is
  `off`, `on` or `connected`; `battery` only when BlueZ reports one), and
  nothing while there is no adapter.
- **Options.** `[bluetooth]` takes `menu-command` (no empty argument),
  `margin` and the five [interaction keys](./modules.md#pointer-input).
  Names are cut to 120 bytes; at most 8 adapters and 64 devices are held.

## Power

Lock, log out, suspend, restart and shut down from a popup menu with a
confirm step, so a stray click never ends the session (a bare
`[button.power]` with `on-click = { scoot = "quit" }` quits on one click).

- **It is in the default bar**, last on the right, after the clock. Your
  own `bar.toml` places it only if you name it, and opens its menu only
  with a binding:

```toml title="bar.toml"
right = ["clock", "power"]

[power]
on-click = "popup"
```

  A click bound to `popup` opens the menu; with no binding a click does
  nothing. The tooltip names the rows shown.
- **What it shows** is one icon and no text: scootbar's own power symbol,
  or your `icon` (or `icon-path`, `icon-viewbox` or `icon-image`) in its
  place.

- **The menu** is one row per action — Lock, Log out, Suspend, Restart,
  Shut down — each with an optional glyph before its label (`icon-lock`,
  `icon-logout`, `icon-suspend`, `icon-reboot`, `icon-poweroff`). The
  Restart row's name in config, `rows` and `invoke` is `reboot`.
- **Confirm.** Lock runs at once; every other row arms on its first click
  (its label becomes "…? Click again" on the `urgent` color's tint) and
  runs on a second click on the same row within 5 seconds. Clicking
  another row arms that one instead, and waiting disarms.
- **What each row does.** Every row is overridable with a `*-command`
  argv list, never run through a shell (`lock-command`, `logout-command`,
  `suspend-command`, `reboot-command`, `poweroff-command`, each at most 32
  arguments of 4096 bytes), and hideable with `rows` (a subset of `lock`,
  `logout`, `suspend`, `reboot`, `poweroff`; all when absent):
  - Lock runs `lock-command`. There is no default, and the row is hidden
    without one. The Nix desktop profile sets it to [its own lock
    action](../desktop/idle-lock.md).
  - Log out runs `logout-command` when set, else quits scoot over its
    control socket; with neither available the row is hidden.
  - Suspend, restart and shut down run their command when set, else call
    logind over the system bus (polkit decides). A row logind says is not
    available (`CanSuspend` and the like answer `no` or `na`) is hidden.
    A refused call is said on stderr, shown as the popup's first line, in
    the tooltip and in `query`.
- **An agent's `invoke` follows the same two steps** (`scootbar msg
  invoke power logout` arms; a second within 5 seconds runs it). An agent
  that means to end the session calls `scoot msg action quit`.
- **`query`** reports the rows shown, the armed one if any, and the last
  failure: `{"rows": ["lock", "logout", "reboot"], "armed": "reboot",
  "error": "logind refused restart: ..."}`.
- **Options.** `[power]` takes `icon` (or `icon-path`, `icon-viewbox` or
  `icon-image`, as the clock's), the five per-row glyphs, `rows`, the five
  `*-command` lists, `margin` and the five [interaction
  keys](./modules.md#pointer-input). The system bus is opened only when
  the menu first opens.

## Looks

The active look's name, and the catalog as a popup to pick from.

```toml title="bar.toml"
[looks]
on-click = "popup"
icon = "★"
```

- **What it shows** is the active look's name (`no look` with nothing
  applied yet), with an optional icon before it. A swap from anywhere —
  this picker, `scoot look apply`, a keybinding, an agent — shows here.
- **The picker** is one row per look in catalog order, the active one
  marked with `●` (or the configured `icon`). Past 14 rows it pages, with
  `‹ prev` and `next ›` rows. A click opens it with no binding.
- **A row click runs `scoot look apply`** for that look and closes the
  picker.
- **An agent's `invoke` names rows by position** (`scootbar msg invoke
  looks "apply 0"` applies the picker's first row; `page 1` turns to
  page 1). A row past what the picker showed is refused. With no `scoot`
  on PATH the apply is refused too.
- **`query`** reports the active look, the picker's page, and the names
  it last showed: `{"active": "linen", "page": 0, "pages": 1, "looks":
  ["afterglow", "linen"]}`.

> **Symptom:** the picker opens with no looks, or every `apply` is
> refused. The catalog is empty: no `looks/` directory where the bar
> looks (`SCOOT_LOOKS_DIR` first, then the installed, home-manager,
> system and shipped catalogs). An `apply` refused naming `scoot` means
> the bar started without `scoot` on PATH: fix PATH and restart it.

| Key | Takes | Default | Reload |
| --- | --- | --- | --- |
| `icon` | exactly one character: a glyph from a symbol font in the [font chain](./configure.md#fallback-fonts-and-icons) | the bar text shows no icon; the picker's active row shows `●` | restarts the module |
| `icon-path` | SVG path data, as [Icons](./modules.md#icons) | none | restarts the module |
| `icon-viewbox` | `"min-x min-y width height"`, only with `icon-path` | `"0 0 24 24"` | restarts the module |
| `icon-image` | an absolute path to a PNG file | none | restarts the module |
| `margin` | whole logical pixels on each side, 0 to 1024 | 0 | repaints only |
| `on-click`, `on-right-click`, `on-middle-click`, `on-scroll-up`, `on-scroll-down` | one action each, as [pointer input](./modules.md#pointer-input) | a bare click opens the picker; the rest do nothing | restarts the module |

## Pointer input

Clicks, scrolls and hover, on every module. The bar takes the keyboard
only while a [popup](./modules.md#popups) that grabbed is open, so it
never disturbs focus. **Touch is ignored.**

**Interaction keys.** Each module's table takes five keys, each holding one
action:

| Key | Runs on |
| --- | --- |
| `on-click` | a left click |
| `on-right-click` | a right click |
| `on-middle-click` | a middle click |
| `on-scroll-up` | the wheel or a two-finger swipe up |
| `on-scroll-down` | down |

A value is one of:

```toml title="bar.toml" unchecked
on-scroll-down = "next"                          # an action the module defines
on-middle-click = "activate 3"                   # ... with a whole number
on-click = { exec = ["foot", "-e", "btop"] }     # a command, run directly
# on-click = { scoot = "quit" }                  # ...or a request to scoot's control socket
```

- **A module's own actions** are listed in its section, checked when the
  file is read (a typo is a refusal listing what the module has), and
  optionally take one whole number. The `clock` has none.
- **`exec`** is an array, the command then its arguments, at most 32 of
  them of at most 4096 bytes each, none holding a NUL. **It is never run
  through a shell**; write `["sh", "-c", "..."]` to use one, and the
  quoting is yours. A string instead of an array is refused. The command's
  stdin, stdout and stderr are `/dev/null`, it leads its own process
  group, and its environment is the bar's. At most 8 launched commands run
  at once: a ninth is refused with a line on stderr naming what holds the
  table, oldest first:

  ```text
  not running `foo`: 8 launched commands are still running (stop one by hand to free a slot): `sleep` pid 4121 for 2h 05m, `sh` pid 4188 for 12s, ...
  ```

  Stop one with `kill PID`; the bar never signals or supervises a command
  it launched, so an application started from the bar outlives a bar
  restart (see [the unit's `KillMode`](./index.md)).
- **`{ scoot = "quit" }`** asks scoot to end the session over its control
  socket (`SCOOT_SOCKET`, else `$XDG_RUNTIME_DIR/scoot.sock`). Under
  another compositor it says on stderr that it cannot reach scoot and does
  nothing. `quit` is the only value.
- **A key you do not set keeps the module's default**, listed in each
  module's section. A binding replaces the default.
- **A failing action** (a missing program, a full table) is one line on
  stderr, at most one a second. The bar carries on.

**What a click is.** A press arms the module under the pointer; the
release runs the action only if the pointer is still over that module. A
second button pressed while one is held cancels both. Buttons other than
left, right and middle are ignored.

**What a scroll is.** Vertical only. A wheel notch is one step; a
touchpad's smooth scroll adds up to a step every 15 pixels. A scroll
binding runs at most once a frame, carrying the steps that piled up (at
most 32): a module action moves that many places, and an `exec` command
runs once.

**Hover.** A module with a binding is drawn in the `hover` color while
the pointer is over it; one with no binding is not tinted. The workspaces
module tints its active pill. Unset, `hover` follows a custom `accent`;
setting it pins the tint.

## Popups

A module's **popup** is a small panel opened under the module (above it,
on a bottom bar), slid along and flipped by the compositor where the
output's edge would cut it.

**Opt-in.** Nothing opens a popup until the config binds one:

```toml title="bar.toml"
[volume]
on-click = "popup"      # the slider, instead of the default mute
```

Any click trigger takes it (`on-right-click = "popup"` keeps the click
for mute); a scroll cannot, and says so on stderr. `scootbar msg invoke
volume popup` opens it too, **with no grab** (an agent has no input event
to grab with): it stays until invoked again or one of the endings below,
and takes no keyboard. The network, tray, power and looks modules use
popups too (see their sections).

- **What the volume popup shows**: the device's name and level (`Built-in
  Audio  49%`), a slider from 0 to `max-volume`, and a Mute (Unmute)
  button. Pressing or dragging the slider sets the level; the button runs
  `toggle-mute`. A level changed elsewhere moves the slider.
- **Look.** Popups and tooltips are drawn in the bar's own colors, the
  way scootnotify draws its cards: a hairline frame with a lit top edge,
  and rounded row fills inset from the frame (hover, pressed, and the
  list's current choice). The steps come from the look's `[state]` table,
  else from the bar's foreground; [`[colors]`](./configure.md) can set
  each one.
- **Shape.** `[bar] popup-radius` rounds a popup's corners, in logical
  pixels, 0 to 512 and cut back to what fits. Unset, it follows the bar's
  own `radius`, or 8 when the bar is square. `popup-radius = 0` keeps
  popups square. Tooltips round the same way.
- **What the network list shows**: one row per named network in scan
  order, each with its strength glyph where `icon-wifi` names four
  glyphs, the associated one selected. A row too wide is cut with an
  ellipsis. Selecting a row closes the popup and runs `connect N` on the
  network module.
- **On a low screen** a popup that fits neither under the bar nor over it
  is made shorter, and its rows scroll: with a wheel, with two fingers on
  a touchpad, or with **Up/Down** past the last row in sight. A submenu
  opens at its top.
- **A list that changes while it is open**, as when a scan finds a network,
  scrolls so that the lit row stays where it is. Where it cannot scroll
  that far, a row that **Up/Down** lit stays lit in its new place; after
  the pointer, the row now under it is lit. If the lit row is gone, none
  is, and **Enter** does nothing.
- **Opened on the press, not the release**, the one exception to "clicks
  fire on release" ([pointer input](./modules.md#pointer-input)).
- **It closes** on: a click outside it, **Escape**, a press on the bar (so
  a second click on the module toggles it, and a click on another module
  closes it without acting), its module having nothing to show or leaving
  the bar, its output being unplugged, the bar being hidden or made
  again, a scale change, a `reload`, and, for a popup that grabbed, the
  session locking. A popup is never drawn over the lock screen.
- **The keyboard**, only while a popup that grabbed is open: **Escape**
  closes it, **Up/Down** move the hover among its rows (clamped at the
  ends, and scrolling to it), and **Enter** activates the hovered row as
  a click would. Without a grab (an `invoke`-opened popup) there is no
  keyboard. The compositor's keybindings still win. Under sway none of
  these keys reach a popup: what is typed goes to the window that had the
  keyboard, and only the pointer works the popup.
- **Limits.** One popup at a time. A drag ends when the pointer leaves
  the popup. A compositor without `xdg_wm_base` refuses `popup` (said on
  stderr, or to `invoke`).

## Tooltips

A module's tooltip is shown in a small panel under the module after the
pointer has rested on it for `bar.tooltip-delay` milliseconds, and gone
when the pointer leaves.

```toml title="bar.toml"
[bar]
tooltip-delay = 300     # ms, 0 to 10000; 0 turns tooltips off (default 500)
```

There is no flag for it: the config file only.

- **Which modules have one**: the window title (the full title), network
  (interface, SSID and signal), battery (`Charging 80%`), volume and
  microphone (device and level), brightness (device), tray (item titles),
  media (player and line), bluetooth (devices), power and looks, the bell,
  and a `push` or `exec` module's `tooltip` key ([the update
  payload](./modules.md#the-update-payload)). The clock, workspaces and
  `button` modules have none; an empty tooltip shows nothing.
- **When.** The delay runs from the pointer entering the module. Moving
  to another module hides the tooltip and starts that module's delay over.
- **It goes** on: the pointer leaving the module, **any press** (which
  then acts as it always does), **any scroll**, a
  [popup](./modules.md#popups) opening, the tooltip going empty, the
  module leaving the bar, a `reload`, and the session locking. After a
  press or scroll it does **not** come back until the pointer has left
  that module.
- **One popup at a time, and a click popup wins.** While a popup is open
  no tooltip shows.
- **It never takes the keyboard or a click**: the pointer passes through
  it.
- **Size.** Text is wrapped at spaces at 30 ems (never wider than the
  bar), at most six lines, the last ending in `…` where it was cut. A
  newline breaks a line (`push` and `exec` payloads turn newlines into
  spaces, so theirs only wrap). The frame, shape and colors are the
  popup's. A tooltip that changes while shown redraws in place.

## Button, push and exec modules

Modules that extend the bar without changing its code (and the notification
center's [bell](#the-bell), defined the same way). Each is defined by a
table named for its kind and **a name of your choosing**. The lists then
place it by that name like any built-in module:

```toml title="bar.toml"
left   = ["workspaces", "launcher"]
right  = ["weather", "status", "clock"]

[button.launcher]
icon = "\U000f0e65"                         # or icon-path, icon-image: as the clock's
text = "Apps"                               # shown after the icon
on-click = { exec = ["scootlaunch"] }

[exec.weather]
command = ["sh", "-c", "while :; do curl -s 'wttr.in?format=1'; sleep 600; done"]
format = "text"                             # or "json"
placeholder = "..."                         # until the first line

[push.status]
placeholder = ""
```

A name is 1 to 32 letters, digits, `-` or `_` starting with a letter or
digit, is not a built-in module's id and is unique across the kinds; at
most 32 modules are defined. Every table also takes `margin` and the five
[interaction keys](./modules.md#pointer-input). A table no list names is
never started. Name these modules in the config file's lists only:
`--left`, `--center` and `--right` take the built-in ids. A bad table is
refused naming its dotted key (`exec.weather.command`), and a bad
`reload` changes nothing.

### `button`

An icon and/or text that never changes: a launcher, a power menu, a
toggle. `text` and the icon keys (`icon`, `icon-path` with
`icon-viewbox`, or `icon-image`, at most one) are the clock's. A button
with neither shows nothing. `on-click = { exec = ["scootlaunch"] }` makes
a launcher and `on-click = { scoot = "quit" }` a log-out button.

### `push`

A place anything can write to with `scootbar msg set ID VALUE`. `VALUE` is
JSON, the [payload](./modules.md#the-update-payload) below:

```sh
scootbar msg set status '{"text": "build ok", "class": "normal"}'
scootbar msg set status '"3 new mails"'      # a JSON string is the text alone
scootbar msg set status null                 # clears it (the module takes no space)
```

`set` only changes what the module shows; it cannot run anything. A
refused value (too long, not JSON, an unknown class, a newer `version`)
leaves what was shown and is answered with the reason.

A static `icon` (one glyph, or `icon-path` with `icon-viewbox`, or
`icon-image`, at most one, as the [clock's](./modules.md#icons)) stands
before the text, and `show-text = false` draws only the icon (see
[Per-state and per-level icons](./modules.md#per-state-and-per-level-icons)).
An update's own `icon` replaces the static one while set.

#### The `notifications` module

The name `notifications` is reserved by convention for the notification
daemons: place it once, and the running daemon keeps it current.

```toml title="bar.toml"
center = ["notifications"]

[push.notifications]
placeholder = "idle"
```

scootnotify sends `set notifications <payload>` on every change of DND or
of the unread count: `{text: "DND n", class: "muted"}` while DND holds,
`{text: "n", class: "urgent"}` with an unread critical (`normal`
otherwise), `{text: ""}` when idle — each with a tooltip, and an `icon`
where its [`bar_icon_unread` /
`bar_icon_dnd`](../scootnotify/configure.md#the-bar-feed) are set. Until
the first set the module shows its `placeholder`; a bar started later
catches up.

> **Symptom:** the module stays on its placeholder.
> The daemon pushes on change only. If nothing arrived, was dismissed or
> toggled since the bar started, the next event updates it.

### The bell

The notification center's place on the bar: a bell with an unread
badge, which becomes a crescent while do-not-disturb holds
notifications. A click opens scootnotify's
[notification center](../scootnotify/center.md) from this bar's edge, on
the output clicked; a right click flips do-not-disturb.

```toml title="bar.toml"
right = ["notifications", "clock"]

[bell.notifications]
```

Name it `notifications`: scootnotify sends `set notifications …` on every
change. The bell replaces a `[push.notifications]` table (keep one of the
two). With `programs.scoot.desktop` the profile defines this table when
`notifications.daemon = "scootnotify"`, and the push module when it is
`"mako"`. It reads the payload's `count` and `dnd` keys (the flash keys
`latest-hue`, `received` and `received-hue`), and an older daemon's text
(`3`, `DND 3`, `DND`) when the first two are absent.

- The bell and crescent are drawn paths, so no symbol font is needed.
  They take the foreground, `dim` while do-not-disturb is on, and the
  hover tint under the pointer.
- The badge shows the count (`99+` past 99) on the accent, on `urgent`
  while a counted notification is critical, on `dim` while do-not-disturb
  holds them. There is no badge at 0. Opening the center marks the history
  seen.
- **When a notification arrives**, the badge takes the app's color (its
  card and launcher tile color) for 2 seconds, sent by scootnotify as
  `latest-hue`. It does not flash under do-not-disturb or while a counted
  notification is critical. A bar that starts with the count already up
  may flash once on its first update: there was no earlier count to
  compare against.
- **When a card times out**, it is put away in the center and the badge
  keeps the count while it flies. When the flight lands, the badge takes
  that app's color for 2 seconds again, sent as `received` (a sequence)
  and `received-hue`: a timeout visibly reaches the bell. The same quiet
  rules apply, and a counted critical keeps the `urgent` badge, so its
  landing carries no visible color change. The receipt needs a known
  bell on the stack's output and edge: with none, the card glides up and
  the badge does not flash.
- The table takes `margin` and the five interaction keys; a binding wins
  over the defaults:

  | Input | Default |
  |---|---|
  | click | `scootnotify msg center toggle --edge EDGE --output NAME`, with `SCOOTNOTIFY_BELL=CENTER,WIDTH` set |
  | right click | `scootnotify msg dnd toggle` |

  `SCOOTNOTIFY_BELL` (the bell's center from the output's left edge, and
  the output's width) lets the panel open under the bell.

- The tooltip states the count or do-not-disturb, then a line for each
  click that still has its default action. `scootbar msg query` reports
  `{"count": n, "dnd": bool, "critical": bool}`. It comes with the `push`
  feature.

> **Symptom:** the bell never shows a badge.
> Nothing pushed to it yet (the daemon pushes on change only), or the
> table is not named `notifications`, or the notification daemon is not
> scootnotify. `scootbar msg set notifications '{"count": 2}'` shows a
> badge by hand.

### `exec`

Runs a command and shows what it prints, one line per update. **It
streams; it does not poll**: the command runs once and the bar waits on
its output. There is **no `interval` key**. A script that has to poll
writes `while :; do ...; sleep 60; done`, printing before it sleeps so the
module shows a line at once. A command that prints once and exits
(`["date"]`) is restarted on the backoff below, so write the loop yourself
for a steady rhythm.

`command` is an array, the program and its arguments, **never run
through a shell** (write `["sh", "-c", "..."]` to use one), at most 32
arguments of at most 4096 bytes. `format` says how a line is read: `text`
(the default) or `json` (one [payload](./modules.md#the-update-payload)
object per line). A static `icon` (one glyph, or `icon-path` with
`icon-viewbox`, or `icon-image`, at most one, as the
[clock's](./modules.md#icons)) stands before the text, and `show-text =
false` draws only the icon (see [Per-state and per-level
icons](./modules.md#per-state-and-per-level-icons)). A JSON line's own
`icon` replaces the static one.

- **What is shown** is the latest line. An invalid JSON line is ignored
  with a line on stderr, and what was shown stays. A blank line shows
  nothing. A line longer than 4096 bytes is **dropped whole**, never
  truncated.
- **Restarts**: when the command exits it is started again after 1 s,
  then 2, 4, ... up to 60 s; a run that lasted 30 s or more starts the
  sequence over. The warning says why: `exit status: 127, command not
  found`, or `126, not executable`. Status `125` may be the bar failing to
  start the command (a line above then says why) or the command's own.
- **Children**: stdin is `/dev/null` and stderr is the bar's own. **The
  whole process group is killed when the module goes** (a reload that
  changed or removed its table; an unchanged table keeps its child), and
  the command ends with the bar however the bar ends. What the command
  started in turn and detached from its group is not reached. This needs
  `/proc` mounted: without it no `exec` module starts, and the warning is
  ``cannot start `/proc/self/exe` to run `sh`: No such file or
  directory``.
- **Count**: at most 8 `exec` modules are placed.

#### CPU, memory and pressure-stall recipes

There is no built-in CPU, memory, temperature or disk module: those
values have no change notification, so showing them means sampling on a
timer. Each recipe below is one `exec` module, so you choose the interval.
Place them by name like any module:

```toml title="bar.toml"
right = ["cpu", "mem", "pressure", "clock"]
```

Edits apply on `scootbar msg reload`: changing a recipe's table restarts
that script, while an unchanged one keeps running.

**CPU use**, from `/proc/stat`: two samples a second apart, shown once a
minute (`CPU 42%`). Sampling every second would cost sixty times the
spawns for a number that jitters, so keep it coarse:

```toml title="bar.toml"
[exec.cpu]
command = ["sh", "-c", "while :; do set -- $(awk '/^cpu /{print $2+$3+$4, $2+$3+$4+$5}' /proc/stat); sleep 1; awk -v b1=\"$1\" -v t1=\"$2\" '/^cpu /{t=$2+$3+$4+$5; u=(t>t1)?($2+$3+$4-b1)*100/(t-t1):0; if(u<0)u=0; printf \"CPU %.0f%%\\n\", u}' /proc/stat; sleep 60; done"]
format = "text"
placeholder = "..."
```

**Memory use**, from `/proc/meminfo`: the used share (`MEM 75%`), shown
once a minute, from `MemAvailable` where the kernel has it, else
`MemFree`:

```toml title="bar.toml"
[exec.mem]
command = ["sh", "-c", "while :; do awk '/^MemTotal:/{t=$2} /^MemFree:/{f=$2} /^MemAvailable:/{a=$2} END{if(a==\"\")a=f; if(t>0) printf \"MEM %.0f%%\\n\", (t-a)*100/t}' /proc/meminfo; sleep 60; done"]
format = "text"
placeholder = "..."
```

**Pressure stalls**, from `/proc/pressure/memory`, with no timer: the
script prints `pressure ok`, then blocks in the kernel and prints one line
per stall (`stall memory 0.35`), at most one a minute while pressure
lasts. It needs `python3` on the bar's `PATH` and pressure-stall
information in the kernel (`CONFIG_PSI=y`; some distributions also need
`psi=1` on the kernel command line). Save it first:

```sh
mkdir -p ~/.config/scoot
cat > ~/.config/scoot/pressure.py <<'EOF'
#!/usr/bin/env python3
"""Print one line when pressure stalls pass the trigger, then wait again."""
import select
import sys
import time

SOURCE = sys.argv[1] if len(sys.argv) > 1 else "memory"
if SOURCE not in ("cpu", "memory", "io"):
    print(f"pressure.py wants cpu, memory or io, not {SOURCE!r}", file=sys.stderr)
    sys.exit(2)
PATH = f"/proc/pressure/{SOURCE}"
TRIGGER = "some 150000 2000000\n"  # 150 ms stalled in a 2 s window


def wait_forever():
    # No PSI here (or no trigger): block with no timer and no wakeups
    # until the bar ends us. Exiting instead would restart us on backoff.
    select.poll().poll(None)


try:
    f = open(PATH, "r+")
except OSError as e:
    print(f"cannot open {PATH}: {e.strerror}", file=sys.stderr, flush=True)
    print("pressure n/a", flush=True)
    wait_forever()

try:
    f.write(TRIGGER)
    f.flush()
except OSError as e:
    print(f"cannot arm {PATH}: {e.strerror}", file=sys.stderr, flush=True)
    print("pressure n/a", flush=True)
    wait_forever()

print("pressure ok", flush=True)
watcher = select.poll()
watcher.register(f, select.POLLPRI)
while True:
    watcher.poll(None)  # blocks: the kernel wakes us past the trigger
    f.seek(0)
    some = f.readline().split()
    # "some avg10=0.12 avg60=0.03 avg300=0.01 total=12345": numbers only,
    # so the line is short and carries no control characters.
    avg10 = some[1].split("=", 1)[1] if len(some) > 1 and "=" in some[1] else "?"
    print(f"stall {SOURCE} {avg10}", flush=True)
    f.seek(0)
    f.readline()  # consume, so the level trigger re-arms
    time.sleep(60)  # one line a minute at most while pressure lasts
EOF
```

```toml title="bar.toml"
[exec.pressure]
command = ["sh", "-c", "exec python3 \"$HOME/.config/scoot/pressure.py\" memory"]
format = "text"
placeholder = "..."
```

- Swap `memory` for `cpu` or `io` to watch those, and tune the `150000
  2000000` in the script. The window must be a multiple of 2 seconds;
  anything else is refused by the kernel and shows `pressure n/a`.
- **Without PSI** in the kernel (or a refused trigger) the module shows
  `pressure n/a`, and stderr says why: `cannot arm /proc/pressure/memory:
  Invalid argument`.

> **Symptom:** the pressure recipe shows nothing but `...`, and the bar's
> log says `exec: python3: not found`, the command ending with `exit
> status: 127, command not found` and restarting on backoff. The bar's
> environment has no `python3` on its `PATH`: a systemd user unit, a
> minimal container, and a NixOS module all start the bar with a small
> `PATH`. Give the unit the path (for example
> `Environment=PATH=/run/current-system/sw/bin:/usr/bin:/bin` naming the
> directory that holds `python3`), or add `pkgs.python3` to the NixOS
> module's path. The CPU and memory recipes need only `sh` and `awk`.

### The update payload

What a `push` takes and an `exec` in `json` mode prints per line. It is
scootbar's own format, not Waybar's (no `alt`, no `percentage`, no class
lists), version 1:

```json
{"version": 1, "text": "72%", "class": "warn", "tooltip": "battery low", "icon": "󰂁"}
```

Every key is optional. `text` and `tooltip` are strings; `class` is one of
`normal`, `warn`, `urgent` or `muted` (colored by the theme's tokens);
`icon` is exactly one character (a glyph from a symbol font), drawn
before the text instead of the module's static icon while set; `version`
is the shape this was written for, and a `version` above 1 is refused.
Unknown keys are ignored. Text and tooltip are cut at 256 bytes on a
character boundary, and every control character becomes a space. A line
or value past 4096 bytes, or JSON nested more than 8 deep, is refused. The
tooltip shows as a [tooltip](./modules.md#tooltips).

### Icons

An icon is drawn before a module's text, the size of the text at the
output's real scale, with a space after it when text follows. Three keys
give one, at most one of them per module; the clock, `button`, `push`,
`exec`, volume, microphone, network, battery, brightness, bluetooth,
media, window-title, looks and power modules take them, and most take one
glyph per state or level besides
([below](./modules.md#per-state-and-per-level-icons)). The workspaces
module takes none.

| Key | Takes | Drawn |
| --- | --- | --- |
| `icon` | exactly one character: a glyph from a symbol font in the [font chain](./configure.md#fallback-fonts-and-icons) | as text, in the state's color |
| `icon-path` | SVG path data, a `d` string: `M m L l H h V v C c S s Q q T t A a Z z`, up to 16 KiB and 1024 commands | filled by the bar, **tinted from the theme token** of the module's state (`normal` `fg`, `warn` `accent`, `urgent` `urgent`, `muted` `dim`), so it follows Stylix |
| `icon-viewbox` | `"min-x min-y width height"`, only with `icon-path`; default `"0 0 24 24"` | which part of the path's plane is the icon, fitted into the square and centered |
| `icon-image` | an absolute path to a PNG file | scaled to the size, in its own colors (not tinted) |

```toml title="bar.toml"
[clock]
# Material's "home", straight from an SVG's <path d="...">:
icon-path = "M10 20v-6h4v6h5v-8h3L12 3 2 12h3v8z"
# Font Awesome-style paths are on a 512 plane:
# icon-path = "M..."
# icon-viewbox = "0 0 512 512"
```

![A path icon at scale 1.5](/images/scootbar-path-1.5x.png)

An invalid path is a config error naming the key (`clock.icon-path`) and
the byte it stopped at. A viewbox without a path, or two of the three icon
keys, is an error too. A PNG is read when the config is read, so a missing,
unreadable, huge (past 1024 x 1024 or 8 MiB) or corrupt file is a config
error naming the key and the file; the bar keeps the picture until the next
reload. Give a PNG **at least as large as the icon**; it is scaled down and
centered keeping its aspect ratio.

![A PNG icon at scale 1.5](/images/scootbar-image-1.5x.png)

Without the `icon-image` feature `icon-image` is an unknown key. **SVG
files are not read**: put the `d` string of a one-color icon in
`icon-path`, or convert a full-color SVG to PNG ahead of time.

#### Per-state and per-level icons

Where one glyph cannot say it (a charge, a signal, a state), the key takes
one glyph, or one glyph per level picked by the value. Each entry is
exactly one character; an array takes exactly the count named; anything
else is a config error naming the dotted key. A per-state glyph wins over
the static icon for its own state. Per-level icons are glyphs only, never
paths or pictures.

| Module | Keys | Picks |
| --- | --- | --- |
| `network` | `icon-ethernet`, `icon-wifi`, `icon-vpn`, `icon-offline` (or `icon-ethernet-path`, `icon-vpn-path`, `icon-offline-path`: path data) | the state; `icon-wifi` takes one glyph, or 4 (weakest to strongest), picked by the signal level |
| `battery` | `icon`, plus `icon-charging` and `icon-full` | `icon` takes one glyph, or 5 (empty to full, quintiles: 0–19, 20–39, 40–59, 60–79, 80–100); charging wins over the level, full over charging |
| `brightness` | `icon` | one glyph, or 4 (dim to bright, quartiles: 0–24, 25–49, 50–74, 75–100) |
| `bluetooth` | `icon-off`, `icon-on`, `icon-connected` | the state |
| `media` | `icon-playing`, `icon-paused` | the state (a stopped player shows nothing, so there is no third key) |
| `window-title` | `icon` | one static glyph, whenever a window is focused (never for the placeholder) |
| `power` | `icon`, plus `icon-lock`, `icon-logout`, `icon-suspend`, `icon-reboot`, `icon-poweroff` | one glyph per menu row, drawn before its label; a row with none shows its label alone |
| `push` | `icon` | one static glyph, drawn before the text; an update's own `icon` wins for its own update |
| `exec` | `icon` | one static glyph, drawn before the text; a JSON line's own `icon` wins for its own line (a text line carries none) |

`show-text = false` draws only the icon; the text is still in the
tooltip, so an icon can stand alone where the text is just a value, as
with brightness and bluetooth.

#### Example: Nerd Font icons for every module

Glyphs from a symbol font in the [font chain](./configure.md#fallback-fonts-and-icons)
(Nerd Font's Material Design set; see
[Pictogrammers/MDI](https://pictogrammers.com/library/mdi/)):

```toml title="bar.toml"
[bar]
fallback-fonts = ["/path/to/SymbolsNerdFont-Regular.ttf"]

[battery]
icon = ["\U000F008E", "\U000F007B", "\U000F007E", "\U000F0081", "\U000F0079"]   # battery-outline, battery-20, battery-50, battery-80, battery: empty to full
icon-charging = "\U000F0084"   # battery-charging
icon-full = "\U000F0079"       # battery

[brightness]
icon = ["\U000F00DD", "\U000F00DE", "\U000F00DF", "\U000F00E0"]   # brightness-4, brightness-5, brightness-6, brightness-7: dim to bright, a sun at every level

[bluetooth]
icon-off = "\U000F00B2"        # bluetooth-off
icon-on = "\U000F00AF"         # bluetooth
icon-connected = "\U000F00B1"  # bluetooth-connect

[media]
icon-playing = "\U000F040A"    # play
icon-paused = "\U000F03E4"     # pause

[window-title]
icon = "\U000F08C6"            # application

[network]
icon-wifi = ["\U000F091F", "\U000F0922", "\U000F0925", "\U000F0928"]   # wifi-strength-1..4: weakest to strongest

[power]
icon = "\U000F0425"   # power
```
