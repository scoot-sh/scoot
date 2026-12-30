---
title: scootbg CLI reference
description: "Every scootbg command, when it returns, apply-config, query, and exit statuses."
url: /scootbg/cli/
sidebar_label: "CLI reference"
order: 8
---

Every `scootbg` command, what it waits for, and how it fails. What
scootbg is for is in [Overview](./index.md); in scoot, a `[wallpaper]`
section runs it for you ([The `[wallpaper]`
section](./index.md#the-wallpaper-section)).

## Commands

```sh
scootbg daemon                        # connect to $WAYLAND_DISPLAY and serve the control socket
scootbg daemon --profile sway         # restore and save the `sway` profile's state instead
scootbg daemon --no-restore           # start with nothing shown (the state is kept)
scootbg set '#1e1e2e'                 # every output, including ones plugged in later
scootbg set '#101014' --output DP-2   # one output, by connector name (as `query` lists them)
scootbg set ~/Pictures/hills.jpg      # an image, covering every output (--mode fill)
scootbg set https://example.com/hills.jpg  # a link: downloaded once, cached, then shown
scootbg set https://example.com/hills.jpg --sha256 9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08
                                      # ...pinned: anything else fails instead of showing
scootbg set ./#draft.png              # a file whose name starts with '#'
scootbg set city.png --output DP-2 --mode fit --fill '#101014'
scootbg set tile.png --mode tile --filter nearest
scootbg set ~/wallpapers --every 30m --shuffle
                                       # a slideshow: its files in turn, one every 30 minutes
scootbg set '#101014' --transition fade --duration-ms 800
scootbg set city.png --transition wipe --angle 90
scootbg set grid.png --transition grow --position 0,0 --output DP-1
scootbg set dune.jpg --transition bloom --duration-ms 1100 --glow '#fd8c60'
scootbg set ~/Pictures/focus.jpg --workspace 2  # one workspace, while it is active
scootbg clear                         # back to the compositor's own background
scootbg clear --output DP-2           # ... on one output
scootbg clear --workspace 2           # ... one workspace mapping off
scootbg query                         # each output, its surface and what it shows, one JSON line
scootbg version                       # the running daemon's version and protocol
scootbg kill                          # stop it; returns once a new daemon can start
scootbg apply-config --profile scoot '{"color":"#1e1e2e"}'
                                      # what scoot runs with its [wallpaper] section
scootbg check-image ~/Pictures/hills.jpg
                                      # validate a file without showing it (exit 0/1)
scootbg sample-image ~/Pictures/hills.jpg > hills.ppm
                                      # its pixels, at most 256 px a side, as a pixel map
scootbg --help                        # and `scootbg COMMAND --help`
scootbg --help --json                 # the same content as JSON (see below)
```

`scootbg help COMMAND` prints each command's page, and `scootbg --help
--json` emits commands, `set`'s modes and filters, exit codes and
environment — see [Generated CLI pages](../reference/cli.md).
`scootbg version` prints the running daemon's version and protocol as one
JSON line (`{"type":"version","protocol":1,"version":"X.Y.Z"}`).



## When a command returns, and its exit status

**`set` and `clear` return once the change is on screen** on every
targeted output, so a screenshot taken straight after shows it. With
`--transition`, that is once the animation has finished. `set
--workspace` returns once the mapping is preloaded. They print nothing on
success.

- **The newest request wins.** A `set` or `clear` sent while an earlier
  one is still decoding or animating takes over from what shows then; the
  earlier `set` returns 0 once the newer one is on screen.
- **An image that cannot be shown** (no such file, not a regular file,
  not a PNG/JPEG/GIF/WebP, too large, truncated or corrupt — or, for a
  link, a failed download: see [a wallpaper from a
  link](./from-url.md#a-wallpaper-from-a-link)) is an error saying why,
  and every output keeps what it showed.
- **An animated GIF, APNG or animated WebP shows its first frame**, up to
  64 frames and 64 MiB of frames; past that the `set` is refused. Pass
  `--no-animate` to show the first frame as a still instead. That still is
  not saved: after a restart the caps are checked again, and an over-cap
  animation is refused then.
- **An output still being set up, or one scootbg gave up on** (`gave-up`
  in `query`), does not hold up the reply; it is drawn when it is ready,
  or not at all.
- **A scaled draw the daemon has no memory for** fails (exit 1, see
  [Troubleshooting](./troubleshooting.md#symptoms)); the outputs keep what
  they showed and the next `set` retries.

| Status | When |
| --- | --- |
| 0 | done |
| 1 | no daemon running, unknown output, an image that cannot be shown, or drawing failed (`scootbg query`'s `draw_error` says why) |
| 2 | usage error: a malformed color, an unknown `--mode`/`--filter`, a transition flag without `--transition` or a bad transition value ([Transitions](./transitions.md)), a transition flag on `clear`, a directory without `--every`, an `--every` without a directory, `--no-animate` with `--every`, or a slideshow with `--workspace` |

## Slideshows

**`scootbg set DIR --every DURATION [--shuffle]`** cycles a directory's
regular files, one every `DURATION`. `DURATION` is a number and `s`, `m`,
`h` or `d`, such as `30m`: whole minutes, from `1m` to `7d`. The files go
sorted by name, or shuffled once with `--shuffle`; `--mode`, `--fill`,
`--filter` and `--transition` apply to every file.

- The directory is listed once, when set: a file added later shows after
  the next `set` of the directory. At most 10,000 files.
- The first file shows before `set` returns. A file that is not an image
  fails its turn (`draw_failed` in `query`), and the next follows on
  schedule. An animated file shows its first frame, under the same caps
  as one `set`.
- One slideshow runs at a time. A new `set`, a `clear`, or a changed
  `apply-config` stops it. Restarting the daemon shows the last image
  without resuming the slideshow. If the directory goes away, the
  slideshow stops at the next step.
- `--no-animate` with `--every`, and a slideshow with `--workspace`, are
  usage errors.

> **Symptom:** *`set` says the directory needs `--every`.*
> A bare directory is only ever a slideshow: give it a pace, e.g.
> `scootbg set ~/wallpapers --every 30m`.
>
> **Symptom:** *`set` says the directory holds no files.*
> It is empty (exit 1), and nothing changed. `ls -la DIR`: hidden files
> count, subdirectories do not.
>
> **Symptom:** *one step shows nothing / `draw_failed` until the next step.*
> That file is not an image scootbg reads (told apart by content, not
> name). `scootbg query` (`draw_error`) says why; `scootbg set FILE` on
> the file itself shows the error directly.
>
> **Symptom:** *`set` says the directory holds more than 10,000 files.*
> That is the listing cap (exit 1). Split the directory or point the
> slideshow at a smaller one.
>
> **Symptom:** *`set` says it cannot read an entry in the directory.*
> The reply (exit 1) names the entry and why (a dangling symlink, a
> permission), and nothing changes. `find DIR -xtype l` finds dangling
> links.
>
> **Symptom:** *the slideshow stopped after the directory moved.*
> That is intended: the daemon says so on stderr and `query` drops
> `rotation`. Re-`set` the new path.

## `apply-config`

**`scootbg apply-config [--profile NAME] JSON`** is how a config, rather
than a person, sets the wallpaper: scoot runs it at start-up and on every
reload with its `[wallpaper]` section as JSON (`{}` once the section is
gone). The JSON takes the section's keys ([The `[wallpaper]`
section](./index.md#the-wallpaper-section)), with `image` an absolute
path or an `http(s)` URL. Anything else (an unknown key, a key given
twice, `null`, a relative path, a bad value, over 256 outputs or 63 KiB)
is refused with exit 2, so a typo is never silently ignored.

- **Whichever you changed last wins.** The section is applied only if it
  changed since the last `apply-config` for that profile, so a `scootbg
  set` made afterwards keeps showing across restarts and reloads until
  the section itself changes.
- **It starts the daemon when none runs**, detached, starting from the
  section, so the saved state never flashes first. Send its stderr to a
  file or a log, not a pipe read to its end.
- **A running daemon adopts the profile** it is sent, so an
  `[autostart]` `scootbg daemon` ends up on scoot's profile too. `scootbg
  query` reports the profile in use.
- A daemon of another version is a warning; one of another protocol is
  an error.
- It returns once every output shows it, as `set` does. Exit status: 0
  applied or unchanged; 1 no daemon could be started or reached, no
  reply, an image in the section that is not a file (the rest is
  applied), drawing failed, or the state file could not be written; 2 a
  usage error.

## `check-image`

**`scootbg check-image PATH`** validates one image file without showing
it: what `scoot look apply` runs over a look's wallpaper before a swap.
It checks the byte cap (32 MiB), the pixel cap, then decodes the whole
file. It prints `ok: <format> <WxH>, <bytes> bytes` and exits 0. A
symlink, a directory, a FIFO, a device, a missing file, an unknown format
and a corrupt or oversize image refuse with exit 1, naming the reason.
It holds only some rows of the picture at a time, so the largest wallpaper
checks in a few tens of megabytes. An interlaced PNG, a progressive JPEG
and a WebP may take more; if that cannot be had, the refusal says how much
it was (`out of memory: cannot allocate ... bytes`).

## `sample-image`

**`scootbg sample-image PATH [--max N]`** prints an image's pixels at a
bounded size: what `scoot look new --from-image` reads to build a look
from a wallpaper. The file is checked as `check-image` checks it, then
scaled down in its displayed orientation to at most 256 pixels on its
long edge, or `N` with `--max N` (1 to 1024). Transparency is flattened
over black. The output on stdout is a binary pixel map (`P6`). Whatever
`check-image` refuses exits 1.

```sh
scootbg sample-image ~/Pictures/hills.jpg > hills.ppm
scootbg sample-image ~/Pictures/hills.jpg --max 512 > hills-512.ppm
```

## `query`

Each output gets one surface on the `background` layer (namespace
`wallpaper`), covering the whole output and taking no input. `scootbg
query` answers, on one line (wrapped here):

```text
{"type":"outputs","outputs":[{"name":"DP-1","description":"...",
 "mode":{"width":3840,"height":2160},"scale":2,"transform":"normal",
 "logical":{"width":2560,"height":1440},
 "surface":{"state":"configured","size":{"width":2560,"height":1440},
            "scale":1.5,"pixels":{"width":3840,"height":2160}},
 "draw_failed":false,"draw_error":null,"shows":{"color":"#1e1e2e"},
 "workspace":"1","transition":null}],
 "workspaces":[{"output":null,"workspace":"2","shows":{"color":"#101014"}}],
 "saving":true,"profile":"default"}
```

Every key is always present, `null` when not known yet. New keys may be
added; none changes meaning within protocol 1.

| Key | Meaning |
| --- | --- |
| `mode` | the output's mode, in device pixels |
| `scale`, `transform` | the output's integer scale (a fractional one rounded up) and its transform |
| `logical` | the output's size in logical pixels |
| `surface.state` | `waiting`, `pending`, `configured` (with `size`), `closed` (scootbg makes it again, once) or `gave-up` (closed twice: scootbg stops trying on that output until it is plugged in again) |
| `surface.scale`, `surface.pixels` | the scale and device-pixel size an image is drawn at |
| `shows` | what is on screen: `{"color":"#rrggbb"}`, `{"image":"/abs/path","mode":"fill","fill":"#rrggbb","filter":"lanczos3"}` with `"url"` beside `image` for a download, or `null` |
| `draw_failed`, `draw_error` | `true` and why, when the last draw failed (tells that `null` apart from a `clear`); the next request retries. The wording may change. |
| `transition` | the animation running now (`"fade"`, `"bloom"`, ...), else `null` |
| `workspace` | the workspace active on the output, or `null` |
| `workspaces` | the live per-workspace mappings: `output` (`null` for every output), `workspace`, and `shows` ([A wallpaper per workspace](./workspaces.md)) |
| `saving` | `false` while changes are not saved for the next start ([Restore](./restore.md#restore)) |
| `profile` | the profile whose state is restored and saved |
| `rotation` | while a slideshow runs: `{"directory":"/home/me/wallpapers","every_secs":1800,"shuffle":false,"files":12}` |

The control protocol itself (one JSON object per line, for scripts that
skip the CLI) is in
[`request.blood`](https://github.com/scoot-sh/scoot/blob/main/blood/scootbg/request.blood).
