// paper: the scene as a paper-cut diorama. Each solid layer reads as a
// sheet of cut card stacked in a shallow box: it casts a short, soft shadow
// onto the sheets behind it, offset away from the light; a thin highlight
// catches its cut edge on the side that faces the light; and every sheet
// has its own faint fiber texture and a slightly different paper tone, so
// two sheets of one color still separate.
//
// One point-wise program over the G-buffer (gbuffer.ts): it reads the
// scene's structure, never its neighbors' colors, so it merges into the
// pass before it and costs no pass of its own.
//
// - Shadow: SHADOW_TAPS taps from the pixel toward the light, spread over
//   `depth` design px, each moved within a disc of `softness` design px
//   (a golden-angle spiral). The fraction that land on a nearer sheet
//   (greater pseudo-depth) multiplies the pixel toward `shadowColor` by
//   `shadow`: darkest against the casting edge, fading out over `depth`,
//   with a soft contact shadow just past the edge on every side. The light
//   stands in front of the box, so a shadow is shorter near it: both lengths
//   scale from 0 at the light to full LIGHT_REACH design px away (a sun
//   under its own light casts no ring).
// - Edge: two taps EDGE_PX design px (at least one output px) toward the
//   light, turned EDGE_TURN either side. Each that lands on a farther sheet
//   lifts the pixel half of `edge` toward white: an edge that squarely faces
//   the light gets both, one at a slant one, a grazing one none. A sheet's
//   own edge only: the farther sheet's pixels get none.
// - Fiber: per sheet (seeded by its ID), value noise stretched along a
//   seeded angle (FIBER_LONG by FIBER_WIDE design px) plus a fine isotropic
//   octave (FIBER_FINE design px), and a tone offset per sheet, all scaled by
//   `fiber`. The sky (ID 0) is the box's back sheet and gets its own.
//
// Every length is in design px times the output's px per design px (`uK`),
// so a 2560 and a 3840 bake show the same shadow, edge and fibers. The fiber
// and the edge are high-frequency: the quiet weight `hf` scales them. The
// shadow is low-frequency and the same in the bar band.
//
// Light: a point (an anchor; the focus by default, where the scene's sun
// usually stands), so shadows fan out from it across the canvas.
//
// Class 4 (material): physical structure over the drawing, so shadows fall
// across lines; after paint, tone and line, before lens, print and grain.
// It adds no noise: its fiber is a fixed texture, and a film's grain or a
// dither may follow it.

import type { Params } from "../../catalog.ts"
import { RASTER_BUDGET } from "../../budget.ts"
import { ANCHORS } from "../../anchors.ts"
import type { PointStage } from "../types.ts"

/** Shadow taps per pixel. */
export const SHADOW_TAPS = 8
/** The golden angle, radians: each shadow tap's disc direction turns by it. */
const GOLDEN = Math.PI * (3 - Math.sqrt(5))
/** How far from the light, design px, a shadow reaches its full depth (shorter nearer, none at the light). */
export const LIGHT_REACH = 480
/** How far the edge highlight reaches, design px, and how far its two taps turn from the light, radians. */
export const EDGE_PX = 1
export const EDGE_TURN = 0.6
/** The fiber's length and width, design px, and its fine octave's cell. */
export const FIBER_LONG = 8
export const FIBER_WIDE = 2
export const FIBER_FINE = 3
/** How far fiber 1 moves a pixel's brightness (each side) and a sheet's tone. */
export const FIBER_GAIN = 0.5
export const TONE_GAIN = 0.6
/**
 * What one G-buffer read at a computed offset costs, in taps: measured with
 * scripts/raster-fuzz.cjs (see its record), paper's dependent reads cost
 * SwiftShader about twice a plain tap.
 */
export const FETCH_TAP = 2
/**
 * Taps (or their ALU equivalent) beyond the pass's own read, at full
 * strength: the shadow's reads and the edge's 2 (each FETCH_TAP), the
 * pixel's own depth, and the fiber's two value-noise octaves (eight hashes
 * and a sheet hash, about 4 taps). Parts at 0 skip their work.
 */
export const paperTaps = (p: Params) => ((p.shadow as number) > 0 ? SHADOW_TAPS * FETCH_TAP : 0) + ((p.edge as number) > 0 ? 2 * FETCH_TAP : 0) + 1 + ((p.fiber as number) > 0 ? 4 : 0)

