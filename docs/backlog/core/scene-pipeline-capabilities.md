---
title: "Scene pipeline capabilities: determinism harness, critique loop, camera solver, bake budgets, variants, aspects, CC0 intake"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# Scene pipeline capabilities: determinism harness, critique loop, camera solver, bake budgets, variants, aspects, CC0 intake

Filed 2026-12-01. Serves **daily-drive**: the default is the product, and every later wallpaper artwork rides on this pipeline. It also serves **computer use** indirectly: agents design wallpapers through the lab's `lab_*` tools, and items 2 and 3 make that loop reliable.

## The gap

From `dev/design/art-research/research-pipeline.md` (branch `research/art-concepts`):

- `lab/scripts/gl-determinism.cjs` exists but is not in CI; nothing records which toolchain produced a shipped WebP, and the spec hash names a file whose bytes can change under it.
- `lab/src/wallpaper/prims.ts` `pine(..., r = Math.random)` is a latent determinism hazard.
- Agents compose once and read `lab_critique`; there is no preview, no image metric for busyness or thumbnail read, and no sweep.
- Each GL layer round-trips through readback, WebP and a base64 data URL, which caps a scene at two GL layers and costs ~33 MB per layer at 4K.
- One scene is one wallpaper: no light/dark, time-of-day or season variants, and no per-aspect bakes.

## What to do

One PR each, in order:

1. Golden-hash determinism harness and pinned toolchain: exact geometry hash in Node CI, exact RGBA hash under pinned Chromium with a per-wallpaper manifest (renderer, three.js version, CPU flags), a perceptual fallback, gl-determinism in CI with a path filter, and the `pine` fix.
2. Agent critique loop: `lab_preview`, image scores (busyness under windows, subject salience, thumbnail read, banding, palette drift), `lab_sweep` across seeds and params.
3. Composition and camera solver with bar-band and window-region validator rules.
4. Bounded bake time and memory: composite GL straight to canvas, budgets and kills, pooled render targets.
5. Variant sets (light/dark, time of day, season) with scootbg selection so lab and native match.
6. Per-output aspect matrix, with scootbg picking the nearest aspect.
7. CC0 asset intake: manifest, sha256, licenses, CI check.

## Not in this ticket

The `scene3d`/`still` 3D layer and the prop registry (`wallpaper-art-components`), nature and atmosphere, generative styles (`wallpaper-generative-styles`) and transitions (`wallpaper-transitions`).
