---
title: "Flat lay: an orthographic music still life on scene3d"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# Flat lay: an orthographic music still life on scene3d

Filed 2026-12-01. Serves **daily-drive**: the user asked for music and lofi wallpapers.

## The gap

Scene 3 of `dev/design/art-research/research-music-lofi.md`: a straight-down orthographic still of a table, with fanned sleeves, a half-out record, cassettes, folded headphones and a mug-ring stain, lit by a soft off-frame window and drawn in risograph bands. It is not built yet.

## What to do

- The `scene3d` layer (#1047, merged) already has `camera.kind: "ortho"`, and the `records` fan mode, `cassette`, `headphones` and `mug` props (#1062, merged). What remains is mostly content: a `flat-lay.scene.json` with no window set, a table filling the frame, high shadow softness, and `bands 3`.
- Keep the top edge plain table for the bar band.
- Check it under linen, matte ink and graphite; it is a candidate for Linen.
- Contact AO and long shadows are what keep it from reading as clip-art.

## Not in this ticket

New props.
