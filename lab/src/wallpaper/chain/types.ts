// The style chain's types: what a stage definition declares (the registry's
// unit), a normalized stage as a validated spec carries it, and the plain-JSON
// job the renderer hands the runner.
//
// A style chain is an optional top-level `style` array on a scene spec: named
// post-process stages that run over the scene's raster, after the SVG (and
// its GL layers) is drawn and before the grain. Every stage is a curated GLSL
// program with typed, ranged params; a spec never carries GLSL.
//
// Pure and DOM-free: the validator, the renderer and Node import it.

import type { ParamDef, Params } from "../catalog.ts"

/**
 * Where a stage sits in a chain. The validator holds a chain to this order
 * (it never reorders): each class acts on what the classes before it made.
 */
export type StageClass = 1 | 2 | 3 | 4 | 5 | 6 | 7

/** Each class's name, in order (index = class - 1). */
export const CLASS_NAMES = ["paint", "tone", "line", "material", "lens", "print", "grain"] as const

/** The class whose stages a chain may hold only one of (two screens moiré). */
export const PRINT_CLASS: StageClass = 6

/** A resolution a pass draws at, as a fraction of the output's width and height. */
export type PassScale = 1 | 0.5 | 0.25
export const PASS_SCALES: readonly PassScale[] = [1, 0.5, 0.25]

/** A uniform's value: a float, int or uint, or a vector or array of floats. */
export type UniformValue = number | readonly number[]

/** What a stage's `uniforms` gets to resolve its params with. */
export interface StageContext {
  /** Output px per design px (the shader layer's uK): multiply a design-px length by it for output px. */
  k: number
  /** Design-space size (W is 1920). */
  W: number
  H: number
  /** Output size in px. */
  w: number
  h: number
  /** A color param (a role, or a mix of two) as sRGB 0..1, the way the shader layer gets its colors. */
  color: (v: unknown) => [number, number, number]
  /** A position param (a fraction or an anchor) in design px. */
  x: (v: unknown) => number
  y: (v: unknown) => number
}

/** A constant table: w x h RGBA8 texels, rows top-down (read exactly, never filtered). */
export interface StageTable {
  w: number
  h: number
  data: Uint8Array
}

