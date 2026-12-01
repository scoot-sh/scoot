#!/usr/bin/env node
// Calibrate the raster cost model (src/wallpaper/cost.ts) against measured
// rasters. Not run in CI: it needs a browser, takes minutes, and its numbers
// are machine-specific.
//
//   pnpm --dir lab exec vite --port 5423 &   # the dev server
//   NODE_PATH=/path/to/node_modules node lab/scripts/raster-fuzz.cjs [URL]
//
// URL defaults to http://localhost:5423/. CHROME names a Chromium binary if
// Playwright's own is not installed. N (default 300) is how many random valid
// specs to measure, SEED (default 1) seeds the generator, OUT names a JSON
// file for the raw samples (with each one's cost-term features, for fitting),
// REPLAY names earlier OUT files whose worst samples to re-check.
//
// It generates random VALID specs across every primitive and param: random
// layer stacks, single-primitive stacks at extreme params (every number at
// its min or max, every option), filled up to the raster budget, with one or
// two mirroring water layers spliced in late (where they double the most).
// For each it times one raster of the scene's SVG at 1920x1080 (drawImage
// plus a one-pixel readback to force it; median of 3 seeds) and compares it
// with the validator's score. A scene with WebGL layers (shader, terrain3d)
// also times each layer's blocking GL draw (src/wallpaper/gl/draw.ts:
// drawJobSync, after the program's one-time compile) and adds it, then
// rasterizes the SVG with the bitmaps embedded, as the page does. The
// browser runs WebGL on SwiftShader, as the bake does. The bound it checks:
//
//   ratio = (measured_ms / score) / (blobs8_ms / blobs8_score) <= RATIO_MAX
//
// blobs8 (eight full-canvas blobs at the budget) is re-measured every 25
// samples, and each sample is judged against the nearest reference, so the
// box's load (concurrent builds) cancels out. With every valid spec within
// RATIO_MAX of blobs8's ms per pass, the slowest valid spec rasterizes in at
// most RATIO_MAX x blobs8's time. The reviewer's attack specs (B-2b) are
// fixed cases: each must be refused, or valid within the bound.
//
// Recorded fit, 2026-11-28 (4 vCPU container under concurrent cargo builds,
// headless Chrome, software raster), with COST as in cost.ts and
// LIMITS.raster = 8.5. blobs8 scores 8.32 and took 494-686 ms raw over the
// runs (about 72 ms per pass).
//   N=300 SEED=4: ratio median 0.23, p90 0.50, max 0.94; slowest valid spec
//     527 ms raw = 0.95x blobs8 (22 ridges, raster 8.44).
//   REPLAY of the 45 worst samples of three earlier runs (fit in progress):
//     max 1.08 (8 textures, raster 8.2, 522 ms), then 1.00 (#275: blobs,
//     waves, patterns), 0.95 (4 blobs + 2 water, 546 ms).
//   Fixed cases: all of the reviewer's B-2b specs refused (pattern22+2 water
//     81.6, sun22+2 water 101.8, ridges22+2 water 99.3, pattern24 21.8,
//     glow22+2 water 14.7, mix22+2 water 94.6, ridges+7 shadows 18.1);
//     valid: pattern24 without fade 0.55-0.57, textures8 0.80,
//     textures3+water+texture 0.62-0.67.
// The runs below predate the removal of the caustics program (2026-12-01,
// for its license): its fixed case is gone, and their random samples could
// still draw it.
// WebGL layers, recorded 2026-11-30 (8 vCPU box shared with cargo builds,
// headless Chrome 151, WebGL on SwiftShader; blobs8 542-750 ms raw):
//   GL=only N=80 SEED=7: ratio median 0.37, p90 0.66, max 1.06 (#6, 16 skies
//     and 6 textures: an SVG sample); the highest GL samples 0.89 (2 shaders),
//     0.82 (warp), 0.74 (terrain3d + 23 buildings).
//   N=200 SEED=11 (every primitive): GL samples at most 1.17 (terrain3d,
//     aurora, 2 skies).
//   GL fixed cases: warp6 0.79-0.84, contours6 0.78-0.81, mesh6 0.86-0.99,
//     terrain400_8 0.71-0.94, terrain400_wire 0.73-0.87, mesh6_terrain
//     0.67-0.71; terrain400_low (amp 40) is refused
//     since the overdraw term (amp 40 over scale 2 measured 1968 ms at
//     detail 400 against 311 ms at the default amp and scale).
//   On this box the SVG fit's own worst cases run over the bound with or
//   without GL code: textures8 1.45-1.61 and textures3_w_t 1.10-1.42 on this
//   branch, 1.46 and 1.21 on unmodified main (bb95e990), and one N=200
//   sample of 4 lowpoly, 8 blobs and 12 cypresses at 1.94. COST's SVG
//   coefficients are unchanged here; refitting them for this box is not
//   part of the GL work.
// Review round (2026-11-30): a narrow, low camera over far, unflattened land
// (terrain_far_*) measured 1.05-1.23 against the amp/scale-only model, so
// the terrain cost gained a framing factor (plains, fov, depth, camera
// height, a numeric horizon, wireframe) and a higher raster and vertex
// price. GL=only N=10 at a load under 2.5 (blobs8 534-617 ms): warp6 0.87,
// contours6 0.77, mesh6 0.79, terrain400_8 0.71,
// terrain_far_300 0.96, terrain_far_wire_300 0.81, terrain_far_100 0.90;
// the costliest framings at detail 400 are refused. GL=only N=80 at a load
// of 5-10 (blobs8 819-943 ms): GL cases up to 1.38, one random sample 1.69:
// SwiftShader spreads over every core and the reference blur does not, so
// contention inflates GL ratios. An N=80 run at a load under 3 with
// terrainPixel 1.3: random max 0.96.
// Second review round: the framing discounts inverted under a low camera
// over steep land (terrain_low_steep measured 1.43-1.49 at 8.50), so they
// are gone: every terrain is priced at its costliest framing, and
// terrainSteep went from 0.33 to 0.45 after GL=framing found steep land
// under a narrow, deep view at 1.28 (amp 18.2, scale 4, detail 160,
// contour, facets). GL=framing N=80 SEED=4 with REPLAY of the first search,
// load 1.56-2.31, blobs8 509-544 ms: max 0.85 (first 0.90); fixed GL cases
// 0.56-0.95; the reviews' framings at detail 400 refused (12.7-21.2).
// Style and filter layers, recorded 2026-12-01 (4 vCPU box, headless
// Chromium 158, load 1.0-2.6, blobs8 502-580 ms raw), at 4954341e:
//   STYLE=only N=80 SEED=21: median 0.26, p90 0.69, max 0.90 (outline +
//     23 stars). STYLE=only N=120 SEED=41 with REPLAY of that run: median
//     0.27, p90 0.82, max 1.04 (one 12 px outline); replayed 0.84-0.96.
//   Fixed cases: duotone4 0.58, duotone3 0.66, pixelate4 0.70, pixelate96
//     0.87, pixelate4_nosmooth 0.74, pixelate4_color 0.41, outline12 0.83,
//     outline2 0.69, pixelate_blobs 0.89, wraps3 0.81, linework3_hatch12
//     0.60, linework5_hatch12_w5 0.83, linework_w05 0.27, linework_w8_h0
//     0.50, emblem24 0.17, emblem8 0.15, fill24 0.41; pixelate3,
//     outline3_12, wraps3_w2, pixelate_w, outline_terrain,
//     linework_hatch12 and linework_nognd refused. Before the linework
//     stroke term, six hatched layers at width 8 measured 1.96-2.45 (a long
//     wide polyline stroke costs far more than its coverage).
//   N=200 SEED=31 (every primitive): max 2.00 and 1.36, both SVG-only specs
//     with no style layer (24 ridges at raster 0.69, 82-92 ms; 8 thin tall
//     blobs and a mirror, 725-779 ms); both reproduce on main 0f4b0bbd
//     (1.90, 1.37). Filed as docs/backlog/core/raster-cost-svg-refit.md.
// The style chain (src/wallpaper/chain/), recorded 2026-12-01 (4 vCPU box,
// headless Chromium, WebGL on SwiftShader, idle but for this script), with
// the fixture stages:
//   styleTap 0.06: CHAIN=only N=80 SEED=3 (blobs8 547-689 ms): random
//     median 0.72, p90 0.91, max 1.10; fixed style_blur16 1.29 (509 ms at
//     5.05; a two-pass 33-tap blur measured 308 ms in another idle run), the
//     rest 0.67-0.89. nnls: styleTap 0.058, styleBase 0.
//   styleTap 0.07 (shipped): CHAIN=only N=80 SEED=5: median 0.58, p90 0.85,
//     max 1.00 (an outline plus five stages at raster 8.48); fixed
//     style_invert 0.54, style_merged4 0.60, style_blur16 0.92,
//     style_blur1x6 0.77, style_halfsoft 0.62; style_blur16x2 and
//     style_blobs4_blur16 refused. nnls: styleTap 0.059, styleBase 0.
//   styleBase 0.45 is kept from the measured fixed part, which nnls cannot
//   separate (every sample has exactly one): an invert at 1920x1080, canvas
//   read and write included, takes 36 ms in style-check.cjs, about 0.5 of
//   blobs8's ms per pass, against a priced 0.45 + 3 taps x 0.07 = 0.66.
// The G-buffer (COST.gbuffer), recorded 2026-12-01 (4 vCPU box shared with
// other agents' browsers, load 2.7 to 4.8; blobs8 549-692 ms raw):
//   CHAIN=ids N=60 SEED=7 at gbuffer 0.5: median 0.76, p90 1.15, max 1.28
//     (#3 rings, spires and idedge + halfsoft at raster 2.66, 243 ms) and
//     1.27 (#15, raster 2.41): cheap scenes, where the fixed part dominates.
//     Fixed: style_invert 0.57, gbuf_sky 0.62 (75 ms against 40 ms without
//     the G-buffer), gbuf_forest8 0.65, gbuf_ridges_water 0.65, gbuf_peaks12
//     0.23; gbuf_terrain and gbuf_terrain_steep refused. Shipped 0.8.
// What the fit changed, worst offender first: the earlier model costed only
// blurs (pattern masks, sun bands, mist gradients and glows were free); then
// aurora rays overlap (costed by their own area, not the curtain's box: 1.42
// first measured), a drop shadow costs 2.4 blurs over its input's box (7
// nested shadows measured 168 ms each), a texture's noise ignores its clip,
// and inverted halftones fill every cell (1.05). The NNLS cross-check fits
// lower coefficients than COST everywhere (base 0.09, gradient 0.06, pattern
// 0.07, mask 0.11, blur 0.15 of a pass per canvas, ...): COST is a bound, not
// a mean. The 20 highest ratios (CONFIRM) are re-measured between two fresh
// references, against load spikes (an earlier run read one sample at 174 ms,
// then 55).

