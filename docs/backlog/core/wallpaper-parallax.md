---
title: "Wallpaper parallax with the column scroll"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# Wallpaper parallax with the column scroll

Filed 2026-12-01. Serves **daily-drive** (scoot signature: the strip moves over a world).

## The gap

The lab slides the wallpaper at a fraction of the column scroll
(`lab/src/scene/Wallpaper.vue`, token `lab.parallax`, 0.15). The compositor
draws scootbg's buffer fixed. Gap `wallpaper-parallax` in
`lab/src/fidelity.ts`.

## What to do

- The wallpaper pans with the strip's view at a look-set factor, by an
  integer offset of a wallpaper rendered wider than the output: no scaling,
  no filtering, nothing per frame when the strip is still.
- Works on pixman, damage-limited (the scroll already repaints the output),
  benchmarked; color wallpapers are unaffected.
- Lab and native match; the gap closes in `lab/src/fidelity.ts`.

## Not in this ticket

Per-workspace wallpapers, wallpaper transitions.

## Status (2026-12-01)

Not started: dropped from the 2026-12-01 polish push by its 05:45 UTC
deadline. No branch. Open design question to settle first: the lab pans by
`view × factor` over a picture widened by `overflow × factor`, which
changes width with every column opened; natively that means re-rendering
scootbg's buffer on column changes. A fixed headroom (scootbg renders the
wallpaper `1 + m` wide once, the compositor maps the strip's scroll
fraction onto it by an integer offset) costs nothing per column change;
pick one, then make the lab match. Color wallpapers need no headroom.
