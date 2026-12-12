// riso: the scene printed on a risograph. The picture is separated into one
// to three spot inks (palette roles) over a paper role, and printed plate by
// plate: every plate after the first is shifted a little in a seeded
// direction and turned a fraction of a degree about the canvas's centre, so
// a sliver of bare paper or a darker overprint line shows along the edges of
// shapes; the drum starves the ink in seeded blotches; each plate is
// screened (a stochastic blue-noise speck screen, an angled dot screen, or
// none); and the inks overprint subtractively.
//
// The print model: each pixel is the area-weighted average (Demichel's
// weights, in linear light) of the 2^n "primaries" the inks can make: the
// bare paper, each ink alone, and every overprint. The primaries are
// computed once per job on the CPU:
//
// - `km`: Kubelka-Munk over the colors' spectra. Each color's 38-band
//   reflectance comes from spectral.js (MIT); an overprint's K/S is the
//   paper's plus each of its inks' K/S over the paper's, turned back into
//   reflectance and into linear sRGB through spectral.js's own CIE matching.
//   Blue over yellow reads green, blue over coral a deep plum.
// - `multiply`: each ink a transmittance over the paper in linear sRGB, an
//   overprint their product.
//
// Two full-scale passes:
//
//   0  separation  (`tone: "fit"` first moves the pixel so the scene's black
//                  lands on the darkest overprint and its white on the
//                  paper: a dark scene keeps its tonal steps in a light
//                  print) each pixel's coverage per ink, into R, G and B (up to
//                  three plates): the coverages whose print is nearest the
//                  pixel in linear light. The print is multilinear in the
//                  coverages, so a few damped Gauss-Newton steps (STEPS,
//                  a 3 x 3 solve each, on a fixed damping schedule) and
//                  one or two coordinate sweeps (SWEEPS, exact per ink
//                  with the others held) solve it, a fixed count:
//                  deterministic. An ink that repeats an earlier one is
//                  merged onto its plate (mergeInks), and two alike inks
//                  are pulled toward equal coverage (alikeWeights), so
//                  their split moves smoothly from pixel to pixel instead
//                  of printing seams.
//   1  print       each plate sampled at its misregistered place (bilinear,
//                  so a sub-pixel offset is a true shift), mottled,
//                  screened, then the print model over the primaries.
//
// Duotone is riso with two inks, offset 0, rotate 0, grain 0 and screen
// none; with `tone: "exact"`, a picture printed in two distinct inks comes
// back as it was (two alike inks are pulled together, which moves it).
//
// Every length (offset, cell, the grain's blotch and tooth) is in design px
// and every noise is hashed in design px, so a 2560 and a 3840 bake are the
// same print. The grain and the screen are high-frequency: the quiet weight
// `hf` turns them down in the bar band; the misregistration stays.
//
// Class 6 (print): a chain takes one print stage, and riso already holds a
// screen. With a screen or grain it adds noise (one noise source a chain).

import { Color } from "spectral.js"
import type { Params } from "../../catalog.ts"
import type { ConvStage, StageContext } from "../types.ts"
import { BLUE_TABLE } from "./quantize.ts"

/** Most inks a print takes (the separation writes one per channel). */
export const MAX_INKS = 3
/** The primaries a print of MAX_INKS inks can make (paper, each ink, every overprint). */
export const MAX_PRIMS = 1 << MAX_INKS
/**
 * Damped Gauss-Newton steps in the separation, by ink count (then SWEEPS
 * coordinate sweeps): one ink needs none (a sweep is exact). Each step holds
 * an ink at 0 or 1 that the residual would push further out (an active set),
 * so a clamped ink does not bend the others' step.
 */
export const STEPS = [0, 0, 2, 6] as const
/** The step's floor of damping: keeps the solve finite for an ink that prints nothing. */
export const RIDGE = 1e-6
/**
 * The steps' damping, as a share of the normal matrix's trace (so it scales
 * with the inks' contrast): DAMP at the first step, times DAMP_DECAY at each
 * one after. A fixed schedule, with no step tested and dropped: a pixel's
 * coverages then move smoothly with its color, where a kept-or-dropped test
 * flips neighbouring pixels between two answers.
 */
export const DAMP = 0.03
export const DAMP_DECAY = 0.4
/**
 * Coordinate sweeps after the steps, by ink count: each is exact for its ink
 * with the rest held, so never worse (one ink needs one).
 */
