---
title: "G-buffer: scene3d layers write no ID, so layer-scoped styles leak over the room"
status: "open"
area: "core"
priority: "medium"
blocked: "PR #1056 (claude/style-chain-gbuffer) must merge first"
---

# G-buffer: scene3d layers write no ID, so layer-scoped styles leak over the room

Filed 2026-12-01. Serves **daily-drive**: styled wallpapers must scope correctly before any ship.

## The gap

PR #1056's ID pass classifies `scene3d` as atmosphere (`lab/src/wallpaper/chain/idrules.ts`), because only terrain3d has an ID draw. A scene3d layer's pixels keep the IDs of the layers under it: on the Side B scene the ID map reports 98.2% sky and 1.8% sun, so a stage scoped `layers: ["sky"]` or `exceptLayers: "solid"` also applies over the room. Not reachable yet (no G-buffer stage ships), and documented in the README and tool text. Found by review of #1056 at `88b406e1`.

## What to do

Before the first shipped stage that reads the G-buffer: give scene3d an ID draw (the depth material path already exists in `gl/scene3d/draw.ts`), or refuse a G-buffer chain or scope in any scene with a scene3d layer in `validateStyle`. Add a scripted terrain ID case with `light` and `shape` set to `gbuffer-check.cjs` (every library terrain scene is over the raster budget, so nothing scripted covers that path today).

## Not in this ticket

The G-buffer itself (#1056).
