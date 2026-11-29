---
title: "Frosted backdrops for cards, center, toasts and pickers"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# Frosted backdrops for cards, center, toasts and pickers

Filed 2026-11-29 (user-approved). Serves **daily-drive** polish.

## What to do

- The notification card, notification center, toasts and pickers get a
  translucent fill over a blurred backdrop.
- Per-look on/off, opacity and blur strength, user-overridable, and off-able
  entirely.
- One shared blur path serves all of them, together with the wallpaper/look
  picker's backdrop and the preblurred bar backdrop and window glass (gap
  `wallpaper-preblur` and its neighbors in
  `dev/design/scootui-polish-gaps.md`). Build it with the picker backdrop if
  that lands first.
- CPU/pixman: preblur. Blur the wallpaper once per output or look change, as
  scootbg's lock blur does, never per-frame blur of live content. The GPU
  tier may blur live content only if a benchmark shows it is cheap.
- Legibility is checked by measured contrast, not by eye, over the lab's
  photograph test set (busy, bright, dark, saturated, foggy, portrait crop),
  not only generated wallpapers.
- A reduced-transparency setting falls back to opaque. No such setting
  exists yet; add it with this work, alongside
  [reduced-motion](./reduced-motion.md).
