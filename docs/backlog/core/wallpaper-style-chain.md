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

## Status (2026-12-01, updated after #1042 merged)

#1042 merged as `ba7c0fe6`. #1056 (G-buffer) is next in the merge train, rebased (head `a072f576`) and on auto-merge; #1058 (quantize) follows it.

| PR | Branch | Head | State |
|---|---|---|---|
| #1042 runner: `style` array, registry, planner (point-wise merging), RGBA8 ping-pong on the shared renderer, class-order validator, `COST.styleTap`/`gbuffer`, `LIMITS.styles`/`stylePasses`, `style-chain-bake-only` fidelity entry, cache keys, compile-failure guard | `claude/style-chain-runner` | `7d886126` | **merged, `ba7c0fe6`** (re-reviewed after a merge of main; the earlier head was `d958f61a`) |
| #1056 G-buffer ID pass, `layers`/`exceptLayers`, `lab.wallpaperIdMap` | `claude/style-chain-gbuffer` | `a072f576` | rebased onto the new history (was `88b406e1`), on auto-merge |
| #1058 `quantize` (roles/ramp, OKLab, bayer/ign/blue-noise dither), Stipple dusk scene | `claude/style-chain-quantize` | `547c532c` (pre-rebase) | review clean (3 rounds); after #1056, same rebase and re-review |

## Next

1. Land #1056, then #1058: rebase #1058 onto main once #1056 merges, re-run typecheck/test/`style-check.cjs`/no-style bake, re-review, wait for the lab CI job, merge. The lab is a hot spot; merge each quickly once green.
2. Styles in rank order, one PR each: film, paper, riso (spectral.js is MIT), outline + toon bands, screen (halftone, Ben-Day), bokashi, tilt-shift, hatch, paint (watercolor). Shared implementer brief and research: see `dev/design/art-research/research-styles.md` on `research/art-concepts`.
3. Once `wallpaper-generative-styles` (#1020) has landed, express flat as a quantize tone preset, duotone as a riso preset, line art scoped with `layers`, pixel art at the print stage.
4. Follow-ups from review: `wallpaper-style-chain-scene3d-ids` (must land before the first G-buffer stage ships); in `spec.ts`, a style error currently hides scene3d framing errors (run `validateStyle` after that block); `raster-fuzz.cjs` throws with `N=0`.
   - Done (#1058 counted the chain in `estimateBytes`; #1082 models the pool per size): from #1042's merge-train re-review: the bake's `--max-mb` check ignores the style chain's buffers. `estimateBytes` (`lab/scripts/bake.cjs`, line 268) counts the 2D canvases and each GL job's MSAA and color buffers, but not the chain's RGBA8 ping-pong targets (or #1056's G-buffer), about +175-240 MB at 4K, so a styled scene can pass the budget and still overrun it. No spec reaches this yet because no stage ships. Fix it with, or before, the first shipped stage: add the chain's targets to the estimate (from `r.style`'s pass count), say so in the `MAX_MB` comment, and test a styled 4K spec against the budget.
   - Also from that review: re-check `raster-fuzz.cjs`'s `styleTap` fit on a quiet machine before the first real stage; the numbers were noisy under load.

## Not in this ticket

Stained glass (dropped). A native in-process renderer (`native-scene-renderer`): scootbg still loads the baked WebP.