interface StageCommon {
  /** The name a spec uses (`"type": "film"`). */
  type: string
  /** Where it sits in the canonical order; a function when a param moves it (a dithering quantize prints). */
  class: StageClass | ((p: Params) => StageClass)
  /**
   * Where it ends, for a stage that splits itself across classes (film: its
   * lens parts at 5, its grain at 7): no stage of a class before this one may
   * follow it. Absent: it ends where it sits (`class`).
   */
  lastClass?: (p: Params) => StageClass
  /**
   * For a stage with `lastClass`: its two parts, and how the validator words
   * them when a stage belongs between them. `early` and `late` map a stage's
   * params (shared ones included) to each part's (film: grain 0, and only
   * grain); the validator builds each fix it might offer from them and
   * offers only the ones that leave the chain in order and in budget.
   * `clean(it)`: split the stage (`it`, as the error names it) into both
   * parts, the late one at the chain's end. `noisy(it)`: keep only the early
   * part, for when another stage adds noise (a split would hold two noise
   * sources).
   */
  split?: {
    early: (p: Params) => Params
    late: (p: Params) => Params
    clean: (it: string) => string
    noisy: (it: string) => string
  }
  /** One sentence for the catalog. */
  help: string
  /**
   * Its own params (the shared `mix`, `region` and `quiet` are the
   * runner's, never declared here). The same kinds as a layer's: colors are
   * palette roles (or a mix of two), never hex.
   */
  params: Record<string, ParamDef>
  /** A good-default stage entry, `type` included, for the catalog. */
  example: Record<string, unknown>
  /**
   * A rule across its params, run once each param has passed its own check
   * and the defaults are filled (`roles` or `ramp`, not both): an error
   * sentence, or null.
   */
  check?: (p: Params) => string | null
  /**
   * Constant tables its GLSL reads, by name (declared `uniform sampler2D $name;`
   * and read with `texelFetch`): fixed data, the same for every params, which
   * the runner uploads once per renderer. A table too big for a uniform array
   * goes here (a large `const` array in GLSL is copied per pixel on
   * SwiftShader: a 2048-entry table made a 1080p pass take 970 ms
   * instead of 54 to 94).
   */
  tables?: Record<string, StageTable>
  /**
   * Whether it reads the scene's structure map (the G-buffer: layer ID,
   * depth, sub-index and coverage per pixel, gbuffer.ts) through the
   * prelude's `g*` helpers (glsl.ts). The scene is then drawn a second time
   * in ID mode (idmap.ts), which the chain's cost counts (COST.gbuffer).
   */
  gbuffer?: boolean
  /**
   * Whether it adds noise at these params (film grain, a dither). A chain
   * holds at most one, and none when the spec's top-level grain is over 0.
   */
  addsNoise?: (p: Params) => boolean
  /**
   * Its uniform values, by the names its GLSL declares (without the `$`
   * prefix). Return every name its passes at these params declare, and no
   * other (the runner refuses either gap). Lengths go through `ctx.k`, so
   * a 2560 and a 3840 bake are the same picture.
   */
  uniforms: (p: Params, ctx: StageContext) => Record<string, UniformValue>
  /**
   * Fixed cases for scripts/raster-fuzz.cjs, by name: chains (each a spec's
   * `style` array) that use this stage where it costs most. The fuzz runs
   * each over a plain sky at grain 0, as `<type>:<name>`, beside the random
   * chains it draws from every registered stage.
   */
  fuzz?: Record<string, readonly Record<string, unknown>[]>
}

/**
 * A point-wise stage: each output pixel from the same input pixel only.
 * Consecutive point-wise stages merge into one pass (and into the last pass
 * of a convolution stage before them).
 *
 * `glsl` declares the stage's own uniforms and defines
 *
 *     vec3 $apply(vec3 c, vec2 p, ivec2 ip, float hf)
 *
 * `c` is the color so far (sRGB 0..1), `p` the pixel's center in design px
 * (y down), `ip` its integer output pixel, and `hf` the quiet weight: 1, or
 * less inside the bar band. Multiply every high-frequency term (a screen,
 * hatching, grain, a dither) by `hf`. The runner applies `mix` and `region`.
 * Every name the stage defines or declares starts with `$` (the runner
 * renames it per pass, so two stages never collide); `$seed` (uint) is the
 * stage's seed.
 */
export interface PointStage extends StageCommon {
  kind: "point"
  /**
   * Texture taps per pixel (or their ALU equivalent: a hash, an fbm
   * octave), beyond the pass's own read, at `k` output px per design px
   * (a kernel in design px takes k times the taps at a larger output).
   */
  taps: (p: Params, k: number) => number
  glsl: string
}

/**
 * One pass of a convolution stage. `glsl` defines
 *
 *     vec4 $pass(vec2 p, ivec2 ip, vec2 uv, float hf)
 *
 * at this pass's resolution: `ip` is its integer pixel, `uv` its center in
 * 0..1 (y down, as every texture here is), `p` the design px. It samples
 * `$src` (the previous pass's output, or the stage's input for the first
 * pass), `$in` (the stage's input) and `$p0`, `$p1`, ... (the earlier passes
 * it lists in `reads`) with `tap(s, ip)` (exact, clamped) or
 * `tapUv(s, uv)` (bilinear). The last pass draws at scale 1 and its result
 * is blended with `$in` by `mix` and `region`.
 */
export interface ConvPass {
  scale: PassScale
  /** Texture taps per pixel of this pass (or their ALU equivalent). */
  taps: number
  /** Earlier passes of this stage it samples besides `$src`, by index. */
  reads?: readonly number[]
  glsl: string
}