export const SWEEPS = [0, 1, 2, 2] as const
/**
 * The pull between two alike inks toward equal coverage (alikeWeights): ALIKE
 * of the square of the lesser ink's contrast with the paper, for two inks at
 * the same color, fading to none at ALIKE_UNTIL of that contrast apart.
 */
export const ALIKE = 0.1
export const ALIKE_UNTIL = 0.3
/** Inks nearer each other than this in OKLab look the same, and print as one (mergeInks). */
export const SAME_INK = 0.02
export const SCREENS = ["none", "dots", "grain"] as const
export const MIXINGS = ["multiply", "km"] as const
export const TONES = ["fit", "exact"] as const
export type Mixing = (typeof MIXINGS)[number]
export type Tone = (typeof TONES)[number]
/** The drum's starved blotches and the paper's tooth, design px. */
export const BLOTCH = 28
export const TOOTH = 1.5
/** How much ink grain 1 can starve away, at the worst blotch. */
export const GRAIN_GAIN = 0.35
/** Each plate's dot-screen angle, degrees (the classic 15, 75, 45). */
export const DOT_ANGLES = [15, 75, 45] as const
/** spectral.js's bands. */
export const BANDS = 38
/** Least reflectance a band takes before its K/S (keeps K/S finite). */
export const R_FLOOR = 1e-4

const lin = (v: number) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)
const unlin = (v: number) => (v <= 0.0031308 ? v * 12.92 : 1.055 * v ** (1 / 2.4) - 0.055)
const clamp01 = (v: number) => Math.min(1, Math.max(0, v))
type RGB = readonly number[]

/** A color's 38-band reflectance (spectral.js's upsampling of sRGB 0..1), floored at R_FLOOR. */
export const reflectance = (srgb: RGB): number[] => new Color(srgb.map((v) => clamp01(v) * 255)).R.map((r) => Math.min(1, Math.max(R_FLOOR, r)))
/** Kubelka-Munk K/S of a reflectance. */
export const ks = (r: number) => ((1 - r) * (1 - r)) / (2 * r)
/** The reflectance of a K/S (1 + ks - sqrt(ks^2 + 2 ks), in a form that keeps its precision). */
export const km = (k: number) => 1 / (1 + k + Math.sqrt(k * (k + 2)))

/** Reflectance to linear sRGB: spectral.js's CIE matching and XYZ matrix, read band by band (it is linear). */
let toLinCache: number[][] | null = null
function bandsToLin(): number[][] {
  if (toLinCache) return toLinCache
  const rows: number[][] = [[], [], []]
  for (let b = 0; b < BANDS; b++) {
    const e = new Array<number>(BANDS).fill(0)
    e[b] = 1
    const l = new Color(e).lRGB
    for (let c = 0; c < 3; c++) rows[c]!.push(l[c]!)
  }
  return (toLinCache = rows)
}

/**
 * The primaries of a print, in linear sRGB, indexed by the set of inks that
 * overprint there (bit i: ink i): [0] the paper, [1] ink 0 alone, [3] inks 0
 * and 1, ... 2^n of them for n inks.
 */
export function primaries(paper: RGB, inks: readonly RGB[], mixing: Mixing): [number, number, number][] {
  const n = inks.length
  const out: [number, number, number][] = []
  if (mixing === "multiply") {
    const P = paper.map(lin)
    for (let m = 0; m < 1 << n; m++)
      out.push([0, 1, 2].map((c) => inks.reduce((a, ink, i) => (m & (1 << i) ? (a * lin(ink[c]!)) / Math.max(P[c]!, 1e-6) : a), P[c]!)) as [number, number, number])
    return out.map((c) => c.map(clamp01) as [number, number, number])
  }
  const kp = reflectance(paper).map(ks)
  const ki = inks.map((c) => reflectance(c).map(ks))
  const rows = bandsToLin()
  for (let m = 0; m < 1 << n; m++) {
    const o: [number, number, number] = [0, 0, 0]
    for (let b = 0; b < BANDS; b++) {
      const R = km(Math.max(0, kp[b]! + ki.reduce((a, x, i) => (m & (1 << i) ? a + x[b]! - kp[b]! : a), 0)))
      for (let c = 0; c < 3; c++) o[c]! += R * rows[c]![b]!
    }
    out.push(o.map(clamp01) as [number, number, number])
  }
  return out
}

