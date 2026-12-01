---
title: "Generative wallpaper styles: flat subject, duotone, line art, pixel art"
status: "resolved"
area: "resolved"
priority: null
blocked: null
resolved: "2026-12-01"
---

# Generative wallpaper styles: flat subject, duotone, line art, pixel art

Filed 2026-12-01. Serves **daily-drive**: the default is the product, and the wallpaper is most of what a default desktop shows.

## The gap

The lab's scene specs (`lab/src/wallpaper/`) draw layered landscapes, plus the `shader` and `terrain3d` WebGL layers from #1013. Four styles from the design push (handoff item 6, `dev/handoff/2026-11-29-design-push.md`) have no layer type: flat saturated backgrounds behind one subject, duotones, line art and outlines, and pixel art.

## What to do

New declarative scene layer types and styles next to `shader` and `terrain3d`: each with a JSON Schema entry, validator rules, a cost-model entry measured on SwiftShader, agent tools, and honoring the per-look `composition` (#1015). Ship a few scenes in `lab/src/scenes/`, baked to WebP.

## Not in this ticket

Wallpaper transitions (another session owns them). A native renderer (`native-scene-renderer`).

## Resolution

Landed in #1020 (lab only; scoot loads the baked WebP). New layer types
`fill`, `emblem` and `linework` (`lab/src/wallpaper/styles.ts`,
`emblems.ts`) and the filter layers `duotone`, `pixelate` and `outline`
(`filters.ts`), which transform every layer before them in z-order. Each
has a catalog entry, JSON Schema, validator rules (at most 3 filters, a
luma range check) and cost terms measured with `raster-fuzz.cjs`
(`STYLE=only`, N=80 and N=120: max 0.90 and 1.04 against a 1.25 bound).
Six library scenes: Flat planet, Pixel planet, Duotone range, Ink range,
Engraving and Pixel dusk; `gl-determinism.cjs` reports every library scene
byte-identical across 3 renders. `describeCatalog()` gives agents a recipe
per style. Evidence and screenshots are in the PR.
