// quantize: snap every pixel to a few palette colors, with an ordered
// dither between the two nearest.
//
// Two ways to name the colors:
//
// - `roles`: 2 to 8 palette roles; each pixel goes to the nearest in OKLab.
// - `ramp` + `steps`: 2 to 6 roles, first to last, and `steps` tones evenly
//   along them (mixed in OKLab). A pixel's OKLab lightness picks its place
//   on the ramp: it falls between the two steps whose lightness brackets
//   it, so a ramp from ink to paper reads a scene as tones of ink. That
//   needs the ramp's lightness to run one way; a ramp that turns back (ink,
//   paper, ink) or ends where it starts spaces its steps evenly on a
//   lightness axis instead, and its dither does not keep the average.
//
// With `dither: "none"` the result is flat bands (a tone stage, class 2).
// With a dither, each pixel picks between its two nearest colors by an
// ordered threshold map (a print stage, class 6, that adds noise), so an
// area's average keeps the input's color. The split is made in linear
// light, so the spatial average matches what the eye averages (for roles,
// and for a ramp whose lightness runs one way): a mid grey
// dithered in black and white reads as that grey, not darker. `spread` 0..1
// narrows the dither toward the hard OKLab split (at 0 the result is the
// nearest color again); `quiet` narrows it inside the bar band the same way.
// `cell` sets the size of the map's cells in design px (rounded to whole
// output px, at least 1): 1 is a fine anti-banding dither, 2 to 4 a chunky
// print. The cell only sizes the dither: edges stay at full resolution.
//
// The maps: "bayer4" and "bayer8" (computed, no table), "ign" (Jimenez's
// interleaved gradient noise, one line), and "blue" (a 64 x 64
// void-and-cluster rank map, blue-noise.ts). The stage's seed offsets the
// map, so two scenes do not share a pattern.
//
// Per-layer ramps (`"ramp": "per-layer"`: each layer quantized along its own
// colors) need the G-buffer's layer IDs. That hook is not built: `ramp` takes
// roles only. When the G-buffer lands, it adds the keyword to `ramp`, sets
// `gbuffer` for it, and fills `$col` per layer from a table indexed by the
// pixel's layer ID instead of from one ramp; the rest of this program (the
// lightness axis, the two-level dither) stays as it is.

import type { Params } from "../../catalog.ts"
import { RASTER_BUDGET } from "../../budget.ts"
import { hexToOklab, mixOklab } from "../../../tokens/color.ts"
import type { PointStage, StageClass } from "../types.ts"
import { BLUE_NOISE_64 } from "./blue-noise-data.ts"
import { BLUE_SIZE } from "./blue-noise.ts"

export const DITHERS = ["none", "bayer4", "bayer8", "ign", "blue"] as const
export type Dither = (typeof DITHERS)[number]

/** Most roles a `roles` list takes, and most steps a ramp takes (the GLSL arrays' sizes). */
export const MAX_ROLES = 8
export const MAX_STEPS = 16
/** Most roles a ramp takes. */
export const MAX_RAMP = 6
/** A ramp whose ends' lightness differ by less than this reads tone over the whole 0..1 range instead. */
export const FLAT_RAMP = 0.02
/** Least lightness between two neighboring ramp steps for the ramp to count as running one way. */
export const MIN_STEP_L = 1e-4

/**
 * The OKLab lightness each ramp step sits at on the pixel's lightness axis,
 * given the steps (#rrggbb): each step's own lightness when they run one way
 * (so a dithered area between two steps averages to the input); otherwise
 * evenly from the first step's lightness to the last's, or over 0..1 when
 * those differ by less than FLAT_RAMP.
 */
export function rampAxis(levels: readonly string[]): number[] {
  const L = levels.map((h) => hexToOklab(h).L)
  const n = L.length
  const dir = Math.sign(L[n - 1]! - L[0]!)
  const flat = Math.abs(L[n - 1]! - L[0]!) < FLAT_RAMP
  if (!flat && L.every((v, j) => j === 0 || (v - L[j - 1]!) * dir > MIN_STEP_L)) return L
  const [a, b] = flat ? [0, 1] : [L[0]!, L[n - 1]!]
  return L.map((_, j) => a + ((b - a) * j) / (n - 1))
}