/** The darkest overprint (every ink), as sRGB 0..1. */
const darkest = (prims: readonly (readonly number[])[]) => prims[prims.length - 1]!.map((v) => clamp01(unlin(clamp01(v))))

/** `tone: "fit"`: a pixel (sRGB) moved so the scene's black lands on the darkest overprint and its white on the paper. */
export function fitTone(px: RGB, prims: readonly (readonly number[])[], paper: RGB): number[] {
  const d = darkest(prims)
  return px.map((v, c) => d[c]! + v * (paper[c]! - d[c]!))
}

/**
 * The print at coverages `k` (linear sRGB) and its slope along each ink's
 * coverage (zero for an ink past the n'th): Demichel's weights, the share of
 * the area where exactly primary m's inks overprint.
 */
function model(prims: readonly (readonly number[])[], k: readonly number[]): { f: number[]; d: number[][] } {
  const n = k.length
  const f = [0, 0, 0]
  const d = [0, 1, 2].map(() => [0, 0, 0])
  for (let m = 0; m < 1 << n; m++) {
    const fac = [0, 1, 2].map((i) => (i >= n ? 1 : m & (1 << i) ? k[i]! : 1 - k[i]!))
    const sgn = [0, 1, 2].map((i) => (m & (1 << i) ? 1 : -1))
    const P = prims[m]!
    for (let c = 0; c < 3; c++) {
      f[c]! += fac[0]! * fac[1]! * fac[2]! * P[c]!
      d[0]![c]! += sgn[0]! * fac[1]! * fac[2]! * P[c]!
      d[1]![c]! += fac[0]! * sgn[1]! * fac[2]! * P[c]!
      d[2]![c]! += fac[0]! * fac[1]! * sgn[2]! * P[c]!
    }
  }
  for (let i = n; i < 3; i++) d[i] = [0, 0, 0]
  return { f, d }
}

const dot3 = (a: readonly number[], b: readonly number[]) => a[0]! * b[0]! + a[1]! * b[1]! + a[2]! * b[2]!

/** A print's color (sRGB 0..1), as the GLSL composites it: the inks at coverages `cov` over the paper. */
export function print(paper: RGB, inks: readonly RGB[], cov: readonly number[], mixing: Mixing): [number, number, number] {
  return model(primaries(paper, inks, mixing), cov).f.map((v) => clamp01(unlin(clamp01(v)))) as [number, number, number]
}

/** The 3 x 3 solve of (A + lambda I) x = g, by the adjugate (as GLSL's inverse does). */
function solve3(A: number[][], g: readonly number[], lambda: number): number[] {
  const a = A.map((r, i) => r.map((v, j) => v + (i === j ? lambda : 0)))
  const [r0, r1, r2] = a as [number[], number[], number[]]
  const c00 = r1[1]! * r2[2]! - r1[2]! * r2[1]!
  const c01 = r1[2]! * r2[0]! - r1[0]! * r2[2]!
  const c02 = r1[0]! * r2[1]! - r1[1]! * r2[0]!
  const det = r0[0]! * c00 + r0[1]! * c01 + r0[2]! * c02
  const inv = [
    [c00, r0[2]! * r2[1]! - r0[1]! * r2[2]!, r0[1]! * r1[2]! - r0[2]! * r1[1]!],
    [c01, r0[0]! * r2[2]! - r0[2]! * r2[0]!, r0[2]! * r1[0]! - r0[0]! * r1[2]!],
    [c02, r0[1]! * r2[0]! - r0[0]! * r2[1]!, r0[0]! * r1[1]! - r0[1]! * r1[0]!],
  ]
  return inv.map((row) => dot3(row, g) / det)
}

/** A color (sRGB 0..1) in OKLab, a perceptual space: a distance there reads alike in light and dark. */
export function oklab(c: RGB): [number, number, number] {
  const [r, g, b] = c.map(lin) as [number, number, number]
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b)
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b)
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b)
  return [0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s, 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s, 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s]
}

/**
 * The inks that print: each one, unless it repeats an earlier one (within
 * SAME_INK in OKLab, so it looks the same), with the index of each kept ink.
 * A repeat would make the separation's normal matrix singular, its plate a
 * coin toss with the first's; merged, it prints nothing and the first
 * carries its share. (A repeat does not print darker: its overprint on
 * itself is gone with it.) Inks that are alike but visibly different stay
 * plates of their own, pulled toward equal coverage (alikeWeights).
 */
