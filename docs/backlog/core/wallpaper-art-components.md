---
title: "Wallpaper art components: groove sun, atmosphere, still-life layer and music scenes"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# Wallpaper art components: groove sun, atmosphere, still-life layer and music scenes

Filed 2026-12-01. Serves **daily-drive**: the default is the product, and the wallpaper is most of what a default desktop shows. The user asked for music- and lofi-inspired scenes (record players, cassettes, instruments, desks).

## The gap

The lab's GL layers are `shader` (`warp`, `contours`, `caustics`, `mesh`) and `terrain3d` (#1013). `lab/LOOKS.md` records that *Music Desk* lost to Linen for reading as "isometric clip-art": a music scene needs a real, softly lit 3D still, which no layer can draw today.

## What to do

From the research on `research/art-concepts` (`dev/design/art-research/threejs-concepts.md` and `research-music-lofi.md`), one PR each:

1. `grooves` shader program (groove sun).
2. Atmosphere: `terrain3d` height fog with sun inscatter, plus a `shafts` program.
3. The `still` GL layer (bounded prop library, transparent window glass showing the look's own sky, baked per-vertex AO, window-light form factor, banded shading, exported `prop:*` anchors) with `turntable` and `records`: scene *Side B*.
4. `rain` program, `lamp`, `cassette`/`tapedeck`, `headphones`, `mug`: *Night desk, rain*.
5. Ortho camera: *Flat lay*.
6. Blinds and `keys`: *Morning keys through blinds*.
7. `guitar`, `speaker`, `books`, `plant`: *Practice corner*. The isometric room comes last.

Each is declarative JSON with a schema, validator rules, a cost-model entry and agent tools; deterministic from a seed; palette roles and per-look composition (#1015); procedural geometry only. Ship the strongest as look wallpapers.

## Not in this ticket

The generative styles (flat, duotone, line art, pixel art), the picker and transitions (other sessions own them). A native renderer (`native-scene-renderer`).
