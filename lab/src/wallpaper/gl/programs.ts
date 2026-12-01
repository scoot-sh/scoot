// The shader layer's curated programs: GLSL ES 3.00 fragment shaders,
// each a `shade(p)` over one shared prelude (seeded integer hash, gradient
// noise, fbm, the palette ramp). A scene names a program and its typed,
// ranged params; it never carries GLSL. Raw GLSL is not accepted: its cost
// cannot be bounded before it runs (a loop or a deep warp can stall the GPU
// process, or SwiftShader for seconds), and a compile error would surface
// only in the browser. A new look gets a new program here, reviewed and
// costed like any primitive.
//
// Determinism: no time, no random uniforms. Every value comes from the job
// (seeded), the hash is integer arithmetic (PCG), every loop runs a
// constant bound, and precision is highp. In headless Chromium's SwiftShader
// the same job gives the same bytes (scripts/gl-determinism.cjs checks it);
// a GPU may differ in the last bit of a float, which is why the shipped
// WebP is always baked in SwiftShader.
//
// Pure: the strings are data. draw.ts compiles them.
//
// License: every program is written here from first principles. Shadertoy
// code (CC BY-NC-SA 3.0 unless it says otherwise) and unlicensed article
// code may be read for technique, never copied.

export const PROGRAMS = ["warp", "contours", "mesh", "rain", "grooves"] as const
export type Program = (typeof PROGRAMS)[number]

/**
 * What a pixel costs, in noise evaluations (the cost model's unit,
 * COST.shaderEval): per octave, and a fixed part for the program's own
 * shading (the ramp, the lines' derivatives, the color points). Measured
 * by lab/scripts/raster-fuzz.cjs.
 */
export const PROGRAM_EVALS: Record<Program, { perOctave: number; fixed: number; area?: number; perDensity?: number; perStreak?: number }> = {
  // One warp pass (two fbm), then the field.
  warp: { perOctave: 3, fixed: 9 },
  // One warp pass (two fbm), then the field and its derivatives.
  contours: { perOctave: 3, fixed: 10 },
  // A two-fbm warp, then up to five weighted color points.
  mesh: { perOctave: 2, fixed: 6 },
  // Outside its rectangle a pixel returns at once (fixed); inside, two
  // layers of 3x3 drop cells (area, plus perDensity times the density: the
  // lenses drawn) and every streak's test (perStreak). Measured on
  // SwiftShader (raster-fuzz rain_*): about 10% over the costliest.
  rain: { perOctave: 0, fixed: 1, area: 6, perDensity: 9, perStreak: 0.25 },
  // No noise: the disc, its grooves, up to six track gaps and the sheen,
  // over the disc's box only (the draw is scissored to it). Measured
  // 2026-12-01 on SwiftShader (4 vCPU): a disc at r 600 with every track,
  // 160 grooves and full sheen draws in 70 ms at 1080p against 45 ms at
  // r 300, so about 53 ms per canvas of box: 5.7 evaluations at warp's
  // 9.3 ms each (warp at 6 octaves, 27 evaluations, 285 ms, both less
  // the 35 ms any draw spends whatever it covers). Priced above that.
  grooves: { perOctave: 0, fixed: 8 },
}

export const PROGRAM_HELP: Record<Program, string> = {
  warp: "domain-warped noise: marbled smoke and silk (scale, warp, octaves, contrast, angle, stretch)",
  contours: "topographic lines over warped noise: the last color draws the lines (lines, lineWidth, warp, octaves)",
  mesh: "a gradient mesh: one soft point of each color, blended and warped (warp, contrast: how crisp the blend is)",
  rain: "rain on glass, clipped to a rectangle (top, bottom, left, right: the box of a scene3d window's glass, set:window.tl and set:window.br; fractions are priced by their area, an anchored edge as the whole axis): seeded still drops, each a small lens with a darker rim (the first color), a tinted body (the second) and a light highlight (the third, horizon by default) on the side away from the horizon, as a lens inverts the view, plus `streaks` trails that wobble and fade upward; transparent between them (density, size, streaks)",
  grooves:
    "the groove sun: a vinyl record as the sun or moon disc at x, y (radius r, tilt squashes it into an ellipse), ramping down the colors but the last, which tints the grooves; a label disc, a spindle hole, seeded track gaps and a bow-tie sheen (label, labelR, grooves, tracks, sheen, sheenAngle). A focal subject; bottom: \"horizon\" sets it into the horizon",
}