export function mergeInks<T extends RGB>(inks: readonly T[]): { inks: T[]; kept: number[] } {
  const ok = inks.map(oklab)
  const kept: number[] = []
  inks.forEach((_, i) => {
    const near = (j: number) => Math.hypot(ok[i]![0] - ok[j]![0], ok[i]![1] - ok[j]![1], ok[i]![2] - ok[j]![2]) <= SAME_INK
    if (!kept.some(near)) kept.push(i)
  })
  return { inks: kept.map((i) => inks[i]!), kept }
}

/**
 * The separation, as the GLSL does it: each ink's coverage 0..1 of an sRGB
 * pixel (0 for an ink merged onto an earlier one's plate). `tone` defaults to
 * "exact" here, the strict inverse the tests round-trip; the stage's own
 * default is "fit".
 */
export function separate(px: RGB, paper: RGB, all: readonly RGB[], mixing: Mixing, tone: Tone = "exact"): number[] {
  const { inks, kept } = mergeInks(all)
  const out = all.map(() => 0)
  separateMerged(px, paper, inks, mixing, tone).forEach((v, i) => (out[kept[i]!] = v))
  return out
}

/**
 * The pull between each pair of inks toward equal coverage (w01, w02, w12):
 * strong for two alike inks (their contrast-relative distance under
 * ALIKE_UNTIL), fading to none for distinct ones. Two alike inks print
 * nearly the same, so a pixel cannot say how to split it between them, and
 * the split would swing from pixel to pixel; the pull settles it, smoothly.
 */
export function alikeWeights(inks: readonly RGB[], paper: RGB): [number, number, number] {
  const P = paper.map(lin)
  const I = inks.map((c) => c.map(lin))
  const far = (a: readonly number[], b: readonly number[]) => Math.hypot(a[0]! - b[0]!, a[1]! - b[1]!, a[2]! - b[2]!)
  const w = (i: number, j: number) => {
    if (!I[i] || !I[j]) return 0
    const c = Math.min(far(I[i]!, P), far(I[j]!, P))
    if (c <= 0) return 0
    const s = Math.max(0, 1 - far(I[i]!, I[j]!) / c / ALIKE_UNTIL)
    return ALIKE * s * s * c * c
  }
  return [w(0, 1), w(0, 2), w(1, 2)]
}

function separateMerged(px: RGB, paper: RGB, inks: readonly RGB[], mixing: Mixing, tone: Tone): number[] {
  const prims = primaries(paper, inks, mixing)
  const L = (tone === "fit" ? fitTone(px, prims, paper) : px).map(lin)
  const n = inks.length
  const [w01, w02, w12] = alikeWeights(inks, paper)
  // The pull as a graph Laplacian: its quadratic form is the sum of w_ij (k_i - k_j)^2.
  const W = [
    [w01 + w02, -w01, -w02],
    [-w01, w01 + w12, -w12],
    [-w02, -w12, w02 + w12],
  ]
  let k = [0, 0, 0].slice(0, n)
  let { f, d } = model(prims, k)
  let damp = DAMP
  for (let it = 0; it < STEPS[n as 1 | 2 | 3]; it++) {
    const kk = [k[0] ?? 0, k[1] ?? 0, k[2] ?? 0]
    const A = d.map((a, i) => d.map((b, j) => dot3(a, b) + W[i]![j]!))
    const g = d.map((a, i) => dot3(a, L.map((v, c) => v - f[c]!)) - dot3(W[i]!, kk))
    const lambda = damp * (A[0]![0]! + A[1]![1]! + A[2]![2]!) + RIDGE
    // The active set: an ink at 0 or 1 that the step would push further out is held there.
    const free = [0, 1, 2].map((i) => i < n && !((kk[i]! <= 0 && g[i]! <= 0) || (kk[i]! >= 1 && g[i]! >= 0)))
    const step = solve3(
      A.map((row, i) => row.map((v, j) => (free[i] && free[j] ? v : i === j ? 1 : 0))),
      g.map((v, i) => (free[i] ? v : 0)),
      lambda,
    )
    k = k.map((v, i) => clamp01(v + step[i]!))
    ;({ f, d } = model(prims, k))
    damp *= DAMP_DECAY
  }
  // Coordinate sweeps: each exact for its ink with the rest held.
  for (let sw = 0; sw < SWEEPS[n as 1 | 2 | 3]; sw++)
    for (let i = 0; i < n; i++) {
      const { f, d } = model(prims, k)
      const kk = [k[0] ?? 0, k[1] ?? 0, k[2] ?? 0]
      const dd = dot3(d[i]!, d[i]!) + W[i]![i]!
      if (dd > 1e-10) k[i] = clamp01(k[i]! + (dot3(d[i]!, L.map((v, c) => v - f[c]!)) - dot3(W[i]!, kk)) / dd)
    }
  return k
}