const GLSL = `
uniform vec2 $light;
uniform float $shadow;
uniform float $depth;
uniform float $softness;
uniform vec3 $shade;
uniform float $edge;
uniform float $fiber;
// The full-resolution pixel at design-px offset o from pixel ip (rounded half away from zero, so
// left and right, up and down, reach alike).
ivec2 $at(ivec2 ip, vec2 o) { vec2 v = o * uK; return ip + ivec2(sign(v) * floor(abs(v) + 0.5)); }
// The G-buffer's depth at pixel q, clamped to last (its last pixel): one textureSize per pixel, not per tap.
float $depthAt(ivec2 q, ivec2 last) { return texelFetch(uG, clamp(q, ivec2(0), last), 0).g; }
// Value noise 0..1 at u (lattice units), seeded.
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
vec3 $apply(vec3 c, vec2 p, ivec2 ip, float hf) {
  ivec2 last = textureSize(uG, 0) - 1;
  float d0 = $depthAt(ip, last);
  vec2 toL = $light - p;
  float len = length(toL);
  vec2 dir = len > 0.5 ? toL / len : vec2(0.0);
  // Fiber and tone, per sheet.
  if ($fiber > 0.0) {
    uint sheet = $seed ^ (uint(gId(ip)) * 2654435761u);
    float a = sHash01(ivec2(0), sheet) * 3.14159265;
    vec2 along = vec2(cos(a), sin(a));
    vec2 u = vec2(dot(p, along) / ${FIBER_LONG.toFixed(1)}, dot(p, vec2(-along.y, along.x)) / ${FIBER_WIDE.toFixed(1)});
    float n = 0.5 * ($vnoise(u, sheet ^ 0x68e31da4u) * 2.0 - 1.0) + 0.5 * ($vnoise(p / ${FIBER_FINE.toFixed(1)}, sheet ^ 0xb5297a4du) * 2.0 - 1.0);
    float tone = (sHash01(ivec2(1), sheet) - 0.5) * ${TONE_GAIN.toFixed(1)};
    c *= 1.0 + $fiber * (tone + ${FIBER_GAIN.toFixed(1)} * n * hf);
  }
  // The cut edge's highlight, on the side facing the light.
  if ($edge > 0.0 && len > 0.5) {
    // Two taps EDGE_PX design px (at least one output px) toward the light, turned EDGE_TURN either side.
    float r = max(${EDGE_PX.toFixed(1)}, 1.0 / uK);
    vec2 a = vec2(dir.x * ${Math.cos(EDGE_TURN).toFixed(6)} - dir.y * ${Math.sin(EDGE_TURN).toFixed(6)}, dir.x * ${Math.sin(EDGE_TURN).toFixed(6)} + dir.y * ${Math.cos(EDGE_TURN).toFixed(6)});
    vec2 b = vec2(dir.x * ${Math.cos(EDGE_TURN).toFixed(6)} + dir.y * ${Math.sin(EDGE_TURN).toFixed(6)}, -dir.x * ${Math.sin(EDGE_TURN).toFixed(6)} + dir.y * ${Math.cos(EDGE_TURN).toFixed(6)});
    float facing = 0.5 * (step($depthAt($at(ip, a * r), last), d0 - 0.5 / 255.0) + step($depthAt($at(ip, b * r), last), d0 - 0.5 / 255.0));
    c = mix(c, vec3(1.0), $edge * facing * hf);
  }
  // The shadow nearer sheets cast on this one.
  if ($shadow > 0.0 && len > 0.5) {
    // Shorter near the light: a light in front of the box throws a sheet's shadow
    // straight back near it, and its full depth LIGHT_REACH design px away.
    float s = min(len / ${LIGHT_REACH.toFixed(1)}, 1.0);
    vec2 side = vec2(-dir.y, dir.x);
    float hit = 0.0;
    // The disc's direction, turned by the golden angle each tap (a rotation, not a cos and sin per tap).
    vec2 cs = vec2(1.0, 0.0);
    for (int i = 0; i < ${SHADOW_TAPS}; i++) {
      float u = (float(i) + 0.5) / ${SHADOW_TAPS.toFixed(1)};
      // Along the light over depth, plus a disc of softness (a golden-angle spiral: every prefix spread).
      vec2 o = dir * ($depth * s * u) + (cs.x * side + cs.y * dir) * ($softness * s * sqrt(u));
      cs = vec2(cs.x * ${Math.cos(GOLDEN).toFixed(6)} - cs.y * ${Math.sin(GOLDEN).toFixed(6)}, cs.x * ${Math.sin(GOLDEN).toFixed(6)} + cs.y * ${Math.cos(GOLDEN).toFixed(6)});
      if ($depthAt($at(ip, o), last) > d0 + 0.5 / 255.0) hit += 1.0;
    }
    c *= mix(vec3(1.0), $shade, $shadow * hit / ${SHADOW_TAPS.toFixed(1)});
  }
  return c;
}
`

