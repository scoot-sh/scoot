---
title: "Wallpaper nature and atmosphere: sea, clouds, terrain light, fog, aurora, deep sky"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# Wallpaper nature and atmosphere: sea, clouds, terrain light, fog, aurora, deep sky

Filed 2026-12-01. Serves **daily-drive**: the default is the product, and the wallpaper is most of what a default desktop shows.

## The gap

The lab's GL layers (`shader`: `warp`, `contours`, `mesh`; `terrain3d`) cannot draw lit water, clouds or mist with their own alpha, golden- or blue-hour light, an aurora with rays or a deep night sky. The `caustics` program from #1013 matched the Shadertoy "Tileable Water Caustic" (MdlXz8, CC BY-NC-SA 3.0 by default) and had to go.

## What to do

From `dev/design/art-research/research-nature.md` on `research/art-concepts`, one PR each. Each item needs a schema, validator rules, a cost-model entry and agent tools. It must be deterministic from a seed, use palette roles and per-look composition, and be scoot's own code (no copied Shadertoy code). Ship the strongest results as look wallpapers.

### Done (2026-12-01)

- #1023: removed `caustics` (it matched Shadertoy MdlXz8, CC BY-NC-SA 3.0); the PR body records the license audit of the remaining GLSL.
- #1031: `terrain3d` `hour` (day/golden/blue): a three-light rig, a per-vertex sun-shadow bake, analytic valley height fog and sun haze. Adds the Ember range (golden) and Alpenglow library scenes.
- #1054: `terrain3d` `shape` (dunes, mesas, snowfield) with a per-shape default `amp`. Adds the Dune sea, Mesa dusk and Snowfield library scenes.
- #1034 (shader enablers): density (alpha) output, `blend: add`, `resolution` 1/0.5/0.25, `gnoiseD`/`fbmD`, and `sunX`/`sunY` with a `sun` anchor in #1036's anchor system. `LIMITS.gl` goes from 2 to 3 on measurement (`dev/benches/lab-gl-layers/`). **Open, not merged:** review-clean and CI-green at `5ca5a2f` (branch `claude/nature-shader-enablers`), but main moved at the deadline (#1035 `grooves`, #1062 `rain`, #1047 `scene3d`, #1030 golden-hash harness) and it conflicts. Next: rebase, re-run the checks listed in the PR's review comment, merge.
- #1051 (branch `claude/nature-sea`): the `sea` program (the glitter path) and the Glitter sea library scene. **Open, not merged:** review-clean at `0fff44d`, stacked on #1034. Next: once #1034 merges, `git rebase origin/main` and re-verify (typecheck/test/build, gl-determinism for glitter-sea, the golden-hash harness from #1030), then merge.

### Next, in rank order

1. **`clouds`**: a lit 2.5D cloud deck using density output and `resolution: 0.5`. It takes coverage, a silver lining from the `sun` anchor, and Beer-law cores, and clears the bar band.
2. **`mist`**: fog banks that sit between SVG ridges (density, half resolution).
3. **GL `aurora`**: folded curtains with rays (`blend: add`). Cap the opacity, and have the validator keep the hem below the bar band.
4. **Deep sky**: a `nebula` program with power-law stars and a shaded moon.
5. **Pool light**: clean-room Voronoi-border caustics written from first principles, replacing what #1023 removed.
6. Instanced vegetation (trees to the tree line, backlit meadow), then weather stills (snow, rain).

### Follow-ups found in review

- The `terrain3d` golden and blue hours aim from their own `azimuth`/`elevation`, not from #1034's `sun` anchor, so in a scene with both a drawn sun and a lit terrain they can disagree. Let the hours default to the anchor.
- Look decisions are open. Glitter sea under afterglow was the best render, but it measured over the shipped-look cost ceiling, and `generateLook` refuses a GL base scene without WebGL2 (see LOOKS.md). Alpenglow is recommended for frostline, and Dune sea is a candidate afterglow alternate. Decide with full-desktop screenshots.
- Dune sea's wavelength of 5× amp sits exactly at the symmetric limit for crest 0.85 (`slipShare`): raise wavelength to about 11.5 or more.
- No test pins the height-fog formula against an independent numeric integral; add 2–3 points.
- The `warp` program uses two arbitrary offsets from IQ's warp article. They are not a license concern, but swapping in scoot-chosen offsets would remove the last fingerprint; that change needs a re-bake of silk.
- From #1034's merge-train re-review (merged as `dfb15ece`), nits:
  - Every shader job now carries `sun` and `horizon` (`lab/src/wallpaper/gl/prims.ts`, lines 293-294), and so does its bitmap key, even for programs that read neither. Moving the sun in the live lab redraws warp and contours bitmaps for nothing (a **daily-drive** cost in the lab, not in scoot). Add them only for programs that read them, the way rain's params are added (line 290), and pin that a warp job's key ignores the sun.
  - `discRect` (`lab/src/wallpaper/gl/jobs.ts`, lines 144-157) scales y by the x factor (`k = job.w / job.W`), while the shader uses `uKy = job.h / job.H` (`gl/draw.ts`, line 179). Harmless at 16:9, where the two agree; at another aspect the grooves scissor can clip the disc or over-draw. Use a separate y factor and test at 16:10 or 21:9.
  - The `MAX_MB` comment in `lab/scripts/bake.cjs` (lines 214-219) says "an 8K GL bake is refused". An 8K scene whose shader layers run at `resolution` 0.5 or 0.25 passes, correctly. Say that only a full-resolution 8K GL bake is refused.
- From #1051's merge-train re-review (the sea; queued, reviewed head `d9001037`), nits:
  - `lab/src/wallpaper/gl/draw.ts` lines 217-220 on that head fall back to `job.glint ?? 0` and `job.haze ?? 0`, but the schema defaults are 0.7 and 0.5. No current path reaches the fallback (the sea's jobs always carry both). Use the defaults, or drop the fallback where the type guarantees the field.
  - No test asserts the schema's `only: {program: sea}` condition on `swell`, `glint`, `shininess` and `haze` directly (that the four are accepted for sea and absent from every other program's jobs). Add one beside `sea.test.ts`.

## Not in this ticket

The groove sun, `shafts`, the still-life layer and music scenes (`wallpaper-art-components`), generative styles, the picker and transitions.