const URL_ = process.argv[2] ?? "http://localhost:5423/"
const N = Number(process.env.N ?? 300)
const SEED = Number(process.env.SEED ?? 1)
const RATIO_MAX = Number(process.env.RATIO_MAX ?? 1.25)
// GL=only: random specs that each hold one or two GL layers (spliced into
// a random stack), for calibrating the GL terms.
const GL_ONLY = process.env.GL === "only"
// GL=framing: a joint random search over a terrain's framing (camera
// height, depth, fov, horizon, plains, style, scale) at 8 ridged octaves,
// each at a random detail and an amp drawn uniformly up to the largest the
// budget accepts there.
const GL_FRAMING = process.env.GL === "framing"
// STYLE=only: random specs that each hold one or two of the flat, line-art
// and filter layers (fill, emblem, linework, duotone, pixelate, outline),
// for calibrating their terms.
const STYLE_ONLY = process.env.STYLE === "only"
const STYLE_TYPES = ["fill", "emblem", "linework", "duotone", "pixelate", "outline"]
// CHAIN=only: random specs that each carry a style chain (src/wallpaper/chain/)
// over a random stack, for calibrating COST.styleBase and COST.styleTap. The
// chains draw from every registered stage (lab.describeCatalog().styleChain:
// the shipped stages and the fixture stages, tests/chain/fixture-stages.ts),
// except one that reads the G-buffer, with params from each stage's ranges.
// The fixture stages are registered in the page in every mode (the fixed
// chain cases below use them); no shipped scene can name them. A stage's own
// `fuzz` chains (StageDef.fuzz) join the fixed cases as `<type>:<name>`.
const CHAIN_ONLY = process.env.CHAIN === "only" || process.env.CHAIN === "ids"
// CHAIN=ids: the same, each chain also reading the G-buffer (a stage scoped
// to layers, or the idedge fixture), for calibrating COST.gbuffer.
const CHAIN_IDS = process.env.CHAIN === "ids"

const rep = (n, f) => Array.from({ length: n }, (_, i) => f(i))
const W = { type: "water", y: 0.3, mirror: 1, ripple: 2 }
const blob = (x) => ({ type: "blob", x, y: 0.5, rx: 2400, ry: 2400, blur: 300 })
const REFERENCE = { version: 1, layers: rep(8, (i) => blob(i / 8)) }

