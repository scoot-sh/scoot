---
title: "Native scene renderer (Rust, tiny-skia) so scoot look new can generate wallpapers"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# Native scene renderer (Rust, tiny-skia) so scoot look new can generate wallpapers

Filed 2026-11-30. Serves **daily-drive**: a user making a look on the
command line (`scoot look new NAME`, today seeds or `--from-image`) could
get a generated wallpaper in the look's palette without opening the design
lab. Filed by design-push item 3 (the lab's shader and terrain3d layers),
which the user approved with this as the later idea.

## The gap

Every procedural wallpaper is a scene spec (`lab/src/wallpaper/`, JSON
Schema `lab/src/wallpaper/scene.schema.json`) that only the lab can draw:
`renderSpec` builds SVG in TypeScript and headless Chromium rasterizes it
(`lab/scripts/wallpapers.cjs`). The shader and terrain3d layers need
WebGL2 on top (`lab/src/wallpaper/gl/`). scoot and scootbg only load the
baked WebP (`lab/src/fidelity.ts`, `gap:procedural-wallpaper`), so
`scoot look new` cannot make a wallpaper for the palette it generates, and
a look's wallpaper cannot follow a palette edit without a re-bake.

## What to do

A Rust renderer for the scene spec, in a crate `scoot-look` can call (or a
`scoot-scene` crate), CPU only:

- The SVG primitives on tiny-skia (paths, gradients, masks, Gaussian blur);
  the raster budget (`LIMITS.raster`, `lab/src/wallpaper/cost.ts`) already
  bounds what a valid spec costs in Chromium's rasterizer, and tiny-skia is
  the same order. The spec validator ported with the same limits, pinned by
  a parity test against the lab's (as `lab/tests/parity.test.ts` pins
  `scoot-look validate`).
- The shader programs and terrain3d as CPU code: the programs are a curated
  list of small fragment shaders (`lab/src/wallpaper/gl/programs.ts`) and the
  terrain a heightfield (`terrain.ts`; dunes, mesas and snowfield in
  `shapes.ts`), so each ports as a per-pixel loop
  (rayon over rows) and a small triangle rasterizer. Byte parity with
  SwiftShader is not the goal; a tolerance test against the lab's bakes is.
- The filter layers (duotone, pixelate, outline, `lab/src/wallpaper/filters.ts`)
  as per-pixel passes over the canvas drawn so far: a luma ramp, a cell
  sample with an ordered dither, and a dilate-minus-erode gradient. Each is
  simpler on a CPU than as the SVG filter chain the lab uses.
- `scoot look new NAME --scene SCENE` (a library scene or a look's own)
  writing `wallpaper.webp` into the new look, and the time it takes at
  1440p and 4K measured on the 4 vCPU reference box.

## Not in this ticket

Drawing a spec at wallpaper-set time in scootbg (the
`gap:procedural-wallpaper` route) and animating anything: this is a
build-time generator only.