/**
 * The shader params each program reads (beyond colors, the band and the
 * opacity, which every program reads): what an agent sets for it.
 */
export const PROGRAM_PARAMS: Record<Program, readonly string[]> = {
  warp: ["scale", "warp", "octaves", "angle", "stretch", "contrast"],
  contours: ["scale", "warp", "octaves", "angle", "stretch", "contrast", "lines", "lineWidth"],
  mesh: ["scale", "warp", "octaves", "angle", "stretch", "contrast"],
  rain: ["left", "right", "density", "size", "streaks"],
  grooves: ["x", "y", "r", "tilt", "label", "labelR", "grooves", "tracks", "sheen", "sheenAngle"],
}

/** The vertex shader: one triangle covering the canvas. */
export const FULLSCREEN_VERTEX = `
in vec3 position;
void main() { gl_Position = vec4(position.xy, 0.0, 1.0); }
`

/** Shared by every program (and the terrain's fragment shader). */
export const PRELUDE = `
precision highp float;
precision highp int;
uniform uint uSeed;

uint pcg(uint v) {
  uint s = v * 747796405u + 2891336453u;
  uint w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
  return (w >> 22u) ^ w;
}
uint hash2(ivec2 i) { return pcg((uint(i.x) * 1597334677u) ^ (uint(i.y) * 3812015801u) ^ uSeed); }
float hash01(ivec2 i) { return float(hash2(i)) / 4294967295.0; }

// A corner's gradient: two 16-bit halves of its hash, in -1..1 (no trig).
vec2 grad(ivec2 i) {
  uint h = hash2(i);
  return vec2(float(h & 65535u), float(h >> 16u)) * (2.0 / 65535.0) - 1.0;
}
// Gradient noise in about -1..1, quintic fade.
float gnoise(vec2 x) {
  ivec2 i = ivec2(floor(x));
  vec2 f = fract(x);
  vec2 u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
  float v0 = dot(grad(i), f);
  float v1 = dot(grad(i + ivec2(1, 0)), f - vec2(1.0, 0.0));
  float v2 = dot(grad(i + ivec2(0, 1)), f - vec2(0.0, 1.0));
  float v3 = dot(grad(i + ivec2(1, 1)), f - vec2(1.0, 1.0));
  return 1.2 * mix(mix(v0, v1, u.x), mix(v2, v3, u.x), u.y);
}
`

const SHADER_HEAD = `
uniform vec2 uRes;
uniform float uK;
uniform float uW;
uniform float uH;
uniform vec3 uColors[5];
uniform int uCount;
uniform float uScale;
uniform float uWarp;
uniform int uOctaves;
// The angle's turn, then the stretch along it (rows: x / sqrt(stretch), y * sqrt(stretch)).
uniform mat2 uRot;
uniform float uContrast;
uniform float uLines;
uniform float uLineWidth;
uniform float uTop;
uniform float uBottom;
uniform float uFeather;
uniform float uLeft;
uniform float uRight;
uniform float uOpacity;
// rain: the composition's horizon (design px), drop density and size, streak count.
uniform float uHorizon;
uniform float uDensity;
uniform float uDropSize;
uniform int uStreaks;
out vec4 outColor;

const mat2 ROT = mat2(0.8, 0.6, -0.6, 0.8);
float fbm(vec2 p) {
  float s = 0.0;
  float a = 0.5;
  float n = 0.0;
  for (int i = 0; i < 6; i++) {
    if (i >= uOctaves) break;
    s += a * gnoise(p);
    n += a;
    p = ROT * p * 2.0 + vec2(13.1, 7.7);
    a *= 0.5;
  }
  return s / n;
}

// The ramp over the first n colors, t in 0..1.
vec3 rampN(float t, int n) {
  if (n <= 1) return uColors[0];
  float x = clamp(t, 0.0, 1.0) * float(n - 1);
  float i = min(floor(x), float(n - 2));
  float f = x - i;
  if (i < 0.5) return mix(uColors[0], uColors[1], f);
  if (i < 1.5) return mix(uColors[1], uColors[2], f);
  if (i < 2.5) return mix(uColors[2], uColors[3], f);
  return mix(uColors[3], uColors[4], f);
}
vec3 ramp(float t) { return rampN(t, uCount); }

// Canvas-relative coordinates: the scale counts features across the width,
// turned by the angle and stretched along it.
vec2 field(vec2 p) {
  return uRot * ((p - vec2(uW, uH) * 0.5) * (uScale / uW));
}
float shaped(float v) { return 0.5 + 0.5 * tanh(v * 2.2 * uContrast); }
`