/**
 * Taps (or their ALU equivalent) per pass, beyond each pass's own read.
 * Separation: the sRGB decode (2), then 1 + STEPS[n] + SWEEPS[n] x n
 * evaluations of the print model (MODEL_TAPS each: a trilinear lerp over the
 * eight primaries and its slopes; one at the start, one per step, one per
 * ink per sweep) and STEPS[n] 3 x 3 solves (SOLVE_TAPS each, an inverse).
 * Print, per plate: its read at an offset (2), the grain's two blotch
 * octaves and its tooth (12 hashes and two turns: 6), the screen (a table
 * read and two hashes, or two cosines: 2); then one model and the sRGB
 * encode (2). Fitted to scripts/riso-check.cjs's timings
 * and held by scripts/raster-fuzz.cjs (its record, riso:*); upper bounds,
 * as COST is.
 */
export const MODEL_TAPS = 2
export const SOLVE_TAPS = 3
export const separationTaps = (n: number) => {
  const steps = STEPS[n as 1 | 2 | 3]
  return 2 + (1 + steps + SWEEPS[n as 1 | 2 | 3] * n) * MODEL_TAPS + steps * SOLVE_TAPS
}
export const printTaps = (p: Params, n: number) => n * (2 + ((p.grain as number) > 0 ? 6 : 0) + (p.screen === "none" ? 0 : 2)) + 2 + MODEL_TAPS

// The print model, shared by both passes: at coverages k (only the first $n
// count; the rest are 0), the print f in linear sRGB and its slope d0, d1,
// d2 along each coverage. Demichel's weights over the eight primaries are a
// trilinear interpolation between them (corner m at bits x, y, z), so the
// slopes come from the same lerps. Primaries past 2^n repeat the ones
// without the unused inks (risoUniforms), so no branch on $n is needed.
const PRINT_MODEL = `
uniform int $n;
uniform vec3 $prim[${MAX_PRIMS}];
void $model(vec3 k, out vec3 f, out vec3 d0, out vec3 d1, out vec3 d2) {
  vec3 x00 = $prim[1] - $prim[0];
  vec3 x10 = $prim[3] - $prim[2];
  vec3 x01 = $prim[5] - $prim[4];
  vec3 x11 = $prim[7] - $prim[6];
  vec3 e00 = $prim[0] + k.x * x00;
  vec3 e10 = $prim[2] + k.x * x10;
  vec3 e01 = $prim[4] + k.x * x01;
  vec3 e11 = $prim[6] + k.x * x11;
  vec3 g0 = mix(e00, e10, k.y);
  vec3 g1 = mix(e01, e11, k.y);
  f = mix(g0, g1, k.z);
  d2 = $n > 2 ? g1 - g0 : vec3(0.0);
  d1 = $n > 1 ? mix(e10 - e00, e11 - e01, k.z) : vec3(0.0);
  d0 = mix(mix(x00, x10, k.y), mix(x01, x11, k.y), k.z);
}
`

/** GLSL: sweep sw's exact coordinate update of ink i of the coverages k (with the pull W), if it prints. */
const sweepGlsl = (i: number, sw: number) => `  if ($n > ${i} && sweeps > ${sw}) {
    $model(k, f, d0, d1, d2);
    float dd = dot(d${i}, d${i}) + W[${i}][${i}];
    if (dd > 1e-10) k.${"xyz"[i]} = clamp(k.${"xyz"[i]} + (dot(d${i}, L - f) - dot(W[${i}], k)) / dd, 0.0, 1.0);
  }`
