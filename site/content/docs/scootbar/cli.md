---
title: scootbar CLI reference
description: "Every scootbar command and flag, scootbar msg, the agent interface, checks and exit statuses."
url: /scootbar/cli/
sidebar_label: "CLI reference"
order: 5
---

Every `scootbar` command and flag. What scootbar is for is in
[Overview](./index.md). Every option is also in the [config
file](./cli.md#the-config-file) (`$XDG_CONFIG_HOME/scoot/bar.toml`); a
flag overrides the file's value for its option, at start-up and on every
reload.

## Commands

```sh
scootbar daemon                              # a 28-pixel bar along the top of every output, the clock in the middle
scootbar daemon --left workspaces --center clock  # each output's workspace numbers on the left, the clock in the middle
scootbar daemon --clock-format '%H:%M'       # a 24-hour clock (the default is 12-hour: 3:07 pm)
scootbar daemon --font ~/.local/share/fonts/Inter.ttf --font-size 13
scootbar daemon --right clock                # the clock at the right end
scootbar daemon --edge bottom --height 32    # along the bottom, 32 logical pixels tall
scootbar daemon --layer overlay --exclusive false  # over everything, reserving nothing
scootbar daemon --margin 8                   # floating 8 pixels in from its edge and both sides
scootbar daemon --margin 8,12                # 8 above and below, 12 either side
scootbar daemon --background '#101014' --foreground '#e0e0e0'
scootbar daemon --outputs DP-1,eDP-1        # a bar only on those two outputs
scootbar daemon --config ~/alt-bar.toml    # another file than the default
scootbar msg query                         # every placed module's state as JSON
scootbar msg layout                        # where each module is on screen, for a click
scootbar msg invoke volume set 50         # run a module's action, as its click would
scootbar msg invoke volume popup           # open (or close) the volume slider popup
scootbar msg toast volume 49               # a value as a short popup from the volume module
scootbar msg subscribe                     # stream changes, one JSON line each
scootbar msg reload                        # re-read the file and live-apply it
scootbar msg toggle                        # hide the bar (and release its space), or show it
scootbar --help                              # and `scootbar daemon --help`, `scootbar msg --help`
scootbar --help --json                       # the same content as JSON (see below)
scootbar --version
```

`scootbar help daemon` and `scootbar help msg` print each command's page.
`scootbar --help --json` emits commands, daemon flags (with types and
defaults), msg commands, the modules in the build, exit codes and
environment; see [Generated CLI pages](../reference/cli.md).

`scootbar daemon` runs in the foreground until the compositor goes away
(start it from your compositor's autostart). It connects to the compositor
named by `$WAYLAND_DISPLAY`, which must support `wlr-layer-shell`.

## `daemon` flags

Each flag at most once, as `--flag VALUE` or `--flag=VALUE`.

| Flag | Takes | Default | What it does |
| --- | --- | --- | --- |
| `--outputs` | `all`, or connector names, comma-separated | `all` | Which outputs get a bar (`DP-1,eDP-1`). See [Outputs](./configure.md#outputs). |
| `--edge` | `top` or `bottom` | `top` | The output edge the bar runs along. There are no vertical bars. |
| `--layer` | `bottom`, `top` or `overlay` | `top` | The layer-shell layer. See [Layers and the zone](./configure.md#layers-and-the-zone). |
| `--exclusive` | `true` or `false` | `true` | Whether the bar reserves its height, so windows are arranged beside it, or floats over them, reserving nothing. |
| `--height` | 1 to 1024 | 28 | The bar's height in logical pixels. |
| `--margin` | one to four of 0 to 1024, comma-separated | `0` | Space between the bar and the output's edges, in logical pixels, in CSS order: `ALL`, `VERTICAL,HORIZONTAL`, `TOP,HORIZONTAL,BOTTOM` or `TOP,RIGHT,BOTTOM,LEFT`. Replaces a file's `margin = "gap"` (the file alone takes `"gap"`). See [Margins](./configure.md#margins). |
| `--background` | `'#rrggbb'` | `'#1e1e2e'` | The bar's color. Quote it: the shell reads `#` as a comment. Its opacity is the file's `[bar] opacity`: see [Shape, opacity and depth](./configure.md#shape-opacity-and-depth). |
| `--foreground` | `'#rrggbb'` | `'#cdd6f4'` | The text's color (the theme's `fg` token: see [Colors](./configure.md#colors)). |
| `--font` | a path | the first [well-known font](./configure.md#fonts) found | The font file, TrueType or OpenType (`.ttf`, `.otf`; a collection's first face). |
| `--font-size` | 1 to 256 | 14 | The text's size, the em, in logical pixels. An `[output."NAME"]` table's `font-size` overrides it for that output. |
| `--left`, `--center`, `--right` | module ids, comma-separated, or empty | with no config file, the [built-in default](./configure.md#the-built-in-default); with one, the clock in the center | The modules along each part of the bar, in order. Giving any of the three sets the whole layout: a part not given is empty, so `--right clock` moves the clock rather than adding a second one. `--center ''` places nothing: a plain bar that needs no font. See [Layout](./configure.md#layout). |
| `--padding` | 0 to 1024 | 8 | Logical pixels either side of each module's content. |
| `--spacing` | 0 to 1024 | 0 | Logical pixels between neighboring modules. |
| `--clock-format` | a format, at most 256 bytes | `'%-I:%M %P'` | What the clock shows; see [The clock](./modules.md#the-clock). |
| `--config` | a path | `$XDG_CONFIG_HOME/scoot/bar.toml` (`~/.config/scoot/bar.toml` without it) | The config file to read instead of the default; see [below](./cli.md#the-config-file). |
| `--check` | nothing (a switch) | off | Validate and exit instead of running: see [`--check`](./cli.md#--check-validate-without-running). |

A malformed or out-of-range value, an unknown flag or a flag given twice
is a usage error (exit status 2) and nothing starts. So is an unknown
module id, a module placed twice, or a clock format with an unknown
specifier or a control character.

## The config file

`scootbar daemon` reads `$XDG_CONFIG_HOME/scoot/bar.toml`
(`~/.config/scoot/bar.toml` when `XDG_CONFIG_HOME` is unset or empty). It
is separate from scoot's `config.toml`, so it works on other compositors
and a bar change never breaks scoot. `--config PATH` reads another file
instead. A missing file means the [built-in
default](./configure.md#the-built-in-default); a `--config` naming no file
is refused, and so is anything but a regular file.

Every section is optional; absent is the plain default below, not the
built-in default bar, which only a missing file gets. Precedence is
defaults, then the file, then the flags; a reload keeps the flags over
the file. An overview of the keys (each module's full set is on
[Modules](./modules.md)):

```toml title="bar.toml"
outputs = "all"       # or ["DP-1", "eDP-1"]: see Outputs
left = ["workspaces"]
center = ["clock"]
# left = ["cpu", "load", "|", "memory"]: a "|" marks where a separator goes

[bar]
edge = "top"          # top or bottom
layer = "top"         # bottom, top or overlay
exclusive = true      # false: float over the windows, reserving nothing
height = 28           # 1 to 1024
margin = "8,4"        # one number, the CSS shorthand "VERTICAL,HORIZONTAL", ..., or "gap" (scoot's layout gap)
radius = 8            # 0 to 512, and at most half the height; 0 is square
popup-radius = 8      # 0 to 512; unset is the bar's radius, or 8 under a square bar: see Popups
opacity = 0.9         # 0 (transparent) to 1 (opaque), the background's alpha
font = "/path/to/Font.ttf"
fallback-fonts = ["/path/to/Symbols.ttf", "/path/to/Cjk.otf"]   # at most 2: see Fonts
font-size = 14        # 1 to 256
padding = 8           # 0 to 1024
spacing = 0           # 0 to 1024
separator = 0         # a line in the gap between modules, 0 to spacing: see Spacing
tooltip-delay = 500   # ms the pointer rests on a module before its tooltip shows, 0 to 10000; 0 is off

[colors]
background = "#1e1e2e"
foreground = "#cdd6f4"
accent = "#f9e2af"
dim = "#6c7086"
urgent = "#f38ba8"

[clock]
format = "%-I:%M %P"
on-click = { exec = ["foot", "-e", "calcurse"] }   # or on-right-click, on-middle-click, on-scroll-up, on-scroll-down
icon = "\U000f0e65"     # one glyph before the time, from a symbol font: see Fonts
# icon-path = "M10 20v-6h4v6h5v-8h3L12 3 2 12h3v8z"   # or SVG path data, or:
# icon-viewbox = "0 0 24 24"                          # the path's plane (that is the default)
# icon-image = "/abs/path/icon.png"                   # or a PNG: see Icons
margin = 0            # extra room on each side of the module, 0 to 1024: see Spacing

[workspaces]
pill-shape = "square" # the active number's pill: square, rect, pill, circle or underline
pill-radius = 3       # a rect's or square's corner radius, 0 to 1024
pill-inset = 6        # the pill's gap from the bar's top and bottom, 0 to 1024
on-scroll-up = "previous"   # the interaction keys, on every module: see Pointer input
on-scroll-down = "next"

[minimap]             # scoot only: the current workspace's columns
max-width = 56        # the capsule's width, 16 to 512 logical pixels
show-empty = true     # an empty workspace keeps the room, drawn empty (false hides it)

[agent]               # scoot only: what an agent at work does
max-width = 280       # the chip's most, 32 to 1024 logical pixels

[window-title]
show-app-id = false   # the app id after the title: "title - app"
max-width = 480       # the most logical pixels wide the title's span may be
placeholder = ""      # shown when no window is focused (empty takes no space)
allow-close = false   # a middle click (or the close action) closes the window
app-dot = true        # a disc in the window's app color before the title (where no icon is set)

[volume]
step = 5              # percent points per scroll notch and per raise, 1 to 50
max-volume = 100      # the cap a raise stops at: 100 is full scale, to 150 is over-amplification
on-right-click = { exec = ["pavucontrol"] }   # a mixer, or any command
on-click = "popup"    # a slider popup under the module, instead of mute: see Popups

[microphone]          # the default source, same keys as [volume]
step = 5

[battery]
warn-below = 20       # the class turns warn at or below this percent, 0 to 100
urgent-below = 10     # urgent at or below this percent; the on-low crossing
batteries = "combine" # the mean, or "first" for the first battery
on-low = { exec = ["notify-send", "Battery low"] }   # run once per downward crossing of urgent-below

[brightness]
device = "apple-panel-bl"   # the backlight to follow; absent is the first usable one
step = 5              # percent points per scroll notch and per raise, 1 to 50

[media]
player = "spotify"    # the player to prefer when several run
max-width = 320       # the most logical pixels wide the module's span may be, 1 to 4096

[network]
# icon-offline-path = "M3 3L21 21..."   # a state's icon as SVG path data (also icon-ethernet-path, icon-vpn-path)

[bluetooth]
menu-command = ["fuzzel", "--dmenu"]   # the device picker, fed the device list on stdin
connected-only = false   # true: shown only while a device is connected

[tray]
scroll-convention = "gtk"   # or "qt" for KDE items like kmix: see Tray

[button.launcher]     # modules the file defines, placed by name in the lists above
icon = "\U000f0e65"
on-click = { exec = ["scootlaunch"] }
[exec.weather]
command = ["sh", "-c", "while :; do curl -s 'wttr.in?format=1'; sleep 600; done"]
[push.status]
placeholder = "..."

[output."eDP-1"]      # what differs on one output: see Outputs
height = 36
font-size = 20        # this output's em, 1 to 256; absent is [bar] font-size
right = ["clock"]
```

`margin` takes an integer (every side) or the `--margin` shorthand string.
`radius`, `popup-radius`, `opacity`, `separator`, the modules' `margin`
and the pill's keys have no flags (see [Shape, opacity and
depth](./configure.md#shape-opacity-and-depth),
[Spacing](./configure.md#spacing) and [the
pill](./modules.md#the-active-workspaces-pill)). The module lists take the
ids in [Modules](./modules.md#modules). An unknown key anywhere is an
error naming it, as is a bad value, which names its dotted key
(`bar.height`, `colors.background`, `left`, `clock.format`;
`output."eDP-1".height` in an output table). A bad file does not
keep the bar away: it starts with its built-in settings and names the
file and the line on stderr, and once under the bar. A `font` that cannot
be used costs that font alone. Mend the file and run `scootbar msg
reload`; a bad `reload` is refused and the running bar is left as is.
`--check` ends with exit status 1 for all of these, and so does a start
with a `--config` that cannot be read.

<a id="--check-validate-without-running"></a>

### `--check`: validate without running

```sh
scootbar daemon --check --config ./bar.toml     # prints `ok` and exits 0, or says why and exits 1
scootbar daemon --check                         # the default file, as a start would read it
```

Does what a start does before it connects to anything: reads the config
file, merges the look layer under it, applies the other flags, starts the
placed modules and loads the font. It prints `ok` and exits 0, or prints
what is wrong on stderr and exits 1 (a flag clash is a
usage error, status 2). It needs no `WAYLAND_DISPLAY` and runs beside a
live bar without touching it, so use it over a file before installing it.
A module that reports itself unavailable is noted and left out, as at a
start; that is not a failure.

## `scootbar msg`

Asks the running daemon over its control socket,
`$XDG_RUNTIME_DIR/scootbar-DISPLAY.sock` (owner-only, line-framed JSON),
one daemon per display. Without a daemon, every command fails saying so
(exit status 1).

```sh
scootbar msg query [ID]             # every placed module's state as JSON (or one module's)
scootbar msg layout                 # each module's rectangle in global logical pixels
scootbar msg invoke ID ACTION [N] [--output NAME]  # run an action as a click would
scootbar msg toast SOURCE VALUE [--max N] [--muted]  # a value as a short popup from SOURCE
scootbar msg subscribe [module] [output]           # stay connected, print events
scootbar msg reload [--look]        # re-read the file and live-apply it (`--look`: the layer only)
scootbar msg hide                   # remove the bar's surfaces and release its space
scootbar msg show                   # make them again
scootbar msg toggle                 # hide if shown, show if hidden
scootbar msg version                # the daemon's version and protocol, as JSON
scootbar msg kill                   # stop the daemon, once its reply is sent
scootbar msg set ID JSON            # write a push module's text, class, tooltip and icon
```

`query`, `layout`, `version`, `reload`, `hide`, `show` and `toggle` print
the reply; `kill`, `set`, `invoke` and `toast` print nothing on success.

- **`query`** prints one JSON object: one entry per placed module per
  output that shows it, with its `id`, `section` (`left`, `center` or
  `right`), `output` (the compositor's output name, `null` where it never
  sent one), the `text` it shows and its `class` (`normal`, `warn`,
  `urgent`, `muted`), plus `icon` where the module shows a glyph icon,
  `tooltip` (absent while empty) and a `value` where it has one (table
  below). `query ID` lists only that module. Text and tooltip are capped
  at 256 bytes. The reply comes from the same state the screen is drawn
  from, so it cannot disagree with a screenshot.
- **`reload`** re-reads the file and live-applies it after validating it;
  a bad file is refused and the running bar is left as is. A reload that
  changes only style keeps every module running (see [Outputs: a
  reload](./configure.md#outputs) for what counts). **`reload --look`**
  re-reads only the look layer, so a look swap never applies pending
  edits; with no layer it is refused. Over the socket it is its own
  `reload-look` request, answered `{"type":"ok","scope":"look"}`, taking
  two optional fields: `fade-ms` (0 to 60000) and `easing` (`linear`,
  `ease-in`, `ease-out`, `ease-in-out` or `smooth`; unknown is
  `ease-out`), which cross-fade the bar's colors to the new look's.
  `scoot look apply` sends the look's wallpaper timing, so the bar fades
  with the wallpaper.
- **`hide`, `show` and `toggle`** are on [Hiding the
  bar](./configure.md#hiding-the-bar).
- **`set`** writes to a [`push` module](./modules.md#push). An id that is
  not placed, a module that takes no value and a refused value are each an
  error naming why.

| Module | `value` |
| --- | --- |
| `workspaces` | `{"active": 2, "workspaces": [1, 2, 3]}` for that output; `active` `null` when none is |
| `window-title` | `{"title": "editor", "app_id": "foot", "fullscreen": false}`; absent when no window is focused |
| `volume` | `{"volume": 49, "muted": false, "sink": "alsa_output..."}`; absent while no server answers (`microphone`: `"source"` for `"sink"`) |
| `battery` | `{"percent": 72, "state": "discharging", "batteries": 1}`; absent with no battery |
| `network` | `{"state": "wifi", "ssid": "Wimbly", "signal": -54, "bars": 4, "interface": "wlan0", "vpn": false}`, `"ethernet"` and `"vpn"` with the interface, or `{"state": "disconnected"}` |
| `brightness` | `{"percent": 49, "device": "apple-panel-bl"}`; absent with no backlight |
| `bluetooth` | `{"state": "connected", "adapters": 1, "powered": true, "connected": 1, "device": "Headset", "battery": 72}`; `state` is `off`, `on` or `connected`; absent with no adapter |
| `minimap` | `{"workspace": 0, "focused": 1, "view_x": 0, "view_width": 1888, "columns": [{"x": 0, "width": 936, "windows": 1, "window": 4}, ...], "truncated": false}`, as scoot's `columns` event carries it; absent until the first snapshot |
| `agent` | `{"status": "running the tests", "window": 4}`, `window` `null` for none; absent while no agent is live |
| `activities` | `[{"id": 7, "app": "builds", "summary": "Building scoot", "value": 40}, ...]`, oldest first, `id` the notification's; empty while nothing goes on |
| `tray`, `media`, `power`, `looks`, bell | see each module's section on [Modules](./modules.md) |

## The agent interface

All of it is on the bar's own socket, separate from scoot's IPC, so an
agent reads the bar as data instead of by OCR, and acts through the same
code a click runs.

**`layout`** prints, per output, its `output` name, `origin` (in the
compositor's global logical pixels), `size` (the output's logical `width`
and `height`, `null` before its first mode), `scale`, the `bar`
rectangle (`null` while the bar is hidden) and the `modules` that show
something, left to right, each with `id`, `section` and an `x`, `y`,
`width`, `height` rectangle in global logical pixels. It is the layout as
last drawn. Aim scoot's pointer injection at the middle of a rectangle
(`scoot msg pointer click X Y`; `right` and `middle` name the other
buttons) and the module is pressed.

**`invoke ID ACTION [N] [--output NAME]`** runs an action exactly as a
click or scroll would. `ACTION` is one of the module's own actions
(`scootbar msg --help`, or the refusal, lists them), or a trigger
(`click`, `right-click`, `middle-click`, `scroll-up`, `scroll-down`),
which runs the binding configured for it. A scroll's `N` is its steps (1
to 32, default 1); a module's own action takes the number it asks for.
`--output` names the output whose module is meant (default: the first that
shows it). Anything that does not apply is an error naming why and runs
nothing.

**`toast SOURCE VALUE [--max N] [--muted]`** shows `VALUE` of `--max`
(default 100) as a short, input-transparent popup emerging from module
`SOURCE` on the bar (the usual corner when `SOURCE` is not placed), with
`(muted)` added to the line. A burst of requests keeps one popup and
extends its hold; it never enters the notification center. Over the socket
it is `{"type":"toast","source":"volume","value":49,"max":100,"muted":false}`,
answered `ok` once the popup exists; no bar on screen is an error. The
desktop audio profile uses it for the volume and brightness keys, and falls
back to the wob OSD when no bar is running.

**`activities`** (a raw request, not a `msg` verb) says what the
[`activities`](./modules.md#activities) module shows:
`{"protocol":1,"type":"activities","items":[{"id":7,"app":"builds","hue":210,"value":40,"summary":"Building scoot"}]}`,
at most 64 items. Each list replaces the one before. `id` is a whole number
from 1 up, `value` a percent (cut to 0 to 100), `hue` the app's color in degrees
(optional: the accent without it). The connection then stays open: the rings
are there for as long as it is, and a click on one sends
`{"type":"activity","action":"open","id":7}` back on it. One client tells of
activities at a time, and a new one takes the place of the one before. An
error says that nobody would see them (the module is not placed, or the bar
is hidden), and the bar closes the connection once that becomes so.
scootnotify sends this; run your own sender only without it.

**`highlight-window [WINDOW]`** (a raw request, not a `msg` verb) marks
the [minimap](./modules.md#column-minimap) column whose focused window is
`WINDOW`. The request is
`{"protocol":1,"type":"highlight-window","window":12,"hue":280}` and
answers `ok`; no `window` (or `null`, or `0`) clears the mark. `hue` is optional,
the card's app color in degrees: without it the bar uses the column's own
app hue, and with `app-colors = false` it uses the accent either way. A
focused column keeps its focused fill (`active-color` included); the mark
lights another column, and a source in a clipped column marks nothing
(see [Column minimap](./modules.md#column-minimap)). scootnotify sends it
while a card is hovered or a notification center row is focused.

**`subscribe [module] [output]`** keeps the connection open and prints one
JSON line per event, after one `{"type":"subscribed","events":[...]}`
line. With no kind named, it is both. A `module` event is a `query` entry
with `"type":"module"`, sent when that module's view changed, once per
output that shows it; an `output` event is
`{"type":"output","change":"added"|"removed","name":...}`. Events are
coalesced to the frame rate, each module's latest view. A reload tells
every module again.

- **There is no snapshot**: to read the state and then follow it,
  **subscribe first, then `query`**. The other order can miss a change.
- A subscribed connection serves no further requests, at most 4 may be
  subscribed at once, and **a subscriber that stops reading is
  disconnected**, never buffered.
- **How it ends.** A `{"type":"dropped"}` line, a line cut in the middle
  (discarded, not printed), or an error reply to the `subscribe` exits
  **1**. Anything else exits 0 — the daemon exiting, or this subscriber
  dropped for being slow — and the two cannot be told apart. So after
  **any** end, subscribe again, then `query`.

## Edge cases

- **Side margins wider than the output** leave the bar one pixel wide;
  its space is still reserved.
- **A bar taller than the output** leaves no window any room, and
  compositors clamp it differently: avoid it.
- **The compositor going away** ends the daemon with exit status 1 and one
  line on stderr saying why. There is no reconnect; your session's
  autostart starts it again with the compositor.
- **SIGTERM and SIGINT** end it at once, and its `exec` commands with it.
  **SIGHUP also ends it**; a reload is `scootbar msg reload`.
- **One daemon per display**: a second refuses at start-up and says one
  already runs. A socket left by a crash is replaced; a crash at the
  instant of start-up can leave an empty `.scootui-*` directory beside it,
  safe to delete.
- **Linux only.**

## Exit status

| Status | When |
| --- | --- |
| 0 | `--help` or `--version`, or `daemon --check` found nothing wrong |
| 1 | no usable font (with a module placed), cannot connect, the compositor lacks `wl_compositor` v4, `wl_shm` or `zwlr_layer_shell_v1`, the compositor went away, `daemon --check` found the config file malformed, the `--config` file cannot be read, a `msg` command failed (no daemon, or the daemon refused), or a `msg subscribe` ended on a `dropped` line or in the middle of a line |
| 2 | a usage error |
