---
title: "frostline's committed wallpaper.webp does not match its scene"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# frostline's committed wallpaper.webp does not match its scene

Filed 2026-12-01. Serves **daily-drive**: the shipped file should be what
its scene renders, so a re-bake changes nothing a user sees by accident.

## The gap

`node lab/scripts/wallpapers.cjs` re-bakes all eight looks. Seven reproduce
their committed `looks/<name>/wallpaper.webp` byte for byte; frostline's
differs. It differs identically with unmodified main's script (origin/main
0f4b0bbd: sha256 `94f4bcbc…` from both main and the generative-styles
branch), so the committed file predates a change elsewhere. #1013 saw the
same (sha256 `423db60e…` then).

## What to do

Find which change moved frostline's render (its scene, the palette
derivation, the composition change in #1015), check the new render on the
full default desktop, and commit the re-baked WebP if it is right.

## Not in this ticket

Any change to frostline's scene itself.
