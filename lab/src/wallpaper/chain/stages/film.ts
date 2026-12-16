// film: the scene as if photographed on film. Highlights over `threshold`
// bloom softly, a thin rim tinted toward `halationColor` lights the dark
// side of the brightest edges (light scattered back through the film base),
// a vignette darkens the corners away from the composition's focus, and a
// tonal grain sits heaviest in the midtones and nearly vanishes in deep
// shadow and full highlight.
//
// Passes (UnrealBloomPass's structure, cut down to the runner's scales):
//
//   0  half     bright pass: a bilinear tap averages each 2 x 2 block; a
//               luminance high pass keeps the light over `threshold` (with
//               a soft knee KNEE either side), scaled to how far over it is
//   1  half     level A, horizontal Gaussian
//   2  half     level A, vertical Gaussian
//   3  quarter  level B, horizontal Gaussian (from A)
//   4  quarter  level B, vertical Gaussian
//   5  full     the composite: bloom screens mix(A, B, by radius) over the
//               input; halation screens the role's color by the glow's
//               luma where the pixel itself is under the threshold; the
//               vignette; the grain
//
// Without bloom and halation it is pass 5 alone, at full scale.
//
// Each Gaussian is bilinear-merged (two texels per tap, Rákos's linear
// sampling): its offsets and weights are computed here, once per job, from a
// sigma in design px times the output's px per design px (`k`) times the
// pass's scale, so a 2560 and a 3840 bake show the same glow. A kernel
// wider than MAX_PAIRS pairs spaces its taps wider instead (its input is
// already a blurred level, so the gaps do not show). The GLSL loops have
// constant bounds.
//
// Grain: the prelude's PCG hash per grain cell, `grainSize` design px square
// and counted in whole cells from the canvas's corner (an exact integer hash,
// and the same cells at every output size; triangular, two hashes), plus a
// clumping octave of value noise at twice the cell, shaped by 4 l (1 - l)
// so midtones carry it and black and white stay clean. Multiplied by the
// quiet weight `hf`: the bar band stays calm. Bloom, halation and the
// vignette are low-frequency and the same in the bar band.
//
// Class: film splits itself. Its lens parts (bloom, halation, vignette) sit
// at class 5 and its grain at class 7, so a film with both spans 5 to 7 and
// no stage of class 6 (a print) may follow it; split it into a lens film
// (grain 0) before the print and a grain-only film after it (or, when the
// print adds noise, as a dither does, give it grain 0). A film with only
// grain is a grain stage (7); any other film, every part at 0 included, is
// lens (5).

import type { Params } from "../../catalog.ts"
import { RASTER_BUDGET, STYLE_LIMITS } from "../../budget.ts"
import type { ConvPass, ConvStage, StageClass } from "../types.ts"

/** Most bilinear pairs a side of one Gaussian pass takes (the GLSL arrays hold MAX_PAIRS + 1). */
export const MAX_PAIRS = 20
/** The bright pass's soft knee: half its width in luma, either side of the threshold. */
export const KNEE = 0.1
/** How far bloom 1 screens the glow in (the glow's color times this, at most 1). */
export const BLOOM_GAIN = 3
/** How far halation 1 screens the rim in. */
export const HALATION_GAIN = 4
/**
 * What one bilinear tap of a blur's loop costs, in taps, measured with
 * scripts/raster-fuzz.cjs: at 1, film:widest ran at 1.37 times blobs8's ms
 * per pass (over the 1.25 bound); at 2.5 at 1.03 to 1.13, and random chains
 * holding a film reached 1.23 under load. 3.5 leaves a margin. A filtered
 * read with its offset and weight from uniform arrays costs SwiftShader
 * more than an exact texelFetch.
 */
export const LOOP_TAP = 3.5

/** Level A's sigma in design px at a radius 0..1. */
export const sigmaA = (radius: number) => 3 + 5 * radius
/** Level B's sigma in design px at a radius 0..1 (always wider than A's). */
export const sigmaB = (radius: number) => 12 + 36 * radius
/** How far the composite weighs level B over level A at a radius 0..1. */
export const mixB = (radius: number) => 0.25 + 0.5 * radius


/** Whether these params draw the glow (bloom or halation): the six-pass form. */
export const glows = (p: Params) => (p.bloom as number) > 0 || (p.halation as number) > 0