const hex = (c: readonly number[]) => "#" + c.map((v) => Math.round(Math.min(1, Math.max(0, v)) * 255).toString(16).padStart(2, "0")).join("")
const lin = (v: number) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)
const unhex = (h: string): [number, number, number] => {
  const n = parseInt(h.slice(1, 7), 16)
  return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255]
}

/** Which colors a stage at these params uses. */
export const usesRamp = (p: Params) => Array.isArray(p.ramp) && p.ramp.length > 0

/**
 * The ramp's `steps` tones as #rrggbb: evenly along the polyline through its
 * roles' colors (given as #rrggbb), mixed in OKLab.
 */
export function rampLevels(stops: readonly string[], steps: number): string[] {
  const out: string[] = []
  const segs = stops.length - 1
  for (let j = 0; j < steps; j++) {
    const u = (j / (steps - 1)) * segs
    const s = Math.min(segs - 1, Math.floor(u))
    out.push(mixOklab(stops[s]!, stops[s + 1]!, u - s))
  }
  return out
}

/** The dither's index in the GLSL. */
const ditherIndex = (d: unknown) => Math.max(0, DITHERS.indexOf(d as Dither))

/** Output px per map cell: `cell` design px at `k` output px each, whole, at least 1. */
export const cellPx = (cell: number, k: number) => Math.max(1, Math.round(cell * k))

/** The blue-noise map as a table: each texel's rank, low byte in R, high byte in G. */
const BLUE_TABLE = (() => {
  const n = BLUE_SIZE * BLUE_SIZE
  const data = new Uint8Array(n * 4)
  for (let i = 0; i < n; i++) {
    const r = parseInt(BLUE_NOISE_64.slice(i * 3, i * 3 + 3), 16)
    data[i * 4] = r & 255
    data[i * 4 + 1] = r >> 8
    data[i * 4 + 3] = 255
  }
  return { w: BLUE_SIZE, h: BLUE_SIZE, data }
})()

