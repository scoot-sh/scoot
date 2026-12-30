---
title: scootbg wallpaper overview
description: "The lightest wallpaper daemon for Wayland — color or image on each output, one command to change it."
url: /scootbg/
sidebar_label: "Overview"
order: 1
section_title: "scootbg"
section_order: 7
section_hint: "Wallpaper"
---

A wallpaper daemon for Wayland, in place of `swaybg`, `hyprpaper`,
`wpaperd` and friends. It shows a color or an image on each output, and
one command changes it. scoot sets it up from its own config, but it runs
on any compositor with `wlr-layer-shell-v1`. Once on screen a wallpaper
costs no CPU.

```sh
scootbg set '#1e1e2e'                  # every output, including ones plugged in later
scootbg set ~/Pictures/hills.jpg      # an image, covering every output
scootbg set ~/Pictures/hills.jpg --output DP-2 --mode fit
scootbg clear                          # back to the compositor's own background
scootbg query                          # each output and what it shows, one JSON line
```

## The `[wallpaper]` section

In scoot, a `[wallpaper]` section runs all of this for you: scoot
starts scootbg itself and re-applies the section on every reload. Leave
`scootbg daemon` out of `[autostart]` when you use this section (a second
start flashes the wrong profile's wallpaper for a moment).

```toml title="config.toml"
[wallpaper]
image = "~/Pictures/hills.jpg"   # or: color = "#1e1e2e"
mode = "fill"                    # fill | fit | stretch | center | tile

[wallpaper.output."DP-2"]        # optional, one table per output
color = "#101014"

[wallpaper.workspace."2"]        # optional, while workspace 2 is active
image = "~/Pictures/focus.jpg"

[wallpaper.output."DP-1".workspace."2"]  # optional, workspace 2 on one output
color = "#101014"
```

| Field | Type | Reload | Meaning |
|---|---|---|---|
| `image` | string (path or URL) | live (re-applied) | A PNG, JPEG, GIF or WebP image. A path: `~` expands against `HOME`, a relative path resolves against the config file's directory. A URL (`http://`/`https://`): downloaded once and cached — see [Wallpaper from a link](./from-url.md). |
| `color` | string (`"#rrggbb"`) | live (re-applied) | A solid color. `image` or `color`, never both; neither is nothing (the compositor's own `background_color`). |
| `mode` | string | live | With an `image` only: `fill` (cover and crop), `fit` (letterbox with the fill color), `stretch`, `center`, `tile`. |
| `fill` | string (`"#rrggbb"`) | live | With an `image` only: the color around a `fit` or `center` image. |
| `filter` | string | live | With an `image` only: `lanczos3`, `catmull-rom`, `bilinear` or `nearest`. |
| `sha256` | string (64 hex digits) | live (re-downloads) | With a URL `image` only: the download's expected SHA-256. Anything else fails instead of showing. Refused beside a path. |
| `transition` | string | live (re-applied) | How the next change arrives: `none` (at once), `fade`, `wipe`, `grow`, `bloom`, `curtain`, `dawn` or `dusk`. See [Transitions](./transitions.md). |
| `duration-ms` | string (digits) | live (re-applied) | With a `transition` only: milliseconds, `0`–`60000` (default `500`). |
| `easing` | string | live (re-applied) | With a `transition` only: `linear`, `ease-in`, `ease-out` (default), `ease-in-out` or `smooth`. |
| `angle` | string (number) | live (re-applied) | A wipe's or curtain's direction in degrees: `0` from the left, `90` from the top, `180` from the right, `270` from the bottom (default `0` for a wipe, `90` for a curtain). |
| `position` | string (`X,Y`) | live (re-applied) | Where a grow or bloom starts, as fractions (`0.5,0.5`, the center, by default; a bloom without one opens from the picture's brightest region). |
| `feather` | string (digits) | live (re-applied) | A wipe's or grow's soft edge in pixels, `0`–`8192` (default 3 % of the output's shorter side; `0` is a hard edge). |
| `glow` | string (`"#rrggbb"`) | live (re-applied) | A color lit in the soft front of a bloom, curtain, dawn, dusk, or feathered wipe or grow (default none). |
| `output."NAME"` | table | live | The same keys for one output, by connector name (as `scootbg query` lists them). Each output table stands alone: an output's `image` does not take the top level's `mode`. An empty table is nothing on that output. |
| `workspace."NAME"` | table | live | The same keys while workspace `NAME` is active, on every output (the name is what the compositor announces: `"1"`, `"2"`, ... on scoot). Each workspace table stands alone: it takes no other table's `mode` or `transition`. An empty table takes that mapping back off. Absent tables leave live mappings alone. |
| `output."NAME".workspace."WS"` | table | live | The same keys while workspace `WS` is active on output `NAME` alone. Within one section, where both it and `workspace."WS"` name one output, this table wins for that output (it applies after the global one). Against `set --workspace` the newest change wins. |
| `variant."NAME"` | table | live | Another image that stands in for the top-level `image` at a time of day or in a scheme: `image` (a file, resolved like `image`), and `time` (`dawn`, `day`, `dusk` or `night`), `scheme` (`dark` or `light`), or both. Needs a file `image` at the top level. See [Variants by time of day](#variants-by-time-of-day). |
| `aspects` | string | live | The shapes the image comes in, `"W:H,W:H,..."`: the first is the image's own, each other a file beside it named for its shape. Needs a file `image` at the top level. See [A file per output shape](#a-file-per-output-shape). |
| `scheme` | string | live | `dark` or `light`: the scheme a `scheme` variant is matched against. A look sets it from its polarity. |
| `times` | table | live | When each time of day starts, `"HH:MM"` local time: `dawn` (default `06:00`), `day` (`08:00`), `dusk` (`18:00`), `night` (`20:00`), in that order through the day. |
| `command` | string | live | The `scootbg` to run. Default `"scootbg"` on `PATH`; the Nix modules set it to the installed package's store path. |

Limits: at most 256 outputs, 64 workspace mappings in a section, and
63 KiB of JSON per section; transition keys (`duration-ms`, `easing`,
`angle`, `position`, `feather`, `glow`) without a `transition` are
refused.

**Whichever you changed last wins.** Edit `[wallpaper]` (and start or
reload scoot): the config's wallpaper shows, workspace mappings included.
Run `scootbg set` (or `scootbg set --workspace 2`) after that: your pick
shows, and keeps showing across restarts and unrelated reloads, until you
next change `[wallpaper]` itself. A workspace table you remove from the
section leaves its live mapping alone (write it empty to take it off, as
`clear --workspace` does); a mapping a `set --workspace` changed since
keeps showing until the section itself changes.

## Variants by time of day

A section can name variants of its image: a night picture, a light one.
Afterglow ships one; your own section can too.

```toml title="config.toml"
[wallpaper]
image = "~/Pictures/hills.jpg"
transition = "fade"

[wallpaper.variant.night]
image = "~/Pictures/hills-night.jpg"
time = "night"

[wallpaper.times]                # optional; these are the defaults
dawn = "06:00"
day = "08:00"
dusk = "18:00"
night = "20:00"
```

- **Which one shows.** A variant shows while every condition it names
  holds; with several, the one naming more wins (a time outweighs a
  scheme, a time and a scheme outweigh a time). Otherwise the top-level
  `image` shows.
- **The switch comes on its own** at the next time of day, through the
  section's `transition`, local time (`TZ`, else `/etc/localtime`), and
  safe across daylight-saving changes. scootbg wakes once per time of day
  and not otherwise, so a new time zone counts from the next one on, or
  from the next reload of scoot's config.
- **A `scootbg set` since wins.** The switch happens only while the
  section's own image is what was last chosen for every output. A `set`
  of exactly the section's own image or one of its variant files counts
  as the section's: the switch still follows the clock from it.
- **A time that is not `HH:MM`** (`night = "8pm"`), or times out of
  order, is left out with a config problem in scoot's log and reload
  reply; the wallpaper shows with the default in its place.
- **A variant file that is missing** shows the top-level `image` instead,
  with a warning in scootbg's log. A look that names one fails
  `scoot look validate` and `scoot-look validate`, and `scoot look
  install` refuses it. `scoot look apply` still applies a look already
  in your catalog, with this fallback.
- **Under a look,** `[wallpaper.times]` alone in your config keeps the
  look's wallpaper and its variants, with your times. Any other
  `[wallpaper]` key makes the whole section yours, as before. A key that
  is misspelled or of the wrong type does not: it is refused by name in
  scoot's log and reload reply, and the look's wallpaper keeps showing.

Two variants naming the same conditions, a variant naming none, more than
eight, and a variant beside a `color` or a URL `image` are refused.

## A file per output shape

One picture made for 16:9 is cropped on an ultrawide or a portrait
output. `aspects` names more files, one per shape, and each output shows
the one nearest its own shape. Afterglow ships four; your own section can
too.

```toml title="config.toml"
[wallpaper]
image = "~/Pictures/hills.jpg"   # 16:9, the first shape listed
aspects = "16:9,21:9,9:16"       # hills.21x9.jpg, hills.9x16.jpg beside it

[wallpaper.variant.night]
image = "~/Pictures/hills-night.jpg"   # hills-night.21x9.jpg, ... beside it
time = "night"
```

- **The files.** Each shape after the first is a file beside the image,
  its shape before the extension: `hills.21x9.jpg` for `21:9`. A variant's
  image takes the same shapes beside it (`hills-night.21x9.jpg`).
- **Which one shows.** The shape whose ratio is nearest the output's
  pixels (1920x1080 takes 16:9, 2560x1080 and 3440x1440 take 21:9,
  1080x1920 takes 9:16), the first listed on a tie. Each is then drawn by
  `mode` as the image would be. A mode change or a new output picks
  again.
- **A missing or broken file** shows the image itself on that output,
  with a warning in scootbg's log. It is never an error here, but a look
  missing one of its shape files fails `scoot look validate` and
  `scoot-look validate`, and `scoot look install` refuses it. `scoot look
  apply` still applies a look already in your catalog, with this
  fallback.
- **They go with the image's path.** While the section is applied, an
  `output` or `workspace` table, or a `scootbg set`, that names the image
  or a variant's image shows its shape files too. Those tables cannot set
  `aspects` of their own. `scootbg query` and saved state still name the
  image.

Each shape is `W:H` with sides 1 to 100. Two to eight shapes, no two of
one ratio (`16:9` and `32:18` are one), beside a file `image` only:
anything else is refused.

## One wallpaper per workspace

`scootbg set ... --workspace 2` shows a wallpaper while workspace 2 is
active, `scootbg clear --workspace 2` takes it off, and switching
workspaces switches the wallpaper at once — see [A wallpaper per
workspace](./workspaces.md).

**When it fails, the session carries on** with scoot's
`background_color`, which also shows until scootbg's first frame: scootbg
not installed (a warning naming the command; the next reload tries
again), a failed run (exit status in the log), or a section with a
problem (unknown key, wrong type — the rest of the file still applies).

## A picture for your lock screen

The compositor publishes no screen capture, so a locker cannot grab
scoot's screen. Instead scootbg keeps a small blurred copy of what each
output shows, following every change (`set`, `clear`, a slideshow step, a
workspace mapping, a look applied).

It lives in `$XDG_RUNTIME_DIR/scootbg-NAME.lockscreen/` (`NAME` as for the
socket), a `0700` directory:

```text
index
output-3.png
output-4.png
```

`index` has one line per output with a picture: the output's name, a tab,
the picture's full path.

```text
DP-1	/run/user/1000/scootbg-wayland-1.lockscreen/output-3.png
HDMI-A-1	/run/user/1000/scootbg-wayland-1.lockscreen/output-4.png
```

- **One picture per output**, the wallpaper as that output shows it,
  scaled down to at most 320 pixels on its long side and blurred. `clear`
  removes the picture, so the locker's own background shows. A color
  wallpaper gets a flat picture of that color.
- **Written whole**: each file and the index are replaced atomically, so a
  locker reads the old picture or the new.
- **Names**: file names are numbers. An output whose name contains `:` or
  a control character has no line.
- **Lifetime**: starting the daemon empties the directory, and a clean
  exit removes it. If it cannot be made, scootbg says so once and carries
  on.

The desktop profile's locker reads the index at lock time and passes one
`-i OUTPUT:FILE` to swaylock per line ([Idle and
lock](/desktop/idle-lock/)). To do the same by hand (this assumes a
display name of letters, digits and `.`, `_`, `-`; any other byte is an
`_` in the directory's name):

```sh
args=()
display="${WAYLAND_DISPLAY:-wayland-0}"
index="$XDG_RUNTIME_DIR/scootbg-${display##*/}.lockscreen/index"
if [ -r "$index" ]; then
    while IFS=$'\t' read -r name file; do
        args+=(-i "$name:$file")
    done <"$index"
fi
exec swaylock -f "${args[@]}"
```

## A backdrop for frosted surfaces

scootbg also keeps an unblurred copy of what each output shows, which the
shell apps frost their floating surfaces with (the notification cards and
center: [Frosted backdrop](../scootnotify/configure.md#frosted-backdrop)).
Nothing to set.

It lives in `$XDG_RUNTIME_DIR/scootbg-NAME.backdrop/`, with the lock
directory's rules (an `index` of `NAME<TAB>FILE` lines, numbered files,
each replaced atomically):

```text
index
output-3.bgra
```

- **Small**: the wallpaper as the output shows it, scaled down to at most
  480 pixels on its long side. Each app blurs it itself.
- **The format**: a 24-byte header of little-endian 32-bit numbers
  (`SCBD`, format version 1, the output's logical width and height, the
  picture's width and height), then the pixels, 4 bytes each (blue,
  green, red, 255), row by row. A color wallpaper is one pixel of that
  color.
- It follows the chosen wallpaper, never a transition's frames.

## The daemon and its socket

One daemon per display: its socket is
`$XDG_RUNTIME_DIR/scootbg-NAME.sock`, `NAME` being the last component of
`$WAYLAND_DISPLAY` (`wayland-0` when it is unset or empty). A second
`scootbg daemon` refuses while one runs, and a socket left by a dead one
is replaced (a crash at start-up can leave an empty `.scootbg-*`
directory beside it, safe to delete). The daemon exits 0 on `kill`,
SIGTERM, SIGINT or SIGHUP, and 1 when the compositor goes away. Every
command exits 2 on a usage error.