/** Whether these params have a lens part (glow or vignette). */
const lens = (p: Params) => glows(p) || (p.vignette as number) > 0

export interface FilmKernel {
  /** Pairs a side (1..MAX_PAIRS). */
  n: number
  /** Offsets in texels: [0] the center (0), [i] pair i's merged offset; padded to MAX_PAIRS + 1. */
  off: number[]
  /** Weights: [0] the center's, [i] each side's pair i; center + 2 x the pairs sum to 1. Padded with 0. */
  w: number[]
}

/**
 * A normalized Gaussian of `sigma` texels as a center tap and `n` bilinear
 * pairs a side: pair i merges texels 2i - 1 and 2i (spaced by `step`
 * texels when the kernel needs more than MAX_PAIRS pairs to reach 3 sigma).
 */
export function filmKernel(sigma: number): FilmKernel {
  const s = Math.max(sigma, 1e-3)
  const need = Math.max(1, Math.ceil((3 * s) / 2))
  const n = Math.min(MAX_PAIRS, need)
  const step = need > MAX_PAIRS ? (3 * s) / (2 * MAX_PAIRS) : 1
  const g = (x: number) => Math.exp(-(x * x) / (2 * s * s))
  const off = new Array<number>(MAX_PAIRS + 1).fill(0)
  const w = new Array<number>(MAX_PAIRS + 1).fill(0)
  w[0] = g(0)
  let total = w[0]
  for (let i = 1; i <= n; i++) {
    const a = (2 * i - 1) * step
    const b = 2 * i * step
    const wa = g(a)
    const wb = g(b)
    w[i] = wa + wb
    off[i] = (a * wa + b * wb) / (wa + wb)
    total += 2 * w[i]!
  }
  for (let i = 0; i <= n; i++) w[i] = w[i]! / total
  return { n, off, w }
}

// One Gaussian direction over `$src`, in this pass's texels or in `unit`
// (a quarter-scale pass reading the half-scale level A steps in its own
// quarter-scale texels: its bilinear tap averages a 2 x 2 block of A).
const blur = (level: "A" | "B", dir: "x" | "y") => `
uniform int $n${level};
uniform float $off${level}[${MAX_PAIRS + 1}];
uniform float $w${level}[${MAX_PAIRS + 1}];
vec4 $pass(vec2 p, ivec2 ip, vec2 uv, float hf) {
  vec2 d = ${dir === "x" ? "vec2(1.0 / uRes.x, 0.0)" : "vec2(0.0, 1.0 / uRes.y)"};
  vec3 s = tapUv($src, uv).rgb * $w${level}[0];
  for (int i = 1; i <= ${MAX_PAIRS}; i++) {
    if (i > $n${level}) break;
    vec2 o = d * $off${level}[i];
    s += (tapUv($src, uv + o).rgb + tapUv($src, uv - o).rgb) * $w${level}[i];
  }
  return vec4(s, 1.0);
}
`

// The light over the threshold, not the whole pixel (a soft knee, quadratic
// over threshold +- KNEE): a pale sky just over it adds a little haze, a sun
// well over it a strong glow.
const BRIGHT = `
uniform float $threshold;
vec4 $pass(vec2 p, ivec2 ip, vec2 uv, float hf) {
  vec3 c = tapUv($src, uv).rgb;
  float l = luma(c);
  float k = clamp(l - $threshold + ${KNEE}, 0.0, ${(2 * KNEE).toFixed(1)});
  float over = max(k * k / ${(4 * KNEE).toFixed(1)}, l - $threshold);
  return vec4(c * (over / max(l, 1e-4)), 1.0);
}
`

