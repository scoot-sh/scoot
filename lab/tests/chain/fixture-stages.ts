// Style stages that exist only to prove the runner: simple, exactly
// predictable programs covering both kinds (point-wise and convolution),
// every scale, a pass that reads an earlier one, a seeded noise, a palette
// role, the print class and the noise rule. No shipped stage depends on them.
// The vitest suites register them; scripts/style-check.cjs and
// gl-determinism.cjs --styles bundle them into the bake's page
// (fixture-page.ts).

import { registerStage } from "../../src/wallpaper/chain/registry.ts"
import type { ConvStage, PointStage, StageDef } from "../../src/wallpaper/chain/types.ts"

const num = (min: number, max: number, def: number, help: string) => ({ kind: "number" as const, min, max, default: def, help })

/** 1 - c, by `amount` (exact at 0 and 1). */
export const invert: PointStage = {
  type: "invert",
  class: 2,
  kind: "point",
  help: "Fixture: inverts the color by amount.",
  params: { amount: num(0, 1, 1, "how far to invert") },
  example: { type: "invert", amount: 1 },
  taps: () => 0,
  uniforms: (p) => ({ amount: p.amount as number }),
  glsl: `
uniform float $amount;
vec3 $apply(vec3 c, vec2 p, ivec2 ip, float hf) { return mix(c, 1.0 - c, $amount); }
`,
}

/** Toward a palette role by `strength`. */
export const tint: PointStage = {
  type: "tint",
  class: 2,
  kind: "point",
  help: "Fixture: mixes toward a palette role.",
  params: { color: { kind: "color", default: "accent", help: "the role to mix toward" }, strength: num(0, 1, 0.5, "how far") },
  example: { type: "tint", color: "accent", strength: 0.5 },
  taps: () => 0,
  uniforms: (p, ctx) => ({ color: ctx.color(p.color), strength: p.strength as number }),
  glsl: `
uniform vec3 $color;
uniform float $strength;
vec3 $apply(vec3 c, vec2 p, ivec2 ip, float hf) { return mix(c, $color, $strength); }
`,
}

/** Seeded per-pixel noise, quieted in the bar band (a grain-class stage that adds noise). */
export const speckle: PointStage = {
  type: "speckle",
  class: 7,
  kind: "point",
  help: "Fixture: seeded noise, turned down in the bar band.",
  params: { amount: num(0, 0.5, 0.2, "noise amplitude") },
  example: { type: "speckle", amount: 0.2 },
  fuzz: { max: [{ type: "speckle", amount: 0.5, quiet: 0 }] },
  addsNoise: (p) => (p.amount as number) > 0,
  taps: () => 1,
  uniforms: (p) => ({ amount: p.amount as number }),
  glsl: `
uniform float $amount;
vec3 $apply(vec3 c, vec2 p, ivec2 ip, float hf) { return c + ($amount * hf) * (sHash01(ip, $seed) - 0.5); }
`,
}

/** Steps each channel to `levels` (a print-class stage). */
export const posterize: PointStage = {
  type: "posterize",
  class: 6,
  kind: "point",
  help: "Fixture: steps each channel.",
  params: { levels: { kind: "int", min: 2, max: 16, default: 4, help: "steps per channel" } },
  example: { type: "posterize", levels: 4 },
  fuzz: { afterSpeckle: [{ type: "posterize", levels: 16 }, { type: "speckle", amount: 0.5 }] },
  taps: () => 0,
  uniforms: (p) => ({ levels: p.levels as number }),
  glsl: `
uniform float $levels;
vec3 $apply(vec3 c, vec2 p, ivec2 ip, float hf) { return floor(c * ($levels - 1.0) + 0.5) / ($levels - 1.0); }
`,
}

const boxPass = (axis: "x" | "y") => ({
  scale: 1 as const,
  taps: 0,
  glsl: `
uniform int $r;
vec4 $pass(vec2 p, ivec2 ip, vec2 uv, float hf) {
  vec4 s = vec4(0.0);
  for (int i = 0; i < 65; i++) {
    if (i > 2 * $r) break;
    s += tap($src, ip + ivec2(${axis === "x" ? "i - $r, 0" : "0, i - $r"}));
  }
  return s / float(2 * $r + 1);
}
`,
})

/** The blur's radius in output px (the GLSL loop's bound is 32). */
const boxR = (radius: number, k: number) => Math.min(32, Math.max(1, Math.round(radius * k)))

