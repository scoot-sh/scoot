---
title: Screenshots
description: "Capture outputs reproducibly over IPC: the request, the pointer, physical vs logical pixels, retry rules."
url: /msg/screenshots/
sidebar_label: "Screenshots"
order: 5
---
Capture the screen reproducibly, on every backend including
`--headless`.

## Take one

```sh
scoot msg screenshot --out /tmp/shot.png
scoot msg screenshot --output 2 --out /tmp/second.png
scoot msg screenshot --no-cursor --out /tmp/clean.png
```

| Flag | Type | Default | Meaning |
|---|---|---|---|
| `--output ID` | int | the primary output | Which output to capture. An id naming no output is refused, and so is a powered-off output, naming the recovery. |
| `--out FILE` | path | stdout | Where the PNG goes. |
| `--no-cursor` | switch | drawn in | Leave the pointer out ([below](#the-pointer-in-a-screenshot)). |

The PNG is in physical pixels, while `windows` and `outputs` report
logical ones: convert with the scale of the output the window is on
(see [Rules an agent needs](./index.md#rules-an-agent-needs)). A
screenshot taken straight after a `scootbg set` shows the new wallpaper.

## Pre-LUT: captures show the unmodified frame

`screenshot` reads the framebuffer, which sits *before* the display's
gamma LUT and color matrix, so a night light (`wlsunset`, `gammastep`,
or the desktop profile's [night light](../desktop/night-light.md))
never shows in a capture: two screenshots across a warming boundary are
byte-identical, apart from the pointer. To observe the ramp itself, read
the CRTC color state back on the `--tty` session (`drm_info`,
`modetest`).

## Retry rules

Captures are paced: one per connection per 16 ms frame, one in flight
per connection, and four in flight across every client. A second
capture inside the same frame is refused, and its refusal arrives
*first*, so match replies by content, not position. On the `--tty` GPU
scanout tier a capture can also be refused with a retry while the screen
shows a client's buffer directly. Treat every one of these refusals as
retryable; the full list is in [what the socket
refuses](./troubleshooting.md#what-the-socket-refuses).

## The pointer in a screenshot

A screenshot shows the pointer, the same way on every backend and
renderer, unless the request says not to. On the wire that is an
optional `cursor` field:

```json
{"type": "screenshot"}
{"type": "screenshot", "cursor": false}
```

Omitted means drawn in; `false`, which `--no-cursor` sends, leaves it
out. The pointer is drawn with its own image, hotspot and scale at its
position on the captured output, including under `--headless` and
`--nested`, whose screens draw no cursor themselves. A fresh session's
pointer sits at the center of the first output. While an [agent](../agents/index.md#show-what-an-agent-does)
is marked, its pointer is there too, and `false` leaves out both. Leave it out to diff two
screenshots, or to read the pixels it would cover.

A server older than the field ignores `cursor: false` rather than
refusing it, and reports the same protocol number, so a client cannot
tell from `version` whether the pointer will be left out.