// The reviewer's specs (B-2b), and the earlier worst cases, as fixed cases.
const FIXED = {
  pattern22_w2: { version: 1, layers: [...rep(22, (i) => ({ type: "pattern", kind: i % 2 ? "hatch" : "dots", step: 4, size: 30, angle: 17 + i, opacity: 0.3, fade: "center" })), W, W] },
  pattern22_nofade_w2: { version: 1, layers: [...rep(22, (i) => ({ type: "pattern", kind: i % 2 ? "hatch" : "dots", step: 4, size: 30, angle: 17 + i, opacity: 0.3, fade: "none" })), W, W] },
  pattern22_step120_w2: { version: 1, layers: [...rep(22, () => ({ type: "pattern", kind: "dots", step: 120, size: 1, opacity: 0.3, fade: "center" })), W, W] },
  pattern24: { version: 1, layers: rep(24, (i) => ({ type: "pattern", kind: i % 2 ? "hatch" : "dots", step: 4, size: 30, angle: 17 + i, opacity: 0.3, fade: "center" })) },
  pattern24_nofade: { version: 1, layers: rep(24, (i) => ({ type: "pattern", kind: i % 2 ? "hatch" : "dots", step: 4, size: 30, angle: 17 + i, opacity: 0.3, fade: "none" })) },
  sun22_w2: { version: 1, layers: [...rep(22, (i) => ({ type: "sun", x: i / 22, y: 0.5, r: 600, halo: 6, bands: 14, halftone: "accent" })), W, W] },
  sun22_nohalf_w2: { version: 1, layers: [...rep(22, (i) => ({ type: "sun", x: i / 22, y: 0.5, r: 600, halo: 6, bands: 14 })), W, W] },
  sun24: { version: 1, layers: rep(24, (i) => ({ type: "sun", x: i / 24, y: 0.5, r: 600, halo: 6, bands: 14, halftone: "accent" })) },
  ridges22_w2: { version: 1, layers: [...rep(22, () => ({ type: "ridges", count: 8, amp: 500, mist: 1, roughness: 1, top: 0.1, bottom: 1 })), W, W] },
  glow22_w2: { version: 1, layers: [...rep(22, (i) => ({ type: "glow", x: i / 22, y: 0.5, rx: 2400, ry: 2400, opacity: 0.3 })), W, W] },
  mix22_w2: {
    version: 1,
    layers: [
      ...rep(7, (i) => ({ type: "pattern", kind: "hatch", step: 4, size: 30, angle: 17 + i, opacity: 0.3, fade: "center" })),
      ...rep(8, (i) => ({ type: "sun", x: i / 8, y: 0.5, r: 600, halo: 6, bands: 14, halftone: "accent" })),
      ...rep(7, () => ({ type: "ridges", count: 8, amp: 500, mist: 1, roughness: 1, top: 0.1, bottom: 1 })),
      W,
      W,
    ],
  },
  textures8: { version: 1, layers: rep(8, () => ({ type: "texture", scale: 0.9, stretch: 10, opacity: 0.5 })) },
  textures3_w_t: { version: 1, layers: [...rep(3, () => ({ type: "texture", scale: 0.9, opacity: 0.5 })), W, { type: "texture", scale: 0.9, opacity: 0.5 }] },
  ridges_shadow7: { version: 1, layers: [{ type: "ridges", count: 8, amp: 500, mist: 1, top: 0.1, bottom: 1 }, ...rep(7, () => ({ type: "shadowed", blur: 60, dy: 80, opacity: 1 }))] },
  halftone6_blobs7: { version: 1, layers: [{ type: "halftone", step: 6, dot: 40, reach: 2600 }, ...rep(7, (i) => blob(i / 7))] },
  columns8: { version: 1, layers: rep(8, () => ({ type: "columns", from: -0.5, to: 1.5, top: -0.5, bottom: 1.5, count: 40, blur: 60, opacity: 0.4 })) },
  aurora8: { version: 1, layers: rep(8, () => ({ type: "aurora", from: -0.5, to: 1.5, y: "horizon", wave: 300, height: 900, rays: 260 })) },
  halftone8_w2: { version: 1, layers: [{ type: "halftone", step: 8, dot: 40, reach: 2600 }, W, W] },
  rings22_w2: { version: 1, layers: [...rep(22, () => ({ type: "rings", r: 1600, step: 2, count: 40, width: 20, opacity: 1 })), W, W] },
  mix_tex_shadow_w2: { version: 1, layers: [{ type: "texture", opacity: 0.5 }, { type: "shadowed", blur: 60 }, W, { type: "texture", below: 0.5 }, W] },
  blobs9: { version: 1, layers: rep(9, (i) => blob(i / 9)) },
  blobs12_w2: { version: 1, layers: [...rep(12, (i) => blob(i / 12)), W, W] },
  // WebGL layers at their most expensive params, alone, paired, and under the rest of the budget.
  warp6: { version: 1, layers: [{ type: "shader", program: "warp", octaves: 6 }] },
  contours6: { version: 1, layers: [{ type: "shader", program: "contours", octaves: 6, lines: 80, lineWidth: 6 }] },
  mesh6: { version: 1, layers: [{ type: "shader", program: "mesh", octaves: 6, colors: ["bg", "accent", "glow", "paper", "sky-top"] }] },
  terrain400_8: { version: 1, layers: [{ type: "terrain3d", detail: 400, octaves: 8, ridged: 1, facets: true }] },
  terrain400_wire: { version: 1, layers: [{ type: "terrain3d", detail: 400, octaves: 8, ridged: 1, style: "wireframe", grid: 0.2, lineWidth: 4 }] },
  terrain400_low: { version: 1, layers: [{ type: "terrain3d", detail: 400, octaves: 8, ridged: 1, height: 0.1, fov: 100, horizon: 0.05, depth: 200, amp: 40 }] },
  // The review's framings (a narrow, low camera over far, unflattened land):
  // the overdraw that terrainFraming prices.
  terrain_far_narrow: { version: 1, layers: [{ type: "terrain3d", detail: 400, octaves: 8, ridged: 1, amp: 9.8, scale: 14, height: 2, fov: 20, horizon: 0.3, depth: 200, plains: 0, valley: 0 }] },
  terrain_far_h4: { version: 1, layers: [{ type: "terrain3d", detail: 400, octaves: 8, ridged: 1, amp: 9.8, scale: 14, height: 4, fov: 20, horizon: 0.2, depth: 200, plains: 0, valley: 0 }] },
  terrain_far_facets: { version: 1, layers: [{ type: "terrain3d", detail: 400, octaves: 8, ridged: 1, amp: 9.8, scale: 14, height: 2, fov: 30, horizon: 0.3, depth: 200, plains: 0, valley: 0, facets: true }] },
  terrain_far_contour: { version: 1, layers: [{ type: "terrain3d", detail: 400, octaves: 8, ridged: 1, amp: 9.8, scale: 14, height: 2, fov: 20, horizon: 0.3, depth: 200, plains: 0, valley: 0, style: "contour", grid: 0.2 }] },
  terrain_far_oct1: { version: 1, layers: [{ type: "terrain3d", detail: 400, octaves: 1, ridged: 1, amp: 9.8, scale: 14, height: 2, fov: 20, horizon: 0.3, depth: 200, plains: 0, valley: 0 }] },
  terrain_far_300: { version: 1, layers: [{ type: "terrain3d", detail: 300, octaves: 8, ridged: 1, amp: 9.8, scale: 14, height: 2, fov: 20, horizon: 0.3, depth: 200, plains: 0, valley: 0 }] },
  terrain_far_wire_300: { version: 1, layers: [{ type: "terrain3d", detail: 300, octaves: 4, ridged: 1, amp: 9.8, scale: 14, height: 2, fov: 20, horizon: 0.3, depth: 200, plains: 0, valley: 0, style: "wireframe", grid: 0.2, lineWidth: 4 }] },
  terrain_far_100: { version: 1, layers: [{ type: "terrain3d", detail: 100, octaves: 8, ridged: 1, amp: 9.8, scale: 14, height: 2, fov: 20, horizon: 0.3, depth: 200, plains: 0, valley: 0 }] },
  // The re-review's low camera over steep land (the framing discounts inverted there).
  terrain_low_steep: { version: 1, layers: [{ type: "terrain3d", detail: 400, octaves: 8, ridged: 1, valley: 0, height: 0.1, depth: 25, fov: 20, horizon: 1.5, plains: 1, scale: 2, amp: 7.3 }] },
  terrain_low_steep_f100: { version: 1, layers: [{ type: "terrain3d", detail: 400, octaves: 8, ridged: 1, valley: 0, height: 0.1, depth: 25, fov: 100, horizon: 1.5, plains: 0, scale: 2, amp: 7.3 }] },
  terrain_low_steep_d50: { version: 1, layers: [{ type: "terrain3d", detail: 400, octaves: 8, ridged: 1, valley: 0, height: 0.1, depth: 50, fov: 20, horizon: 1.5, plains: 0, scale: 2, amp: 3.3 }] },
  terrain_low_steep_150: { version: 1, layers: [{ type: "terrain3d", detail: 150, octaves: 8, ridged: 1, valley: 0, height: 0.1, depth: 25, fov: 20, horizon: 1.5, plains: 1, scale: 2, amp: 7.3 }] },
  // The third review's: moderate steepness at the highest detail the budget
  // allows with a low camera (priced 8.50; measured 1.00-1.18 over 7 runs at
  // load 2.3-3.4, the horizon 0.3 variant 1.02-1.05).
  terrain_steep3_212: { version: 1, layers: [{ type: "terrain3d", octaves: 8, ridged: 1, valley: 0, scale: 8, amp: 20, detail: 212, height: 0.1, fov: 20, depth: 200, horizon: 0.5, plains: 0 }] },
  terrain_steep3_212_hz03: { version: 1, layers: [{ type: "terrain3d", octaves: 8, ridged: 1, valley: 0, scale: 8, amp: 20, detail: 212, height: 0.1, fov: 20, depth: 200, horizon: 0.3, plains: 0 }] },
  terrain_low_hz03_220: { version: 1, layers: [{ type: "terrain3d", detail: 220, octaves: 8, ridged: 1, valley: 0, height: 0.1, depth: 200, fov: 20, horizon: 0.3, plains: 0, scale: 2, amp: 2 }] },
  mesh6_terrain: { version: 1, layers: [{ type: "shader", program: "mesh", octaves: 1 }, { type: "terrain3d", detail: 300, octaves: 5 }] },
  shader2_w2: { version: 1, layers: [{ type: "shader", program: "mesh", octaves: 1 }, { type: "shader", program: "mesh", octaves: 1, opacity: 0.5 }, W, W] },
  // Filter layers (duotone, pixelate, outline: each wraps everything below
  // it) at their costliest params, alone, stacked to the limit, over the
  // rest of the budget and under mirrors; and the flat and line-art layers.
  duotone4: { version: 1, layers: [{ type: "sky" }, { type: "duotone", colors: ["ground", "mid", "glow", "sun"], amount: 0.5 }] },
  duotone3: { version: 1, layers: [{ type: "sky" }, ...rep(3, () => ({ type: "duotone", colors: ["ground", "mid", "glow", "sun"], amount: 0.5 }))] },
  pixelate4: { version: 1, layers: [{ type: "sky" }, { type: "pixelate", cell: 4, smooth: 1, dither: 1, colors: ["ground", "near", "mid", "far", "haze", "horizon", "glow", "sun"] }] },
  pixelate96: { version: 1, layers: [{ type: "sky" }, { type: "pixelate", cell: 96, smooth: 1, dither: 1 }] },
  pixelate4_nosmooth: { version: 1, layers: [{ type: "sky" }, { type: "pixelate", cell: 4, smooth: 0, dither: 1 }] },
  pixelate4_color: { version: 1, layers: [{ type: "sky" }, { type: "pixelate", cell: 4, smooth: 1, mode: "color" }] },
  pixelate3: { version: 1, layers: [{ type: "sky" }, ...rep(3, (i) => ({ type: "pixelate", cell: [4, 23, 96][i], smooth: 1, dither: 1 }))] },
  outline12: { version: 1, layers: [{ type: "sky" }, { type: "ridges", count: 8 }, { type: "outline", weight: 12, threshold: 0.01 }] },
  outline2: { version: 1, layers: [{ type: "sky" }, { type: "ridges", count: 8 }, { type: "outline", weight: 2, ground: "none" }] },
  outline3_12: { version: 1, layers: [{ type: "sky" }, ...rep(3, () => ({ type: "outline", weight: 12, threshold: 0.01 }))] },
  wraps3_w2: { version: 1, layers: [{ type: "sky" }, { type: "pixelate", cell: 4, smooth: 1, dither: 1 }, W, { type: "outline", weight: 12 }, { type: "duotone", amount: 0.5 }, W] },
  pixelate_blobs: { version: 1, layers: [blob(0.2), blob(0.8), { type: "pixelate", cell: 4, smooth: 1, dither: 1 }, blob(0.4)] },
  wraps3: { version: 1, layers: [{ type: "sky" }, { type: "duotone", amount: 0.5 }, { type: "pixelate", cell: 4, smooth: 0, dither: 1 }, { type: "outline", weight: 2 }] },
  pixelate_w: { version: 1, layers: [{ type: "sky" }, { type: "ridges", count: 8 }, { type: "pixelate", cell: 4, smooth: 1, dither: 1 }, W] },
  linework3_hatch12: { version: 1, layers: [{ type: "ridges", count: 8, amp: 500, top: 0.1, bottom: 1 }, ...rep(3, () => ({ type: "linework", ground: "bg", hatch: 12, spacing: 3, width: 8 }))] },
  linework5_hatch12_w5: { version: 1, layers: [{ type: "ridges", count: 8, amp: 500, top: 0.1, bottom: 1 }, ...rep(5, () => ({ type: "linework", ground: "none", hatch: 12, spacing: 3, width: 5 }))] },
  outline_terrain: { version: 1, layers: [{ type: "sky" }, { type: "terrain3d", detail: 220, octaves: 5 }, { type: "outline", weight: 12, threshold: 0.01 }] },
  emblem24: { version: 1, layers: rep(24, (i) => ({ type: "emblem", kind: ["planet", "sun", "peak", "arch", "wave", "tree", "sprout"][i % 7], x: (i % 6) / 6, y: 0.5, size: 600, shadow: "black", dx: 120, dy: 120 })) },
  fill24: { version: 1, layers: rep(24, () => ({ type: "fill", opacity: 0.5 })) },
  linework_hatch12: { version: 1, layers: [{ type: "ridges", count: 8, amp: 500, top: 0.1, bottom: 1 }, ...rep(6, () => ({ type: "linework", ground: "bg", hatch: 12, spacing: 3, width: 8 }))] },
  linework_w05: { version: 1, layers: [{ type: "ridges", count: 8, amp: 500, top: 0.1, bottom: 1 }, ...rep(6, () => ({ type: "linework", ground: "bg", hatch: 12, spacing: 3, width: 0.5 }))] },
  linework_w8_h0: { version: 1, layers: [{ type: "ridges", count: 8, amp: 500, top: 0.1, bottom: 1 }, ...rep(6, () => ({ type: "linework", ground: "bg", hatch: 0, width: 8 }))] },
  linework_nognd: { version: 1, layers: [{ type: "ridges", count: 8, amp: 500, top: 0.1, bottom: 1 }, ...rep(6, () => ({ type: "linework", ground: "none", hatch: 12, spacing: 3, width: 8 }))] },
  emblem8: { version: 1, layers: rep(8, (i) => ({ type: "emblem", kind: ["planet", "sun", "peak", "arch", "wave", "tree", "sprout", "planet"][i], x: i / 8, y: 0.5, size: 600, shadow: "black", dx: 120, dy: 120 })) },
  terrain_blobs: { version: 1, layers: [{ type: "terrain3d", detail: 120, octaves: 3, ridged: 0 }, blob(0.2), blob(0.7), blob(0.5), W] },
  // Style chains (fixture stages) over a plain sky: the fixed part, merged
  // point-wise stages, convolution taps at their largest, a half-scale pass,
  // and a chain at the budget over blobs.
  style_invert: { version: 1, grain: 0, layers: [{ type: "sky" }], style: [{ type: "invert" }] },
  style_merged4: { version: 1, grain: 0, layers: [{ type: "sky" }], style: [{ type: "tint" }, { type: "invert", mix: 0.5 }, { type: "posterize" }, { type: "speckle" }] },
  style_blur16: { version: 1, grain: 0, layers: [{ type: "sky" }], style: [{ type: "boxblur", radius: 16 }] },
  style_blur16x2: { version: 1, grain: 0, layers: [{ type: "sky" }], style: [{ type: "boxblur", radius: 16 }, { type: "boxblur", radius: 16 }] },
  style_blur1x6: { version: 1, grain: 0, layers: [{ type: "sky" }], style: rep(6, () => ({ type: "boxblur", radius: 1 })) },
  style_halfsoft: { version: 1, grain: 0, layers: [{ type: "sky" }], style: [{ type: "halfsoft" }] },
  style_blobs4_blur16: { version: 1, grain: 0, layers: rep(4, (i) => blob(i / 4)), style: [{ type: "boxblur", radius: 16 }, { type: "speckle" }] },
  // The G-buffer (COST.gbuffer): a scope over a bare sky, dense solid layers drawn twice, a terrain's ID draw.
  gbuf_sky: { version: 1, grain: 0, layers: [{ type: "sky" }], style: [{ type: "invert", layers: "solid" }] },
  gbuf_forest8: { version: 1, grain: 0, layers: [{ type: "sky" }, ...rep(8, (i) => ({ type: "forest", on: "y", y: 0.5 + i * 0.06, min: 6, max: 40, density: 3 }))], style: [{ type: "idedge" }] },
  gbuf_ridges_water: { version: 1, grain: 0, layers: [{ type: "sky" }, { type: "sun", halo: 4, bands: 8 }, { type: "ridges", count: 8, mist: 1 }, { type: "water", mirror: 1 }, { type: "ridges", count: 8, top: 0.8 }], style: [{ type: "idedge" }] },
  gbuf_peaks12: { version: 1, grain: 0, layers: [{ type: "sky" }, ...rep(12, (i) => ({ type: "peak", x: i / 12, width: 2400 }))], style: [{ type: "invert", exceptLayers: "solid" }] },
  gbuf_terrain: { version: 1, grain: 0, layers: [{ type: "sky" }, { type: "terrain3d" }], style: [{ type: "idedge" }] },
  gbuf_terrain_steep: { version: 1, grain: 0, layers: [{ type: "sky" }, { type: "terrain3d", detail: 300, amp: 20, scale: 10 }], style: [{ type: "idprobe" }] },
}