const SEPARATION = `${PRINT_MODEL}
uniform int $tone;
uniform vec3 $alike;
uniform vec3 $dark;
uniform vec3 $paperS;
vec3 $toLin(vec3 c) { return mix(c / 12.92, pow((c + 0.055) / 1.055, vec3(2.4)), step(vec3(0.04045), c)); }
vec4 $pass(vec2 p, ivec2 ip, vec2 uv, float hf) {
  vec3 c = tap($src, ip).rgb;
  // fit: the scene's black to the darkest overprint, its white to the paper (in sRGB, so its tones keep their steps).
  if ($tone == 0) c = $dark + c * ($paperS - $dark);
  vec3 L = $toLin(c);
  vec3 k = vec3(0.0);
  vec3 f, d0, d1, d2;
  vec3 live = vec3(1.0, $n > 1 ? 1.0 : 0.0, $n > 2 ? 1.0 : 0.0);
  int steps = $n == 1 ? ${STEPS[1]} : $n == 2 ? ${STEPS[2]} : ${STEPS[3]};
  // The pull between alike inks, a graph Laplacian (symmetric, so row i is column i).
  mat3 W = mat3(
    $alike.x + $alike.y, -$alike.x, -$alike.y,
    -$alike.x, $alike.x + $alike.z, -$alike.z,
    -$alike.y, -$alike.z, $alike.y + $alike.z);
  $model(k, f, d0, d1, d2);
  float damp = ${DAMP.toExponential()};
  for (int it = 0; it < ${STEPS[3]}; it++) {
    if (it >= steps) break;
    // Damped Gauss-Newton on a fixed schedule over the active set, as riso.ts separate.
    mat3 A = mat3(
      dot(d0, d0), dot(d1, d0), dot(d2, d0),
      dot(d0, d1), dot(d1, d1), dot(d2, d1),
      dot(d0, d2), dot(d1, d2), dot(d2, d2)) + W;
    vec3 r = L - f;
    vec3 g = vec3(dot(d0, r), dot(d1, r), dot(d2, r)) - W * k;
    float lam = damp * (A[0][0] + A[1][1] + A[2][2]) + ${RIDGE.toExponential()};
    // An ink at 0 or 1 that the step would push further out is held there.
    vec3 fr = live * (1.0 - step(k, vec3(0.0)) * step(g, vec3(0.0))) * (1.0 - step(vec3(1.0), k) * step(vec3(0.0), g));
    A = matrixCompMult(A, outerProduct(fr, fr)) + mat3(1.0 - fr.x, 0.0, 0.0, 0.0, 1.0 - fr.y, 0.0, 0.0, 0.0, 1.0 - fr.z) + mat3(lam);
    k = clamp(k + inverse(A) * (g * fr), 0.0, 1.0) * live;
    $model(k, f, d0, d1, d2);
    damp *= ${DAMP_DECAY.toFixed(2)};
  }
  // Coordinate sweeps: each exact for its ink with the others held (the model is linear in each).
  int sweeps = $n == 1 ? ${SWEEPS[1]} : $n == 2 ? ${SWEEPS[2]} : ${SWEEPS[3]};
${Array.from({ length: SWEEPS[3] }, (_, sw) => [0, 1, 2].map((i) => sweepGlsl(i, sw)).join("\n")).join("\n")}
  return vec4(k, 1.0);
}
`