const GLSL = `
uniform int $mode;
uniform int $n;
uniform vec3 $lab[${MAX_ROLES}];
uniform vec3 $lin[${MAX_ROLES}];
uniform vec3 $col[${MAX_STEPS}];
uniform float $lev[${MAX_STEPS}];
uniform int $dither;
uniform int $cell;
uniform float $spread;
uniform sampler2D $blue;
vec3 $toLin(vec3 c) { return mix(c / 12.92, pow((c + 0.055) / 1.055, vec3(2.4)), step(vec3(0.04045), c)); }
vec3 $toLab(vec3 c) {
  vec3 lms = vec3(
    dot(c, vec3(0.4122214708, 0.5363325363, 0.0514459929)),
    dot(c, vec3(0.2119034982, 0.6806995451, 0.1073969566)),
    dot(c, vec3(0.0883024619, 0.2817188376, 0.6299787005)));
  lms = pow(max(lms, vec3(1e-10)), vec3(1.0 / 3.0));
  return vec3(
    dot(lms, vec3(0.2104542553, 0.793617785, -0.0040720468)),
    dot(lms, vec3(1.9779984951, -2.428592205, 0.4505937099)),
    dot(lms, vec3(0.0259040371, 0.7827717662, -0.808675766)));
}
vec3 $labToLin(vec3 o) {
  vec3 lms = vec3(
    o.x + 0.3963377774 * o.y + 0.2158037573 * o.z,
    o.x - 0.1055613458 * o.y - 0.0638541728 * o.z,
    o.x - 0.0894841775 * o.y - 1.291485548 * o.z);
  lms = lms * lms * lms;
  return vec3(
    dot(lms, vec3(4.0767416621, -3.3077115913, 0.2309699292)),
    dot(lms, vec3(-1.2684380046, 2.6097574011, -0.3413193965)),
    dot(lms, vec3(-0.0041960863, -0.7034186147, 1.707614701)));
}
// The threshold at this pixel's map cell, 0..1 (the seed offsets the map).
float $threshold(ivec2 ip) {
  ivec2 q = ip / $cell + ivec2(int($seed & 63u), int(($seed >> 6u) & 63u));
  if ($dither == 1 || $dither == 2) {
    int bits = $dither == 1 ? 2 : 3;
    int v = 0;
    for (int i = 0; i < 3; i++) {
      if (i >= bits) break;
      int xb = (q.x >> i) & 1;
      int yb = (q.y >> i) & 1;
      v = (v << 2) | ((xb ^ yb) << 1) | yb;
    }
    return (float(v) + 0.5) / float(1 << (2 * bits));
  }
  if ($dither == 3) return fract(52.9829189 * fract(0.06711056 * float(q.x) + 0.00583715 * float(q.y)));
  vec4 t = texelFetch($blue, q & 63, 0);
  return (floor(t.r * 255.0 + 0.5) + 256.0 * floor(t.g * 255.0 + 0.5) + 0.5) / 4096.0;
}
// Pick b over a when the linear-light fraction t passes the threshold, narrowed
// by s toward m (the fraction at the two colors' OKLab midpoint: the hard split).
bool $pick(float t, float m, ivec2 ip, float s) {
  if ($dither == 0) return t > m;
  return t > mix(m, $threshold(ip), s);
}
vec3 $apply(vec3 c, vec2 p, ivec2 ip, float hf) {
  vec3 cl = $toLin(clamp(c, 0.0, 1.0));
  vec3 ok = $toLab(cl);
  float s = $spread * hf;
  if ($mode == 1) {
    // Ramp: place the pixel on the lightness axis, between the two steps
    // that bracket it ($lev runs one way, up or down; past an end, the end
    // segment, and the clamps below pin it to that end).
    float dir = $lev[$n - 1] >= $lev[0] ? 1.0 : -1.0;
    int j = 0;
    float la = $lev[0];
    float lb = $lev[1];
    for (int i = 1; i < ${MAX_STEPS} - 1; i++) {
      if (i >= $n - 1) break;
      float past = dir * (ok.x - $lev[i]) >= 0.0 ? 1.0 : 0.0;
      j += int(past);
      la = mix(la, $lev[i], past);
      lb = mix(lb, $lev[i + 1], past);
    }
    float lc = ok.x;
    float ya = la * la * la;
    float d = lb * lb * lb - ya;
    float lm = 0.5 * (la + lb);
    // Linear light along the axis is lightness cubed (OKLab's L of a grey).
    float t = clamp((lc * lc * lc - ya) / d, 0.0, 1.0);
    float m = clamp((lm * lm * lm - ya) / d, 0.0, 1.0);
    return $col[$pick(t, m, ip, s) ? j + 1 : j];
  }
  // Roles: the two nearest in OKLab, tracked by value (indexing the arrays
  // by a per-pixel index afterwards is a gather, several times slower here).
  vec3 la = $lab[0];
  vec3 lb = $lab[1];
  vec3 na = $lin[0];
  vec3 nb = $lin[1];
  vec3 ca = $col[0];
  vec3 cb = $col[1];
  vec3 e0 = ok - la;
  vec3 e1 = ok - lb;
  float da = dot(e0, e0);
  float db = dot(e1, e1);
  if (db < da) {
    vec3 t3 = la; la = lb; lb = t3;
    t3 = na; na = nb; nb = t3;
    t3 = ca; ca = cb; cb = t3;
    float t1 = da; da = db; db = t1;
  }
  for (int i = 2; i < ${MAX_ROLES}; i++) {
    if (i >= $n) break;
    vec3 li = $lab[i];
    vec3 e = ok - li;
    float dd = dot(e, e);
    // Branch-free (neighboring pixels take different branches): first, second, or neither.
    float first = dd < da ? 1.0 : 0.0;
    float second = (1.0 - first) * (dd < db ? 1.0 : 0.0);
    lb = mix(mix(lb, la, first), li, second);
    nb = mix(mix(nb, na, first), $lin[i], second);
    cb = mix(mix(cb, ca, first), $col[i], second);
    db = mix(mix(db, da, first), dd, second);
    la = mix(la, li, first);
    na = mix(na, $lin[i], first);
    ca = mix(ca, $col[i], first);
    da = mix(da, dd, first);
  }
  if ($dither == 0) return ca;
  // The pixel's place between the two, along the OKLab segment (so the hard
  // split, at 0.5, is the nearest color), then that point's fraction in
  // linear light (so the dither keeps the average the eye sees).
  vec3 lab = lb - la;
  float tok = clamp(dot(ok - la, lab) / max(dot(lab, lab), 1e-12), 0.0, 1.0);
  vec3 ab = nb - na;
  float len = max(dot(ab, ab), 1e-12);
  float t = clamp(dot($labToLin(la + tok * lab) - na, ab) / len, 0.0, 1.0);
  float m = clamp(dot($labToLin(la + 0.5 * lab) - na, ab) / len, 0.0, 1.0);
  return $pick(t, m, ip, s) ? cb : ca;
}
`