const BODIES: Record<Program, string> = {
  warp: `
vec3 shade(vec2 p) {
  vec2 q = field(p);
  vec2 a = vec2(fbm(q + vec2(5.2, 1.3)), fbm(q + vec2(1.7, 9.2)));
  float v = fbm(q + 3.0 * uWarp * a);
  float t = shaped(v);
  // Light catches the folds: lean toward the far end of the ramp where the warp is strong.
  return mix(ramp(t), ramp(clamp(t + 0.35 * length(a), 0.0, 1.0)), 0.4);
}`,
  contours: `
vec3 shade(vec2 p) {
  vec2 q = field(p);
  vec2 a = vec2(fbm(q + vec2(3.1, 7.7)), fbm(q + vec2(9.4, 2.2)));
  float t = shaped(fbm(q + 1.6 * uWarp * a));
  float x = t * uLines;
  float d = abs(fract(x - 0.5) - 0.5) / max(fwidth(x), 1e-5);
  float line = 1.0 - smoothstep(uLineWidth * 0.5 - 0.5, uLineWidth * 0.5 + 0.5, d);
  return mix(rampN(t, uCount - 1), uColors[uCount - 1], line);
}`,
  mesh: `
vec3 shade(vec2 p) {
  vec2 uv = p / vec2(uW, uH);
  vec2 q = field(p);
  uv += uWarp * 0.12 * vec2(fbm(q), fbm(q + vec2(4.7, 8.1)));
  vec3 sum = vec3(0.0);
  float wsum = 0.0;
  for (int k = 0; k < 5; k++) {
    if (k >= uCount) break;
    vec2 at = vec2(hash01(ivec2(k, 17)), hash01(ivec2(k, 91))) * 0.8 + 0.1;
    vec2 d = (uv - at) * vec2(uW / uH, 1.0);
    float w = 1.0 / pow(dot(d, d) + 0.015, 1.0 + uContrast);
    sum += w * uColors[k];
    wsum += w;
  }
  return sum / wsum;
}`,
  rain: `
// A seeded value 0..1 per cell and slot.
float cellHash(ivec2 c, int k) { return float(pcg(hash2(c) ^ (uint(k) * 2654435761u)) & 65535u) / 65535.0; }

// One drop as a lens, premultiplied: d is the pixel in the drop's own
// units (1 at its edge, y down), aa the width of a design px in those
// units, s +1 when the horizon lies below the drop (the lens shows it
// upside down: the light side is the top).
vec4 lens(vec2 d, float aa, float s) {
  float q = length(d);
  float cover = 1.0 - smoothstep(1.0 - aa, 1.0 + aa, q);
  if (cover <= 0.0) return vec4(0.0);
  // Body: from the second color toward the third on the side facing away from the horizon.
  float lift = clamp(-s * d.y * 0.5 + 0.5, 0.0, 1.0);
  vec3 body = mix(uColors[1], uColors[2], lift * 0.6);
  float rim = smoothstep(0.55, 0.95, q);
  vec3 c = mix(body, uColors[0], rim * 0.85);
  float hl = 1.0 - smoothstep(0.12, 0.42 + aa, length(d - vec2(0.18, -0.48 * s)));
  c = mix(c, uColors[2], hl * 0.85);
  float a = cover * mix(0.34, 0.62, max(rim, hl));
  return vec4(c * a, a);
}

// Premultiplied over: a over b.
vec4 over(vec4 a, vec4 b) { return a + b * (1.0 - a.a); }

// Drops on a grid of cell px, the 3x3 cells around p: each cell holds at
// most one drop, kept where its hash falls under the density (scaled by a
// slow noise field, so drops gather and thin out), centered within its
// cell and small enough never to reach past the next one.
vec4 drops(vec2 p, float cell, int layer) {
  vec2 g = p / cell;
  ivec2 c0 = ivec2(floor(g));
  ivec2 salt = ivec2(layer * 7919, layer * 104729);
  vec4 acc = vec4(0.0);
  for (int j = -1; j <= 1; j++)
    for (int i = -1; i <= 1; i++) {
      ivec2 c = c0 + ivec2(i, j);
      ivec2 k = c + salt;
      // A slow field (two crossed waves: no noise lookups) gathers and thins the drops.
      vec2 cf = vec2(c) + vec2(float(layer) * 3.7, 1.3) + vec2(float(uSeed & 255u), float((uSeed >> 8u) & 255u));
      float field = 0.5 + 0.5 * sin(cf.x * 0.37 + 1.7 * sin(cf.y * 0.21)) * sin(cf.y * 0.29 + 0.9);
      // Two hashes give the cell's four values (16 bits each).
      uint h0 = hash2(k);
      if (float(h0 & 65535u) / 65535.0 > uDensity * (0.35 + 1.3 * field)) continue;
      uint h1 = pcg(h0);
      vec2 center = (vec2(c) + 0.25 + 0.5 * vec2(float(h0 >> 16u), float(h1 & 65535u)) / 65535.0) * cell;
      float r = cell * (0.1 + 0.13 * float(h1 >> 16u) / 65535.0) * (0.7 + 0.6 * field);
      // A drop hangs a little taller than wide.
      vec2 d = (p - center) / vec2(r, r * 1.12);
      if (dot(d, d) > 1.6) continue;
      acc = over(lens(d, 1.0 / (r * uK), sign(uHorizon - center.y + 0.5)), acc);
    }
  return acc;
}

// A streak's x at height y: its seeded column plus two slow wobbles.
float streakX(float x0, float y, float ph, float amp) {
  return x0 + amp * (sin(y * 0.031 + ph) * 0.7 + sin(y * 0.083 + ph * 2.3) * 0.3);
}

vec4 shadeA(vec2 p) {
  float k = uDropSize;
  vec4 acc = drops(p, 34.0 * k, 0);
  acc = over(acc, drops(p, 19.0 * k, 1));
  float h = uBottom - uTop;
  float px = 1.0 / uK;
  for (int i = 0; i < 48; i++) {
    if (i >= uStreaks) break;
    ivec2 id = ivec2(i, 9001);
    float x0 = mix(uLeft, uRight, cellHash(id, 0));
    // Cull on one hash. A streak reaches at most its wobble (4 size units)
    // plus its head drop's radius (under 4.9) and that drop's anti-aliased
    // edge (a px) from its column.
    if (abs(p.x - x0) > 9.0 * k + 2.0 * px) continue;
    float amp = (1.5 + 2.5 * cellHash(id, 4)) * k;
    // The streak's running end (its head) sits in the lower part of the glass; its trail reaches up.
    float yb = uTop + h * mix(0.25, 1.0, cellHash(id, 1));
    float len = min((50.0 + 190.0 * cellHash(id, 2)) * k, yb - uTop);
    float t = (yb - p.y) / max(len, 1.0);
    float w = (0.9 + 1.0 * cellHash(id, 3)) * k;
    float ph = 6.2831 * cellHash(id, 5);
    if (t > -0.2 && t < 1.0) {
      float dx = abs(p.x - streakX(x0, p.y, ph, amp));
      float line = 1.0 - smoothstep(w * 0.5 - px * 0.5, w * 0.5 + px * 0.5, dx);
      float fade = pow(1.0 - clamp(t, 0.0, 1.0), 1.6) * step(0.0, t);
      vec3 c = mix(uColors[0], uColors[2], 0.35 + 0.65 * (1.0 - clamp(dx / max(w * 0.5, px), 0.0, 1.0)));
      float a = line * fade * 0.45;
      acc = over(acc, vec4(c * a, a));
    }
    // Its head: one drop where the trail ends.
    vec2 head = vec2(streakX(x0, yb, ph, amp), yb);
    float r = w * 1.9 + 1.2 * k;
    vec2 d = (p - head) / vec2(r, r * 1.2);
    if (dot(d, d) < 1.6) acc = over(lens(d, px / r, sign(uHorizon - yb + 0.5)), acc);
  }
  return acc;
}`,
  // The groove sun. Disc-local coordinates q (unit radius, the tilt undone)
  // give the radius rho; everything else is a function of rho and the
  // direction from the center, so the cost is flat per pixel (one track loop
  // of constant bound, no noise). Anti-aliasing works in output px through
  // the gradient of rho (its length, not fwidth's |dx| + |dy|, so the
  // grooves fade at the same pitch in every direction and leave no diagonal
  // cross): every edge is a one-px ramp, and the grooves fade to their mean
  // between a pitch of 4 and 2 output px, so no size moires.
  grooves: `
uniform vec4 uDisc;
uniform vec3 uLabel;
uniform float uLabelR;
uniform float uGrooves;
uniform int uTracks;
uniform float uSheen;
uniform vec2 uSheenDir;

// Ward's anisotropic lobe with the half vector leaning M off the disc's
// normal toward the light: roughness AT across the grooves' direction (the
// tangent), AB along the radius. Its peak (the half vector on the radius)
// is normalized to 1.
const float M = 0.55;
const float HN = 0.8351647;
const float AT = 0.2;
const float AB = 1.0;
const float WARD_PEAK = 0.7192;

// How much of a px (aa wide, at x) the ring [c - w, c + w] covers: the box
// filter of the ring, so its share of an area is the same at every size.
float ring(float x, float c, float w, float aa) {
  return clamp((min(x + 0.5 * aa, c + w) - max(x - 0.5 * aa, c - w)) / aa, 0.0, 1.0);
}

vec4 shadeA(vec2 p) {
  vec2 d = p - uDisc.xy;
  vec2 q = vec2(d.x, d.y / uDisc.w) / uDisc.z;
  float rho = length(q);
  // One output px in rho, whatever the direction.
  float aa = max(length(vec2(dFdx(rho), dFdy(rho))), 1e-6);

  // The disc ramps over the colors but the last, top to bottom on screen.
  float t = clamp(d.y / (uDisc.z * uDisc.w) * 0.5 + 0.5, 0.0, 1.0);
  vec3 base = rampN(t, uCount - 1);
  vec3 ink = uColors[uCount - 1];

  // The grooved band: from a run-out past the label to a smooth rim.
  float inner = uLabelR + 0.05;
  float outer = 0.965;
  float band = clamp((rho - inner) / aa + 0.5, 0.0, 1.0) * clamp((outer - rho) / aa + 0.5, 0.0, 1.0);
  // Track gaps: smooth vinyl at seeded radii, spread evenly with a jitter.
  // Their width is the disc's, not the output's, so a small disc at 720p
  // keeps the 4K picture's proportions (a gap narrower than a px dims).
  float gap = 0.0;
  for (int i = 0; i < 6; i++) {
    if (i >= uTracks) break;
    float at = inner + (outer - inner) * (float(i) + 1.0 + 0.5 * (hash01(ivec2(i, 433)) - 0.5)) / float(uTracks + 1);
    gap = max(gap, ring(rho, at, 0.009, aa));
  }
  band *= 1.0 - gap;

  // The grooves: a cosine of their phase (band-limited), faded to its mean
  // where the pitch passes 4 output px and gone at 2.
  float g = rho * uGrooves + float(pcg(uSeed) & 1023u) / 1024.0;
  float vis = 1.0 - smoothstep(0.25, 0.5, aa * uGrooves);
  float wave = cos(6.2831853 * g) * vis;
  vec3 c = mix(base, ink, band * 0.15 * (0.5 + 0.5 * wave));

  // The bow-tie: the lobe is brightest where the radius points along the
  // light, so two wedges cross the center. Smooth vinyl (the gaps, the
  // run-out, the label) scatters none of it, so the gaps cross the wedges
  // as dark rings.
  vec2 radial = rho > 1e-5 ? q / rho : vec2(1.0, 0.0);
  vec2 tangent = vec2(-radial.y, radial.x);
  float hT = M * dot(tangent, uSheenDir);
  float hB = M * dot(radial, uSheenDir);
  float ward = exp(-2.0 * (hT * hT / (AT * AT) + hB * hB / (AB * AB)) / (1.0 + HN)) / WARD_PEAK;
  // Off the wedges the grooves turn their faces away and read darker; on
  // them they lift toward the light.
  c *= mix(1.0, mix(1.0 - 0.15 * uSheen, 1.0, ward), band);
  vec3 lift = mix(uColors[0], vec3(1.0), 0.5);
  c = mix(c, lift, clamp(uSheen * 0.55 * ward * band * (0.85 + 0.15 * wave), 0.0, 1.0));

  // The label, a printed ring on it, and the spindle hole (labelR 0: none).
  if (uLabelR > 0.0) {
    float onLabel = clamp((uLabelR - rho) / aa + 0.5, 0.0, 1.0);
    vec3 label = mix(uLabel, base, 0.12 * t);
    label = mix(label, ink, 0.22 * ring(rho, 0.72 * uLabelR, 0.004, aa));
    c = mix(c, label, onLabel);
  }
  float hole = uLabelR > 0.0 ? clamp((rho - 0.03) / aa + 0.5, 0.0, 1.0) : 1.0;
  float disc = clamp((1.0 - rho) / aa + 0.5, 0.0, 1.0);
  // Premultiplied, as the coverage path takes it.
  float cov = disc * hole;
  return vec4(c * cov, cov);
}`,
}