/** A separable box blur of `radius` design px: two passes (a lens-class convolution stage). */
export const boxblur: ConvStage = {
  type: "boxblur",
  class: 5,
  kind: "convolution",
  help: "Fixture: a separable box blur.",
  params: { radius: { kind: "int", min: 1, max: 16, default: 3, help: "design px" } },
  example: { type: "boxblur", radius: 3 },
  passes: (p, k) => {
    const taps = 2 * boxR(p.radius as number, k) + 1
    return [
      { ...boxPass("x"), taps },
      { ...boxPass("y"), taps },
    ]
  },
  uniforms: (p, ctx) => ({ r: boxR(p.radius as number, ctx.k) }),
}

/** Down to half scale and back (bilinear both ways): a pass at another scale, and one that reads an earlier pass. */
export const halfsoft: ConvStage = {
  type: "halfsoft",
  class: 5,
  kind: "convolution",
  help: "Fixture: a half-scale round trip.",
  params: {},
  example: { type: "halfsoft" },
  passes: () => [
    { scale: 0.5, taps: 1, glsl: "vec4 $pass(vec2 p, ivec2 ip, vec2 uv, float hf) { return tapUv($src, uv); }\n" },
    { scale: 1, taps: 1, reads: [0], glsl: "vec4 $pass(vec2 p, ivec2 ip, vec2 uv, float hf) { return tapUv($p0, uv); }\n" },
  ],
  uniforms: () => ({}),
}

/**
 * Shows the G-buffer through the prelude's decoders: R the ID, G the depth,
 * B the sub-index, so at amount 1 the output is the resolved ID map's RGB.
 */
export const idprobe: PointStage = {
  type: "idprobe",
  class: 3,
  kind: "point",
  help: "Fixture: shows the G-buffer (ID, depth, sub-index) as the color.",
  params: { amount: num(0, 1, 1, "how far toward the G-buffer") },
  example: { type: "idprobe" },
  gbuffer: true,
  taps: () => 1,
  uniforms: (p) => ({ amount: p.amount as number }),
  glsl: `
uniform float $amount;
vec3 $apply(vec3 c, vec2 p, ivec2 ip, float hf) { return mix(c, vec3(float(gId(ip)) / 255.0, gDepth(ip), float(gSub(ip)) / 255.0), $amount); }
`,
}

/** Darkens where the layer or the sub-index changes within `width` design px: an outline from the G-buffer. */
export const idedge: PointStage = {
  type: "idedge",
  class: 3,
  kind: "point",
  help: "Fixture: an ink line along every G-buffer edge.",
  params: { width: num(0.5, 8, 1.5, "how far the line reaches, design px"), color: { kind: "color", default: "ink", help: "the line" }, layersOnly: { kind: "bool", default: false, help: "only where the layer changes" } },
  example: { type: "idedge" },
  gbuffer: true,
  taps: () => 9,
  uniforms: (p, ctx) => ({ r: Math.max(1, Math.round((p.width as number) * ctx.k)), color: ctx.color(p.color), layersOnly: p.layersOnly ? 1 : 0 }),
  glsl: `
uniform int $r;
uniform vec3 $color;
uniform int $layersOnly;
vec3 $apply(vec3 c, vec2 p, ivec2 ip, float hf) {
  float e = $layersOnly == 1 ? gLayerEdge(ip, $r) : gEdge(ip, $r);
  return mix(c, $color, e);
}
`,
}

/**
 * GLSL that passes the registry but does not compile (it calls a function
 * nothing defines): the runner must throw, never return what a pass that
 * drew nothing left behind. Not in FIXTURE_STAGES (raster-fuzz.cjs draws
 * from every registered stage); scripts/style-check.cjs registers it.
 */
export const broken: PointStage = {
  type: "broken",
  class: 2,
  kind: "point",
  help: "Fixture: does not compile.",
  params: {},
  example: { type: "broken" },
  taps: () => 0,
  uniforms: () => ({}),
  glsl: "vec3 $apply(vec3 c, vec2 p, ivec2 ip, float hf) { return $missing(c); }\n",
}

export const FIXTURE_STAGES: StageDef[] = [invert, tint, speckle, posterize, boxblur, halfsoft, idprobe, idedge]

/** Register every fixture stage; returns the function that removes them. */
export function registerFixtureStages(): () => void {
  const off = FIXTURE_STAGES.map((d) => registerStage(d))
  return () => off.forEach((f) => f())
}
