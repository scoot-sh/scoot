---
title: "Windows cast the shared shadow presets"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# Windows cast the shared shadow presets

Filed 2026-11-30. Serves **daily-drive**: the default desktop reads as one
family when every surface, windows included, casts the same shadow
("the default is the product").

## The gap

The bar, the launcher and the notification cards cast the look's
`[effects] shadow` preset (`scootui::effects::ShadowStyle`, painted by
`scootui::paint::Shadow`). Windows cast none (`decorations.rs` module doc:
"drop shadows" out of scope; the lab's `gap:window-shadow`). Design-push
item 2w put the windows on the shared gap, radii and ring, and left the
shadow here: it is the one part with a per-frame cost on the pixman path,
and it needs its own measurement.

## What to do

Draw the look's shadow preset under each window from tables built once per
`(radius, blur, scale)`, the way `scootui::paint::Shadow` caches by
`(radius, blur)`: four corner images and four edge strips (the straight
runs are one falloff profile, stretched), as persistent
`MemoryRenderBuffer`s with stable ids, so the damage tracker repaints them
only when a window moves or resizes. Never under the window's own opaque
body (a translucent terminal must not show its own shadow), never for a
fullscreen window, under each floating window directly (not under the
strip). Clip at the output edge. A self-decorated (CSD) window draws its own
shadow inside its geometry margin: skip it there.

Measure before/after on the pixman path (focus changes and a column
scroll on three windows, `dev/benches`), and on `--tty` hardware for the
damage claim.

## Not in this ticket

Blur behind translucent windows (`gap:window-glass`).
