---
title: "Bake: composite GL layers straight to the canvas, pool render targets, then raise the 2-GL-layer cap"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# Bake: composite GL layers straight to the canvas, pool render targets, then raise the 2-GL-layer cap

Filed 2026-12-01 from `scene-pipeline-capabilities` item 4. The wall-clock kill, the memory budget and the stuck-GL-chain fix landed in PR #1057, or are on its branch `claude/scene-pipeline-lab-e9xu0v-bounds` if it has not merged. This entry is the rest. Research: `dev/design/art-research/research-pipeline.md` section 6.

## The gap

Each GL layer is read back (`readPixels`, 33 MB at 4K), WebP-encoded at q 0.95, base64-inlined (+33%) into the SVG, then decoded again when the SVG rasterizes (`lab/src/wallpaper/gl/jobs.ts`, `GlSource`). That lossy round trip and the large strings are why `LIMITS.gl = 2`.

## What to do

1. **Direct compositing for the bake.** Render the SVG in z-order segments: the layers between GL layers, each as its own SVG image. Draw them and the GL canvases (`drawImage(glCanvas)` or `createImageBitmap`) onto the one 2D canvas in order.
   - Keep the data-URL path for the lab's live view if it is simpler there.
   - Premultiplied alpha and sRGB handling must match today's compositing. Check perceptually once against the current WebPs with `verify-bakes.cjs`'s perceptual tier, then re-bake and re-record manifests in the same PR (the shipped looks have no GL layer, so only library scenes move).
2. **Pool `WebGLRenderTarget`s by size** for multipass effects. Prefer half resolution plus a depth-aware upsample. Dispose them in `dropRenderer()`. Use 8-bit targets where grain masks banding, half-float only where a dark gradient needs it.
3. **Then raise `LIMITS.gl`.** Re-fit `cost.ts`'s `gl` term with `raster-fuzz.cjs`, and the memory estimate in `bake.cjs` `estimateBytes`. That estimate is a budget proxy: it omits the depth buffer and counts MSAA per job, as #1057's review noted.
4. Measure peak RSS of the renderer and GPU processes per job (`/proc`) into the manifest's `memory`.

## Not in this ticket

The `still`/`scene3d` layer (`wallpaper-art-components`), which is the main consumer of a higher GL cap.