// --- in the page --------------------------------------------------------------------

async function pageSetup() {
  const [S, K, R, P, G, J] = await Promise.all([
    import("/src/wallpaper/spec.ts"),
    import("/src/wallpaper/catalog.ts"),
    import("/src/wallpaper/render.ts"),
    import("/src/wallpaper/palette.ts"),
    import("/src/wallpaper/gl/draw.ts"),
    import("/src/wallpaper/gl/jobs.ts"),
  ])
  const [Y, F, Reg] = await Promise.all([import("/src/wallpaper/chain/run.ts"), import("/tests/chain/fixture-stages.ts"), import("/src/wallpaper/chain/registry.ts")])
  F.registerFixtureStages()
  // COST from spec.ts itself: a separate import of cost.ts can be a second
  // module instance under the dev server (after an edit), which the
  // validator would not read.
  const C = { COST: S.COST }
  const pal = P.derivePalette({ background: "#14161c", foreground: "#e6e1d6", accent: "#e0a458", polarity: "dark" })
  const geo = R.defaultGeometry(1920, 1080)
  const canvas = document.createElement("canvas")
  canvas.width = 1920
  canvas.height = 1080
  const ctx = canvas.getContext("2d", { willReadFrequently: false })
  // One raster of a validated spec at `seed`: its GL layers' draws (timed,
  // each after its program compiled once), then decode, then time drawImage
  // plus a one-pixel readback (which forces the draw), then its style chain
  // (timed as the page times it, a pass's first compile left out).
  const once = async (spec, seed) => {
    const full = { ...spec, seed }
    let r = R.renderSpec(full, pal, geo)
    let glMs = 0
    if (r.gl.jobs.length) {
      const bitmaps = new Map()
      for (const job of r.gl.jobs) {
        // A G-buffer's terrain ID bitmap (a chain that reads the G-buffer) draws apart, losslessly.
        const d = await G.drawJob(job)
        glMs += d.ms
        bitmaps.set(J.jobKey(job), d.url)
      }
      r = R.renderSpec(full, pal, geo, undefined, undefined, (job) => bitmaps.get(J.jobKey(job)) ?? null)
    }
    const img = new Image()
    img.src = R.svgDataUrl(r.svg)
    await img.decode()
    ctx.clearRect(0, 0, 1920, 1080)
    const t = performance.now()
    ctx.drawImage(img, 0, 0)
    ctx.getImageData(0, 0, 1, 1)
    const svgMs = performance.now() - t
    // The G-buffer's ID image decodes off the clock (as the page decodes it); its draw is timed in styleCanvas.
    return glMs + svgMs + (r.style ? Y.styleCanvas(canvas, r.style, await Y.idImage(r.style)).ms : 0)
  }
  // The cost-term features: the score with one COST coefficient at 1, the rest 0.
  // The style terms come from the validator (rasterCost prices layers only).
  const keys = Object.keys(C.COST)
  const STYLE_KEYS = ["styleBase", "styleTap", "gbuffer"]
  const features = (spec) => {
    const saved = { ...C.COST }
    const out = {}
    try {
      for (const k of keys) {
        for (const j of keys) C.COST[j] = j === k ? 1 : 0
        out[k] = STYLE_KEYS.includes(k) ? (spec.style ? S.validateSpec(spec).raster : 0) : S.rasterCost(spec.layers)
      }
    } finally {
      Object.assign(C.COST, saved)
    }
    return out
  }
  window.__fuzz = {
    S,
    K,
    // Every registered stage's own fixed cases, each chain over a plain sky.
    stageCases: () => {
      const out = {}
      for (const d of Reg.allStages())
        for (const [name, style] of Object.entries(d.fuzz ?? {})) out[`${d.type}:${name}`] = { version: 1, grain: 0, layers: [{ type: "sky" }], style }
      return out
    },
    cost: { ...C.COST },
    roles: [...P.ROLES],
    validate: (spec) => {
      const v = S.validateSpec(spec)
      return { ok: !!v.spec, raster: v.raster, errors: v.errors.slice(0, 3), spec: v.spec }
    },
    measure: async (spec, runs = 3) => {
      const v = S.validateSpec(spec)
      const full = v.spec ?? spec
      const ms = []
      for (let k = 0; k < runs; k++) ms.push(await once(full, (spec.seed ?? 1) + 11 + k))
      ms.sort((a, b) => a - b)
      return { ok: !!v.spec, raster: v.raster, ms: ms[Math.floor(ms.length / 2)], all: ms.map(Math.round), features: features(full) }
    },
  }
}