const num = (min: number, max: number, def: number, help: string) => ({ kind: "number" as const, min, max, default: def, help })

export const paper: PointStage = {
  type: "paper",
  class: 4,
  kind: "point",
  gbuffer: true,
  help: `The scene as cut paper stacked in a shallow box: each solid layer casts a short, soft shadow (toward shadowColor) onto the layers behind it, away from the light; a thin highlight catches its cut edge on the side facing the light; and each layer, the sky included, has its own faint fiber texture and paper tone, so two sheets of one color still separate. It reads the G-buffer, so it works on any scene's solid layers without new geometry. Lengths are design px, so the picture is the same at every size. Class 4 (material): after paint, tone and line stages (so shadows fall across lines), before lens, print and grain. It adds no noise: a film's grain or a dither may follow it. quiet turns the fiber and the edge highlight down inside the bar band; the shadow is low-frequency and stays. layers limits where it draws, not what casts: a sheet outside the scope still shadows one inside it. Each sheet's fiber angle, fiber and tone come from its layer ID and the stage's seed. Cost: one point-wise pass merged into the pass before it, plus the G-buffer: about 3.4 of the ${RASTER_BUDGET}-pass raster budget at its defaults over a plain sky, 1.7 with every part at 0; with a film and a scoped quantize it still fits over a four-ridge scene.`,
  params: {
    light: { kind: "enum", options: ANCHORS, default: "focus", help: "where the light stands: an anchor; shadows fall away from it. At the focus, where a scene's sun usually is, a sun casts no ring and the hills' shadows fall behind the hills in front; a light off to a side or above (thirds.tl) shows the paper cut best, as a lamp over the box would" },
    shadow: num(0, 1, 0.35, "how dark the shadows are, toward shadowColor (0: none; in light looks keep it near 0.25)"),
    depth: num(2, 40, 14, "how far a shadow reaches from its casting edge, design px (how deep the box is between sheets). The light stands in front of the box, so shadows are shorter near it: full length 480 design px away, none at the light"),
    softness: num(0, 16, 6, "the shadow's soft edge, design px: 0 crisp, 16 soft (it also lays a faint contact shadow just past each cut edge)"),
    shadowColor: { kind: "color", default: "ink", help: "the shadow's color, multiplied in: a role (ink or ground)" },
    edge: num(0, 1, 0.4, "how bright the highlight on each layer's cut edge facing the light is (0: none); one design px wide"),
    fiber: num(0, 0.2, 0.06, "the paper fiber and each layer's tone offset (0: none); fibers about 8 by 2 design px along an angle seeded per layer, a fine octave at 3"),
  },
  example: { type: "paper", light: "focus", shadow: 0.35, depth: 14, softness: 6, shadowColor: "ink", edge: 0.4, fiber: 0.06 },
  taps: (p) => paperTaps(p),
  uniforms: (p, ctx) => ({
    light: [ctx.x(p.light), ctx.y(p.light)],
    shadow: p.shadow as number,
    depth: p.depth as number,
    softness: p.softness as number,
    shade: ctx.color(p.shadowColor),
    edge: p.edge as number,
    fiber: p.fiber as number,
  }),
  glsl: GLSL,
  fuzz: {
    defaults: [{ type: "paper" }],
    widest: [{ type: "paper", shadow: 1, depth: 40, softness: 16, edge: 1, fiber: 0.2, quiet: 0 }],
    scoped: [{ type: "paper", layers: "solid" }],
  },
}
