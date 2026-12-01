---
title: "Window switcher: live window thumbnails on the cards"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# Window switcher: live window thumbnails on the cards

Filed 2026-12-01, from the window-switcher PR. Serves **daily-drive**: a
thumbnail tells two windows of one app apart faster than a title does.

## The gap

The switcher's cards (`crates/scootlaunch/src/switcher/paint.rs`) show the
app icon, the title and the window's position. The ticket allowed "no
thumbnail" as a first version, which is what shipped.

## What to do

- Capture each window in the cycle once, when the cycle opens (and when a
  window commits a frame while it is open), downscaled to the card's icon
  area, on the CPU path. Never per frame, never at idle.
- Hand the pixels to the UI without a PNG round trip: a shared memfd per
  cycle, or the UI binding `ext-image-copy-capture` itself.
- Measure the cost at 64 windows on pixman before shipping.

## Not in this ticket

Live-updating thumbnails while a window animates.
