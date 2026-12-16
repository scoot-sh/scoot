# The lab's wallpaper engine

How the design lab draws, prices and checks a wallpaper scene, and how to
extend it. The scene format itself (every layer, param, default, range and
rule) is documented in the descriptions of
[`lab/src/wallpaper/scene.schema.json`](../lab/src/wallpaper/scene.schema.json);
using the lab is in [`lab/README.md`](../lab/README.md). Paths below are
relative to `lab/`.

## How GL layers reach the picture

The lab's live view and its export embed each GL bitmap in the SVG as a
WebP. The engine's headless harness (`scripts/bake.cjs`) can instead draw
a GL layer straight from its pixels onto the picture, between the SVG
layers below and above it, so one layer's buffers are live at a time and
no bitmap is encoded; a scene that draws a GL layer again inside other
markup (a water mirror after it, a duotone, pixelate or outline layer, a
`shadowed` layer over it), or a render smaller than the 1920x1080 design
on both axes (1680x1050, 1366x768), where Chromium samples an embedded
image differently from a canvas, embeds there too. The two paths composite
alike: `scripts/gl-determinism.cjs` holds each directly composited scene
to the same scene with its bitmaps embedded losslessly.

The same scene always bakes to the same bytes in one Chromium build on one
machine. [Determinism](#determinism) below says how that is checked.
`scripts/terrain-light-check.cjs` draws the golden and blue hours at their
params' extremes under afterglow and linen and fails when a case draws no
land or near-black land (a NaN in the lit shader renders black). In the page
on a real GPU a layer can differ in the last bit of a float from the bake
([`gl-layers-on-a-gpu`](../lab/src/fidelity/approximations/gl-layers-on-a-gpu.ts)).
The live SVG preview does not show a style chain; the raster the lab
paints and the baked WebP do
([`style-chain-bake-only`](../lab/src/fidelity/approximations/style-chain-bake-only.ts)).

The numbers are calibrated on SwiftShader, WebGL's software renderer, which
is how a box with no GPU runs it. A program's first draw in a page session
also compiles it, outside the estimate and the ceiling.

## The camera solver

The camera solver ([`src/wallpaper/solve.ts`](../lab/src/wallpaper/solve.ts))
is the closed-form framing a 3D layer uses to land a target on an anchor.
`solveFrame` takes a target's bounding sphere, a screen point in NDC
(`screenToNdc` converts design px), a size (0.18 to 0.45 of the output
height), the pitch (pinned to the horizon with `pitchFor`, so the SVG sky
and the 3D ground agree), the field of view and a viewing bearing, and
returns the camera position and yaw. `solveYaw` aims a camera that cannot
move. Both clamp a request that cannot be met (a non-finite input, a
target with no size, an anchor outside the frame, a target straight above
or behind the camera) and return a finite camera with an error sentence.
`terrain3d` does not use it (its valley is carved toward `valleyAt`
assuming a level camera, close enough to be invisible). A 3D layer calls the solver where it builds its GL job (its
`render` in `gl/prims.ts`), with the anchor's design-px point from
`resolvePos` in [`src/wallpaper/anchors.ts`](../lab/src/wallpaper/anchors.ts).

## Adding a shader program

A program writes either opaque color inside its band, as the current
programs do, or a density: premultiplied color with its own coverage, so its
thin parts let the layers behind show through (a mist between two
`ridges` layers). A new program declares which in
[`src/wallpaper/gl/programs.ts`](../lab/src/wallpaper/gl/programs.ts)
(`vec3 shade(vec2 p)` for color, `vec4 shadeA(vec2 p)` for density). It
can read the sun and the scene's horizon in design px (`uSun`,
`uHorizon`), and the prelude's `gnoiseD` and `fbmD`, which return the
noise's value and its gradient for normals and lighting without a second
sample, for about the cost of one evaluation.
`scripts/gl-determinism.cjs` checks both gradients against finite
differences, and that a density program's pixels stay valid
premultiplied.

## Adding a scene3d prop

The props are original procedural geometry (no models, textures or fonts); a new prop is one file in
[`src/wallpaper/gl/scene3d/props/`](../lab/src/wallpaper/gl/scene3d/props/) with
a test pinning its triangle count and geometry hash.

## Pricing a primitive