const PRINT = `${PRINT_MODEL}
uniform float $offset;
uniform float $rotate;
uniform vec2 $center;
uniform float $grain;
uniform int $screen;
uniform float $cell;
uniform sampler2D $blue;
float $vnoise(vec2 u, uint seed) {
  ivec2 g = ivec2(floor(u));
  vec2 f = fract(u);
  f = f * f * (3.0 - 2.0 * f);
  float a = sHash01(g, seed);
  float b = sHash01(g + ivec2(1, 0), seed);
  float c = sHash01(g + ivec2(0, 1), seed);
  float d = sHash01(g + ivec2(1, 1), seed);
  return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}
vec2 $rot(vec2 v, float a) { float c = cos(a); float s = sin(a); return vec2(c * v.x - s * v.y, s * v.x + c * v.y); }
vec3 $unlin(vec3 c) { return mix(c * 12.92, 1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055, step(vec3(0.0031308), c)); }
// Plate i's ink 0..1 at output px ip, from coverage c read at its own design px q.
float $plate(ivec2 ip, vec2 q, int i, uint si, float c, float ang, float hf) {
  // The drum starves the ink in blotches, with the paper's tooth in them.
  if ($grain > 0.0) {
    // Two blotch octaves on turned grids (one grid alone prints as squares), then the tooth.
    float m = 0.4 * $vnoise($rot(q, 0.62) / ${BLOTCH.toFixed(1)}, si ^ 0x68e31da4u)
      + 0.3 * $vnoise($rot(q, -1.13) / ${(BLOTCH * 0.43).toFixed(2)}, si ^ 0x1b873593u)
      + 0.3 * $vnoise(q / ${TOOTH.toFixed(2)}, si ^ 0xb5297a4du);
    c *= 1.0 - $grain * hf * ${GRAIN_GAIN.toFixed(2)} * smoothstep(0.3, 0.8, m);
  }
  // The screen: ink or paper per cell (a stochastic speck, or an angled dot).
  if ($screen == 2) {
    // A stochastic (FM) screen: the 64 x 64 blue-noise rank map on the output grid, its cell
    // rounded to whole px (a cell on a moved plate's own grid aliases, in tiles where the turn
    // slips its phase; a stochastic screen shows no misregistration anyway), offset per plate
    // by its seed and turned or mirrored per plate so no two plates correlate.
    ivec2 o = ivec2(int(sHash(ivec2(0, 3), si) & 63u), int(sHash(ivec2(1, 3), si) & 63u));
    ivec2 g = (ip / max(1, int($cell * uK + 0.5)) + o) & 63;
    if (i == 1) g = g.yx;
    else if (i == 2) g = ivec2(63 - g.y, g.x);
    vec4 t = texelFetch($blue, g, 0);
    float th = (floor(t.r * 255.0 + 0.5) + 256.0 * floor(t.g * 255.0 + 0.5) + 0.5) / 4096.0;
    c = mix(c, c > th ? 1.0 : 0.0, hf);
  } else if ($screen == 1) {
    vec2 u = $rot(q, ang) / $cell;
    float s = 0.5 + 0.25 * (cos(6.28318531 * u.x) + cos(6.28318531 * u.y));
    // Anti-aliased over about one output px of the spot function (its steepest slope is
    // pi/2 per cell), its threshold kept w/2 inside 0..1 so no coverage is paper only and
    // full coverage is solid ink.
    float w = clamp(1.57079633 / ($cell * uK), 1e-3, 0.5);
    float th = 0.5 * w + (1.0 - s) * (1.0 - w);
    c = mix(c, clamp((c - th) / w + 0.5, 0.0, 1.0), hf);
  }
  return clamp(c, 0.0, 1.0);
}
// Where plate i (1 or 2) reads its coverage for design px p: shifted offset design px in a
// seeded direction and turned up to rotate radians either way about the centre.
vec2 $place(vec2 p, int i) {
  float a = sHash01(ivec2(i, 1), $seed) * 6.28318531;
  float t = $rotate * (sHash01(ivec2(i, 2), $seed) * 2.0 - 1.0);
  return $center + $rot(p - $offset * vec2(cos(a), sin(a)) - $center, -t);
}
vec4 $pass(vec2 p, ivec2 ip, vec2 uv, float hf) {
  // The key plate (the first ink) never moves; each plate is unrolled, so every index is a constant.
  vec3 k = vec3($plate(ip, p, 0, $seed ^ 0x9e3779b9u, tap($src, ip).x, ${((DOT_ANGLES[0] * Math.PI) / 180).toFixed(6)}, hf), 0.0, 0.0);
  if ($n > 1) {
    vec2 q = $place(p, 1);
    k.y = $plate(ip, q, 1, $seed ^ 0x3c6ef372u, tapUv($src, q * uK / uRes).y, ${((DOT_ANGLES[1] * Math.PI) / 180).toFixed(6)}, hf);
  }
  if ($n > 2) {
    vec2 q = $place(p, 2);
    k.z = $plate(ip, q, 2, $seed ^ 0xdaa66d2bu, tapUv($src, q * uK / uRes).z, ${((DOT_ANGLES[2] * Math.PI) / 180).toFixed(6)}, hf);
  }
  vec3 f, d0, d1, d2;
  $model(k, f, d0, d1, d2);
  return vec4($unlin(clamp(f, 0.0, 1.0)), 1.0);
}
`

