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

export const PROGRAMS = ["warp", "contours", "mesh", "rain", "grooves", "sea", "clouds", "mist", "aurora", "nebula", "caustics"] as const
export type Program = (typeof PROGRAMS)[number]

/**
 * What a pixel costs, in noise evaluations (the cost model's unit,
 * COST.shaderEval): per octave, and a fixed part for the program's own
 * shading (the ramp, the lines' derivatives, the color points). Measured
 * by lab/scripts/raster-fuzz.cjs. A gnoiseD call (value and gradient)
 * counts as about one evaluation: the same four hashes (its measured cost
 * next to gnoise varies by run: dev/benches/lab-gl-layers/). `banded`: the
 * fixed part runs only inside the band too, so it is charged over the band
 * (a program that runs every pixel, or may fill the canvas, is charged its
 * fixed part over the whole canvas).
 */
export const PROGRAM_EVALS: Record<Program, { perOctave: number; fixed: number; area?: number; perDensity?: number; perStreak?: number; perCurtain?: number; perNet?: number; stars?: number; perStarSize?: number; moon?: number; glow?: number; banded?: true }> = {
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
  // One gnoiseD per wave octave (skipped once the octave is finer than a
  // pixel), then the ray, the Fresnel, the sky, the sun's lobe, a sparkle
  // hash and the haze; nothing above the horizon or outside the band.
  sea: { perOctave: 3, fixed: 8, banded: true },
  // A two-sample warp, one gnoiseD per octave (skipped once the octave is
  // finer than a pixel), then the light, the lining and the horizon fade;
  // nothing below the horizon or outside the band.
  clouds: { perOctave: 2, fixed: 8, banded: true },
  // A two-sample warp, one gnoise per octave (skipped once the octave is
  // finer than a pixel), then the light; nothing outside the band, and
  // above the bank's reach a pixel returns before the noise. Measured
  // 2026-12-12 on SwiftShader (4 vCPU, interleaved with warp, medians of 9):
  // about 1.25 evaluations per octave and 3.6 fixed over a whole-canvas
  // bank, priced above both (at 6 octaves 14 against a measured 11).
  mist: { perOctave: 1.5, fixed: 5, banded: true },
  // No octaves: per curtain a fold, a two-octave hem, the rays and the
  // patches (five noise samples, 1D along a lane of the field), then the
  // light; nothing outside the band, and below the lowest hem or above
  // where the light has gone a pixel returns before any noise. Measured
  // 2026-12-12 on SwiftShader (4 vCPU, interleaved with warp, medians of 9,
  // three runs): about 5.9 evaluations a curtain and nothing fixed past the
  // draw's overhead, priced at 7 and 1 (22 at 3 curtains against 17).
  aurora: { perOctave: 0, fixed: 1, perCurtain: 7, banded: true },
  // Over its band: the stars when there are any (three grids of cells,
  // each pixel testing the one to four cells in reach: hashes, no noise)
  // and the moon when there is one (its disc's few px shaded, the rest a
  // distance test); over the glow's box only (nebulaShare), its shading
  // (glow, the dust lanes included) and three fbm per octave: two for the
  // warp and the glow's own. Measured 2026-12-12 on SwiftShader (4 vCPU,
  // interleaved with warp at 8.0 ms an evaluation, medians of 9, less the
  // 28 ms of an empty draw): stars 8.9 evaluations at starSize 0.8 and 12
  // at 1.5 (a larger star reaches more cells), the moon 1, the glow 3.5
  // and 3.0 an octave; priced above each (stars 11.1 and 14.3).
  nebula: { perOctave: 3.4, fixed: 0.5, stars: 7.5, perStarSize: 4.5, moon: 1.5, glow: 4, banded: true },
  // Over its band: per net 17 troughs (a hash each) and 8 bisectors, then
  // the span's hat weight over the 8; the shading and the dispersion's two
  // extra folds (no extra net: across one border the distance is linear);
  // the swell's fbmD (one gnoiseD an octave) only with warp. Measured
  // 2026-12-12 on SwiftShader (4 vCPU, interleaved with warp at 8.1 ms an
  // evaluation, medians of 9, three runs, less the 28 ms of an empty
  // draw): one net 21.6 evaluations, the second 18.2 more, dispersion 0.9,
  // the warp 1.7 for one octave and 8.3 for six; the cells' count changes
  // nothing. Priced at or above each (at nets 2, dispersion and 6 octaves
  // 49 against a measured 49).
  caustics: { perOctave: 1.5, fixed: 4, perNet: 18, banded: true },
}

/** The clouds program's own params when a layer leaves them out. */
export const CLOUDS = { coverage: 0.4, softness: 0.15, lining: 0.6, thickness: 1 } as const

/** The aurora program's own params when a layer leaves them out. */
export const AURORA = { curtains: 2, hem: { at: "horizon", d: -0.2 }, fold: 0.5, height: 160, rays: 0.6 } as const

/**
 * The aurora's fixed geometry, px at 1080p (the shader's constants: a test
 * pins them to its body): each curtain behind the first stands `stagger`
 * higher, a hem rises up to `swing` times fold above its baseline, and the
 * light it adds is at most `cap` of a color.
 */
export const AURORA_SHAPE = { stagger: 70, swing: 120, cap: 0.8 } as const

/**
 * The highest any of an aurora's hems can reach, design px (y down), for a
 * hem baseline at `hem` on a canvas `H` tall: the farthest curtain's
 * baseline, less the fold's whole swing. The hem's noise is clamped, so
 * this bound is exact.
 */
export function auroraHighestHem(hem: number, curtains: number, fold: number, H: number): number {
  return hem - ((curtains - 1) * AURORA_SHAPE.stagger + fold * AURORA_SHAPE.swing) * (H / 1080)
}

/**
 * The nebula program's own params when a layer leaves them out: no moon.
 * Sizes are px at 1080p.
 */
export const NEBULA = { reach: 220, dust: 0.5, stars: 0.5, starSize: 0.8, bright: 0.15, moon: 0, phase: 0.3, maria: 0.5 } as const

/**
 * The nebula's fixed geometry (the shader's constants: a test pins them to
 * its body). Its glow is exp(-|d|^2) in reach units around its center,
 * with d pushed by up to `shift` times warp, so past `glowR + shift *
 * warp` reaches it is under half a level (in the field's turned and
 * stretched units: up to sqrt(stretch) times that along the angle). Star
 * cells are `cells` px at 1080p (faint, middle, bright), each holding a
 * star with probability `keep` times stars, and the moon's halo reaches
 * `halo` of its radius past its limb.
 */
export const NEBULA_SHAPE = { glowR: 2.5, shift: 0.8, cells: [28, 64, 160], keep: [1, 0.7, 0.5], halo: 1 } as const

/**
 * How far a nebula's glow reaches from its center, design px, on a canvas
 * `H` tall: nothing is drawn past it (the shader returns before its
 * noise), so the cost model charges the noise over this box only.
 */
export function nebulaRadius(reach: number, warp: number, stretch: number, H: number): number {
  const along = Math.sqrt(Math.max(stretch, 1 / stretch))
  return reach > 0 ? (NEBULA_SHAPE.glowR + NEBULA_SHAPE.shift * warp) * along * reach * (H / 1080) : 0
}

/** The highest a nebula's moon reaches (its halo left out), design px, y down. */
export function nebulaMoonTop(moonY: number, moon: number, H: number): number {
  return moonY - moon * (H / 1080)
}

