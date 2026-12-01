---
title: "Wallpaper art components: groove sun, scene3d layer, prop registry and music scenes"
status: "resolved"
area: "resolved"
priority: null
blocked: null
resolved: "2026-12-01"
---

# Wallpaper art components: groove sun, scene3d layer, prop registry and music scenes

Filed 2026-12-01. Serves **daily-drive**: the default is the product, and the wallpaper is most of what a default desktop shows. The user asked for music- and lofi-inspired scenes (record players, cassettes, instruments, desks).

## The gap

The lab's GL layers are `shader` (`warp`, `contours`, `mesh`; `caustics` was removed in #1023 for its license) and `terrain3d` (#1013). `lab/LOOKS.md` records that *Music Desk* lost to Linen for reading as "isometric clip-art": a music scene needs a real, softly lit 3D still, which no layer can draw today.

## What to do

From the research on `research/art-concepts` (`dev/design/art-research/threejs-concepts.md` and `research-music-lofi.md`), one PR each:

1. `grooves` shader program (groove sun).
2. The general `scene3d` GL layer (research-pipeline.md items 3 and 4: camera, set, role materials, a prop registry with typed params, triangle bounds and geometry hashes), with research-music-lofi.md's lighting (baked per-vertex AO, window-light form factor, banded shading, transparent window glass showing the look's own sky, exported `prop:*` anchors), and `turntable` and `records`: scene *Side B*.
3. `rain` program, `lamp`, `cassette`/`tapedeck`, `headphones`, `mug`: *Night desk, rain*.
4. Ortho camera: *Flat lay*.
5. Blinds and `keys`: *Morning keys through blinds*.
6. `guitar`, `speaker`, `books`, `plant`: *Practice corner*. The isometric room comes last.

Each is declarative JSON with a schema, validator rules, a cost-model entry and agent tools; deterministic from a seed; palette roles and per-look composition (#1015); procedural geometry only. Ship the strongest as look wallpapers.

## What landed (2026-12-01)

- #1035 `grooves` shader program and the *Side A* library scene, plus the research in `dev/design/art-research/`.
- #1047 the `scene3d` layer, the prop registry (`turntable`, `records`) and *Side B*.
- #1062 the `rain` program, the `lamp`, `cassette`, `tapedeck`, `headphones` and `mug` props, `wisp`, and *Night desk*.

All three ship as library scenes; none beat a look's current wallpaper by the LOOKS.md bar yet. What remains has its own entries: `scene3d-flat-lay`, `scene3d-morning-keys`, `scene3d-practice-corner`, `scene3d-listening-room`, `wallpaper-vinyl-backgrounds` and `scene3d-followups`.

## Not in this ticket

The generative styles, the picker, transitions, terrain3d lighting/fog/atmosphere/shafts, and the pipeline items (determinism hashing, critique loop, camera solver, bake budgets, variants, aspects, asset intake): other sessions own them. A native renderer (`native-scene-renderer`).