/** A stage that samples neighboring pixels: each of its passes is a pass of its own. */
export interface ConvStage extends StageCommon {
  kind: "convolution"
  /**
   * Its passes at these params and `k` output px per design px, in order (at
   * least one; the last at scale 1). Their taps may grow with `k`, their
   * number must not: the validator holds a chain to the pass budget at
   * k = 1, and the planner refuses a stage whose count differs at another k.
   */
  passes: (p: Params, k: number) => readonly ConvPass[]
}

export type StageDef = PointStage | ConvStage

/** A stage's region: where it applies, top and bottom as positions (fractions or anchors), with a soft edge in design px. */
export interface StageRegion {
  top: unknown
  bottom: unknown
  feather: number
}

/**
 * A stage's layer scope: `"solid"` (every layer that writes an ID),
 * `"all"`, or a list of layer indices (into the spec's `layers`) and
 * layer types. The runner turns it into a per-pixel mask from the G-buffer.
 */
export type LayerScope = "solid" | "all" | readonly (number | string)[]

/** A validated stage: its own params with defaults filled, and the shared ones. */
export interface StyleStage extends Params {
  type: string
  /** 0..1: how much of the stage shows over its input. */
  mix: number
  /** 0..1: how far its high-frequency work is turned down inside the bar band. */
  quiet: number
  /** Absent: the whole canvas. */
  region?: StageRegion
  /** Only where these layers are on top (absent: everywhere). At most one of layers and exceptLayers. */
  layers?: LayerScope
  /** Everywhere but where these layers are on top. */
  exceptLayers?: LayerScope
  note?: string
}

/** One stage of a job: everything resolved to numbers. */
export interface StyleJobStage {
  type: string
  /** The stage's own params, normalized (its passes and taps depend on them). */
  params: Params
  /** The spec's seed + 7919 x (its index + 1). */
  seed: number
  mix: number
  quiet: number
  /** Top, bottom and feather in design px, or null for the whole canvas. */
  region: [number, number, number] | null
  /**
   * Its layer scope as a mask over G-buffer IDs: 8 uint32 words, bit `r`
   * set where the stage applies to pixels of ID `r` (gbuffer.ts
   * scopeMask); null when it applies everywhere.
   */
  scope: number[] | null
  uniforms: Record<string, UniformValue>
}

/** One ID the G-buffer holds: a solid layer, and what its pixels carry. */
export interface IdEntry {
  /** The R value: the layer's index in the spec + 1. */
  r: number
  /** Its index in the spec's layers. */
  layer: number
  type: string
  /** How many sub-indices its pixels use (B is 0 .. subs - 1). */
  subs: number
  /** Its depth (G) span, bytes 0..255: far end and near end (equal for a flat layer). */
  depth: [number, number]
  /**
   * Present (true) when its ID-mode markup draws through a clip path, whose
   * edge Chromium anti-aliases whatever shape-rendering says: only next to
   * such a layer can a blend of two IDs name a third (gbuffer.ts resolveIds).
   */
  clipped?: true
}

/**
 * The scene drawn in ID mode, for a chain that reads the G-buffer: the
 * SVG (the same size as the scene's) and every ID it can hold.
 */
export interface GbufferJob {
  svg: string
  ids: IdEntry[]
}

/**
 * What the runner draws: a scene's chain resolved against its palette,
 * composition and output size. Plain JSON, so the bake's page gets it as is.
 */
export interface StyleJob {
  /** Output size in px. */
  w: number
  h: number
  /** Design-space size. */
  W: number
  H: number
  /** The bottom of the bar band in design px (0: no bar band, nothing is quieted). */
  bar: number
  stages: StyleJobStage[]
  /** The ID-mode render, when a stage reads the G-buffer or is scoped to layers; else null. */
  gbuffer: GbufferJob | null
}
