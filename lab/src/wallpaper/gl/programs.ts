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

export const PROGRAMS = ["warp", "contours", "caustics", "mesh"] as const
export type Program = (typeof PROGRAMS)[number]

/**
 * What a pixel costs, in noise evaluations (the cost model's unit,
 * COST.shaderEval): per octave, and a fixed part for the program's own
 * shading (the ramp, the lines' derivatives, the caustic iterations, the
 * color points). Measured by lab/scripts/raster-fuzz.cjs.
 */
export const PROGRAM_EVALS: Record<Program, { perOctave: number; fixed: number }> = {
  // One warp pass (two fbm), then the field.
  warp: { perOctave: 3, fixed: 9 },
  // One warp pass (two fbm), then the field and its derivatives.
  contours: { perOctave: 3, fixed: 10 },
  // A two-fbm warp, then five trig iterations.
  caustics: { perOctave: 2, fixed: 11 },
  // A two-fbm warp, then up to five weighted color points.
  mesh: { perOctave: 2, fixed: 6 },
}

export const PROGRAM_HELP: Record<Program, string> = {
  warp: "domain-warped noise: marbled smoke and silk (scale, warp, octaves, contrast, angle, stretch)",
  contours: "topographic lines over warped noise: the last color draws the lines (lines, lineWidth, warp, octaves)",
  caustics: "light caustics on a pool floor (scale, warp, contrast)",
  mesh: "a gradient mesh: one soft point of each color, blended and warped (warp, contrast: how crisp the blend is)",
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
uniform float uOpacity;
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
  caustics: `
vec3 shade(vec2 p) {
  vec2 q = field(p) * 6.2831853;
  q += uWarp * 2.0 * vec2(fbm(q * 0.25), fbm(q * 0.25 + vec2(5.1, 3.3)));
  float ph = float(pcg(uSeed) & 1023u) * 0.0613;
  vec2 i = q;
  float c = 1.0;
  float inten = 0.005;
  for (int n = 0; n < 5; n++) {
    float t = ph * (1.0 - 3.5 / float(n + 1));
    i = q + vec2(cos(t - i.x) + sin(t + i.y), sin(t - i.y) + cos(t + i.x));
    c += 1.0 / length(vec2(q.x / (sin(i.x + t) / inten), q.y / (cos(i.y + t) / inten)));
  }
  c /= 5.0;
  c = 1.17 - pow(c, 1.4);
  float v = clamp(pow(abs(c), 8.0) * uContrast, 0.0, 1.0);
  return ramp(v);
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
}

const SHADER_MAIN = `
void main() {
  // Design px, y down (gl_FragCoord is y up).
  vec2 p = vec2(gl_FragCoord.x, uRes.y - gl_FragCoord.y) / uK;
  float top = uFeather > 0.0 ? smoothstep(uTop, uTop + uFeather, p.y) : step(uTop, p.y);
  float bottom = uFeather > 0.0 ? 1.0 - smoothstep(uBottom - uFeather, uBottom, p.y) : step(p.y, uBottom);
  float a = clamp(uOpacity * top * bottom, 0.0, 1.0);
#ifndef DERIVATIVES
  if (a <= 0.0) { outColor = vec4(0.0); return; }
#endif
  vec3 c = shade(p);
  // Half a level of ordered noise: no banding survives the 8-bit bitmap.
  c += (hash01(ivec2(gl_FragCoord.xy) + ivec2(7919, 104729)) - 0.5) / 255.0;
  outColor = vec4(clamp(c, 0.0, 1.0) * a, a);
}`

/** One program's whole fragment shader (three.js adds the #version line). */
export function fragmentSource(program: Program): string {
  const defines = program === "contours" ? "#define DERIVATIVES\n" : ""
  return defines + PRELUDE + SHADER_HEAD + BODIES[program] + SHADER_MAIN
}
