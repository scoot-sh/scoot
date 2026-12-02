---
title: "Lab: a first-class wallpaper generator (generate, compare, keep new backgrounds)"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# Lab: a first-class wallpaper generator (generate, compare, keep new backgrounds)

Filed 2026-12-02 (user request). Serves **daily-drive**: the default is the
product, and a look is only as good as its wallpaper. A person should be
able to make a new background in the lab without writing a scene spec.

## The gap

The lab can already generate wallpapers, but mostly through the agent API;
the one control in the page only reseeds:

- `lab/src/editor/FilePanel.vue` ("Generate wallpaper", in the File tab)
  only reseeds an existing scene: pick a look's scene or a library scene,
  pick a seed, render. There is no way to choose a style, subject, light or
  palette, and no way to see several results side by side.
- The real tools are API-only: `lab.composeWallpaper`, `lab.generateLook`,
  `lab.sweep` (up to 8 seeds or 8 values of one parameter, scored without
  applying), `lab.critique`, `lab.describeCatalog` and `lab.wallpaperFile`
  (lab/README.md, "Designing with an agent" and "The critique loop").

## What to do

A **Generate** panel in the lab, built on those same calls, so a person and
an agent drive one code path:

- **Inputs:** start from a library scene, a shipped look's scene or the
  current one; style (`flat`, `duotone`, `lineart`, `pixel`, from the
  catalog's recipes); for terrain scenes, shape and hour; the palette from
  the slot's look, or seeds (base, accent, contrast) as `generateFromSeeds`
  takes them; a seed, and "shuffle".
- **Compare:** a grid of variants from `lab.sweep` (seeds, or one
  parameter), each with its critique score and the desktop preview
  (`lab.preview`), so the default-desktop judgement happens before you keep
  one. Keep-clear refusals and the 2 s raster budget show as the reason, not
  a silent failure.
- **Keep:** apply a variant to slot a or b, and export it the way a look's
  wallpaper ships: the PNG/WebP from `lab.wallpaperFile` plus the scene
  JSON, inside the existing look export (`lab.exportLook`, the zip and
  look.nix).
- Reduced motion, keyboard use and the ui-sdk agent names for every new
  control (`agent.act` must reach them).

Lab == native: the generated picture reaches scoot as a baked file, so
scootbg shows exactly what the lab rendered. Generating natively (`scoot
look new` from a spec) is
[native-scene-renderer](./native-scene-renderer.md), not this ticket; say
so in `lab/src/fidelity.ts` if the panel offers anything scoot cannot bake.

Edge cases: a scene over the raster budget, WebGL-only library scenes on a
browser without WebGL, a seed that collides with a shipped look's, and an
export from slot b.

## Not in this ticket

Image-model generation (text to picture), a native generator, and new
catalog primitives (those are the per-family wallpaper entries).