/** The uniforms of a print at these params. */
export function risoUniforms(p: Params, ctx: StageContext) {
  // An ink that repeats an earlier one is merged onto its plate (see mergeInks); the plates after it move up.
  const paper = ctx.color(p.paper)
  const inks = mergeInks((p.inks as unknown[]).map((v) => ctx.color(v))).inks
  const prims = primaries(paper, inks, p.mixing as Mixing)
  // Every corner of the GLSL's trilinear model: a corner naming an ink past the n'th is the
  // primary without it (that ink's coverage is 0, so it never weighs in).
  const prim: number[] = []
  for (let m = 0; m < MAX_PRIMS; m++) prim.push(...prims[m & (prims.length - 1)]!)
  return {
    n: inks.length,
    prim,
    alike: alikeWeights(inks, paper),
    tone: TONES.indexOf(p.tone as Tone),
    dark: darkest(prims),
    paperS: [...paper],
    offset: p.offset as number,
    rotate: ((p.rotate as number) * Math.PI) / 180,
    center: [ctx.W / 2, ctx.H / 2],
    grain: p.grain as number,
    screen: SCREENS.indexOf(p.screen as (typeof SCREENS)[number]),
    cell: p.cell as number,
  }
}

const num = (min: number, max: number, def: number, help: string) => ({ kind: "number" as const, min, max, default: def, help })

export const riso: ConvStage = {
  type: "riso",
  class: 6,
  kind: "convolution",
  help: "The scene printed on a risograph: separated into 1 to 3 spot inks (roles) over a paper role, each plate after the first misregistered by offset design px and turned up to rotate degrees, the ink mottled where the drum starves (grain), each plate screened (grain: a blue-noise speck of cell design px; dots: an angled dot screen; none), the scene's tones fitted between the darkest overprint and the paper (tone fit) or taken as they are (exact), and the inks overprinted subtractively (km: Kubelka-Munk over the colors' spectra, blue over yellow reads green; multiply: linear light). Class 6 (print): one print stage a chain. With a screen or grain it adds noise. Two inks, offset 0, rotate 0, grain 0 and screen none is a duotone.",
  params: {
    inks: { kind: "colors", min: 1, max: MAX_INKS, default: ["ground", "red"], help: `the spot inks, 1 to ${MAX_INKS} roles, the first the key plate (never moved)` },
    paper: { kind: "color", default: "paper", help: "the paper the inks print on: a role (a light one; inks only darken it)" },
    offset: num(0, 8, 2.5, "how far each plate after the first is shifted, design px, in a seeded direction (0: in register)"),
    rotate: num(0, 1, 0.15, "how far each plate after the first may turn about the centre, degrees (0.15 moves a corner up to about 2.9 design px)"),
    grain: num(0, 1, 0.5, "how much the drum starves the ink in blotches (about 28 design px, with a 1.5 design px paper tooth); 0: even ink"),
    screen: { kind: "enum", options: SCREENS, default: "grain", help: "how each plate's coverage becomes ink: grain (a stochastic blue-noise speck screen, the risograph's own), dots (an angled dot screen: 15, 75 and 45 degrees) or none (continuous tone)" },
    cell: num(1, 8, 1.5, "the screen's cell, design px: the speck's size, or the dot screen's pitch"),
    tone: { kind: "enum", options: TONES, default: "fit", help: "how the scene's tones meet the print's: fit (the scene's black prints as the darkest overprint and its white as the paper, so a dark scene keeps its steps) or exact (each color separates as it is: a picture already printed in two distinct inks comes back as it was)" },
    mixing: { kind: "enum", options: MIXINGS, default: "km", help: "how overprints mix: km (Kubelka-Munk over the colors' spectra, from spectral.js: blue over yellow is green) or multiply (linear light)" },
  },
  example: { type: "riso", inks: ["blue", "red"], paper: "paper", offset: 2.5, rotate: 0.15, grain: 0.5, screen: "grain", cell: 1.5, tone: "fit", mixing: "km" },
  addsNoise: (p) => p.screen !== "none" || (p.grain as number) > 0,
  passes: (p) => {
    const n = (p.inks as unknown[]).length
    return [
      { scale: 1, taps: separationTaps(n), glsl: SEPARATION },
      { scale: 1, taps: printTaps(p, n), glsl: PRINT },
    ]
  },
  uniforms: (p, ctx) => risoUniforms(p, ctx),
  tables: { blue: BLUE_TABLE },
  fuzz: {
    defaults: [{ type: "riso" }],
    widest: [{ type: "riso", inks: ["blue", "red", "yellow"], offset: 8, rotate: 1, grain: 1, screen: "dots", cell: 1, quiet: 0 }],
    duotone: [{ type: "riso", inks: ["ink", "red"], offset: 0, rotate: 0, grain: 0, screen: "none", mixing: "multiply" }],
  },
}