Every primitive's raster cost is an upper bound: no valid spec should draw
slower than its cost says, measured against canvas-sized blurs.
`lab/scripts/raster-fuzz.cjs` checks this over random valid specs
(`TYPES=`, `STYLE=`, `CHAIN=` narrow it to a layer type, the style layers
or the style chain); run it when you add or reprice a primitive. A new
primitive is priced at or above what it measures, never below.

## The G-buffer
A stage that needs the scene's structure (an outline along layer edges, a
paper shadow under each layer) reads the G-buffer: the scene drawn a second
time in ID mode into one more RGBA8 image, the size of the output. Per pixel:

| Channel | Holds |
|---|---|
| R | the layer's index in `layers` + 1; 0 where no solid layer is |
| G | depth, 0 far to 255 near: the sky is 0; the other solid layers share 1 to 255, each later one a step nearer; a `ridges` or `waves` layer takes one step per band; `terrain3d` and `scene3d` write their true view depth inside their step |
| B | the sub-index inside the layer: a ridge or wave band, a tree of a forest, a spire, a facet, a building's walls, roof and each window |
| A | coverage: 255 where a solid layer is, 0 where none is |

Only solid layers (land, sky, buildings, suns, water and the like) write
an ID; `lab.describeCatalog().styleChain.gbuffer` lists every layer type's
class. A `scene3d` layer's room and props are one ID; its window's glass is
a hole, so the sky and sun seen through it keep theirs. A `fill`, `waves`,
`water`, `terrain3d` or `scene3d` layer under 0.5 opacity is a tint and
writes none. Light and marks (glow, stars, patterns, shaders,
linework) write none, so a faint pattern never claims the canvas, and the
filters leave the IDs below them as they are. In ID mode a solid layer draws flat,
without its light, gradients or anti-aliasing, so an edge pixel holds one
ID; where Chromium anti-aliases a clip path anyway, the blended pixels are
resolved to the nearer layer's ID and the layer is marked `clipped` in the
ID list.

`layers` and `exceptLayers` scope any stage by it, and
`lab.wallpaperIdMap()` (`lab_wallpaper_id_map`) draws it for any scene, as a
false-color view (a hue per layer, lighter nearer, a dark line at every
edge) or as the raw bytes, with every ID and the share of the canvas it
covers. Look at it before scoping a stage.

A chain that reads the G-buffer costs more: 0.8 passes plus
the scene's solid layers priced again by the layer model, without their
light or mirror; a `terrain3d` reuses its mesh and adds a flat `COST.gl`
(1.4) for its ID bitmap. A scene with heavy solid layers can have no room
for one.

> **Symptom:** `style[0].layers[0]: layers[1] is a glow, which writes no ID`.
> A scope names only solid layers. Name the layer under the glow, or use
> `exceptLayers` to leave the solid layers around it out.

## Style stage checks

`scripts/quantize-check.cjs` checks the page's output against a CPU model
of the shader (`tests/chain/quantize-model.ts`) for every mode, dither and
cell. The blue-noise map is generated by our own void-and-cluster code
(`src/wallpaper/chain/stages/blue-noise.ts`); `node scripts/blue-noise.mjs`
writes the committed data, and a test regenerates it and compares.

`paper` (its costs are in the schema) prices its G-buffer reads at an
offset as two taps each (`FETCH_TAP`); at 1.7 passes with every part at 0,
that is the G-buffer and the ID raster alone. `scripts/paper-check.cjs`
checks it in the bake's browser: each part does
what its param's description says, every part at 0 leaves the image's bytes as they
were, the picture is the same at two sizes, and it repeats to the byte.

`scripts/film-check.cjs` checks `film` in the
bake's browser: each part does what its param's description says, every part at 0 leaves
the image's bytes as they were, and it repeats to the byte.

## Adding a style stage

1. Write `src/wallpaper/chain/stages/<type>.ts` exporting a `StageDef`
   (`src/wallpaper/chain/types.ts`), and add it to `SHIPPED_STAGES` in
   `src/wallpaper/chain/stages/index.ts`. The registry checks the
   definition at startup.
