---
title: "Wallpaper nature and atmosphere: sea, clouds, terrain light, fog, aurora, deep sky"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# Wallpaper nature and atmosphere: sea, clouds, terrain light, fog, aurora, deep sky

Filed 2026-12-01. Serves **daily-drive**: the default is the product, and the wallpaper is most of what a default desktop shows.

## The gap

The lab's GL layers (`shader`: `warp`, `contours`, `mesh`; `terrain3d`) cannot draw lit water, clouds or mist with their own alpha, golden- or blue-hour light, an aurora with rays or a deep night sky. The `caustics` program from #1013 matched the Shadertoy "Tileable Water Caustic" (MdlXz8, CC BY-NC-SA 3.0 by default) and had to go.

## What to do

From `dev/design/art-research/research-nature.md` on `research/art-concepts`, one PR each:

1. Remove `caustics` (license); audit the other programs.
2. Enablers: alpha-output programs, `resolution` (half-res) on shader layers, gradient noise with analytic derivatives, sun placement shared with the SVG `sun`, a measured decision on the 2-GL-layer cap.
3. Ideas in rank order: `sea` (glitter path), `clouds` (lit deck), terrain3d golden/blue-hour light with height fog and sun haze, `mist` (fog banks), GL `aurora`, deep sky (`nebula`, stars, moon), terrain shapes (dunes, mesas, snowfield), pool light (clean-room Voronoi caustics), then vegetation and weather.

Each: schema, validator rules, a cost-model entry and agent tools; deterministic from a seed; palette roles and per-look composition; scoot's own code (no copied Shadertoy code). Ship the strongest as look wallpapers.

## Not in this ticket

The groove sun, `shafts`, the still-life layer and music scenes (`wallpaper-art-components`), generative styles, the picker and transitions.