// Random valid specs, generated in the page from the live catalog.
async function pageGenerate([n, seed, glOnly, framing, styleOnly, styleTypes, chainOnly, chainIds]) {
  const { S, K, roles } = window.__fuzz
  let a = seed >>> 0
  const rnd = () => {
    a = (a + 0x6d2b79f5) >>> 0
    let t = a
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
  const pick = (xs) => xs[Math.floor(rnd() * xs.length)]
  // A param value: mostly an extreme (where costs peak), sometimes anywhere.
  const value = (def, extreme) => {
    const e = extreme ?? rnd() < 0.7
    switch (def.kind) {
      case "number":
      case "int": {
        let v = e ? (rnd() < 0.5 ? def.min : def.max) : def.min + rnd() * (def.max - def.min)
        if (def.kind === "int") v = Math.round(v)
        return v
      }
      case "enum":
        return pick(def.options)
      case "bool":
        return rnd() < 0.5
      case "color":
        return def.optional && rnd() < 0.3 ? "none" : pick(roles)
      case "pos": {
        const r = rnd()
        if (r < 0.2) return pick(["focus", "horizon", "bar"])
        if (r < 0.3) return { at: pick(["focus", "horizon", "bar"]), d: Math.round((rnd() * 2 - 1) * 100) / 100 }
        if (e) return pick([-0.5, 0, 0.3, 0.5, 0.7, 1, 1.5])
        return Math.round((rnd() * 2 - 0.5) * 100) / 100
      }
      case "stops": {
        const k = def.min + Math.floor(rnd() * (def.max - def.min + 1))
        return rep(k, () => rnd())
          .sort((x, y) => x - y)
          .map((o) => [Math.round(o * 100) / 100, pick(roles)])
      }
      case "colors":
        return rep(def.min + Math.floor(rnd() * (def.max - def.min + 1)), () => pick(roles))
    }
  }
  function rep(n, f) {
    return Array.from({ length: n }, (_, i) => f(i))
  }
  const layer = (type, extreme) => {
    const prim = K.PRIMITIVE_BY_TYPE.get(type)
    const out = { type }
    for (const [k, def] of Object.entries(prim.params)) if (rnd() < 0.9) out[k] = value(def, extreme)
    return out
  }
  const types = K.CATALOG.map((p) => p.type).filter((t) => t !== "water")
  const glTypes = K.CATALOG.filter((p) => p.gl).map((p) => p.type)
  const water = () => ({ type: "water", y: pick([0, 0.3, "horizon", 0.9]), mirror: rnd() < 0.85 ? 1 : 0, ripple: pick([2, 2, 9, 40]) })
  const valid = (layers) => S.validateSpec({ version: 1, seed: 1, layers }).spec !== null
  const out = []
  if (framing) {
    const valid1 = (l) => S.validateSpec({ version: 1, seed: 1, layers: [l] }).spec !== null
    while (out.length < n) {
      const l = {
        type: "terrain3d",
        octaves: 8,
        ridged: 1,
        valley: rnd() < 0.5 ? 0 : rnd(),
        height: pick([0.1, 0.1, 0.5, 2, 6, 20]),
        depth: pick([10, 25, 50, 100, 200]),
        fov: pick([20, 20, 40, 70, 100]),
        horizon: pick([-0.5, 0.05, 0.3, 0.5, 0.72, 0.95, 1.5, "horizon"]),
        plains: pick([0, 0, 0.5, 1]),
        style: pick(["solid", "solid", "wireframe", "contour"]),
        facets: rnd() < 0.3,
        grid: pick([0.2, 1.4, 10]),
        lineWidth: pick([1.2, 4]),
        scale: pick([2, 2, 4, 8, 14, 40]),
        detail: pick([100, 160, 220, 280, 340]),
        amp: 0,
      }
      while (!valid1(l) && l.detail > 40) l.detail -= 20
      if (!valid1(l)) continue
      // An amp drawn uniformly up to the largest the budget accepts at this detail.
      let lo = 0
      let hi = 40
      for (let k = 0; k < 16; k++) {
        const mid = (lo + hi) / 2
        if (valid1({ ...l, amp: mid })) lo = mid
        else hi = mid
      }
      l.amp = Math.floor(rnd() * lo * 100) / 100
      out.push({ version: 1, seed: 1 + Math.floor(rnd() * 1000), layers: [l] })
    }
    return out
  }
  if (chainOnly) {
    // A random stack trimmed to leave room, then a random chain of 1 to 6
    // registered stages sorted into class order (grain 0), its params
    // mostly at their extremes. A chain the validator refuses loses the
    // stage its first error names (a second print or noise stage, one out
    // of order by its params), else its last, until it validates.
    const pool = S.describeCatalog().styleChain.stages.filter((s) => !s.gbuffer)
    if (!pool.length) return out
    const limit = S.describeCatalog().styleChain.limits.styles
    let guard2 = 0
    while (out.length < n && guard2++ < n * 50) {
      let layers = rep(1 + Math.floor(rnd() * 8), () => layer(pick(types)))
      let tries = 0
      while (layers.length && !valid(layers) && tries++ < 40) layers.splice(Math.floor(rnd() * layers.length), 1)
      if (!layers.length) continue
      const picked = rep(1 + Math.floor(rnd() * limit), () => pick(pool))
      // Stable: equal classes keep their random order.
      picked.sort((x, y) => x.class.n - y.class.n)
      const style = picked.map((st) => {
        const entry = { type: st.type }
        for (const [p, def] of Object.entries(st.params)) entry[p] = value(def)
        if (rnd() < 0.3) entry.mix = Math.round(rnd() * 100) / 100
        if (rnd() < 0.2) entry.region = { top: pick([0, "bar", 0.3]), bottom: pick([0.6, 1, "horizon"]), feather: pick([0, 40]) }
        return entry
      })
      if (chainIds) {
        // Read the G-buffer: scope one stage, or add an outline from it at its class (3: after tone, before lens).
        if (style.length && rnd() < 0.5) {
          const k = Math.floor(rnd() * style.length)
          style[k] = { ...style[k], ...(rnd() < 0.5 ? { layers: "solid" } : { exceptLayers: "solid" }) }
        } else {
          const at = picked.findIndex((st) => st.class.n > 3)
          style.splice(at < 0 ? style.length : at, 0, { type: "idedge", width: Math.round(rnd() * 8 * 10) / 10 + 0.5 })
        }
      }
      let spec = { version: 1, seed: 1 + Math.floor(rnd() * 1000), grain: 0, layers, style }
      for (let v = S.validateSpec(spec); !v.spec && spec.style.length; v = S.validateSpec(spec)) {
        const at = v.errors.map((e) => /^style\[(\d+)\]/.exec(e)).find(Boolean)
        const drop = at ? Number(at[1]) : spec.style.length - 1
        spec = { ...spec, style: spec.style.filter((_, i) => i !== drop) }
      }
      while (spec.layers.length > 1 && !S.validateSpec(spec).spec) spec = { ...spec, layers: spec.layers.slice(1) }
      if (!spec.style.length || !S.validateSpec(spec).spec) continue
      if (chainIds && !spec.style.some((st) => st.layers || st.exceptLayers || st.type === "idedge")) continue
      out.push(spec)
    }
    return out
  }
  let guard = 0
  while (out.length < n && guard++ < n * 50) {
    const kind = rnd()
    let layers
    if (kind < 0.45) {
      // A random stack.
      layers = rep(1 + Math.floor(rnd() * 24), () => layer(pick(types)))
    } else {
      // One primitive at extreme params, stacked.
      const t = pick(types)
      const one = layer(t, true)
      layers = rep(1 + Math.floor(rnd() * 24), () => (rnd() < 0.7 ? { ...one } : layer(t, true)))
    }
    // GL=only: one or two GL layers at extreme params, anywhere in the stack.
    if (glOnly) {
      layers = layers.filter((l) => !glTypes.includes(l.type)).slice(0, Math.floor(rnd() * 8))
      for (let g = rnd() < 0.5 ? 1 : 2; g > 0; g--) layers.splice(Math.floor(rnd() * (layers.length + 1)), 0, layer(pick(glTypes), rnd() < 0.7))
    }
    // STYLE=only: one or two style layers anywhere in the stack (a linework after a land layer).
    if (styleOnly) {
      layers = layers.filter((l) => !styleTypes.includes(l.type)).slice(0, Math.floor(rnd() * 10))
      for (let g = rnd() < 0.5 ? 1 : 2; g > 0; g--) {
        const t = pick(styleTypes)
        if (t === "linework") layers.splice(0, 0, layer("ridges", rnd() < 0.7))
        layers.splice(t === "linework" ? 1 + Math.floor(rnd() * layers.length) : Math.floor(rnd() * (layers.length + 1)), 0, layer(t, rnd() < 0.7))
      }
    }
    // Splice in mirrors late, where they double the most.
    const mirrors = rnd() < 0.5 ? (rnd() < 0.5 ? 1 : 2) : 0
    for (let m = 0; m < mirrors; m++) layers.splice(Math.max(0, layers.length - Math.floor(rnd() * 3)), 0, water())
    // Trim to valid: drop layers that are not water first, from a random place.
    let tries = 0
    while (layers.length && !valid(layers) && tries++ < 60) {
      const i = Math.floor(rnd() * layers.length)
      if (layers[i].type === "water" && rnd() < 0.7) continue
      layers.splice(i, 1)
    }
    if (!layers.length || !valid(layers)) continue
    // Fill toward the budget with copies, so most samples sit near the limit.
    for (let k = 0; k < 30; k++) {
      const extra = { ...layers[Math.floor(rnd() * layers.length)] }
      if (extra.type === "water") continue
      const at = Math.floor(rnd() * (layers.length + 1))
      const next = [...layers.slice(0, at), extra, ...layers.slice(at)]
      if (valid(next)) layers = next
    }
    out.push({ version: 1, seed: 1 + Math.floor(rnd() * 1000), layers })
  }
  return out
}

// --- driver ---------------------------------------------------------------------

async function main() {
  const { chromium } = require("playwright")
  // The browser the SVG fit was recorded in (default flags). On a box with
  // no GPU its WebGL is SwiftShader, as the bake's: the renderer is printed.
  const browser = await chromium.launch({ executablePath: process.env.CHROME || undefined, args: ["--no-sandbox"] })
  const page = await browser.newPage({ viewport: { width: 800, height: 600 }, deviceScaleFactor: 1 })
  await page.goto(URL_)
  await page.waitForFunction(() => !!window.lab)
  await page.evaluate(pageSetup)
  const measure = (spec) => page.evaluate((s) => window.__fuzz.measure(s), spec)
  const refs = []
  const reference = async (at) => {
    const r = await measure(REFERENCE)
    refs.push({ at, ms: r.ms, raster: r.raster })
    return r
  }
  const perPass = (i) => {
    // The reference measured nearest in sample order.
    let best = refs[0]
    for (const r of refs) if (Math.abs(r.at - i) < Math.abs(best.at - i)) best = r
    return best.ms / best.raster
  }
  await reference(0)
  console.log("cost", JSON.stringify(await page.evaluate(() => window.__fuzz.cost)))
  console.log("reference blobs8", JSON.stringify(refs[0]))
  console.log(
    "webgl",
    await page.evaluate(() => {
      const gl = document.createElement("canvas").getContext("webgl2")
      const d = gl && gl.getExtension("WEBGL_debug_renderer_info")
      return gl ? gl.getParameter(d ? d.UNMASKED_RENDERER_WEBGL : gl.RENDERER) : "none"
    }),
  )

  console.log("\nfixed cases:")
  const fixed = []
  // REPLAY=a.json,b.json (earlier OUT files): their 15 highest-ratio samples
  // become fixed cases too, re-scored by the current model.
  // ONLY=regex: run only the fixed cases whose name matches.
  const only = process.env.ONLY ? new RegExp(process.env.ONLY) : null
  const stageCases = await page.evaluate(() => window.__fuzz.stageCases())
  const cases = Object.fromEntries(Object.entries({ ...FIXED, ...stageCases }).filter(([k]) => !only || only.test(k)))
  for (const f of (process.env.REPLAY ?? "").split(",").filter(Boolean)) {
    const old = JSON.parse(require("fs").readFileSync(f, "utf8")).samples
    for (const s of [...old].sort((a, b) => b.ratio - a.ratio).slice(0, 15)) cases[`${require("path").basename(f, ".json")}#${s.i}`] = s.spec
  }
  for (const [name, spec] of Object.entries(cases)) {
    const v = await page.evaluate((s) => window.__fuzz.validate(s), spec)
    if (!v.ok) {
      console.log(`  ${name.padEnd(22)} refused  raster ${v.raster}`)
      fixed.push({ name, refused: true, raster: v.raster })
      continue
    }
    // Judged between two fresh references, back to back.
    const a = await measure(REFERENCE)
    const r = await measure(spec)
    const b = await measure(REFERENCE)
    const ratio = r.ms / r.raster / ((a.ms + b.ms) / 2 / a.raster)
    fixed.push({ name, refused: false, raster: r.raster, ms: r.ms, ratio })
    console.log(`  ${name.padEnd(22)} valid    raster ${r.raster}  raw ${Math.round(r.ms)} ms  ratio ${ratio.toFixed(2)}`)
  }

  const specs = await page.evaluate(pageGenerate, [N, SEED, GL_ONLY, GL_FRAMING, STYLE_ONLY, STYLE_TYPES, CHAIN_ONLY, CHAIN_IDS])
  console.log(`\n${specs.length} random valid specs`)
  const samples = []
  for (let i = 0; i < specs.length; i++) {
    if (i > 0 && i % 25 === 0) await reference(i)
    const r = await measure(specs[i])
    samples.push({ i, spec: specs[i], raster: r.raster, ms: r.ms, all: r.all, features: r.features })
    if (i % 25 === 24) process.stdout.write(`  ${i + 1}/${specs.length}\n`)
  }
  await reference(specs.length)
  for (const s of samples) s.ratio = s.ms / s.raster / perPass(s.i)
  // A load spike from a concurrent build can land on one sample: re-measure
  // the CONFIRM highest ratios between two fresh references, back to back,
  // and judge those by that pair (the first ratio is kept as `first`).
  const CONFIRM = Number(process.env.CONFIRM ?? 20)
  for (const s of [...samples].sort((a, b) => b.ratio - a.ratio).slice(0, CONFIRM)) {
    const a = await measure(REFERENCE)
    const r = await measure(s.spec)
    const b = await measure(REFERENCE)
    s.first = s.ratio
    s.ms = r.ms
    s.ratio = r.ms / r.raster / ((a.ms + b.ms) / 2 / a.raster)
  }

  const refMs = refs.map((r) => Math.round(r.ms))
  console.log(`\nreference blobs8 raw ms over the run: ${refMs.join(", ")}`)
  const sorted = [...samples].sort((a, b) => b.ratio - a.ratio)
  const summary = (xs) => xs.map((s) => s.ratio)
  const q = (xs, p) => xs[Math.min(xs.length - 1, Math.floor(p * xs.length))]
  const rs = summary(sorted).reverse()
  console.log(`ratio (ms per pass / blobs8's): median ${q(rs, 0.5).toFixed(2)}, p90 ${q(rs, 0.9).toFixed(2)}, max ${rs[rs.length - 1].toFixed(2)} (bound ${RATIO_MAX})`)
  const slowest = [...samples].sort((a, b) => b.ms / perPass(b.i) - a.ms / perPass(a.i))[0]
  console.log(`slowest valid sample: ${Math.round(slowest.ms)} ms raw = ${(slowest.ms / perPass(slowest.i) / refs[0].raster).toFixed(2)}x blobs8 (raster ${slowest.raster})`)
  console.log("worst offenders (highest ratio):")
  for (const s of sorted.slice(0, 10)) {
    const types = {}
    for (const l of s.spec.layers) types[l.type] = (types[l.type] ?? 0) + 1
    for (const st of s.spec.style ?? []) types[`style:${st.type}`] = (types[`style:${st.type}`] ?? 0) + 1
    console.log(`  #${s.i} ratio ${s.ratio.toFixed(2)}${s.first !== undefined ? ` (first ${s.first.toFixed(2)})` : ""} raw ${Math.round(s.ms)} ms raster ${s.raster} ${JSON.stringify(types)}`)
  }
  // The per-term share of the model's score among the samples, and a
  // nonnegative least-squares fit of ms on the features, as a cross-check
  // of COST (in passes: divided by blobs8's ms per pass).
  const keys = Object.keys(samples[0].features)
  const X = samples.map((s) => keys.map((k) => s.features[k]))
  const y = samples.map((s) => s.ms / perPass(s.i))
  const fit = nnls(X, y, 300)
  console.log("nnls fit of measured passes on the features (cross-check):")
  console.log("  " + keys.map((k, j) => `${k} ${fit[j].toPrecision(3)}`).join(", "))
  const over = fixed.filter((f) => !f.refused && f.ratio > RATIO_MAX)
  const bad = samples.filter((s) => s.ratio > RATIO_MAX)
  if (process.env.OUT) require("fs").writeFileSync(process.env.OUT, JSON.stringify({ refs, fixed, samples }, null, 1))
  console.log(bad.length || over.length ? `\nFAIL: ${bad.length} samples and ${over.length} fixed cases over the bound` : "\nok: every sample within the bound")
  await browser.close()
  process.exit(bad.length || over.length ? 1 : 0)
}

/** Nonnegative least squares by cyclic coordinate descent (small problems only). */
function nnls(X, y, iters) {
  const m = X[0].length
  const c = new Array(m).fill(0)
  const r = y.map((v) => -v) // residual X c - y
  const h = Array.from({ length: m }, (_, j) => X.reduce((a, row) => a + row[j] * row[j], 0))
  for (let it = 0; it < iters; it++)
    for (let j = 0; j < m; j++) {
      if (!h[j]) continue
      let g = 0
      for (let i = 0; i < X.length; i++) g += X[i][j] * r[i]
      const next = Math.max(0, c[j] - g / h[j])
      const d = next - c[j]
      if (!d) continue
      for (let i = 0; i < X.length; i++) r[i] += X[i][j] * d
      c[j] = next
    }
  return c
}

main().catch((e) => {
  console.error(e)
  process.exit(1)
})