2. Declare `type` (camelCase), `class` (1 to 7, or a function of the
   params when a param moves it), `help`, `params` (the same `ParamDef`
   kinds as a layer's; colors are roles), `example`, and `addsNoise` if
   it adds grain or a dither. Do not declare `mix`, `quiet`, `region`,
   `layers` or `exceptLayers`: the runner owns them. A rule across params
   (`quantize`: `roles` or `ramp`, not both) goes in `check(params)`,
   which returns an error sentence or null. A stage that splits itself
   across classes (`film`: lens parts at 5, grain at 7) declares
   `lastClass(params)`, where it ends, and `split`: its two parts
   (`early(params)` and `late(params)`) and how an error words a fix,
   `clean(it)` to split it around a stage that belongs between and
   `noisy(it)` to drop its late part when another stage adds noise. The
   validator builds each fix it could offer (a move, or either stage's split
   or drop) as the chain it would give, and offers only the ones that leave
   that chain in order and within the pass budget.
3. A **point-wise** stage (`kind: "point"`) gives `taps(params, k)` and
   GLSL that defines `vec3 $apply(vec3 c, vec2 p, ivec2 ip, float hf)`:
   `c` is the color so far (sRGB 0..1), `p` the pixel in design px, `ip`
   the output pixel, `hf` the quiet weight. Multiply every high-frequency
   term by `hf`. A **convolution** stage (`kind: "convolution"`) gives
   `passes(params, k)`: each pass a `scale` (1, 0.5 or 0.25; the last at
   1), its `taps`, the earlier passes it `reads`, and GLSL defining
   `vec4 $pass(vec2 p, ivec2 ip, vec2 uv, float hf)` that samples `$src`,
   `$in` or `$p0`... with `tap()` (exact) or `tapUv()` (bilinear). Taps
   may grow with `k`; the number of passes must not (the planner refuses a
   stage whose pass count changes with the output size).
4. Prefix every top-level name the stage declares with `$`: uniforms,
   helper functions, constants (the runner renames them per pass, so two
   stages, or one stage twice, share a pass without colliding; the
   registry refuses a bare name). The pass declares `$mix`, `$quiet`,
   `$region`, `$seed`, `$scope`, `$src`, `$in` and `$p0`, `$p1`... for the
   stage itself, so the registry refuses a `$` name, table or uniform that
   takes one. `uniforms(params, ctx)` returns a value for each `$` uniform
   by its bare name; scale lengths by `ctx.k` and resolve colors with
   `ctx.color`. `$seed` (uint) is the stage's seed: the spec's seed plus
   7919 times its place in the chain plus one. Use the prelude's `sHash`
   for noise, integer pixel coordinates, constant loop bounds, and no
   clock. Fixed data too big for a uniform (a threshold map, a lookup
   table) goes in `tables`: RGBA8 bytes by name, declared in the GLSL as
   `uniform sampler2D $name;` and read with `texelFetch`. The runner
   uploads each once per renderer. Do not put it in a large GLSL `const`
   array: SwiftShader runs one many times slower.
5. A stage that reads the [G-buffer](#the-g-buffer) declares `gbuffer:
   true`, and its GLSL gets these from the prelude, each at a
   full-resolution pixel (a pass at another scale converts its `uv` with
   `gAt(uv)`): `gId(ip)` (the ID, R decoded by rounding), `gDepth(ip)`
   (0 far to 1 near), `gSub(ip)`, `gCover(ip)`, `gKey(ip)` (ID and
   sub-index in one int), `gEdge(ip, r)` (1 where a pixel `r` px away in
   any of 8 directions holds another layer or sub-index) and
   `gLayerEdge(ip, r)` (another layer only), and `gTexel(ip)` for the raw
   texel. A G-buffer read counts as a tap. The G-buffer comes from the
   scene, never from a stage's output: a stage that moves color (a print's
   misregistration) does not move it.
6. Declare honest `taps`: they price the stage. Run
   `CHAIN=only scripts/raster-fuzz.cjs`: its random chains draw from every
   registered stage with params across their ranges (`CHAIN=ids` for a
   stage that reads the G-buffer). Add the stage's costliest settings as
   `fuzz` (named `style` arrays; the fuzz runs each over a plain sky as the
   fixed case `<type>:<name>`). Run `scripts/gl-determinism.cjs` on a scene
   that uses it.
7. Test it in its own file under `tests/` (the fixture stages in
   `tests/chain/fixture-stages.ts` show the shapes), and run
   `scripts/style-check.cjs` (it compiles every registered stage twice in
   one chain), and `scripts/gbuffer-check.cjs` for a stage that reads the
   G-buffer.

## Places helpers

The lit windows come from a helper, not a layer:
[`src/wallpaper/places/lights.ts`](../lab/src/wallpaper/places/lights.ts)
(`litWindows`). Give it facades (a rect and a window width, in output
pixels) on one floor grid, the resolved light colors, the density and
`clusters`. It returns one path per color, one shared gradient per color
and one path of unlit windows. Every decision is an integer hash of (seed,
building, floor, column), so the result does not depend on the order the
buildings are drawn in. A new "places" primitive with lit windows uses it.

The cable curve is a shared helper (`src/wallpaper/places/catenary.ts`:
`catenary(from, to, sag, segments)`), also used by `rooftop`'s string of
bulbs.

## Checks for the Generate tab and the critique

`scripts/generate-check.cjs` checks the Generate tab's flow in a real Chromium on the
built lab (`CHROME=<chromium> node lab/scripts/generate-check.cjs lab/dist`,
as for [the WebMCP check](../lab/README.md#the-browser-check); CI's `lab` job runs it).

`lab/scripts/critique-calibrate.cjs` scores every shipped look's wallpaper
against the critique's image-metric limits (`ADVISORY` in
`src/critique/score.ts`); run it when you change a metric or a limit.

## Determinism

A scene draws to the same WebP every time, so a look exported from the lab
gives the same file wherever it is exported in one browser build. No
shipped look wears a scene (afterglow and linen wear photos), so nothing in
the repository is a baked scene to keep current; the checks below hold the
engine itself.

- **Nothing in the generator reads a clock or an unseeded random.** Every
  random draw comes from the scene's seed (`svg.ts` `rng`).
  [`tests/determinism-lint.test.ts`](../lab/tests/determinism-lint.test.ts) parses
  `src/wallpaper/`, `scripts/gl-determinism-scenes.ts` and `src/tokens/color.ts` and fails on any
  read of `Math.random`, `Date`, `performance.now`,
  `crypto.getRandomValues` or `crypto.randomUUID`, however it is spelled
  (`Math["random"]`, `performance?.now`, destructuring, an alias of `Math`).
  The only exceptions are the timing guards it lists, each with its reason.
- **The GL layers' geometry is pinned exactly, in `pnpm test`.**
  [`tests/geometry-golden.test.ts`](../lab/tests/geometry-golden.test.ts) hashes the
  terrain mesh (positions, indices, normals, camera pitch) as raw bytes for a
  fixed set of jobs and for a few small terrain scenes (every shape, a lit
  hour) and the looks, and every buffer a scene3d layer builds in JS for a
  room holding every prop (positions, normals,
  uvs, colors, baked AO, indices). It reports changed, new and removed jobs separately. Changed means
  the geometry moved; if you meant that, or for a new or removed scene, run
  `SCOOT_LAB_REBASELINE=1 pnpm vitest run tests/geometry-golden.test.ts`
  and commit `tests/fixtures/geometry-golden.json`.
- **The engine's harness refuses to run without WebGL2 on SwiftShader**
  (`scripts/bake.cjs`), or with a `CHROME` that is not an executable. It
  checks the renderer string before any GL job, so a missing context fails
  loudly instead of drawing a scene without its GL layers.
- **`scripts/gl-determinism.cjs`** renders its default scenes
  ([`scripts/gl-determinism-scenes.ts`](../lab/scripts/gl-determinism-scenes.ts):
  small hand-written inputs that between them draw every layer kind, shader
  program, terrain shape, style and hour, scene3d prop and shipped style
  stage; [`tests/gl-determinism-scenes.test.ts`](../lab/tests/gl-determinism-scenes.test.ts)
  fails when a new one has no scene, and pins each scene's specHash) under
  afterglow and linen, twice in one browser and once in a fresh one, at
  1920x1080. Each GL layer's RGBA, its encoded bitmap and the WebP must be
  identical all three times, and each scene whose GL layers are composited
  directly must pass the perceptual gates
  ([`src/wallpaper/perceptual.ts`](../lab/src/wallpaper/perceptual.ts), CIEDE2000:
  no pixel over 2 ΔE00, at most 0.1% of pixels over 1 ΔE00, and the bar
  band's luminance mean and stdev within 0.5%) against the same scene with
  its GL layers embedded losslessly.

The pinned toolchain is nixpkgs' Chromium at the flake's nixpkgs rev,
driven by the lab's locked `playwright-core`; `CHROME` names the binary.
SwiftShader compiles shaders for the CPU it runs on, so a machine with other
CPU features can draw other bytes.

CI's `lab-gl` job runs `gl-determinism.cjs` with the pinned Chromium
whenever something that decides a scene's pixels changes.
