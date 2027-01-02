---
title: Configure scootbar
description: "Layout, fonts, colors, layers, outputs, hiding, margins, spacing, shape — and icons."
url: /scootbar/configure/
sidebar_label: "Configure"
order: 2
---

Shape the bar: where it sits, what it looks like, which outputs it covers, and the icons it draws.

## The built-in default

With no `bar.toml` (and no `--config`), scootbar draws its built-in
default: one full-width bar, inset from the output's edges by scoot's
layout gap (`margin = "gap"`, see [Margins](#margins)), in three sections.

- **Left, where you are:** the workspaces, the [column
  minimap](./modules.md#column-minimap) and the focused window's title
  behind its app's color dot.
- **Center, what goes on:** a [ring](./modules.md#activities) for each download,
  build or upload in progress, and empty otherwise.
- **Right, status:** an [agent's chip](./modules.md#agent) while one works, network, volume, battery, Bluetooth, media and
  brightness, then the tray, the notification [bell](./modules.md#the-bell),
  the clock, and the [power](./modules.md#power) button at the far edge,
  whose menu logs out, suspends, restarts or shuts down with a confirm
  click (and locks, once you set a `lock-command`). Each status module shows only when it has
  something to report: battery only where a battery exists, brightness only
  with a backlight, media only while a player runs, Bluetooth only while a
  device is connected (`connected-only`).

The icons are scootbar's own path icons, so no symbol font is needed. The
active look applies over the default: its colors, radius, opacity and font
win. Without a look the default draws a rounded, slightly translucent bar.

The default is `resources/default-bar.toml` in the scoot
repository. To change one thing, copy that file to
`~/.config/scoot/bar.toml` and edit it. A `bar.toml` replaces the default
whole: a file that sets only `[colors]` gets the plain defaults (the
clock in the center), not the built-in default with new colors.

> **Symptom:** the bar shows only a clock after you created `bar.toml`.
> Your file has no `left`, `center` or `right` list, so the plain
> default layout applies. Start from a copy of `default-bar.toml`.

## Layout

- **Left** modules are packed from the left edge, **right** ones from the
  right edge, in the order listed; **center** ones are packed together and
  centered on the bar.
- **Groups**: a `"|"` entry in a list marks where a separator goes.
  `left = ["cpu", "load", "|", "memory"]` draws one line, between `load`
  and `memory`. A list with no `"|"` draws a line in every gap. A `"|"`
  needs a module on both sides of it in its own section (leading, trailing
  and doubled marks are refused).
- Each module is as wide as its content plus `--padding` on both sides.
  `--spacing` separates neighbors, and a module's own `margin` adds room
  on each side of it ([Spacing](./configure.md#spacing)). A module with
  nothing to show takes no space.
- **A rounded bar keeps its ends clear of the corners**: the first and
  last modules start `radius` less half a padding in from the bar's end.
- **When they do not fit**, the left part keeps its place, the right part
  gives way to it, and the center part is pushed off center, then cut.
  Nothing overlaps; text is clipped to its module's space.
- Text is not shaped: one glyph per character, no ligatures, kerning or
  right-to-left runs (see [Fonts](./configure.md#fonts)), and not hinted.
  A character no font in the chain has draws the primary font's
  missing-glyph box.
- **Numbers keep their width.** The clock, battery, volume, microphone and
  brightness modules set every digit at the width of the font's widest
  digit, so `11:11` is as wide as `08:48`. A number still widens when it
  gains a digit (`9:59` to `10:00`, `9%` to `10%`); for a clock that never
  changes width, use a zero-padded format such as `%I:%M %P` or `%H:%M`.
  Other modules use the font's own digit widths.

## Fonts

A font file, not a font name: there is no fontconfig. Without `--font`,
the first of these that exists and loads is used:

```text
/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf         Debian, Ubuntu
/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf       Fedora
/usr/share/fonts/TTF/DejaVuSans.ttf                     Arch
/usr/share/fonts/truetype/DejaVuSans.ttf                openSUSE
/usr/share/fonts/dejavu/DejaVuSans.ttf                  Alpine
/run/current-system/sw/share/X11/fonts/DejaVuSans.ttf   NixOS, with fonts.fontDir.enable
/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf     Debian, Ubuntu (Noto)
/usr/share/fonts/noto/NotoSans-Regular.ttf              Arch (Noto)
```

With none of them, DejaVu Sans and then Noto Sans are looked for by file
name in the [font directories](../scootnotify/configure.md#fonts), and
then in the ones fontconfig's own configuration lists. That is where
NixOS puts `fonts.packages`, so a NixOS machine with DejaVu or Noto
installed needs no `--font`.

With no font found and no `--font`, the daemon **refuses to start** (exit
status 1) and says how to give one. It does the same for a `--font` it
cannot use (missing, not a regular file, empty, over 64 MiB, or not a
TrueType or OpenType font), naming the file and why. A `font` of the config
file that it cannot use is named and passed over at a start. A bar with no
modules placed needs no font.

The font is read at start and on every reload: change `bar.font` and run
`scootbar msg reload` to swap it live. Replacing the font file under a
running bar is safe.

### Font weight

`font-weight` sets how heavy the bar's text is, as a CSS weight: 400 is
regular, 500 medium, 600 semibold, 700 bold.

```toml title="bar.toml"
[bar]
font-weight = 500   # 100 to 900; default 400
```

- **Type:** a whole number from 100 to 900. **Default:** 400. A look sets
  it from its `fonts.ui-weight`. **Reload:** `scootbar msg reload`
  applies it as style, with no module restart.
- **Which face draws it:** a variable font (one file with a weight axis,
  such as `InterVariable.ttf`) is set to the exact weight; a font
  collection (`.ttc`) gives its own face of that weight. Otherwise the bar
  looks beside the font file for one named for the weight:
  `Inter-Medium.otf` (500), `Inter-SemiBold.otf` (600), `Inter-Bold.otf`
  (700), and `Thin`, `ExtraLight`, `Light`, `ExtraBold` and `Black` for the
  rest.
- **A weight the family does not have** draws the nearest face it has,
  never an error: 500 with only regular and bold files draws regular, 600
  draws bold. DejaVu Sans, the default font, has only those two. On
  NixOS, the `inter` package installs Inter as a variable font and as a
  collection, so every weight works.

> **Symptom:** `font-weight = 500` looks the same as regular.
> The font has no Medium face beside it (and is not a variable font).
> Install the family's Medium file next to the regular one, with the same
> name and `-Medium` in place of `-Regular`, or use a variable font.

### Fallback fonts and icons

`bar.fallback-fonts` (file only, no flag) names at most **two** more font
files, tried in order for a character the primary lacks. A character in
none of them draws the **primary's** missing-glyph box. A fallback that
cannot load is named: a start goes on without the file's fonts, a reload
is refused with the running bar untouched. Line height and vertical centering come
from the primary. There is no fontconfig, so give the paths (Stylix
supplies them on NixOS).

**Icons** work the same way: an icon is a glyph from a symbol font (Nerd
Font, Material Symbols, Font Awesome) given as text in the config, with the
symbol font as a fallback. The clock takes one, drawn before the time:

```toml title="bar.toml"
[bar]
fallback-fonts = ["/path/to/SymbolsNerdFont-Regular.ttf"]
[clock]
icon = "\U000f0e65"   # or the character itself; exactly one, else a config error
```

The icon is one code point: an emoji with a variation selector or a ZWJ
sequence is refused, and a lone combining character draws as a box or a
blank, so give a real symbol.

**Not supported (will look wrong)**: shaping (ligatures, complex scripts
such as Arabic or Devanagari, combining marks) and right-to-left layout.

### Emoji

Emoji draw in color in the bar, the launcher, the notifications, the lock
screen and the login screen, a family, a flag or a skin tone as one picture. There is nothing to set: the
first emoji makes scoot look for an emoji font in the
[usual font directories](../scootnotify/configure.md#fonts). Most desktops
have one. If yours has none:

| System | Package |
|---|---|
| Debian, Ubuntu | `fonts-noto-color-emoji` |
| Fedora | `google-noto-color-emoji-fonts` |
| openSUSE | `google-noto-coloremoji-fonts` |
| Arch | `noto-fonts-emoji` |
| NixOS | `fonts.packages = [ pkgs.noto-fonts-color-emoji ];` |

Any font with `CBDT`, `sbix` or `COLR` glyphs works, such as Twemoji or
OpenMoji; one with only `SVG` glyphs does not. To choose between two, name
yours in `bar.fallback-fonts` (that is the bar's alone).

> **Symptom:** an emoji is a box, or an outline in one color.
> No emoji font was found. Install one from the table, then restart the
> program: `systemctl --user restart scootbar scootnotify`.

DejaVu Sans with `SymbolsNerdFont-Regular.ttf` and
`NotoSansCJK-VF.otf.ttc` (nixpkgs' `nerd-fonts.symbols-only` and
`noto-fonts-cjk-sans`) draw Latin, a symbol icon and Japanese, Korean and
Chinese together. A `.ttc` collection loads its first face, and a variable
font its default instance.

![Latin digits, a Nerd Font symbol icon and Japanese, Korean and Chinese in one clock](/images/scootbar-fonts-1x.png)

## Colors

Modules name a state, never a color, and the state picks one of the
theme's color tokens: `normal` is drawn in `fg`, `warn` in `accent`,
`urgent` in `urgent` and `muted` in `dim`. The clock is always `normal`.
Every token has a `[colors]` key; `bg` and `fg` are `--background` and
`--foreground` flags too. Their defaults are Catppuccin Mocha's:

| Token | Default |
| --- | --- |
| `bg` | `#1e1e2e` |
| `fg` | `#cdd6f4` |
| `accent` | `#f9e2af` |
| `hover` | the `accent` value (unset, it follows a custom `accent`) |
| `dim` | `#6c7086` |
| `urgent` | `#f38ba8` |

### Popup and tooltip states

Five more `[colors]` keys restyle popups and tooltips: a tint over a
hovered, pressed and selected row, the one-pixel frame, and a one-pixel
lit row inside the frame's top. A look with a [`[state]`
table](../reference/look-format.md#state-ladder) sets all five; you can
also set them yourself.

| Key | What it paints | Default |
| --- | --- | --- |
| `state-hover` | a hovered (or keyboard-cursor) row | `fg` at 8 % |
| `state-pressed` | a row while the button is held over it | `fg` at 22 % |
| `state-selected` | the list's current choice | `fg` at 18 % |
| `hairline` | the frame | `fg` at 10 % |
| `highlight` | the lit top row | white at 6 % |

Type: `#rrggbb` (opaque) or `#rrggbbaa` (alpha as the last byte, `00`
transparent to `ff` opaque). Each tint is blended over what the popup
drew under it, so the same value lifts any background. Popups and
tooltips always draw the five, each one you leave out taking the default
above, so with no settings they match scootnotify's cards. Row fills are
rounded and inset from the frame. Reload: `scootbar msg reload` applies
them to the next popup or tooltip.

Setting any of the five also draws the bar's own [capsules](#shape-one-bar-a-capsule-per-section-or-one-capsule) with
the hairline and lit row; with none set, the bar itself draws neither.

```toml title="bar.toml"
[colors]
background = "#1e1e2e"
hairline = "#cdd6f41a"
state-hover = "#cdd6f414"
```

> **Symptom:** you set `fg` over a look and the popup tints keep the
> look's foreground. A look's tints carry its own colors; set the state
> keys in your file (for example `state-hover = "#rrggbb14"` in your
> `fg`) to tint with yours. A different `bg` needs nothing: the tints are
> blended over it.

## Look layer

A look is a set of tokens rendered to `<state>/look/bar.toml`, which the
bar merges under its own file, per key. Precedence, highest first, per
key: daemon flags (`--background`, `--foreground`), the file, the look,
the built-in defaults. A key set in `bar.toml` always wins over the
look's value for that key.

The state is `$SCOOT_LOOK_STATE` when a private session sets it, else
`$XDG_STATE_HOME/scoot`, else `~/.local/state/scoot`. A missing link means
no layer; a broken one is refused with the reason named, and the bar still
starts.

- **What a look sets**: the six `[colors]` tokens and the five popup
  state tints; `[bar]` `radius`, `popup-radius`, `opacity`, `font-size`,
  `font-weight`, `padding`, `spacing`, `separator`, `shadow`, `fill`,
  `shape`, `chrome` and `font`; the workspaces pill keys and the
  per-module glyph icons. It never sets geometry or placement (`edge`,
  `height`, `margin`, `layer`, `exclusive`), module lists,
  `exec`/`button`/`push` tables, `on-*` actions or `tooltip-delay`: any
  of those in the layer refuses it whole.
- **`hover` follows a custom `accent`** when unset: a file that sets only
  `accent` gets its hover derived from it, and the look's `hover` is
  dropped.

`[look] layer` pins the layer to a file, for a bar that runs without
scoot. Type: a path to a `bar.toml` fragment, relative to the config
file's directory. Default: unset, the state link.

```toml title="bar.toml"
[look]
layer = "/run/current-system/sw/share/scoot/rendered/afterglow/bar.toml"
```

Reload: `scootbar msg reload` re-reads the file and the layer; `--look`
re-reads only the layer, so a look swap never applies your pending edits.
A `--look` reload with no layer is refused.

> **Symptom:** a look applies and nothing changes. The file sets those
> keys itself, and the file wins per key. Remove the file's own values
> (or keep them on purpose) to let the look show through.

> **Symptom:** a reload is refused naming `bar.radius`. The look's
> radius does not fit the file's `height` (at most half of it). An invalid
> layer value refuses the whole layer at startup (the bar starts without
> it) and the whole reload on a swap. Set the file's own `radius`, or
> raise `height`.

## What it does on the compositor

- **One bar per selected output** ([Outputs](./configure.md#outputs)), a
  layer surface with the namespace `scootbar` (for compositor rules that
  match on it). Outputs plugged in later get a bar; an unplugged output
  takes its bar with it.
- **It reserves its space**, so windows are arranged beside it, never
  under it (see [Layers and the zone](#layers-and-the-zone)).
- **It takes no keyboard focus**, except the keys of an open
  [popup](./modules.md#popups).
- **It draws at each output's real device pixels**, fractional scales
  included. A compositor without `wp_fractional_scale_v1` and
  `wp_viewporter` gets the bar drawn at the next integer scale and scaled
  down, and the daemon says so on stderr.
- **It draws only when something changes**, and then only the module that
  changed.
- If the compositor closes a bar (some do when an output goes away), the
  bar is made again once. Closed a second time, that output is given up
  until it is plugged in again, and stderr says so.

## Layers and the zone

`--layer` (or `[bar] layer`) picks the layer-shell layer: `top` (the
default), `bottom` or `overlay`. On scoot, `bottom` sits behind windows,
and `top` and `overlay` in front. **A fullscreen window hides the `top`
layer**, so the bar disappears while something is fullscreen; `overlay`
stays over fullscreen windows. A window that should fill the screen *with*
the bar visible wants scoot's maximize (`Super+m`, `toggle-maximize`).
There is no `background` layer: that is the wallpaper's.

`--exclusive false` (or `exclusive = false`) reserves nothing: windows go
under the bar, and it ignores any other bar's zone. Use it for a floating
overlay-style bar. With the default `true` the zone is the bar's height
plus the margin on its edge (see [Margins](./configure.md#margins)).

Changing either on a running bar takes a `reload`.

To toggle the bar from a key, bind it in scoot's own config (the bar takes
no keyboard, so it has no hotkey of its own):

```toml title="config.toml"
[binds]
"super+shift+b" = "spawn scootbar msg toggle"
```

## Outputs

By default every output gets a bar, all alike. The top-level `outputs` key
(or `--outputs`) picks which, and `[output."NAME"]` tables change one
output's bar. `NAME` is the compositor's own name for the output (the
connector, `DP-1`, `eDP-1`, `HDMI-A-1`; `scoot msg outputs` on scoot,
`swaymsg -t get_outputs` on sway).

```toml title="bar.toml"
outputs = ["eDP-1", "DP-1"]     # before any [table]: TOML puts later keys in it
left = ["workspaces"]
right = ["clock"]

[output."DP-1"]                 # the external monitor: taller, at the bottom, no workspaces
height = 36
edge = "bottom"
left = []
right = ["clock"]
```

A 4K panel next to a 1080p one wants a different em. Give the denser
output its own size:

```toml title="bar.toml"
[output."DP-1"]                 # the 4K panel: larger text, same bar
font-size = 20                  # 1 to 256, as [bar] font-size; absent is the shared value
```

- **`outputs`** is `"all"` (the default) or a list of names: only those
  outputs get a bar, including ones plugged in later. Names are compared
  byte for byte. The flag is `--outputs all` or `--outputs DP-1,eDP-1`;
  when given, it replaces the file's list.
- **`[output."NAME"]`** takes `edge`, `layer`, `exclusive`, `height`,
  `margin`, `font-size` (the same values as `[bar]`) and
  `left`/`center`/`right`. A key not given keeps the shared value. Giving
  any of the three lists sets that output's whole layout: a list not given
  is empty. Colors, the font file, `padding`, `spacing`, `radius`,
  `opacity` and each module's options are shared by every bar. An output
  table wins over a flag for its output (`--height 40` sets every output
  that does not set its own).
- **Refused, naming the key:** `outputs = []` (hide the bar with `msg
  hide` instead), a name listed twice, an empty or over-long (128 bytes)
  name or one with a control character, more than 32 names or tables, an
  `[output."X"]` table for an output `outputs` leaves out (with `outputs =
  "all"` a table for an unplugged output is fine), an unknown key, a bad
  value, and a module placed twice **within one output**. `--outputs` is
  checked against the file's tables the same way.
- **Modules are shared.** Each module runs once and every output's bar
  shows it; there is no "primary" output. To put a module on one output
  only, name it in that output's table. The workspaces module shows each
  bar's own output's workspaces.
- **Scale.** Each bar is drawn at its own output's device pixels. An
  output with its own `font-size` measures, paints and hit-tests at that
  em, popups and tooltips included. `scootbar msg layout` prints each
  module's rectangle per output, to check.
- **`radius`** is shared and at most half the shared height; on an output
  whose own `height` is smaller the corners are cut back to fit.

> **Symptom:** the text is the right size on one monitor and too small (or
> too large) on the other. Give that output its own `font-size` (above)
> and `scootbar msg reload`. If the wrong output changed, the compositor's
> name for it is not the one in the table: compare with
> `scoot msg outputs` on scoot (`swaymsg -t get_outputs` on sway).

**A reload** re-places every output: one the list now leaves out loses its
bar, one it now includes gets one, and a bar whose geometry changed is
made again. Modules restart, except an `exec` whose table is unchanged —
unless the reload changed only style, in which case every module keeps
running and the bar only repaints. Style is `[colors]`; `[bar]` `radius`,
`popup-radius`, `opacity`, `shadow`, `fill`, `motion`,
`motion-duration-ms`, `motion-bounce`, `shape`, `chrome`, `font`,
`fallback-fonts`, `font-size`, `font-weight`; `padding`, `spacing`,
`separator` and per-module `margin`; and `tooltip-delay`. A module's own
colors (like `workspaces` `active-color`) and icons are not style. A
module left out as unavailable (no battery, no interface) is retried on
every full reload.

## Hiding the bar

`scootbar msg hide` removes the bar's surface on every output and releases
its space, so windows reclaim it. `show` makes it again; `toggle` flips
it. The reply says what is now the case: `{"type":"bar","visible":false}`.

- All three are idempotent, and a burst of them is one change to the final
  state, with no flicker.
- Hidden is runtime state: a `reload` keeps it, and a restarted daemon
  starts shown. An output plugged in while hidden gets its bar at `show`.
- The modules keep running while hidden; only drawing stops.
- A `top` bar under a fullscreen window needs nothing from scootbar: the
  compositor stops drawing the layer.

### Not built: auto-hide

There is no auto-hide. Bind `toggle` to a key instead (see [Layers and the
zone](#layers-and-the-zone)).

## Margins

The margin is the layer surface's own margin, so nothing on it catches
clicks, and the compositor keeps windows clear of the bar **and** the
margin on its edge: with `--height 20 --margin 8,4`, a top bar sits 8
pixels below the top edge, 4 in from each side, and windows start 28
pixels down. The margin on the edge opposite the bar's does nothing.

To line the bar up with scoot's tiling, set `margin = "gap"`: the margin
is scoot's `[layout] gap` on every side, so the bar sits one gap from the
screen's edges and windows sit one gap below it. The built-in default bar
does this, and so does the bar of the scoot desktop profile (the Nix
modules) until you set `margin` yourself, `0` included. Type: `"gap"`, or
numbers as above. Default in a `bar.toml` that sets no `margin`: `0`
(flush). Reload: `msg reload`, which also asks scoot for its gap again.

```toml title="bar.toml"
# ~/.config/scoot/bar.toml: a floating bar on the windows' grid
[bar]
margin = "gap"
```

Without an answer from scoot (another compositor) `"gap"` is 12, scoot's
default. An `[output."NAME"]` table takes `margin = "gap"` too. The
`--margin` flag takes numbers only, and replaces a file's `"gap"`.

> **Symptom:** the bar's edge drifts from the windows' after changing scoot's
> `gap`.
> The bar reads the gap when it starts or reloads: run `scootbar msg
> reload`. If it still drifts, `margin` is a number: set `margin = "gap"`.

## Spacing

Three lengths, all logical pixels, whole numbers from 0 to 1024:

| Key | Flag | What it spaces |
| --- | --- | --- |
| `[bar] padding` | `--padding` | inside each module: room either side of its content |
| `[bar] spacing` | `--spacing` | between neighboring modules in a section |
| `[clock] margin`, `[workspaces] margin`, and every module's `margin` | none | outside one module: that much more room on each side of it, on top of `spacing`. A module with nothing to show takes none. |

`[bar] separator` draws a line in the gap between neighboring modules of a
section: that many logical pixels wide, in the theme's `dim` color, over
the middle half of the bar's height. **`separator` may not exceed
`spacing`** (a larger value is refused, naming both); if a `--spacing`
flag later narrows the gap, the line is cut to fit. There is none between
two sections, beside a module with nothing to show, or at the bar's ends.
`0`, the default, draws none. In a section whose list has a `"|"` mark,
only the marked gaps draw (see [Layout](#layout)).

```toml title="bar.toml"
left = ["workspaces", "clock"]

[bar]
spacing = 12
separator = 1          # a hairline centered in each 12-pixel gap

[workspaces]
margin = 4             # 4 more either side: the gaps beside it are 20
```

Group related modules with no line inside the group and lines between
groups:

```toml title="bar.toml"
left = ["cpu", "load", "|", "memory", "|", "disk"]

[bar]
spacing = 12
separator = 1          # one hairline between load and memory, and one between memory and disk
```

A reload keeps the flags over the file: giving any of
`--left`/`--center`/`--right` replaces just that section's list (marks
included).

## Shape, opacity and depth

| Key | Values | Default | Effect |
| --- | --- | --- | --- |
| `[bar] radius` | 0 to half the height | 0 | rounds the bar's corners; half the height is a pill |
| `[bar] opacity` | 0 to 1 | 1 | the background's alpha; text stays opaque |
| `[bar] shadow` | `none`, `soft`, `deep`, `glow` | `none` | lifts the bar and its popups off the windows behind them |
| `[bar] fill` | `solid`, `gradient` | `solid` | `gradient` lays a vertical gradient, light at the top, over the background |
| `[bar] motion` | `none`, `ease-out`, `spring` | `none` | slides popups open away from the bar's edge |
| `[bar] motion-duration-ms` | 0 to 1000 | 250 | how long the slide takes |
| `[bar] motion-bounce` | 0 to 1 | 1.0 | how far a `spring` overshoots |

```toml title="bar.toml"
[bar]
height = 28
margin = "8,8"     # match scoot's [layout] gap: see Margins
radius = 10
opacity = 0.9
shadow = "soft"
fill = "gradient"
motion = "spring"
motion-duration-ms = 250
motion-bounce = 0.6
```

- **The shadow never moves a window**: windows start at height plus
  margin either way, and the shadow overlaps them. Clicks in the shadow or
  in a cut corner reach what is behind the bar (on compositors that honor
  input regions, as scoot does).
- **Translucency has a cost** only when something moves behind the bar (a
  floating window dragged under it, a bar with `exclusive = false`, an
  animated wallpaper): the compositor then blends the bar's strip on every
  frame. An opaque, shadowless bar lets it skip that.
- **Popups open with a slide** toward rest from the bar; `spring`
  overshoots briefly. There is no exit animation: a pick, a click outside
  or Escape closes at once. Tooltips have no shadow or motion.
  [`[accessibility] reduce-motion`](../scoot/configure.md#reduced-motion) in
  scoot's config opens popups in place, whatever `motion` says.
- **The radius is cut back to fit** when `--height` or the compositor
  gives the bar less than twice the file's `radius`.
- **Popups round separately**: that is `[bar] popup-radius`
  ([Popups](./modules.md#popups)), which follows `radius` when unset (8
  under a square bar).

### Effects over any look

`shadow`, `fill`, `motion`, `motion-duration-ms` and `motion-bounce` can
also be set in an `[effects]` table. It wins per key over the active look
and over the file's own `[bar]` keys, so one setting turns a shadow, a
gradient or an entrance on for every look. A key the file does not set
stays the look's, and a key the look does not set keeps the built-in
default (`none`, `solid`, `none`, 250, 1.0).

```toml title="bar.toml"
[effects]
shadow = "soft"
fill = "gradient"
motion = "spring"
motion-duration-ms = 250
motion-bounce = 0.6
```

| Table and key | Value | Same as the look's |
|---|---|---|
| `[effects]` `shadow` | `none`, `soft`, `deep` or `glow` | `bar.shadow` ([Shape, opacity and depth](#shape-opacity-and-depth)) |
| `[effects]` `fill` | `solid` or `gradient` | `bar.fill` ([Shape, opacity and depth](#shape-opacity-and-depth)) |
| `[effects]` `motion` | `none`, `ease-out` or `spring` | `bar.motion` ([Shape, opacity and depth](#shape-opacity-and-depth)) |
| `[effects]` `motion-duration-ms` | whole number, 0 to 1000 | `bar.motion-duration-ms` ([Shape, opacity and depth](#shape-opacity-and-depth)) |
| `[effects]` `motion-bounce` | number, 0 to 1 | `bar.motion-bounce` ([Shape, opacity and depth](#shape-opacity-and-depth)) |

Precedence, highest first, per key: the file's `[effects]` table, the
file's `[bar]` keys, the look layer, the built-in defaults. A bad or
unknown `[effects]` key refuses the file, naming the dotted key; a bad
value in the look layer is reported and ignored.

## Islands and module chrome

Two `[bar]` keys change the bar's outline and what each module sits on.
Both are file-only (no flag), a look may set them, and a reload applies
them as style.

To try shapes, chrome and module placement before writing the file, use
the **Bar** tab of the [design lab](https://www.scoot.sh/lab/): it
generates bar designs from a seed, draws the one you pick on its desktop,
and exports it as `bar.toml`.

### `shape`: one bar, a capsule per section, or one capsule

| | |
| --- | --- |
| Type | `"span"`, `"islands"` or `"island"` |
| Default | `"span"` |
| Reload | `scootbar msg reload` (style only: repaints, modules keep running) |

- **`span`**: one fill across the output.
- **`islands`** draws each section that shows something (`left`,
  `center`, `right`) as its own capsule with the bar's fill, `radius`,
  `opacity`, `shadow` and `fill`. The left capsule starts at the bar's
  left end, the right one ends at its right end, and the center one is
  centered. Between the capsules the bar is transparent.
- **`island`** draws one capsule as wide as its content, centered on the
  bar. The sections run left, center, right inside it, 12 px apart.

```toml title="bar.toml"
# Three floating capsules on the windows' grid
[bar]
margin = "gap"
radius = 14
opacity = 0.86
shape = "islands"
```

```toml title="bar.toml"
# Everything in one centered capsule
[bar]
margin = "gap"
radius = 14
shape = "island"
```

- **Clicks between capsules reach what is below the bar.**
- **The bar keeps its place.** Every shape keeps the margins and the
  reserved space, so windows do not move when the shape changes.
- **With a look's `[state]` ladder**, each capsule also carries the
  ladder's hairline along its outline and the lit row along its top, as
  popups do.

> **Symptom:** a module sits outside its capsule's color, or the capsules
> touch. The bar is too narrow for its content: the sections are cut as on
> a `span` bar, and touching capsules mean there was no room between them.
> Shorten a module (`max-width`) or drop one.

### `chrome`: what each module sits on

| | |
| --- | --- |
| Type | `"none"`, `"chips"` or `"separators"` |
| Default | `"none"` |
| Reload | `scootbar msg reload` (style only) |

- **`none`** draws nothing around modules.
- **`chips`** puts each module on its own capsule: the state ladder's hover
  step (the foreground at 8 %, or the look's `[state]` hover) over the
  bar's fill, the selected step under the pointer on a clickable module.
  A chip is 4 px in from the bar's top and bottom and its corners are the
  bar's radius less that inset. Chips stay at least 4 px apart: a smaller
  `spacing` is widened to 4.
- **`separators`** draws the [separator](#spacing) line in the ladder's
  hairline (the foreground at 10 %, or the look's `[state]` hairline)
  instead of `dim`. It is 1 px wide unless `separator` asks for more, and
  `spacing` is widened to the line's width when it is smaller. `"|"` marks
  still choose which gaps get a line. Under `shape = "island"` a line also
  goes between the sections.

```toml title="bar.toml"
# Chips on a floating bar
[bar]
radius = 14
spacing = 6
chrome = "chips"
```

```toml title="bar.toml"
# A hairline between the workspaces and the title only
left = ["workspaces", "minimap", "|", "window-title"]

[bar]
chrome = "separators"
```

> **Symptom:** modules moved apart after setting `chrome`. That is the
> widened `spacing` (4 px for chips, the line's width for separators); set
> `spacing` to at least that to keep the layout you had.

## Icons

The keys are in [the Icons section](./modules.md#icons) of the modules
page. An icon is one of three things, chosen by which key a module's
section sets (at most one):

| Key | What | Built |
| --- | --- | --- |
| `icon = "\U000f0e65"` | One glyph from the font chain (a symbol font as a fallback) | always |
| `icon-path = "M12 2 ..."` | SVG path data, filled by the bar and tinted from the theme | always |
| `icon-image = "/abs/icon.png"` | A PNG, in its own colors | always |

### Path icons

`icon-path` takes the `d` attribute of an SVG `<path>`, with implicit
repeats and shorthand numbers, up to 16 KiB, 1024 commands and 4096
segments. A path that does not start with `M`, draws nothing, or holds a
number that is not finite or past 1,000,000 is refused, naming the key and
the byte (`clock.icon-path: not usable SVG path data: at byte 7: expected a
number`). `icon-viewbox` fits its plane into the icon's square, scaled
uniformly and centered (SVG's `xMidYMid meet`). The fill rule is
`nonzero`. A path icon is drawn at the text's em in device pixels.

### Image icons

`icon-image` takes an absolute path to a PNG.

The file is read when the config is read (start-up and every reload), so
a large file stalls the bar for as long as it takes to decode; keep it
small. It must be a regular file of at most 8 MiB and 1024 x 1024 pixels.
Gamma, sRGB and ICC profiles are ignored; interlaced and animated PNGs
show their default image. The image is fitted into the em-sized square
keeping its aspect ratio, in its own colors. The bar reads **no SVG
files**: convert a full-color SVG to PNG ahead of time (the Nix module can
do this in a derivation).
