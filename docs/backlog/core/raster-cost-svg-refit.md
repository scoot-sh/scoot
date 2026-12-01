---
title: "Refit the scene raster cost model's SVG terms (thin tall blobs, stacked ridges)"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# Refit the scene raster cost model's SVG terms (thin tall blobs, stacked ridges)

Filed 2026-12-01. Serves **daily-drive**: the lab's raster budget is what
keeps an agent-built wallpaper from stalling the page, so its bound should
hold for every valid spec.

## The gap

`lab/scripts/raster-fuzz.cjs` (`N=200 SEED=31`, 4 vCPU, load 1.5-2.6,
blobs8 509-577 ms) found two valid specs over the 1.25 bound, both with no
layer newer than #1013, and both reproduce on unmodified main (0f4b0bbd):

- 24 `ridges` layers, `amp` 0, `peakHeight` 600 on half of them (raster
  0.69): 82-92 ms, ratio 1.89-2.00. Cheap in absolute time; the model
  underprices a ridge's peak lift, which is not in its land share.
- 8 `blob` layers 20 px wide and 2400 px tall plus a mirroring water layer
  (raster 8.41): 725-779 ms, ratio 1.33-1.37. A thin, tall blur's box cost
  undercounts what the blur costs.

#1013 recorded the textures8 and textures3_w_t fixed cases over the bound
on an 8 vCPU box too.

## What to do

Add both specs as fixed cases, price a ridge's `peakHeight` in its land
share and a blur's minimum cost per row or column, re-run `N=300` and the
fixed cases, and record the fit in the script's header.

## Not in this ticket

The style and filter layers' terms (fitted in their own PR).