/**
 * The highest a nebula's moon lights, halo and all, design px, y down: its
 * halo (up to 8% of the star color) reaches `halo` of its radius past its
 * limb, so one radius above its top. The bar band's rule is on this.
 */
export function nebulaMoonReach(moonY: number, moon: number, H: number): number {
  return moonY - (1 + NEBULA_SHAPE.halo) * moon * (H / 1080)
}

/** The caustics program's own params when a layer leaves them out. */
export const CAUSTICS = { cells: 14, nets: 1, dispersion: 0 } as const

/** The mist program's own params when a layer leaves them out (floor: the horizon). */
export const MIST = { floor: "horizon", rise: 90, fog: 4, wisp: 0.8 } as const

/**
 * What a program writes. `color`: an opaque color per pixel (`vec3
 * shade(vec2 p)`), so the layer covers what is behind it inside its band.
 * `density`: premultiplied color and its own coverage (`vec4 shadeA(vec2 p)`,
 * rgb never above alpha), so a cloud or a mist lets the layers behind it
 * show through where it is thin. The band, feather and opacity multiply
 * either.
 */
export type ProgramOutput = "color" | "density"

/** One program: its GLSL body and what it writes. */
export interface ProgramDef {
  /** GLSL: `vec3 shade(vec2 p)` for color, `vec4 shadeA(vec2 p)` for density. */
  body: string
  output: ProgramOutput
  /** Whether the body uses fwidth (keeps every pixel running, even outside the band, so derivatives hold). */
  derivatives?: boolean
}

/**
 * How a shader layer's pixels combine with what is behind them: `normal`
 * paints over (premultiplied source-over); `add` adds its light (aurora,
 * glints, a glow), so dark parts change nothing and bright parts brighten
 * what is behind.
 */
export const BLENDS = ["normal", "add"] as const
export type Blend = (typeof BLENDS)[number]

