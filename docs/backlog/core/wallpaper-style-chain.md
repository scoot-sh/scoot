---
title: "Wallpaper render style chain: composable post-process styles over any scene"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# Wallpaper render style chain: composable post-process styles over any scene

Filed 2026-12-01. Serves **daily-drive**: the default is the product, and the wallpaper is most of what a default desktop shows.

## The gap

The lab's scene specs (`lab/src/wallpaper/`) rasterize SVG layers plus the `shader` and `terrain3d` GL layers, then add uniform grain. There is no way to give any scene a finish: film, paper-cut, riso, ink outline, halftone, woodblock, tilt-shift, hatching or watercolor. Research: `dev/design/art-research/research-styles.md` on the `research/art-concepts` branch.

## What to do

A top-level `style` array that runs after rasterizing and before grain, as curated fragment programs on the shared three.js renderer. Foundations first (one PR each where practical): the chain runner with the validator's fixed stacking order (errors name the right order), the cost model's `styleTap` and `gbuffer` terms, stage and pass limits, the `LAB_APPROXIMATIONS` entry and a raster-cache key that includes the chain; the structure-map ID pass (G-buffer); `quantize` to palette roles with blue-noise dither. Then styles in rank order, one PR each: film, paper, riso (spectral.js is MIT), outline with toon bands, screen (halftone, Ben-Day), bokashi, tilt-shift, hatch, paint (watercolor). Each has typed, ranged parameters, palette roles and a `quiet` bar-band setting, and is deterministic. Ship the strongest as look wallpapers. Once `wallpaper-generative-styles` lands, express flat, duotone, line art and pixel art as presets of the chain.

## Not in this ticket

Stained glass (dropped). A native in-process renderer (`native-scene-renderer`): scootbg still loads the baked WebP.