const SHADER_MAIN = `
void main() {
  // Design px, y down (gl_FragCoord is y up).
  vec2 p = vec2(gl_FragCoord.x, uRes.y - gl_FragCoord.y) / uK;
  float top = uFeather > 0.0 ? smoothstep(uTop, uTop + uFeather, p.y) : step(uTop, p.y);
  float bottom = uFeather > 0.0 ? 1.0 - smoothstep(uBottom - uFeather, uBottom, p.y) : step(p.y, uBottom);
  // Left and right clip hard (the feather is the band's top and bottom only).
  float a = clamp(uOpacity * top * bottom * step(uLeft, p.x) * step(p.x, uRight), 0.0, 1.0);
#ifndef DERIVATIVES
  if (a <= 0.0) { outColor = vec4(0.0); return; }
#endif
#ifdef ALPHA
  // A program with its own coverage (rain, grooves): premultiplied, transparent between its marks.
  vec4 s = shadeA(p);
  vec3 cs = s.rgb + s.a * (hash01(ivec2(gl_FragCoord.xy) + ivec2(7919, 104729)) - 0.5) / 255.0;
  outColor = vec4(clamp(cs, 0.0, s.a) * a, s.a * a);
#else
  vec3 c = shade(p);
#endif
  // Half a level of ordered noise: no banding survives the 8-bit bitmap.
  c += (hash01(ivec2(gl_FragCoord.xy) + ivec2(7919, 104729)) - 0.5) / 255.0;
  outColor = vec4(clamp(c, 0.0, 1.0) * a, a);
#endif
}`

/** One program's whole fragment shader (three.js adds the #version line). */
export function fragmentSource(program: Program): string {
  const defines = program === "contours" ? "#define DERIVATIVES\n" : program === "rain" ? "#define ALPHA\n" : program === "grooves" ? "#define DERIVATIVES\n#define ALPHA\n" : ""
  return defines + PRELUDE + SHADER_HEAD + BODIES[program] + SHADER_MAIN
}
