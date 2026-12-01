// The raster cost model: what a scene costs to rasterize once, in
// full-canvas filter passes (1 is one Gaussian blur over the whole 1920x1080
// canvas, about 75 ms in Chromium's software rasterizer on the 4 vCPU box
// lab/scripts/raster-fuzz.cjs was calibrated on).
//
// Every primitive's raster() is a sum of terms, each the share of the canvas
// some paint covers times what one canvas of that paint costs: solid fills
// and strokes, gradient fills, pattern fills, masks (by the mask's region,
// which is what the rasterizer allocates and fills), offscreen groups
// (group opacity, clips), blur, turbulence and drop-shadow filters, plus a
// cost per element and per scanline crossing (a path's edges: what a dense
// halftone or a ring stack spends its time on). A box is never placed (an
// anchor depends on the desktop), so it is costed as if it lay wholly on the
// canvas, and each share is capped at 1: the terms are upper bounds.
//
// The validator (spec.ts) sums the layers, doubles the running total at each
// mirroring water layer (the mirror draws every layer before it again) and
// adds the canvas itself. lab/scripts/raster-fuzz.cjs fits COST against
// measured rasters of a few hundred random valid specs and records the fit.

/** Cost of one full canvas of each kind of paint, in full-canvas blur passes. */
export const COST = {
  /** The canvas itself: clearing, compositing and reading back a 1080p bitmap. */
  base: 0.2,
  /** Solid fill or stroke coverage. */
  fill: 0.015,
  /** Linear or radial gradient fill coverage. */
  gradient: 0.14,
  /** Pattern fill coverage (dots, hatching), whatever the tile size. */
  pattern: 0.26,
  /** A mask, by its region (allocated, drawn and applied). */
  mask: 0.5,
  /** An offscreen group: group opacity or a clip around a group. */
  layer: 0.25,
  /** A Gaussian blur filter over its blur-grown box. */
  blur: 1,
  /** A feTurbulence noise filter (its region is the whole rect it fills). */
  noise: 1,
  /** A feDropShadow over its input's blur-grown box (blur, offset, flood and merge). */
  shadow: 2.4,
  /** One element (path setup and its paint). */
  element: 1 / 30000,
  /** One scanline crossing of a path edge, per px of the edge's height. */
  edge: 1e-6,
  /**
   * A WebGL layer's fixed part (shader, terrain3d): sizing and clearing the
   * GL canvas, the readback that forces the draw, and painting the embedded
   * bitmap over the canvas.
   */
  gl: 1.4,
  /**
   * One noise evaluation per pixel over the whole canvas, in a shader layer
   * (a program's fixed shading counts as evaluations too), drawn at full
   * resolution: a layer drawn at `resolution` r pays r squared of it.
   */
  shaderEval: 0.22,
  /**
   * A shader layer with blend `add`: compositing its bitmap through
   * mix-blend-mode plus-lighter instead of painting it (measured 0.62 of a
   * pass for a full-size bitmap, 0.23 for a quarter-size one).
   */
  add: 0.65,
  /** A terrain3d layer's shaded raster over the whole canvas. */
  terrainPixel: 2,
  /** One terrain vertex: its share of the mesh, normals and triangles. */
  terrainVertex: 3.2e-5,
  /** One terrain vertex's height at one octave (doubled with ridged noise). */
  terrainNoise: 5e-7,
  /** A golden or blue hour's lit shading over the whole canvas, beyond day's (three lights, linear light, height fog). */
  terrainLight: 0.35,
  /** One terrain vertex's shadow bake (golden and blue hours with shadows): its march toward the sun, at its longest. */
  terrainShadow: 2e-5,
  /** A terrain's overdraw per unit of steepness (amp / scale) past 0.7: its draw multiplies by 1 + this times that. */
  terrainSteep: 0.45,
  /** A duotone filter's per-pixel chain (luma, ramp, optional mix) over the canvas. */
  duotone: 0.5,
  /** A pixelate filter's chain over the canvas: dither tile, edge padding, sampling map, displacement, quantizing. */
  pixelate: 2.2,
  /** A pixelate filter's smoothing blur over the canvas (its std is up to half a cell). */
  pixelateSmooth: 1.8,
  /** An outline filter's fixed chain over the canvas (gradient, threshold, masks, merge). */
  outline: 2,
  /** An outline's two morphology passes over the canvas, per design px of line weight. */
  outlineWeight: 0.4,
  /** One stroke along a line across the canvas (a linework line or hatch), per px of its width: stroking a long polyline is costlier than its coverage. */
  stroke: 0.0016,
  /**
   * A style chain's fixed part (chain/plan.ts): reading the canvas,
   * uploading it, reading the result back and writing the canvas.
   */
  styleBase: 0.45,
  /**
   * One texture tap (or its ALU equivalent) per pixel over the whole canvas,
   * in a style pass; each pass also counts PASS_TAPS (2) for its draw and
   * its writes.
   */
  styleTap: 0.07,
  /**
   * The G-buffer's fixed part (chain/idmap.ts, run.ts): drawing the ID-mode
   * SVG, reading it back, resolving it and uploading it, and the passes'
   * reads of it. The solid layers it draws are priced on top by the layer
   * model (spec.ts idRasterCost). Calibrated 2026-12-01 with raster-fuzz.cjs
   * CHAIN=ids (see its header): 0.5 left two cheap scenes at ratio 1.27 and
   * 1.28 over the 1.25 bound; 0.8 brings them to about 1.15.
   */
  gbuffer: 0.8,
  /** A scene3d layer's shaded raster over the whole canvas (key light, shadow taps, window fill, surfaces). */
  scene3dPixel: 2.2,
  /** A scene3d layer's shadow pass: a 2048 depth map from the key light, fixed. */
  scene3dShadow: 0.6,
  /** One scene3d triangle: building it in JS, uploading it, drawing it in both passes. */
  tri: 1.5e-5,
  /** One vertex against one AO proxy in the JS AO bake, priced at the densest cluster measured (far proxies are skipped, so most scenes bake faster). */
  aoPair: 7e-6,
}

/** The reference canvas the shares are of. */
export const CANVAS = { w: 1920, h: 1080 } as const

export const clamp01 = (v: number) => Math.min(1, Math.max(0, v))

/** Share of the canvas a w x h px box covers. */
export const box = (w: number, h: number) => clamp01(w / CANVAS.w) * clamp01(h / CANVAS.h)

/** Share of the canvas a w x h px box covers once a blur of `std` grows it by 3 std a side. */
export const blurBox = (w: number, h: number, std: number) => box(w + 6 * std, h + 6 * std)

/** The span between two positions as a canvas fraction; an anchor counts as the whole axis. */
export const span = (a: unknown, b: unknown) => (typeof a === "number" && typeof b === "number" ? clamp01(Math.abs(b - a)) : 1)

/** Share of the canvas from height `y` down to the bottom; an anchor counts as the whole canvas. */
export const below = (y: unknown) => (typeof y === "number" ? clamp01(1 - y) : 1)

/** Scanline crossings of `n` round shapes of radius `r` px (each crosses 2 edges per row over 2r rows). */
export const crossings = (n: number, r: number) => n * 4 * Math.min(r, CANVAS.h)