const colors = (min: number, max: number, help: string) => ({ kind: "colors" as const, min, max, default: [], help })

export const quantize: PointStage = {
  type: "quantize",
  class: (p: Params): StageClass => (p.dither === "none" ? 2 : 6),
  kind: "point",
  help: `Snaps each pixel to the nearest of a few palette roles (roles), or to tone steps along a ramp of roles (ramp + steps), in OKLab; with a dither, an ordered pattern between the two nearest keeps each area's average in linear light (an sRGB 128 gray dithered in black and white is 21.6% white, the way the eye averages it, not 50%; this holds for roles and for a ramp whose lightness runs one way, and a ramp that turns back keeps only its order). Without a dither (dither none) it is a tone stage (class 2: flat bands that line and lens stages can follow); with one it is the chain's print stage (class 6) and adds noise, so it needs grain 0 and no other print or noise stage (at spread 0 it adds no noise, and grain is allowed). quiet narrows the dither inside the bar band the way spread does, toward flat color. The spec's seed offsets the threshold map, so two scenes do not share a pattern. Edges stay at full resolution; only the dither pattern is coarser. A per-layer ramp is not available: ramp takes roles only. Cost: one point-wise pass, merged with point-wise neighbors; more roles, more steps and a dither each cost more taps (four dithered roles about 1.85 of the ${RASTER_BUDGET}-pass raster budget).`,
  params: {
    roles: colors(0, MAX_ROLES, `the colors to snap to, 2 to ${MAX_ROLES} roles (nearest in OKLab); give this or ramp`),
    ramp: colors(0, MAX_RAMP, `a ramp of 2 to ${MAX_RAMP} roles, first to last, with steps tones evenly along it (mixed in OKLab); give this or roles. A pixel's OKLab lightness picks its place between the two steps whose lightness brackets it, so ["ink", "paper"] reads the scene as tones of ink on paper. This needs the ramp's lightness to run one way: a ramp that turns back (["ink", "paper", "ink"] under most looks) spaces its steps evenly from the first role's lightness to the last's, and when the two ends have the same lightness (within 0.02) the whole 0..1 lightness range maps onto the ramp evenly`),
    steps: { kind: "int", min: 2, max: MAX_STEPS, default: 4, help: "tones along the ramp, its ends included (ramp only)" },
    dither: { kind: "enum", options: DITHERS, default: "blue", help: "the threshold map of the ordered dither between the two nearest colors: none (flat bands), bayer4 or bayer8 (a 4x4 or 8x8 Bayer matrix), ign (interleaved gradient noise) or blue (a 64 x 64 void-and-cluster blue-noise map); none makes it a tone stage, any other a print stage" },
    cell: { kind: "number", min: 0.5, max: 16, default: 1, help: "the dither's cell, design px (rounded to whole output px, at least 1): 1 is fine grain, 2 to 4 a chunky print; edges stay at full resolution, only the dither pattern is coarser" },
    spread: { kind: "number", min: 0, max: 1, default: 1, help: "how wide the dither is: 1 keeps each area's average color, 0 is the hard split (the same as none, and it adds no noise)" },
  },
  example: { type: "quantize", roles: ["ground", "near", "horizon", "paper"], dither: "blue", cell: 2, spread: 0.8 },
  check: (p) => {
    const roles = (p.roles as unknown[]).length
    const ramp = (p.ramp as unknown[]).length
    if (roles && ramp) return "give roles or ramp, not both"
    if (!roles && !ramp) return `give roles (2 to ${MAX_ROLES} colors to snap to) or ramp (2 to ${MAX_RAMP} colors, with steps)`
    if (roles === 1) return "roles needs at least 2 colors"
    if (ramp === 1) return "ramp needs at least 2 colors"
    return null
  },
  // At spread 0 the dither is the hard split: flat color, no noise.
  addsNoise: (p) => p.dither !== "none" && (p.spread as number) > 0,
  // ALU, priced as taps: the sRGB decode and OKLab (3), then with roles 2.5
  // per role (each a distance and a select), with a ramp 5 + 0.6 per step
  // (the scan for the two steps around the pixel's lightness), and 4 more for
  // a dither (its map and the linear-light split). Measured with
  // scripts/quantize-check.cjs on SwiftShader against the invert fixture (a
  // 3-tap pass: no taps of its own; dev/lab-wallpaper-engine.md); upper bounds, as COST is.
  taps: (p) => 3 + (usesRamp(p) ? 5 + 0.6 * (p.steps as number) : 2.5 * Math.max(2, (p.roles as unknown[]).length)) + (p.dither === "none" ? 0 : 4),
  uniforms: (p, ctx) => {
    const ramp = usesRamp(p)
    const list = (ramp ? p.ramp : p.roles) as unknown[]
    const srgb = list.map((v) => ctx.color(v))
    const labs = new Array<number>(MAX_ROLES * 3).fill(0)
    const lins = new Array<number>(MAX_ROLES * 3).fill(0)
    const col = new Array<number>(MAX_STEPS * 3).fill(0)
    const lev = new Array<number>(MAX_STEPS).fill(0)
    let n: number
    if (ramp) {
      n = p.steps as number
      const stops = srgb.map(hex)
      const levels = rampLevels(stops, n)
      levels.forEach((h, j) => col.splice(j * 3, 3, ...unhex(h)))
      rampAxis(levels).forEach((l, j) => (lev[j] = l))
    } else {
      n = srgb.length
      srgb.forEach((c, i) => {
        const o = hexToOklab(hex(c))
        labs.splice(i * 3, 3, o.L, o.a, o.b)
        lins.splice(i * 3, 3, ...c.map(lin))
        col.splice(i * 3, 3, ...c)
      })
    }
    return {
      mode: ramp ? 1 : 0,
      n,
      lab: labs,
      lin: lins,
      col,
      lev,
      dither: ditherIndex(p.dither),
      cell: cellPx(p.cell as number, ctx.k),
      spread: p.spread as number,
    }
  },
  fuzz: {
    roles8Blue: [{ type: "quantize", roles: ["ink", "paper", "accent", "ground", "near", "horizon", "glow", "sky-top"], dither: "blue" }],
    roles2None: [{ type: "quantize", roles: ["ink", "paper"], dither: "none" }],
    ramp16Ign: [{ type: "quantize", ramp: ["ink", "accent", "paper"], steps: 16, dither: "ign" }],
  },
  tables: { blue: BLUE_TABLE },
  glsl: GLSL,
}