export const PROGRAM_HELP: Record<Program, string> = {
  warp: "domain-warped noise: marbled smoke and silk (scale, warp, octaves, contrast, angle, stretch)",
  contours: "topographic lines over warped noise: the last color draws the lines (lines, lineWidth, warp, octaves)",
  mesh: "a gradient mesh: one soft point of each color, blended and warped (warp, contrast: how crisp the blend is)",
  rain: "rain on glass, clipped to a rectangle (top, bottom, left, right: the box of a scene3d window's glass, set:window.tl and set:window.br; fractions are priced by their area, an anchored edge as the whole axis): seeded still drops, each a small lens with a darker rim (the first color), a tinted body (the second) and a light highlight (the third, horizon by default) on the side away from the horizon, as a lens inverts the view, plus `streaks` trails that wobble and fade upward; transparent between them (density, size, streaks)",
  grooves:
    "the groove sun: a vinyl record as the sun or moon disc at x, y (radius r, tilt squashes it into an ellipse), ramping down the colors but the last, which tints the grooves; a label disc, a spindle hole, seeded track gaps and a bow-tie sheen (label, labelR, grooves, tracks, sheen, sheenAngle). A focal subject; bottom: \"horizon\" sets it into the horizon",
  sea: "a sea in perspective from the horizon down, with a glitter path under the sun or moon (sunX, sunY): colors are deep water, the sky low, the sky high and the glint; swell, scale (swells across the width), angle (wind), stretch, octaves, glint, shininess, haze",
  clouds:
    'a lit cloud deck in perspective from top down to the horizon, clear between the clouds (its own coverage), lit from the sun (sunX, sunY): colors are shadow, body, lit and rim (cores darken toward the shadow, the side toward the sun takes the lit color, thin cloud near the sun glows in the rim); coverage (the share of sky covered), softness, lining (the rim\'s strength), thickness (how dark the cores are), scale (cells across the width at the top), warp, angle (wind), stretch (above 2: streaks of cirrus), octaves. It must leave the bar band clear: top "bar" with a feather of at least the keep-clear margin. Soft: draw it at resolution 0.5',
  mist:
    'a bank of fog lying on a floor (floor: a y, the horizon by default), opaque there and below it, thinning upward by e every rise px, clear above it, so the layers behind show through where it is thin: put it between two ridges layers and the far range rises out of it. Lit from the sun (sunX, sunY): colors are shade, body and lit (dense fog shades, thin fog near the sun takes the lit color); fog (its optical depth at the floor), wisp (how ragged its top is), scale, warp, angle, stretch (above 2: long low banks), octaves. It must leave the bar band clear, as clouds do. Soft: draw it at resolution 0.5',
  aurora:
    'aurora curtains (draw it with blend "add": it adds light, at most 0.8 of a color): 1 to 3 curtains, each with a sharp lower hem at hem (a y, the lowest of them), folded into S-bends (fold), combed into vertical rays (rays), its light falling upward by e every height px; colors are hem, body and crown, ramped from the hem up; scale (folds across the width). The farther curtains stand higher and dimmer. Its highest hem must stay below the bar band (hem, less 70 px a curtain behind the first, less 120 px times fold), and its cover leaves the bar band clear as clouds do',
  nebula:
    'a deep night sky, opaque over its band: colors are void (the sky), dust, two emission colors and the stars and moon. A faint nebula glows around x, y (fading by e at reach px, at 1080p; reach 0: none), its warped noise blending the two emissions (scale, warp, octaves, angle, stretch) and threaded by dark dust lanes (dust) that pass red more than blue. Stars in three sizes, many faint and few bright (stars: how many; starSize: their size, px at 1080p; bright: the share of the largest drawn bright, with a soft cross), tinted toward the emissions. A shaded moon at moonX, moonY when moon (its radius, px at 1080p) is above 0: lit by phase (0 new, 0.25 lit on the right, 0.5 full), darker seas (maria), a faint earthshine on its night side. The moon is a crisp body: its top must stay below the bar band',
  caustics:
    'pool light: the net of bright lines a wavy water surface throws on a shallow floor, opaque over its band (or with blend "add" and a dark first color, only the light over what is behind). colors are a ramp from the floor to the light (2 to 5). cells (the net\'s cells across the width), nets (1, or 2 for a finer second net across the first), lineWidth (the lines\' core, px at 1080p; their glow reaches several times further), dispersion (0 to 1: red and blue fringes on the lines), the swell that bends the net: scale (swells across the width), warp (how far it bends; 0: none), octaves, and angle and stretch, which turn and stretch the net too (stretch above 1 along a horizontal angle lays it back in perspective). It must leave the bar band clear, as clouds do. Soft: draw it at resolution 0.5',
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
  sea: ["scale", "octaves", "angle", "stretch", "swell", "glint", "shininess", "haze"],
  clouds: ["scale", "octaves", "angle", "stretch", "warp", "coverage", "softness", "lining", "thickness"],
  mist: ["scale", "octaves", "angle", "stretch", "warp", "floor", "rise", "fog", "wisp"],
  aurora: ["scale", "curtains", "hem", "fold", "height", "rays"],
  nebula: ["x", "y", "reach", "scale", "warp", "octaves", "angle", "stretch", "dust", "stars", "starSize", "bright", "moon", "moonX", "moonY", "phase", "maria"],
  caustics: ["cells", "nets", "lineWidth", "dispersion", "scale", "warp", "octaves", "angle", "stretch"],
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
// gnoise and its gradient: (value, d/dx, d/dy), the value computed as gnoise
// computes it. The same four hashes, so it costs about one evaluation: use it
// for normals and lighting instead of sampling the noise again.
// With n = v0 + u.x (v1 - v0) + u.y (v2 - v0) + u.x u.y k, k = v0 - v1 - v2 + v3,
// each corner's v = dot(g, f - corner) has gradient g, and the fade's
// derivative is du = 30 f^2 (f - 1)^2.
vec3 gnoiseD(vec2 x) {
  ivec2 i = ivec2(floor(x));
  vec2 f = fract(x);
  vec2 u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
  vec2 du = 30.0 * f * f * (f * (f - 2.0) + 1.0);
  vec2 g0 = grad(i);
  vec2 g1 = grad(i + ivec2(1, 0));
  vec2 g2 = grad(i + ivec2(0, 1));
  vec2 g3 = grad(i + ivec2(1, 1));
  float v0 = dot(g0, f);
  float v1 = dot(g1, f - vec2(1.0, 0.0));
  float v2 = dot(g2, f - vec2(0.0, 1.0));
  float v3 = dot(g3, f - vec2(1.0, 1.0));
  float k = v0 - v1 - v2 + v3;
  vec2 g = g0 + u.x * (g1 - g0) + u.y * (g2 - g0) + u.x * u.y * (g0 - g1 - g2 + g3) + du * vec2(v1 - v0 + u.y * k, v2 - v0 + u.x * k);
  return vec3(1.2 * mix(mix(v0, v1, u.x), mix(v2, v3, u.x), u.y), 1.2 * g);
}
`

const SHADER_HEAD = `
uniform vec2 uRes;
uniform float uK;
// Bitmap px per design px down the height: the bitmap's width and height
// are rounded separately, so the axes can differ by a rounding.
uniform float uKy;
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
// Design px: the sun the layer is lit from (the scene's sun, crescent or sun emblem
// layer, else where a default sun stands), and the scene's horizon.
uniform vec2 uSun;
uniform float uHorizon;
// rain: drop density and size, streak count.
uniform float uDensity;
uniform float uDropSize;
uniform int uStreaks;
// sea: wave steepness, glitter strength, the sun's specular exponent, haze.
uniform float uSwell;
uniform float uGlint;
uniform float uShininess;
uniform float uHaze;
// clouds: the share of sky covered, the edges' softness, the rim's strength, the cores' optical thickness.
uniform float uCoverage;
uniform float uSoftness;
uniform float uLining;
uniform float uThickness;
// mist: its floor (design px, y down), the height it thins by e over (px at
// 1080p), its optical depth at the floor, how ragged its top is.
uniform float uFloor;
uniform float uRise;
uniform float uFog;
uniform float uWisp;
// aurora: curtains, the lowest hem (design px, y down), how far the hems fold,
// the light's upward falloff (px at 1080p), how strongly it is rayed.
uniform int uCurtains;
uniform float uHem;
uniform float uFold;
uniform float uAuroraHeight;
uniform float uRays;
// nebula: the glow's center (design px) and reach (px at 1080p), the dust
// lanes, the stars' share, size and bright share, the moon's center (design
// px), radius (px at 1080p, 0: none), phase and seas.
uniform vec2 uNebula;
uniform float uReach;
uniform float uDust;
uniform float uStars;
uniform float uStarSize;
uniform float uBright;
uniform vec2 uMoonAt;
uniform float uMoon;
uniform float uPhase;
uniform float uMaria;
// caustics: the net's cells across the width, how many nets (1 or 2), how
// far apart the red and blue nets sit.
uniform float uCells;
uniform int uNets;
uniform float uDispersion;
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
// fbm and its gradient with respect to p: (value, d/dx, d/dy). Octave i
// samples M_i p + c_i with M_i = (2 ROT)^i, so its gradient is M_i^T times
// the noise's (a row vector times M_i).
vec3 fbmD(vec2 p) {
  vec3 s = vec3(0.0);
  float a = 0.5;
  float n = 0.0;
  mat2 m = mat2(1.0);
  for (int i = 0; i < 6; i++) {
    if (i >= uOctaves) break;
    vec3 d = gnoiseD(p);
    s += a * vec3(d.x, d.yz * m);
    n += a;
    p = ROT * p * 2.0 + vec2(13.1, 7.7);
    m = ROT * m * 2.0;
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
  sea: `
// Each wave octave's turn off the wind (cos, sin of 0, 0.42, -0.38, 0.74,
// -0.66 and 0.18 rad): alternate sides, so the crests stay across the wind.
const vec2 SEA_TURN[6] = vec2[6](vec2(1.0, 0.0), vec2(0.9131, 0.4078), vec2(0.9287, -0.3709), vec2(0.7385, 0.6743), vec2(0.79, -0.6131), vec2(0.9838, 0.179));

vec3 shade(vec2 p) {
  // The camera: the eye 1 unit over the water (the plane y = 0), looking
  // level, so the water's vanishing line is the horizon; the focal length is
  // the canvas height. x right, y up, z ahead.
  float F = uH;
  float cx = uW * 0.5;
  // Design px under the horizon, at least a quarter px: the depth stays finite.
  float d = max(p.y - uHorizon, 0.25);
  float db = max(uH - uHorizon, 1.0);
  vec3 ray = normalize(vec3(p.x - cx, -d, F));
  // Where the ray meets the water, in eye heights: no loop, just the projection.
  vec2 w = vec2(p.x - cx, F) / d;
  // The field: uScale swells across the width at the bottom edge.
  float k = uScale * db / uW;
  vec2 q = uRot * (w * k);
  // A pixel's footprint in the field, from the projection's derivatives. The
  // pixel is a design px (a 1920-wide output's), or the bitmap's own where
  // that is larger: the waves and sparks a 1080p bake resolves are the ones a
  // 4K bake draws, so every size keeps the same character.
  float px = 1.0 / min(uK, 1.0);
  float pxy = 1.0 / min(uKy, 1.0);
  float foot = max(length(uRot * vec2(k * px / d, 0.0)), length(uRot * vec2(p.x - cx, F)) * k * pxy / (d * d));

  // The waves: octaves of gradient noise along the wind, each 1.9 times
  // finer. An octave finer than about two pixels is not sampled: its slopes
  // widen the sun's lobe and soften the Fresnel instead (sampled, they would
  // only alias).
  vec2 g = vec2(0.0);
  float rough = 0.0;
  float amp = 1.0;
  float fr = 1.0;
  for (int i = 0; i < 6; i++) {
    if (i >= uOctaves) break;
    float keep = 1.0 - smoothstep(0.2, 0.6, foot * fr);
    rough += (1.0 - keep * keep) * amp * amp * fr * fr;
    if (keep > 0.0) {
      vec2 t = SEA_TURN[i] * fr;
      mat2 m = mat2(t.x, t.y, -t.y, t.x);
      vec3 nd = gnoiseD(m * q + vec2(float(i) * 17.3, float(i) * 5.9));
      g += keep * amp * (nd.yz * m);
    }
    amp *= 0.52;
    fr *= 1.9;
  }
  // Slopes in the water's plane: steepness by swell, whatever the scale.
  float steep = 0.07 * uSwell;
  vec2 gw = steep * (g * uRot);
  vec3 n = normalize(vec3(-gw.x, 1.0, -gw.y));
  vec3 r = reflect(ray, n);
  // The slope variance of the octaves left out, per axis of the water (a
  // noise gradient's axis varies by about a third), turned and stretched
  // with the wind: x across the view, z along it.
  float vs = steep * steep * rough * 0.35;
  float vx = vs * dot(uRot[0], uRot[0]);
  float vz = vs * dot(uRot[1], uRot[1]);

  // Fresnel (Schlick, water's 0.02 head on): the water shows its depth
  // looking down and the sky at grazing angles, so the horizon glows. The
  // slopes left out turn some facets toward the eye (a fifth of a deviation
  // more head on), so the smooth far water keeps some of the waves' depth.
  float fres = 1.0 - clamp(dot(-ray, n) + 0.2 * sqrt(vz), 0.0, 1.0);
  fres = 0.02 + 0.98 * fres * fres * fres * fres * fres;
  // The reflected sky: where that direction stands on the canvas above the
  // horizon, low to high, so the reflection matches the sky drawn above.
  float up = max(r.y, 0.0) / max(r.z, 0.05) * F / max(uHorizon, 1.0);
  vec3 sky = mix(uColors[1], uColors[2], smoothstep(0.0, 1.0, clamp(up, 0.0, 1.0)));
  vec3 c = mix(uColors[0], sky, fres);

  // The sun's (or moon's) path: a lobe around its reflection, Gaussian in
  // elevation and azimuth (the reflection's offset from the sun along the
  // sky's up and sideways at the sun: no trig), 1 / shininess wide (squared,
  // rad) where the waves are resolved. The slopes of the octaves left out
  // widen it: a slope toward the eye tilts the reflection up and down by
  // twice its angle, a slope across it sideways by twice its angle times the
  // sine of the view's grazing angle, so far off the path narrows to a
  // column under the sun. Normalized: the light spreads, its total stays.
  vec3 sun = normalize(vec3(uSun.x - cx, uHorizon - uSun.y, F));
  vec3 side = normalize(vec3(sun.z, 0.0, -sun.x));
  vec3 off = r - sun;
  float dEl = dot(off, cross(side, sun));
  float dAz = dot(off, side);
  float v0 = 1.0 / uShininess;
  float graze = -ray.y;
  float vEl = v0 + 4.0 * vz;
  float vAz = v0 + 4.0 * vx * graze * graze;
  float spread = sqrt(v0 * v0 / (vEl * vAz));
  // exp under a floor: no denormals (which SwiftShader handles slowly); a
  // reflection facing away from the sun gets none.
  float spec = dot(r, sun) > 0.0 ? exp(max(-0.5 * (dEl * dEl / vEl + dAz * dAz / vAz), -40.0)) * spread : 0.0;
  // Glitter: the light of the octaves left out gathers into sparks, one
  // facet in a few cells of the water (the same mean light, so the path
  // keeps its brightness). Cells shrink toward the horizon: broad flashes
  // near the bottom, fine sparks far off, and where a cell is under a couple
  // of pixels the sparks blur back into their mean, a smooth column.
  vec2 cq = q * 3.0;
  uint h = hash2(ivec2(floor(cq)));
  vec2 at = vec2(float((h >> 8u) & 255u), float((h >> 16u) & 255u)) / 255.0 * 0.4 + 0.3;
  // One cell in four, a spark about 0.07 of the cell: 56 times the mean light.
  float on = step(0.75, float(h & 255u) / 255.0) * (1.0 - smoothstep(0.08, 0.22, length(fract(cq) - at)));
  float cellPx = 1.0 / (3.0 * foot);
  spec *= mix(1.0, on * 56.0, (1.0 - spread) * smoothstep(1.5, 4.0, cellPx));
  c += uColors[3] * uGlint * 6.0 * (0.25 + 0.75 * fres) * spec;

  // Haze: distance toward the horizon fades the water into the sky low,
  // warmed toward the glint under the sun.
  // Under a floor like the lobe's: no denormals right at the horizon.
  float fog = 1.0 - exp(max(-uHaze * 0.08 * db / d, -40.0));
  float under = max(dot(normalize(ray.xz), normalize(sun.xz)), 0.0);
  // To the 24th: three squarings, then cubed.
  under *= under;
  under *= under;
  under *= under;
  under *= under * under;
  return mix(c, mix(uColors[1], uColors[3], 0.45 * under * uGlint), fog);
}`,
  clouds: `
vec4 shadeA(vec2 p) {
  if (uCoverage <= 0.0) return vec4(0.0);
  // The camera: the eye one unit under a level cloud deck, looking level,
  // so the deck's vanishing line is the horizon (the sea's camera, looking
  // up); the focal length is the canvas height. x right, y up, z ahead.
  float F = uH;
  float cx = uW * 0.5;
  // Design px above the horizon, at least a quarter px: the depth stays finite.
  float d = max(uHorizon - p.y, 0.25);
  float dt = max(uHorizon, 1.0);
  // Where the ray meets the deck, in deck heights: no march, the projection.
  vec2 w = vec2(p.x - cx, F) / d;
  // The field: uScale cells across the width at the canvas's top edge, so
  // they shrink and crowd toward the horizon.
  float k = uScale * dt / uW;
  vec2 q = uRot * (w * k);
  // A pixel's footprint in the field, from the projection's derivatives (in
  // the bitmap's own px where those are larger than a design px: a half-size
  // deck leaves out the octaves its pixels cannot hold).
  float px = 1.0 / min(uK, 1.0);
  float pxy = 1.0 / min(uKy, 1.0);
  float foot = max(length(uRot * vec2(k * px / d, 0.0)), length(uRot * vec2(p.x - cx, F)) * k * pxy / (d * d));

  // A slow warp, an octave below the cells, folds them into billows; it
  // fades out where it would alias.
  float wk = 1.0 - smoothstep(0.4, 1.2, foot);
  vec2 h = q * 0.5;
  q += uWarp * 0.6 * wk * vec2(gnoise(h + vec2(3.1, 7.4)), gnoise(h + vec2(6.9, 4.6)));

  // The density field: octaves of gradient noise, each twice as fine and
  // turned, with their gradient (gnoiseD: no second sample for the light).
  // An octave finer than about two pixels is not sampled: its share of the
  // variance widens the edge instead, so the far deck blurs into its mean
  // coverage rather than aliasing.
  float n = 0.0;
  vec2 g = vec2(0.0);
  float left = 0.0;
  float all2 = 0.0;
  float total = 0.0;
  float amp = 0.5;
  float fr = 1.0;
  vec2 r = q;
  mat2 m = mat2(1.0);
  for (int i = 0; i < 6; i++) {
    if (i >= uOctaves) break;
    float keep = 1.0 - smoothstep(0.2, 0.6, foot * fr);
    total += amp;
    all2 += amp * amp;
    left += (1.0 - keep * keep) * amp * amp;
    if (keep > 0.0) {
      vec3 nd = gnoiseD(r);
      n += keep * amp * nd.x;
      g += keep * amp * (nd.yz * m);
    }
    r = ROT * r * 2.0 + vec2(13.1, 7.7);
    m = ROT * m * 2.0;
    amp *= 0.5;
    fr *= 2.0;
  }
  n /= total;
  g /= total;
  // The field's deviation: one octave of this gradient noise deviates 0.21
  // (measured over 200k samples, tests/clouds.test.ts ports it), so the
  // normalized sum deviates 0.21 sqrt(sum a^2) / sum a. The edge and the
  // cores are shaped on a wider scale (0.3 an octave), a look choice; the
  // part the octaves left out carry widens the edge.
  float sd = 0.21 * sqrt(all2) / total;
  float sig = 0.3 * sqrt(all2) / total;
  float lost = 0.3 * sqrt(left) / total;

  // Coverage: the threshold the given share of a normal field lies above
  // (the probit, from a logistic: ln(x / (1 - x)) / 1.7), on the measured
  // deviation, so coverage is the share of the deck covered.
  float c0 = clamp(uCoverage, 0.001, 0.999);
  float t0 = sd * log((1.0 - c0) / c0) / 1.7;
  float edge = uSoftness * 2.0 * sig + lost;
  float a = smoothstep(t0 - edge, t0 + edge, n);
  // Far off, the deck thins into the air: the last few px over the horizon clear.
  a *= 1.0 - exp(max(-d / (0.035 * uH), -40.0));
  if (a <= 0.0) return vec4(0.0);

  // The light. How deep in a cloud: 0 at its edge, 1 two deviations in.
  float core = clamp((n - t0) / (2.0 * sig), 0.0, 1.0);
  vec3 ray = normalize(vec3(p.x - cx, d, F));
  vec3 sun = normalize(vec3(uSun.x - cx, uHorizon - uSun.y, F));
  // The sun's bearing on the deck, in the field: the density's slope that
  // way says whether more cloud lies between this point and the sun.
  vec2 toward = uRot * normalize(vec2(sun.x, sun.z));
  float lean = dot(g, toward / max(length(toward), 1e-6));
  // Beer law: light reaching a point falls off as exp(-optical depth), the
  // depth its own plus the cloud a short step toward the sun (a quarter
  // cell, from the slope). A side facing the sun is lit, a side behind
  // more cloud is in its shade; the cores darken toward the shadow color.
  float tau = max(core + 0.25 * lean / (2.0 * sig), 0.0);
  float lit = exp(max(-2.5 * uThickness * tau, -40.0));
  float body = exp(max(-1.5 * uThickness * core, -40.0));
  vec3 c = mix(uColors[0], uColors[1], body);
  c = mix(c, uColors[2], 0.8 * lit);
  // The silver lining: forward scattering (a Henyey-Greenstein lobe, g 0.6,
  // scaled to 1 looking at the sun) lights thin cloud near the sun, most at
  // its edges.
  float den = 1.36 - 1.2 * dot(ray, sun);
  float lobe = 0.064 / (den * sqrt(den));
  float thin = 1.0 - core;
  // Mixed toward the rim, not added: no channel clips to a hue of its own.
  c = mix(c, uColors[3], clamp(uLining * 1.6 * lobe * thin * thin * (0.4 + 0.6 * lit), 0.0, 1.0));
  return vec4(clamp(c, 0.0, 1.0) * a, a);
}`,
  mist: `
vec4 shadeA(vec2 p) {
  // Heights above the floor in e-folds of the bank: 0 at the floor and
  // below it (the bank is whole there, down to the band's bottom).
  float rise = max(uRise * uH / 1080.0, 1.0);
  float h = max(uFloor - p.y, 0.0) / rise;
  // Above where even a wisp four deviations strong leaves under half a
  // level of fog (fog e^(4 wisp - h) < 1/512), the pixel is clear: no noise.
  if (h > log(uFog * 512.0) + 4.0 * uWisp) return vec4(0.0);

  // The field: canvas-relative, turned and stretched along the angle (long
  // low banks above a stretch of 2). A pixel's footprint in it, in the
  // bitmap's own px where those are larger than a design px.
  vec2 q = field(p);
  float px = 1.0 / min(min(uK, uKy), 1.0);
  float foot = (uScale / uW) * px * max(length(uRot[0]), length(uRot[1]));
  // A slow warp an octave below the cells rolls the bank's top over itself.
  vec2 hw = q * 0.5;
  q += uWarp * 0.5 * vec2(gnoise(hw + vec2(2.6, 5.3)), gnoise(hw + vec2(7.9, 0.8)));

  // Octaves of gradient noise, each twice as fine and turned. One finer than
  // about two pixels is left out (its share of the deviation with it), so
  // the far wisps blur rather than alias.
  float n = 0.0;
  float all2 = 0.0;
  float total = 0.0;
  float amp = 0.5;
  float fr = 1.0;
  vec2 r = q;
  for (int i = 0; i < 6; i++) {
    if (i >= uOctaves) break;
    float keep = 1.0 - smoothstep(0.2, 0.6, foot * fr);
    total += amp;
    all2 += amp * amp;
    if (keep > 0.0) n += keep * amp * gnoise(r);
    r = ROT * r * 2.0 + vec2(13.1, 7.7);
    amp *= 0.5;
    fr *= 2.0;
  }
  // In deviations: one octave of this noise deviates 0.21 (tests/mist.test.ts
  // measures it on a port), so the sum deviates 0.21 sqrt(sum a^2) / sum a,
  // and wisp moves the bank's top by wisp e-folds per deviation.
  float sd = 0.21 * sqrt(all2) / total;
  float s = n / sd;

  // The fog's optical depth along the view: fog at the floor, falling by e
  // every rise, the wisps carried in its log. Seen through, it covers 1 - e^-tau.
  float tau = uFog * exp(max(uWisp * s - h, -40.0));
  float a = 1.0 - exp(-tau);
  if (a < 0.5 / 255.0) return vec4(0.0);

  // The light. Sunlight reaches a point through about as much fog as the
  // view crosses (the bank above it), so Beer's law shades dense fog toward
  // the shade color. Forward scattering (a Henyey-Greenstein lobe, g 0.5,
  // scaled to 1 looking at the sun) lights thin fog near the sun.
  float F = uH;
  float cx = uW * 0.5;
  vec3 ray = normalize(vec3(p.x - cx, uHorizon - p.y, F));
  vec3 sun = normalize(vec3(uSun.x - cx, uHorizon - uSun.y, F));
  float den = 1.25 - dot(ray, sun);
  float lobe = 0.125 / (den * sqrt(den));
  float through = exp(max(-0.45 * tau, -40.0));
  vec3 c = mix(uColors[0], uColors[1], 0.35 + 0.65 * through);
  c = mix(c, uColors[2], clamp(lobe * (0.3 + 0.7 * through), 0.0, 1.0));
  return vec4(clamp(c, 0.0, 1.0) * a, a);
}`,
  aurora: `
vec4 shadeA(vec2 p) {
  float s1 = uH / 1080.0;
  float hs = max(uAuroraHeight * s1, 1.0);
  float swing = uFold * 120.0 * s1;
  float stagger = 70.0 * s1;
  float edge = 2.0 * s1;
  // Below the lowest hem's soft edge, or above where even the highest hem's
  // light is under half a level, the sky is dark: no noise. At worst there
  // the rays gather 3.2 times the light, the three curtains add 1 + 0.72 +
  // 0.44 of it and the cap keeps 0.8: 5.53 e^-d/hs < 1/510 past
  // d = log(2821) hs (5.5296 x 510 is 2820.1).
  if (p.y > uHem + edge) return vec4(0.0);
  if (p.y < uHem - float(uCurtains - 1) * stagger - swing - log(2821.0) * hs) return vec4(0.0);
  // A noise cell along the curtains: scale folds across the width, two cells a fold.
  float L = uW / (2.0 * max(uScale, 0.2));
  vec3 c = vec3(0.0);
  for (int k = 0; k < 3; k++) {
    if (k >= uCurtains) break;
    float fk = float(k);
    // Each curtain reads its own lane of the noise (off the lattice rows).
    vec2 lane = vec2(17.0 * fk, 3.37 + 29.71 * fk);
    // The fold: x pushed back and forth by a slow noise, so the hem doubles back.
    float xw = p.x + uFold * 0.45 * L * gnoise(vec2(p.x / L * 0.7, 0.0) + lane + vec2(0.0, 0.53));
    float v = xw / L;
    // The hem: two octaves of 1D noise in the folded x (deviating about a
    // third), spread over the swing and clamped to it, so it rises at most
    // the whole swing above its baseline (the validator's bound).
    float hn = 0.65 * gnoise(vec2(v, 0.0) + lane) + 0.35 * gnoise(vec2(v * 2.3, 0.0) + lane + vec2(0.0, 0.91));
    float yh = uHem - fk * stagger - swing * clamp(0.5 + 1.5 * hn, 0.0, 1.0);
    // Px above the hem: a sharp step at it, then e every height.
    float d = yh - p.y;
    float step0 = smoothstep(-edge, edge, d);
    if (step0 <= 0.0) continue;
    float glow = exp(max(-max(d, 0.0) / hs, -40.0));
    // The hem itself burns brighter: a lip a tenth of the height deep.
    glow *= 1.0 + 1.5 * exp(max(-max(d, 0.0) / (0.1 * hs), -40.0));
    // Rays: fine 1D noise in the curtain's own folded x, about 9 px apart,
    // sharpened and gathered (the same mean light); rays 0 leaves it smooth.
    float r = clamp(0.5 + 0.5 * gnoise(vec2(xw / (9.0 * s1), 0.0) + lane + vec2(0.0, 0.27)), 0.0, 1.0);
    float ray = mix(1.0, r * r * r * 3.2, uRays);
    // Patches: bright and dim stretches along the curtain.
    float patchy = 0.15 + 0.85 * clamp(0.5 + 1.8 * gnoise(vec2(v * 0.6, 0.0) + lane + vec2(0.0, 0.66)), 0.0, 1.0);
    // Hem to body to crown with height; each curtain behind dimmer.
    float t = clamp(max(d, 0.0) / (1.6 * hs), 0.0, 1.0);
    vec3 col = t < 0.5 ? mix(uColors[0], uColors[1], t * 2.0) : mix(uColors[1], uColors[2], t * 2.0 - 1.0);
    c += col * (step0 * glow * ray * patchy * (1.0 - 0.28 * fk));
  }
  // The cap: the light it adds is never more than 0.8 of a color.
  c = min(c, vec3(1.0)) * 0.8;
  return vec4(c, max(max(c.r, c.g), c.b));
}`,
  nebula: `
// erf, to about 1e-4 (Winitzki's approximation, a = 0.147).
float erfa(float x) {
  float x2 = x * x;
  float ax2 = 0.147 * x2;
  return sign(x) * sqrt(1.0 - exp(-x2 * (1.2732395 + ax2) / (1.0 + ax2)));
}
// The share of a unit Gaussian (width sig) inside [d - h, d + h].
float boxShare(float d, float h, float sig) {
  float k = 0.70710678 / sig;
  return 0.5 * (erfa((d + h) * k) - erfa((d - h) * k));
}

// One grid of star cells, px at 1080p, each holding at most one star, kept
// with probability keep. A star's light never reaches half a cell (the
// cells are sized so, NEBULA_SHAPE), so only the cells within that reach
// of p can light it: its own, and near an edge or a corner one or three
// more (most pixels test one or two cells, not nine). A star too faint to
// show is dropped before it is placed, one out of reach before it is
// drawn. Its brightness is a power of a
// uniform hash, so most are faint and few bright. It is a Gaussian
// integrated over the pixel's own box (the pixel's mean, not a sample at
// its center), so a star smaller than a pixel keeps its light at any
// output size: it neither vanishes nor aliases. With cross, the brightest
// share (uBright) of them also throw a soft cross.
vec3 starGrid(vec2 p, float cell, float keep, float gain, int lane, bool cross) {
  float s1 = uH / 1080.0;
  float cpx = cell * s1;
  // Half a bitmap px, design px, across and down.
  vec2 hp = vec2(0.5 / uK, 0.5 / uKy);
  float sigMax = 1.3 * uStarSize * s1;
  float v2Max = sigMax * sigMax + hp.x * hp.x / 3.0;
  float armMax = 3.0 * sqrt(v2Max) + 2.0 * s1;
  float reach = cross ? 6.5 * armMax : 5.0 * sigMax + 1.5 * max(hp.x, hp.y);
  ivec2 lo = ivec2(floor((p - reach) / cpx));
  ivec2 hi = ivec2(floor((p + reach) / cpx));
  vec3 sum = vec3(0.0);
  for (int j = 0; j < 2; j++) {
    if (lo.y + j > hi.y) break;
    for (int i = 0; i < 2; i++) {
      if (lo.x + i > hi.x) break;
      ivec2 ci = lo + ivec2(i, j);
      uint h = hash2(ci + ivec2(0, 7001 * lane));
      if (float(h & 65535u) / 65535.0 >= keep) continue;
      // Magnitude: u^6, so half of them are under 1/64 of the brightest. One
      // too faint to reach half a level even with its cross is dropped here.
      float u = float(h >> 16u) / 65535.0;
      float u3 = u * u * u;
      float m = gain * u3 * u3;
      if (1.7 * m < 1.0 / 510.0) continue;
      uint h1 = pcg(h);
      vec2 at = (vec2(ci) + vec2(float(h1 & 65535u), float(h1 >> 16u)) / 65535.0) * cpx;
      vec2 d = p - at;
      if (max(abs(d.x), abs(d.y)) > reach) continue;
      float sig = uStarSize * s1 * (0.6 + 0.7 * u3);
      // Its light, m at its peak drawn sharp (2 pi sig^2 m in all), over the
      // pixel's area: the Gaussian's share of the box, per design px.
      float light = 0.0;
      if (max(abs(d.x) - hp.x, abs(d.y) - hp.y) < 5.0 * sig) {
        float share = boxShare(d.x, hp.x, sig) * boxShare(d.y, hp.y, sig);
        light = m * 6.2831853 * sig * sig * share / (4.0 * hp.x * hp.y);
      }
      if (cross && u > 1.0 - uBright) {
        // Two thin arms through the star, falling by e every 3 widths plus 2
        // px, as wide as the star and the pixel together.
        float v2 = sig * sig + hp.x * hp.x / 3.0;
        float arm = 3.0 * sqrt(v2) + 2.0 * s1;
        float ax = exp(-abs(d.x) / arm - 0.5 * d.y * d.y / v2);
        float ay = exp(-abs(d.y) / arm - 0.5 * d.x * d.x / v2);
        light += 0.35 * m * (sig * sig / v2) * (ax + ay);
      }
      // Warm or cool: toward the first emission or the second, by up to a third.
      float tint = float(pcg(h1) & 65535u) / 65535.0;
      vec3 col = tint < 0.5 ? mix(uColors[4], uColors[2], (0.5 - tint) * 0.66) : mix(uColors[4], uColors[3], (tint - 0.5) * 0.66);
      sum += col * light;
    }
  }
  return sum;
}

vec3 shade(vec2 p) {
  float s1 = uH / 1080.0;
  vec3 c = uColors[0];
  // What the dust lets through, per channel (stars behind it dim too).
  vec3 pass = vec3(1.0);
  if (uReach > 0.0) {
    float R = uReach * s1;
    // In reach units, turned and stretched as the field is: the glow lies
    // along the angle, sqrt(stretch) times longer than across.
    vec2 d = uRot * (p - uNebula) / R;
    // The warp moves d by at most 0.8 warp reaches (|q| stays under 1 on
    // each axis), so past 2.5 + 0.8 warp the glow is under e^-6.25, half a
    // level: no noise there.
    float far = 2.5 + 0.8 * uWarp;
    if (dot(d, d) < far * far) {
      vec2 f = field(p);
      // A two-fbm warp of the field, then the glow's noise, each from its
      // own place in the noise.
      vec2 q = vec2(fbm(f + vec2(2.9, -1.3)), fbm(f + vec2(-4.1, 3.6)));
      vec2 w = f + 1.7 * uWarp * q;
      float e = fbm(w + vec2(0.7, 5.3));
      // The glow: a radial falloff whose edge the warp tears, times wisps.
      vec2 dw = d + 0.565 * uWarp * clamp(q, -1.0, 1.0);
      float fall = exp(-dot(dw, dw));
      float wisp = clamp(0.4 + 1.1 * e, 0.0, 1.0);
      float glow = fall * wisp * wisp;
      // The two emissions blend where the warp turns.
      float t = clamp(0.5 + 1.4 * (q.x - q.y), 0.0, 1.0);
      vec3 em = mix(uColors[2], uColors[3], t);
      // Dust: thin lanes where the two emissions meet (q.x - q.y near 0,
      // roughened by the glow's own noise: no noise of its own), as dense as
      // the glow (so it too is gone past the cut, and a star there is not
      // dimmed on one side of it only); red passes more than blue.
      float ridge = 1.0 - abs(q.x - q.y + 0.25 * e);
      float lane = smoothstep(0.82, 0.98, ridge) * fall;
      float tau = 2.4 * uDust * lane;
      pass = exp(-tau * vec3(0.55, 0.75, 1.0));
      c = mix(c + em * glow * pass, uColors[1], 0.6 * (1.0 - exp(-tau)) * fall);
    }
  }
  // Stars: faint, middle and bright grids; the bright one throws crosses.
  if (uStars > 0.0) {
    vec3 st = starGrid(p, 28.0, uStars, 0.55, 0, false);
    st += starGrid(p, 64.0, 0.7 * uStars, 0.8, 1, false);
    st += starGrid(p, 160.0, 0.5 * uStars, 1.0, 2, true);
    c += st * pass;
  }
  if (uMoon > 0.0) {
    float mr = uMoon * s1;
    vec2 m = (p - uMoonAt) / mr;
    float r = length(m);
    // Lit by the sun's direction for the phase: 0 behind it, 0.5 in front.
    float th = uPhase * 6.2831853;
    vec3 L = vec3(sin(th), 0.0, -cos(th));
    float lit = 0.5 - 0.5 * cos(th);
    // A halo as bright as the lit share, out to one radius past the limb.
    if (r > 1.0 && r < 2.0) c += uColors[4] * (0.08 * lit) * exp(-4.0 * (r - 1.0)) * smoothstep(2.0, 1.6, r);
    float aa = 1.0 / (mr * uK);
    if (r < 1.0 + aa) {
      vec3 n = vec3(m.x, -m.y, sqrt(max(1.0 - r * r, 0.0)));
      float l = dot(n, L);
      // A soft terminator, the limb a little darker.
      float day = smoothstep(-0.05, 0.15, l) * (0.35 + 0.65 * max(l, 0.0)) * (0.8 + 0.2 * n.z);
      // Seas: two octaves of noise on the sphere, darker patches.
      float sea = 0.6 * gnoise(n.xy * 2.1 + vec2(4.7, -1.9)) + 0.4 * gnoise(n.xy * 4.6 + vec2(-3.2, 2.6));
      float albedo = 1.0 - 0.45 * uMaria * smoothstep(-0.1, 0.35, sea);
      // Earthshine: the night side faintly lit.
      vec3 moon = uColors[4] * albedo * (day + 0.06);
      c = mix(c, moon, 1.0 - smoothstep(1.0 - aa, 1.0 + aa, r));
    }
  }
  return c;
}`,
  caustics: `
// Pool light: the net of light a wavy water surface throws on a shallow
// floor, written here from the optics (lab/README.md, Pool light, says how).
// The surface is ripples riding a long swell. Each ripple's trough is a
// diverging lens, so it spreads its light thin over a cell of the floor,
// and the light it sheds gathers where neighbouring cells meet: on the
// cell borders, where the slopes on either side bend rays onto the same
// line. The ripples' troughs are seeded points (one a grid cell, jittered
// by CJ of the cell: the swell's warp hides the grid), so the cells are their Voronoi cells and the lines
// those cells' borders. Near a fold the light grows as one over the square
// root of the distance to it; the sun's disc blurs that over the line's
// core width w. The swell refracts the whole net sideways by its slope
// (fbmD's gradient). Shorter wavelengths bend more, so with dispersion the
// red and blue nets sit a little apart.
const float CJ = 0.6;

// A trough's point in cell c of net k: a 16-bit hash per axis.
vec2 trough(ivec2 c, int k) {
  uint h = hash2(c + ivec2(9973 * k, -7919 * k));
  return vec2(c) + 0.5 + CJ * (vec2(float(h & 65535u), float(h >> 16u)) / 65535.0 - 0.5);
}

// The border of q's cell, in cell units: how far q is from it (d), its
// normal (n, from q toward it), and how far apart the troughs either side
// of it are (span). Pass 1 finds the nearest trough a in the 3x3 cells
// around q. The cell is the half-planes nearer a than each other trough b,
// so its border is the nearest of those bisectors: (b - a) / |b - a|
// dotted with (a + b) / 2 - q. Pass 2 tries every b in the 3x3 cells
// around a's: with troughs jittered by CJ 0.6 of a cell, a trough further
// off is never a nearer border (tests/caustics.test.ts checks both windows
// against a search of every cell; past about 0.65 the 3x3 misses some,
// and a 5x5 costs twice the hashes). The span blends the spans of the
// bisectors within 0.08 of the nearest, so it changes smoothly where one
// border hands over to the next.
float border(vec2 q, int k, out vec2 n, out float span) {
  ivec2 c = ivec2(floor(q));
  vec2 a = vec2(0.0);
  ivec2 ca = c;
  float near = 1e9;
  for (int j = -1; j <= 1; j++) {
    for (int i = -1; i <= 1; i++) {
      ivec2 cell = c + ivec2(i, j);
      vec2 s = trough(cell, k);
      float d = dot(s - q, s - q);
      if (d < near) {
        near = d;
        a = s;
        ca = cell;
      }
    }
  }
  float ds[8];
  float ls[8];
  float d1 = 8.0;
  n = vec2(1.0, 0.0);
  int m = 0;
  for (int j = -1; j <= 1; j++) {
    for (int i = -1; i <= 1; i++) {
      if (i == 0 && j == 0) continue;
      vec2 e = trough(ca + ivec2(i, j), k) - a;
      float inv = inversesqrt(dot(e, e));
      float d = dot(0.5 * e + a - q, e) * inv;
      ds[m] = d;
      ls[m] = 1.0 / inv;
      m++;
      if (d < d1) {
        d1 = d;
        n = e * inv;
      }
    }
  }
  // Each bisector's span weighted by 1 - (d - d1) / 0.08 (none past it):
  // continuous wherever q moves inside the cell.
  float sw = 0.0;
  float sl = 0.0;
  for (int i = 0; i < 8; i++) {
    float wt = max(1.0 - (ds[i] - d1) / 0.08, 0.0);
    sw += wt;
    sl += wt * ls[i];
  }
  span = sl / sw;
  return d1;
}

// A fold's light at d cell units from it, its core w wide: sqrt(w / (d + w)),
// less what reaches the middle of a cell (half a cell from its borders), so
// the cells go dark between the lines. 1 on the line.
float fold(float d, float w) {
  float f0 = sqrt(w / (0.5 + w));
  return max(sqrt(w / (abs(d) + w)) - f0, 0.0) / (1.0 - f0);
}

// A border's strength: the troughs either side far apart have longer
// slopes, so they shed more light onto it: 0.35 at 0.3 cells apart up to 1
// at 1.3 and over.
float strength(float span) { return 0.35 + 0.65 * smoothstep(0.3, 1.3, span); }

// The eye takes the light in as 1 - exp(-1.6 L), 1 at a full line: two crossing saturate.
float seen(float L) { return min((1.0 - exp(-1.6 * L)) / (1.0 - exp(-1.6)), 1.0); }

vec3 shade(vec2 p) {
  // The net in cells across the width, turned and stretched as the field.
  vec2 q = uRot * ((p - vec2(uW, uH) * 0.5) * (uCells / uW));
  // The swell: its slope moves the net by up to about 0.4 warp cells.
  vec2 shift = vec2(0.0);
  if (uWarp > 0.0) shift = 0.4 * uWarp * fbmD(field(p) + vec2(3.3, -8.1)).yz;
  // The line's core, cell units: lineWidth (px at 1080p, given in bitmap
  // px) and half a bitmap px, so a line never falls between pixels.
  float lw = uLineWidth / uK;
  float hp = 0.5 / uK;
  float w = sqrt(lw * lw + hp * hp) * uCells / uW;
  // The ripples' net, and with nets 2 a finer one turned against it, at
  // 0.45 of its light.
  vec2 n1;
  float s1;
  float d1 = border(q + shift, 1, n1, s1);
  vec2 n2 = vec2(0.0);
  float s2 = 0.0;
  float d2 = 0.0;
  const mat2 TURN = mat2(0.82, -0.57, 0.57, 0.82);
  if (uNets > 1) d2 = border(TURN * (q + shift) * 1.7 + vec2(31.7, -12.9), 2, n2, s2);
  float g1 = strength(s1);
  float g2 = 0.45 * strength(s2);
  float w2 = w * 1.7;
  if (uDispersion <= 0.0) return ramp(seen(fold(d1, w) * g1 + (uNets > 1 ? fold(d2, w2) * g2 : 0.0)));
  // Red bends least, blue most. Water's index runs about 1.331 to 1.343
  // across the visible, so a color's push from the swell differs by about
  // 0.012 / 0.337, some 4% of it: at dispersion 1 red and blue sit 6% of
  // the push either side of green. Under a flat swell the sun's own slant
  // still splits them, here by 1.5 line cores along the angle. Across one
  // border the distance is linear, so a color's is d less the normal's
  // share of its offset (the second net's in its own turned, finer units).
  vec2 off = uDispersion * (0.06 * shift + vec2(1.5 * w, 0.0));
  float o1 = dot(n1, off);
  float o2 = dot(n2, TURN * off * 1.7);
  float r = seen(fold(d1 + o1, w) * g1 + (uNets > 1 ? fold(d2 + o2, w2) * g2 : 0.0));
  float g = seen(fold(d1, w) * g1 + (uNets > 1 ? fold(d2, w2) * g2 : 0.0));
  float b = seen(fold(d1 - o1, w) * g1 + (uNets > 1 ? fold(d2 - o2, w2) * g2 : 0.0));
  return vec3(ramp(r).r, ramp(g).g, ramp(b).b);
}`,
}

export const PROGRAM_DEFS: Record<Program, ProgramDef> = {
  warp: { body: BODIES.warp, output: "color" },
  contours: { body: BODIES.contours, output: "color", derivatives: true },
  mesh: { body: BODIES.mesh, output: "color" },
  // Their own coverage: premultiplied, transparent between their marks.
  rain: { body: BODIES.rain, output: "density" },
  grooves: { body: BODIES.grooves, output: "density", derivatives: true },
  sea: { body: BODIES.sea, output: "color" },
  clouds: { body: BODIES.clouds, output: "density" },
  mist: { body: BODIES.mist, output: "density" },
  // Light: premultiplied, its alpha its brightest channel (drawn with blend add).
  aurora: { body: BODIES.aurora, output: "density" },
  // A whole sky: opaque over its band.
  nebula: { body: BODIES.nebula, output: "color" },
  // A lit floor: opaque over its band (with blend add and a dark first color, only its light).
  caustics: { body: BODIES.caustics, output: "color" },
}

// The output is always premultiplied: the band's alpha times, for a density
// program, its own. With ADDITIVE the alpha becomes the brightest channel,
// which keeps the pixel valid premultiplied (rgb <= alpha) through the
// bitmap, and the embed adds it (mix-blend-mode: plus-lighter): dst + rgb.
const SHADER_MAIN = `
void main() {
  // Design px, y down (gl_FragCoord is y up).
  vec2 p = vec2(gl_FragCoord.x / uK, (uRes.y - gl_FragCoord.y) / uKy);
  float top = uFeather > 0.0 ? smoothstep(uTop, uTop + uFeather, p.y) : step(uTop, p.y);
  float bottom = uFeather > 0.0 ? 1.0 - smoothstep(uBottom - uFeather, uBottom, p.y) : step(p.y, uBottom);
  // Left and right clip hard (the feather is the band's top and bottom only).
  float a = clamp(uOpacity * top * bottom * step(uLeft, p.x) * step(p.x, uRight), 0.0, 1.0);
#ifndef DERIVATIVES
  if (a <= 0.0) { outColor = vec4(0.0); return; }
#endif
#ifdef DENSITY
  vec4 s = shadeA(p);
  float d = clamp(s.a, 0.0, 1.0);
  // The dither scaled by the density: a clear pixel stays exactly clear.
  vec3 c = s.rgb + d * (hash01(ivec2(gl_FragCoord.xy) + ivec2(7919, 104729)) - 0.5) / 255.0;
  vec4 o = vec4(clamp(c, 0.0, d), d) * a;
#else
  vec3 c = shade(p);
  // Half a level of ordered noise: no banding survives the 8-bit bitmap.
  c += (hash01(ivec2(gl_FragCoord.xy) + ivec2(7919, 104729)) - 0.5) / 255.0;
  vec4 o = vec4(clamp(c, 0.0, 1.0) * a, a);
#endif
#ifdef ADDITIVE
  o.a = max(max(o.r, o.g), o.b);
#endif
  outColor = o;
}`

/** A program's whole fragment shader for a blend (three.js adds the #version line). */
export function programSource(def: ProgramDef, blend: Blend = "normal"): string {
  let defines = def.derivatives ? "#define DERIVATIVES\n" : ""
  if (def.output === "density") defines += "#define DENSITY\n"
  if (blend === "add") defines += "#define ADDITIVE\n"
  return defines + PRELUDE + SHADER_HEAD + def.body + SHADER_MAIN
}

/** One curated program's whole fragment shader. */
export function fragmentSource(program: Program, blend: Blend = "normal"): string {
  return programSource(PROGRAM_DEFS[program], blend)
}
