---
title: Backends and rendering
description: "Headless, nested and TTY backends; the pixman and GLES tiers; which DRM device runs; VT switching."
url: /scoot/backends/
sidebar_label: "Backends and rendering"
order: 9
---

The backend flag chooses how scoot *presents* what it drew; the renderer
flag chooses what *draws* it. Any renderer runs on any backend. (Which
*package* to install is on the [install
page](../start/install.md#which-build-do-i-need).)

## The three backends

| Backend | Presents via | Outputs | Scale |
|---|---|---|---|
| `--headless` | nowhere; `scoot msg screenshot` reads the framebuffer | N virtual outputs (`--outputs`, 1–8) | from the config |
| `--nested` | a window in the host compositor | one window; follows the host's size live | the host owns it (a set scale is ignored with a warning) |
| `--tty` | real DRM/KMS hardware on a console | every connected monitor, by connector name | from the config, per output |

Under `--nested` the desktop resizes with the host window; a size that
cannot be allocated is logged and the host letterboxes the difference.
Under `--tty` monitors plug and unplug live (below).

Under `--headless`, a changing screen is redrawn on an exact 60 Hz grid,
and a screen capture is stamped with the grid time of the frame it shows.
A frame that takes longer than 1/60 s skips the frames it ran over; scoot
never renders back to back to catch up. A still screen is not redrawn at
all. `--nested` follows the host's pacing and `--tty` the display's.

### Recording a headless session

`scoot record` records one output of the running session as a 60 fps
stream of PPM images on stdout, for ffmpeg to encode:

```sh
scoot record | ffmpeg -f image2pipe -c:v ppm -framerate 60 -i - clip.mp4
scoot record --output headless-2 > clip.ppm   # another output
```

It runs inside the session (it reads `WAYLAND_DISPLAY`) and uses the
standard [screen-capture protocol](./protocols.md#screen-capture-ext-image-copy-capture-v1).
The video plays at the speed things happened. A still screen repeats its
last frame, and so does a frame the machine could not capture in time.
The pointer is not drawn. Stop it with Ctrl-C (SIGINT) or SIGTERM, or by
closing the pipe; it exits 0 and prints one line on stderr:

```text
scoot record: wrote 612 frames of 1920x1080 at 60 fps: 401 fresh, 211 repeated, 0 hitches
```

The line counts the whole frames that reached the reader. A stop lets the
frame being written finish, so the recording ends on a whole frame, but
waits at most a second for a reader that has stopped reading. If the
reader still has not taken that frame by then, the stream ends partway
through it, and the cut frame is not counted. If the output changes size,
the compositor stops accepting the recording's pixel format, or the
compositor exits, recording stops: it prints the same line, then the
reason, and exits 1.

A *hitch* is a frame that came one to three frames late on a moving
screen: a visible stutter. Hitches mean the machine was too busy to keep
up, so record again with less running. Under `--tty` and `--nested`,
frames are stamped when they are copied, so a recording there is
smooth only as far as the display's pacing allows.

If a nested session loses its host (the host exits or restarts), scoot
logs `lost the connection to the host compositor` and exits 1. A host
that accepts the connection but does not answer within 10 seconds per
startup step (up to 20 with a GPU renderer) makes scoot log `could not
reach the host compositor during startup` and exit 1. Either way a
supervisor (s6, systemd) can restart it once the host is back.

> **Symptom:** `scoot msg` says `Connection refused` right after the host
> went away, or a nested scoot exits 1 seconds after starting with no
> `scoot is up`. Check its log for one of the two lines above, restart the
> host, then the session. A stale `scoot.sock` is replaced on the next
> start.

### Gestures in a nested session

A nested scoot takes the host's touchpad gestures when the host offers
`zwp_pointer_gestures_v1`, and handles them as `--tty` handles the
touchpad's:

- **Swipes** always: a swipe with `swipe_fingers` fingers moves the nested
  strip; any other goes to the window under the pointer when
  `client_gestures` is on.
- **Pinch and hold** only with `client_gestures = true`. Hold needs a host
  at protocol version 3.
- **Units are the host's**, so `[gestures] sensitivity` may need its own
  value nested.
- A gesture still open when the pointer leaves the nested window ends
  cancelled.

> **Symptom:** a three-finger swipe does nothing in a nested session. The
> host may not offer `zwp_pointer_gestures_v1` (`WAYLAND_DEBUG=1` shows
> whether it is in the registry), or may keep three-finger swipes for itself,
> as many desktops do for workspace switching. Use a different
> `swipe_fingers`, or [scroll binds](./keybindings.md#scroll-binds).

## Private look state

A `--headless` session copies your look choice into
`$XDG_RUNTIME_DIR/scoot-look-<display>/` at startup and swaps there, so an
agent's test session never changes your real desktop. `--tty` and
`--nested` sessions use your look state directly, so their swaps survive a
restart. `--private-look` gives any backend a private copy (a nested
preview that must not touch the running desktop).

Only a private session sets `SCOOT_LOOK_STATE`, for its direct children;
systemd user units always act on your real state. The private dir is
owner-only, re-seeded at every startup and removed on a clean exit.

## Which renderer draws the frames

`--renderer cpu|gpu|auto` (config: `[renderer] backend`, env:
`SCOOT_RENDERER`) picks what composites each frame: `cpu` is pixman, `gpu`
is GLES. **The default is `auto`: it picks the best tier for the session
and never fails startup.** With no GPU at all, `auto` resolves to the CPU
renderer.

| Session | `auto` picks | Why |
|---|---|---|
| `--headless` | CPU renderer | Offscreen GPU rendering reads every frame back; the CPU renderer is as fast or faster. |
| `--nested` | CPU renderer | `--renderer gpu` tries the GPU hand-off to the host. |
| `--tty`, real hardware | GPU renderer | The frame scans out directly (see below), for much less compositor CPU. |
| `--tty`, VM / GPU-less box / display-only device / build without the scanout tier | CPU renderer | Nothing to win; `--renderer gpu` overrides it. |

The flag wins, then `SCOOT_RENDERER` (inherited by child processes,
including a nested scoot), then the config file, then `auto`. `[renderer]
backend` takes effect on restart. Every session logs one `renderer chosen`
line: `requested=… source=… tier=… reason=… driver=… gl_renderer=…`. When
the tier is not what you expected, read `reason=` first.

Under `--tty`, `auto` probes the GPU libraries in a helper process with a
2-second deadline, so a broken library costs a warning and a CPU-renderer
session rather than a hung startup. `--renderer cpu` never probes.

> **Symptom:** `auto` chose the CPU renderer on my GPU laptop. Read
> `reason=` on the `renderer chosen` line. It is usually `no-gbm` or
> `no-egl` (the GPU libraries are missing or unloadable), or `display-only` (the
> display device has no 3D engine). Fix the cause or pass `--renderer gpu`.
>
> **Symptom:** `auto` fell back to the CPU renderer with `the libEGL loader
> probe timed out` (or `libgbm`). The library is installed but never
> answered. Pass `--renderer cpu` to skip the probe, or fix or remove the
> broken library.
>
> **Symptom:** `auto` chose the CPU renderer in my VM. That is intended:
> the CPU renderer is usually faster there. `--renderer gpu` overrides it.

What forcing `--renderer gpu` does:

- **Under `--tty`, in a `gpu-scanout` build, the frame is scanned out from
  the GPU** instead of being copied into a dumb buffer. A fullscreen window
  covering its output can be shown straight from its own buffer, and GPU
  clients get the driver's whole format set (tiled, compressed, multi-plane
  YUV) where the CPU tier offers linear RGB only. Without that build, or on
  a device that cannot drive it, `--tty` warns and keeps the CPU renderer.
- **Under `--headless`, the GPU buys no speed**: the frame is read back to
  memory exactly as the CPU renderer's is. On a software rasteriser it is
  several times slower.
- **Under `--nested`, a `gpu-scanout` build hands each frame to the host as
  a dma-buf**, with no copy, when the host and scoot share a DRM device and
  a format. Otherwise it reads back; the startup log says which.
- **The GPU device** is a real one over a software one where both exist,
  logged as `the GLES renderer is up device=… software=…`.
- **With no working EGL, `--renderer gpu` is a startup error** naming each
  failure, not a silent downgrade (except under `--tty`, as above).

**The pointer rides a plane when the display has one**: a cursor plane, or
else a free overlay plane (Apple Silicon has two). Then a visible pointer
does not stop a fullscreen window going direct, and moving it redraws
nothing. It falls back to compositing near the right or bottom screen edge,
for a client's own shared-memory cursor image, or with no plane free.
Screenshots and capture still show the pointer where the panel does.

| Field | Type | Default | Reload | Meaning |
|---|---|---|---|---|
| `[renderer] backend` | `"cpu"` / `"gpu"` / `"auto"` | `"auto"` | restart only | Which renderer composites each frame (`gpu` is the GLES renderer). `auto` picks the best tier for the session (GPU renderer on real hardware, CPU renderer everywhere else). `gpu` with no working EGL is a startup error; `auto` never fails startup; `--renderer` wins over the file. |

<a id="which-drm-device---tty-drives"></a>

## Which DRM device `--tty` drives

Normally whichever one works: scoot asks for the seat's primary GPU, and
if that cannot drive a display it tries every other DRM device on the seat.
The log line is `drm: driving this device`, with the path; a rejected
device gets a `drm: device unusable` warning saying why.

If the search picks wrong, name the device that owns the connectors, never
a render-only node:

```sh
scoot --tty --gpu /dev/dri/card0 -- foot
```

```toml title="config.toml"
[tty]
gpu = "/dev/dri/card0"
```

`--gpu` replaces the search: exactly that device, so a wrong path is a
startup error. It is ignored, with a warning, outside `--tty`. Prefer a
stable `/dev/dri/by-path/...` alias over a `cardN` number.

| Field | Type | Default | Reload | Meaning |
|---|---|---|---|---|
| `[tty] gpu` | string (device path) | unset (automatic search) | restart only | Which DRM device `--tty` drives, when the search is wrong. Set means exactly that device: a wrong or empty path is a startup error naming the key. |

> **Symptom:** every device refused, "seat takes one client at a time".
> Another compositor already holds the seat. To see what the seat has:
> `ls /dev/dri/card*`.

<a id="hdr-readiness-in-the---tty-startup-log"></a>

## HDR readiness in the `--tty` startup log

scoot has no HDR output: every output is 8-bit SDR on every tier. What
`--tty` does is report, once at startup, what each driven connector
would need for HDR, so the answer to "why is my HDR monitor in SDR" is in
the log. The check only reads; it changes nothing on the display.

Each driven connector gets one `drm: hdr probe` line at `info`:

```text
drm: hdr probe: HDR cannot turn on for this connector (output is 8-bit SDR)
  connector=eDP-1 hdr_output_metadata=false colorspace=none max_bpc=none
  ten_bit_plane=false
  missing=no HDR_OUTPUT_METADATA property; no Colorspace property;
  no max bpc property; primary plane lists no 10-bit format (XRGB2101010 family)
```

HDR output needs all four of these, and `missing` names each one the
connector lacks:

| Piece | Where it is read | Missing text |
|---|---|---|
| `HDR_OUTPUT_METADATA` | connector property | `no HDR_OUTPUT_METADATA property` |
| BT.2020 `Colorspace` | connector enum property; `colorspace=` lists its values | `no Colorspace property`, or `Colorspace offers no BT2020 value` |
| `max bpc` of at least 10 | connector range property; `max_bpc=` shows `min..max` | `no max bpc property`, or `max bpc tops out at N (needs 10)` |
| a 10-bit format | the CRTC's primary plane (`XRGB2101010` family); `ten_bit_plane=` | `primary plane lists no 10-bit format (XRGB2101010 family)` |

When nothing is missing the line says the connector exposes everything
HDR output needs and that HDR stays off. The report is about the
driver's controls, not the attached monitor: it does not read the EDID to
check that the display declares HDR support. It runs at startup only, not
again after a VT switch or hotplug, and not on `--nested` or `--headless`.


## Hotplug, VT switching, captures

**Hotplug.** Under `--tty` a plugged monitor gets an output of its own,
placed right of the others, without disturbing lit screens. Pulling one
moves its workspaces elsewhere, and they move back when it returns. With
nothing connected scoot holds the last frame and keeps running. The first
monitor decides the tier for the whole session: a later monitor that
cannot join the GPU tier stays dark rather than mixing tiers.

**VT switching.** `Ctrl+Alt+F1`…`F12` switch VTs under `--tty`. They win
over any colliding config bind (with a warning), work under fullscreen and
the session lock, and survive a reload, so a typo can never lock you out.
Switching back re-takes the display and redraws every output; if another
program still holds it, the session stays alive and `scoot msg outputs`
reports `live: false` until a later switch back succeeds. Check that field
before trusting a screenshot.

> **Symptom:** `--tty` display stays dark after switching back to it.
> `scoot msg outputs` answers with `live: false` on every output, and the
> log names what holds the display. Switch VTs away and back again: each
> return retries. If it never recovers, restart the session.
> `sudo cat /sys/kernel/debug/dri/N/clients` shows who holds `master` while
> your VT is displayed.

**Losing the seat.** If the seat daemon dies under a running session
(seatd killed, logind restarted), scoot logs `Lost the seat connection`
and exits 1. Bring the seat back, then restart the session (or let a
supervisor do it).

### Captures and the pointer

Screenshots and screen capture read the same composited frame the outputs
show, so `scoot msg screenshot` works on every backend, including
`--headless`. See [Screenshots](../msg/screenshots.md). A VNC server like
wayvnc reads the same frame and drives input through the virtual-input
globals (see [Remote desktop](./remote-desktop.md)).