// The composite: `glow` reads level A ($p2) and level B ($src); without it the input is $src.
const composite = (glow: boolean) => `
uniform float $threshold;
uniform float $bloom;
uniform float $mixB;
uniform float $halation;
uniform vec3 $halo;
uniform float $grain;
uniform float $size;
uniform float $vignette;
uniform vec2 $focus;
uniform float $far;
vec3 $screen(vec3 a, vec3 b) { return 1.0 - (1.0 - a) * (1.0 - clamp(b, 0.0, 1.0)); }
// Zero-mean grain about -1.2..1.2 at design px p: a triangular hash per
// grain cell ($size design px, whole cells counted from the canvas's corner,
// so every output size hashes the same cells) plus a clumping value-noise
// octave at twice the cell.
float $noise(vec2 p) {
  ivec2 q = ivec2(floor(p / $size));
  float fine = sHash01(q, $seed) + sHash01(q, $seed ^ 0x9e3779b9u) - 1.0;
  vec2 u = p / (2.0 * $size);
  ivec2 g = ivec2(floor(u));
  vec2 f = fract(u);
  f = f * f * (3.0 - 2.0 * f);
  uint s2 = $seed ^ 0x85ebca6bu;
  float v00 = sHash01(g, s2);
  float v10 = sHash01(g + ivec2(1, 0), s2);
  float v01 = sHash01(g + ivec2(0, 1), s2);
  float v11 = sHash01(g + ivec2(1, 1), s2);
  float clump = mix(mix(v00, v10, f.x), mix(v01, v11, f.x), f.y) * 2.0 - 1.0;
  return 0.7 * fine + 0.5 * clump;
}
vec4 $pass(vec2 p, ivec2 ip, vec2 uv, float hf) {
  vec3 c = tap(${glow ? "$in" : "$src"}, ip).rgb;
${
  glow
    ? `  vec3 a = tapUv($p2, uv).rgb;
  vec3 b = tapUv($src, uv).rgb;
  float own = smoothstep($threshold - ${KNEE}, $threshold + ${KNEE}, luma(c));
  vec3 lit = $screen(c, mix(a, b, $mixB) * ($bloom * ${BLOOM_GAIN.toFixed(1)}));
  c = $screen(lit, $halo * (luma(mix(a, b, 0.5)) * (1.0 - own) * $halation * ${HALATION_GAIN.toFixed(1)}));
`
    : ""
}  float d = clamp(length(p - $focus) / $far, 0.0, 1.0);
  c *= 1.0 - $vignette * d * d;
  float l = clamp(luma(c), 0.0, 1.0);
  c += $grain * 4.0 * l * (1.0 - l) * hf * $noise(p);
  return vec4(c, 1.0);
}
`

const num = (min: number, max: number, def: number, help: string) => ({ kind: "number" as const, min, max, default: def, help })

