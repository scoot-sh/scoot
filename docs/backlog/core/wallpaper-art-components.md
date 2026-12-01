---
title: "Wallpaper art components: groove sun, scene3d layer, prop registry and music scenes"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# Wallpaper art components: groove sun, scene3d layer, prop registry and music scenes

Filed 2026-12-01. Serves **daily-drive**: the default is the product, and the wallpaper is most of what a default desktop shows. The user asked for music- and lofi-inspired scenes (record players, cassettes, instruments, desks).

## The gap

The lab's GL layers are `shader` (`warp`, `contours`, `caustics`, `mesh`) and `terrain3d` (#1013). `lab/LOOKS.md` records that *Music Desk* lost to Linen for reading as "isometric clip-art": a music scene needs a real, softly lit 3D still, which no layer can draw today.

## What to do

From the research on `research/art-concepts` (`dev/design/art-research/threejs-concepts.md` and `research-music-lofi.md`), one PR each:

1. `grooves` shader program (groove sun).
2. The general `scene3d` GL layer (research-pipeline.md items 3 and 4: camera, set, role materials, a prop registry with typed params, triangle bounds and geometry hashes), with research-music-lofi.md's lighting (baked per-vertex AO, window-light form factor, banded shading, transparent window glass showing the look's own sky, exported `prop:*` anchors), and `turntable` and `records`: scene *Side B*.
3. `rain` program, `lamp`, `cassette`/`tapedeck`, `headphones`, `mug`: *Night desk, rain*.
4. Ortho camera: *Flat lay*.
5. Blinds and `keys`: *Morning keys through blinds*.
6. `guitar`, `speaker`, `books`, `plant`: *Practice corner*. The isometric room comes last.

Each is declarative JSON with a schema, validator rules, a cost-model entry and agent tools; deterministic from a seed; palette roles and per-look composition (#1015); procedural geometry only. Ship the strongest as look wallpapers.

## Not in this ticket

The generative styles, the picker, transitions, terrain3d lighting/fog/atmosphere/shafts, and the pipeline items (determinism hashing, critique loop, camera solver, bake budgets, variants, aspects, asset intake): other sessions own them. A native renderer (`native-scene-renderer`).
