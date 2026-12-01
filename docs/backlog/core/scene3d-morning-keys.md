---
title: "Morning keys through blinds: keys, blinds and plant props on scene3d"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# Morning keys through blinds: keys, blinds and plant props on scene3d

Filed 2026-12-01. Serves **daily-drive**.

## The gap

Scene 4 of `research-music-lofi.md`: a low view along a synth or piano keyboard, with morning light through half-tilted blinds laying stripes across the keys and the wall. The stripes are scoot's "columns of light". It is not built yet.

## What to do

- A `keys` prop: piano or synth style, 2–4 octaves, instanced keys at real ratios, `pressed`, and knobs and sliders on the synth.
- A `plant` prop: rosette, upright or trailing, with phyllotaxis leaves.
- `set.window.blinds {slats, tilt}`, drawn through the shadow pass.
- The scene, with the shadow map fitted to the keyboard's bounds.
- Candidate looks: Sumi, Frostline, Linen.
- The scene3d layer is #1047 (`claude/art-scene3d`).