export const film: ConvStage = {
  type: "film",
  // Only grain: a grain stage. Anything else (every part at 0 included, which changes nothing) is lens.
  class: (p: Params): StageClass => (!lens(p) && (p.grain as number) > 0 ? 7 : 5),
  lastClass: (p: Params): StageClass => ((p.grain as number) > 0 ? 7 : 5),
  split: {
    early: (p: Params): Params => ({ ...p, grain: 0 }),
    late: (p: Params): Params => ({ ...p, bloom: 0, halation: 0, vignette: 0 }),
    clean: (it: string) => `split ${it}: give it grain 0 and end the chain with a second \`film\` that has only grain (bloom, halation and vignette 0)`,
    noisy: (it: string) => `give ${it} grain 0 (another stage adds noise of its own, and a chain keeps one noise source)`,
  },
  kind: "convolution",
  help: `The scene photographed on film: highlights over threshold bloom softly (radius widens the glow), a rim tinted toward halationColor lights the dark side of the brightest edges, a vignette darkens the corners away from the focus, and a tonal grain sits in the midtones (grainSize design px). Its lens parts are class 5 and its grain class 7: with both, no print stage may follow it. Split it into a lens film with grain 0 and a grain-only film after the print stage; before a dither, which adds noise of its own, give it grain 0 instead. Grain over 0 adds noise, so the spec sets grain 0 and holds no other noise stage; a film with grain 0 adds none and keeps the top-level grain. A film with only grain (bloom, halation and vignette 0) is a grain stage; any other film is lens. quiet turns the grain down inside the bar band (1 removes it there); bloom, halation and the vignette are low-frequency and stay. The glow's width and the grain's cells are in design px, so a 1920-, 2560- and 3840-wide render hash the same cells; only an output whose pixel is wider than a cell (under 1600 px wide at the default 1.2, such as a small lab preview) shows one cell per pixel, so its grain looks coarser there than in the bake. The grain is a hash of each grain cell and the stage's seed. Cost: with bloom or halation, six passes (a bright pass and a blur at half scale, a wider blur at quarter scale, the composite at full scale): about 3.5 of the ${RASTER_BUDGET}-pass raster budget at its defaults, 4.1 at radius 1, and two such films fill the chain's ${STYLE_LIMITS.stylePasses}-pass budget; without bloom and halation, one full-scale pass, about 1.0.`,
  params: {
    bloom: num(0, 1, 0.35, "how strongly light over the threshold glows into its surroundings (0: no bloom)"),
    threshold: num(0, 1, 0.72, "the luma (0..1) light must pass to bloom; only the part over it glows, with a soft knee of 0.1 either side, so a pale sky just over it adds a little haze and a sun well over it a strong glow"),
    radius: num(0, 1, 0.6, "how wide the glow spreads: 0 tight (about 10 design px), 1 wide (about 150 design px)"),
    halation: num(0, 1, 0.25, "how strongly a tinted rim lights the dark side of bright edges, the warm halo film gets around a bright sun (0: none); the bright pixels themselves keep their color"),
    halationColor: { kind: "color", default: "horizon", help: "the halation rim's color: a role (a warm one, such as horizon or red, reads as film)" },
    grain: num(0, 0.2, 0.05, "the grain's strength in the midtones (0: none; it fades to nothing in black and white)"),
    grainSize: num(0.5, 4, 1.2, "the grain's cell, design px (the same cells at every output size; an output too small to draw one shows a pixel), with a clumping octave at twice it"),
    vignette: num(0, 0.5, 0.08, "how far the corner farthest from the composition's focus darkens (0: none), with a squared falloff from the focus, which keeps its color"),
  },
  example: { type: "film", bloom: 0.35, threshold: 0.72, radius: 0.6, halation: 0.25, halationColor: "horizon", grain: 0.05, grainSize: 1.2, vignette: 0.08 },
  addsNoise: (p) => (p.grain as number) > 0,
  passes: (p, k) => {
    // The composite: input, vignette, grain (a triangular hash and four value-noise hashes, about 3 taps), plus levels A and B with the glow.
    const last: ConvPass = { scale: 1, taps: glows(p) ? 7 : 5, reads: glows(p) ? [2] : [], glsl: composite(glows(p)) }
    if (!glows(p)) return [last]
    const r = p.radius as number
    const a = filmKernel(sigmaA(r) * k * 0.5).n
    const b = filmKernel(sigmaB(r) * k * 0.25).n
    return [
      { scale: 0.5, taps: 3, glsl: BRIGHT },
      { scale: 0.5, taps: LOOP_TAP * (1 + 2 * a), glsl: blur("A", "x") },
      { scale: 0.5, taps: LOOP_TAP * (1 + 2 * a), glsl: blur("A", "y") },
      { scale: 0.25, taps: LOOP_TAP * (1 + 2 * b), glsl: blur("B", "x") },
      { scale: 0.25, taps: LOOP_TAP * (1 + 2 * b), glsl: blur("B", "y") },
      last,
    ]
  },
  uniforms: (p, ctx) => {
    const fx = ctx.x("focus")
    const fy = ctx.y("focus")
    const far = Math.max(Math.hypot(fx, fy), Math.hypot(ctx.W - fx, fy), Math.hypot(fx, ctx.H - fy), Math.hypot(ctx.W - fx, ctx.H - fy), 1)
    const r = p.radius as number
    const out: Record<string, number | number[]> = {
      threshold: p.threshold as number,
      bloom: p.bloom as number,
      mixB: mixB(r),
      halation: p.halation as number,
      halo: ctx.color(p.halationColor),
      grain: p.grain as number,
      size: p.grainSize as number,
      vignette: p.vignette as number,
      focus: [fx, fy],
      far,
    }
    if (glows(p)) {
      const a = filmKernel(sigmaA(r) * ctx.k * 0.5)
      const b = filmKernel(sigmaB(r) * ctx.k * 0.25)
      Object.assign(out, { nA: a.n, offA: a.off, wA: a.w, nB: b.n, offB: b.off, wB: b.w })
    }
    return out
  },
  fuzz: {
    defaults: [{ type: "film" }],
    widest: [{ type: "film", radius: 1, bloom: 1, halation: 1, threshold: 0, grain: 0.2, grainSize: 0.5, vignette: 0.5, quiet: 0 }],
    grainOnly: [{ type: "film", bloom: 0, halation: 0, vignette: 0, grain: 0.2, grainSize: 0.5 }],
  },
}
