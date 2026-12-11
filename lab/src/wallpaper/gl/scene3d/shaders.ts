// The scene3d layer's GLSL ES 3.00: a depth pass for the key light's shadow
// map, and the color pass's lighting model, every term ours (no three.js
// lighting chunks, no tone mapping; colors go in as the sRGB hex the scene
// resolved, like terrain3d):
//
// - key light: one directional light (from the window toward the subject,
//   or an azimuth), shadowed by a 9-tap tent-weighted PCF over a 2048 depth
//   map whose taps spread with `softness`;
// - window fill: the irradiance from the window's rectangle (its polygon
//   form factor), times the baked AO, unshadowed;
// - hemisphere ambient between the `sky` and `ground` roles, times the AO;
// - an optional lamp: smooth inverse-square falloff to `reach`, unshadowed;
// - the light's sum clamped, then quantized into `bands` poster steps with
//   a soft 1 px edge (toon materials take 3);
// - surfaces: wood grain, the record's grooves, track gaps and anisotropic
//   (Kajiya-Kay) sheen, a label's print, a sleeve's cover art, metal and
//   gloss reflecting a three-role gradient;
// - `warmth` split-tones: shadows toward `shade`, lights toward `tint`.
//
// Deterministic: no clock or random input, constant loop bounds, highp,
// the integer PCG hash of the shared prelude.

import { PRELUDE } from "../programs.ts"

export const SCENE_VERTEX = `
in vec3 position;
in vec3 normal;
in vec2 aUv;
in vec3 aColor;
in vec3 aColor2;
in vec4 aInfo;
in float aAo;
uniform mat4 uView;
uniform mat4 uProj;
out vec3 vWorld;
out vec3 vNormal;
out vec2 vUv;
out vec3 vColor;
out vec3 vColor2;
flat out ivec3 vInfo;
out float vGrain;
out float vAo;
void main() {
  vWorld = position;
  vNormal = normal;
  vUv = aUv;
  vColor = aColor;
  vColor2 = aColor2;
  vInfo = ivec3(aInfo.xyz + 0.5);
  vGrain = aInfo.w;
  vAo = aAo;
  gl_Position = uProj * uView * vec4(position, 1.0);
}
`

export const DEPTH_VERTEX = `
in vec3 position;
uniform mat4 uLight;
void main() { gl_Position = uLight * vec4(position, 1.0); }
`

// The G-buffer's ID draw (chain/idmap.ts): the layer's ID, and its view
// depth (the distance along the view axis, linear for both cameras) mapped
// from g1 at the nearest vertex to g0 at the farthest, inside the layer's
// depth step. Flat: no light, no hash, so every pixel is one exact ID.
export const ID_VERTEX = `
in vec3 position;
uniform mat4 uView;
uniform mat4 uProj;
out float vDist;
void main() {
  vec4 v = uView * vec4(position, 1.0);
  vDist = -v.z;
  gl_Position = uProj * v;
}
`

export const ID_FRAGMENT = `
precision highp float;
uniform float uR;
uniform float uG0;
uniform float uG1;
uniform float uNear;
uniform float uFar;
in float vDist;
out vec4 outColor;
void main() {
  float d = clamp((vDist - uNear) / (uFar - uNear), 0.0, 1.0);
  outColor = vec4(uR / 255.0, floor(mix(uG1, uG0, d) + 0.5) / 255.0, 0.0, 1.0);
}
`

export const DEPTH_FRAGMENT = `
precision highp float;
void main() {}
`

export const SCENE_FRAGMENT = `${PRELUDE}
uniform vec3 uEye;
uniform vec3 uViewDir;
uniform float uOrtho;
uniform vec3 uKeyDir;
uniform vec3 uKey;
uniform float uKeyStrength;
uniform float uSoftness;
uniform float uShadowDark;
uniform highp sampler2DShadow uShadowMap;
uniform mat4 uShadowMat;
uniform float uShadowTexel;
uniform float uShadowBias;
// Normalized shadow depth per meter.
uniform float uShadowDepth;
uniform float uShadowOn;
uniform float uShadowOutside;
uniform float uFill;
uniform vec3 uWin[4];
uniform float uHasWin;
uniform vec3 uSky;
uniform vec3 uGround;
uniform float uAmbient;
uniform vec3 uLampPos;
uniform vec3 uLampDir;
uniform float uLampCone;
uniform vec3 uLampColor;
uniform float uLampStrength;
uniform float uLampReach;
uniform float uAoStrength;
uniform float uBands;
uniform float uWarmth;
uniform vec3 uShade;
uniform vec3 uTint;
uniform vec3 uEnv[3];
uniform vec3 uArt[5];
uniform float uOpacity;
in vec3 vWorld;
in vec3 vNormal;
in vec2 vUv;
in vec3 vColor;
in vec3 vColor2;
flat in ivec3 vInfo;
in float vGrain;
in float vAo;
out vec4 outColor;

const float PI = 3.14159265;
const int WOOD = 1;
const int VINYL = 2;
const int LABEL = 3;
const int SLEEVE = 4;
const int METAL = 5;
const int GLOSS = 6;
const int VU = 7;
const float VU_ASPECT = 1.6;

float luma(vec3 c) { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }
// A role's color as a light: its hue at full strength.
vec3 asLight(vec3 c) { return c / max(max(c.r, max(c.g, c.b)), 1e-3); }
// An anti-aliased step at edge e of x (about one pixel wide).
float aastep(float e, float x) {
  float w = max(fwidth(x), 1e-5) * 0.7;
  return smoothstep(e - w, e + w, x);
}
float hashF(int a, int b) { return float(pcg(uint(a) * 2654435761u ^ uint(b) * 40503u ^ uSeed) & 65535u) / 65535.0; }

// The key light's visibility: 9 tent-weighted taps of the shadow map, each
// a bilinear depth comparison, spread wider with softness. The bias grows
// with the kernel's reach across a surface tilted away from the light (a
// tap a few texels over compares against a plane that has moved in depth).
float shadowAt(vec3 p, vec3 n, float ndl) {
  if (uShadowOn < 0.5) return 1.0;
  vec4 s = uShadowMat * vec4(p + n * uShadowTexel * 1.5, 1.0);
  vec3 c = s.xyz / s.w;
  if (c.x < 0.0 || c.x > 1.0 || c.y < 0.0 || c.y > 1.0 || c.z > 1.0) return uShadowOutside;
  float taps = 1.0 + 4.0 * uSoftness;
  float tilt = min(sqrt(max(1.0 - ndl * ndl, 0.0)) / max(ndl, 1e-3), 6.0);
  float bias = uShadowBias + (taps + 1.0) * uShadowTexel * tilt * uShadowDepth;
  float spread = taps / 2048.0;
  float sum = 0.0;
  for (int j = -1; j <= 1; j++)
    for (int i = -1; i <= 1; i++) {
      float w = (2.0 - abs(float(i))) * (2.0 - abs(float(j)));
      sum += w * texture(uShadowMap, vec3(c.xy + vec2(float(i), float(j)) * spread, c.z - bias));
    }
  return sum / 16.0;
}

// Irradiance from the window's rectangle (Lambert's polygon form factor):
// four edge terms, 0 where the opening is behind the surface.
float windowLight(vec3 p, vec3 n) {
  if (uHasWin < 0.5) return 0.0;
  float sum = 0.0;
  for (int i = 0; i < 4; i++) {
    vec3 a = normalize(uWin[i] - p);
    vec3 b = normalize(uWin[(i + 1) & 3] - p);
    vec3 g = cross(a, b);
    float l = length(g);
    if (l < 1e-6) continue;
    sum += acos(clamp(dot(a, b), -1.0, 1.0)) * dot(n, g / l);
  }
  return max(sum, 0.0) / (2.0 * PI);
}

// The reflection gradient: below the horizon the desk, level the wall, above the window's light.
vec3 env(vec3 r) {
  vec3 c = mix(uEnv[0], uEnv[1], smoothstep(-0.35, 0.05, r.y));
  return mix(c, uEnv[2], smoothstep(0.1, 0.7, r.y));
}

// Poster bands: round the light to n steps, each edge softened over a pixel.
float band(float x, float n) {
  float q = x * n;
  float i = floor(q);
  float w = max(fwidth(q), 1e-4) * 0.75;
  return (i + smoothstep(0.5 - w, 0.5 + w, q - i)) / n;
}

vec3 wood(vec3 c, vec2 uv, float amount) {
  float g = gnoise(vec2(uv.x * 1.7, uv.y * 30.0)) + 0.5 * gnoise(vec2(uv.x * 5.0, uv.y * 85.0));
  float rings = 0.5 + 0.5 * sin(uv.y * 140.0 + g * 5.0);
  // Fine streaks fade out where they would crowd under a pixel.
  float fade = 1.0 - smoothstep(0.5, 1.5, fwidth(uv.y * 140.0));
  return c * (1.0 - amount * (0.06 * rings * fade + 0.07 * g));
}

// The label's print over its ground (uv in label radii, 1 at the edge).
float labelPrint(vec2 q, int art, int seed) {
  float r = length(q);
  float m = 0.0;
  if (art == 0) {
    // Rings.
    m = aastep(0.5, fract(r * 3.2 + 0.25)) * aastep(0.22, r);
  } else if (art == 1) {
    // A banded sun: a disc, cut by stripes in its lower half.
    vec2 s = q - vec2(0.0, -0.12);
    float disc = 1.0 - aastep(0.5, length(s));
    float cut = s.y < 0.0 ? aastep(0.45, fract(-s.y * 9.0)) : 1.0;
    m = disc * cut;
  } else if (art == 2) {
    // scoot's strip: three columns, one lit, two outlined.
    int lit = int(hashF(seed, 3) * 2.999);
    for (int k = 0; k < 3; k++) {
      vec2 c = q - vec2(float(k - 1) * 0.36, 0.0);
      vec2 d = abs(c) - vec2(0.12, 0.42);
      float box = 1.0 - aastep(0.0, max(d.x, d.y));
      float inner = 1.0 - aastep(-0.035, max(d.x, d.y));
      m = max(m, k == lit ? box : box - inner);
    }
  } else {
    m = aastep(0.8, r) * (1.0 - aastep(0.86, r));
  }
  // The spindle hole's ring.
  return m * aastep(0.1, r);
}

// A sleeve's cover art (uv 0..1 across the face): five families, colors from the art palette.
vec3 sleeveArt(vec2 uv, int family, int seed) {
  int a = int(hashF(seed, 1) * 4.999);
  vec3 bg = uArt[a];
  // The print: a seeded other entry, walking on until its lightness differs
  // (a look can give two roles one color: linen's accent and ground).
  int start = int(hashF(seed, 2) * 3.999);
  vec3 fg = uArt[(a + 1 + start) % 5];
  for (int k = 0; k < 4; k++) {
    fg = uArt[(a + 1 + (start + k) % 4) % 5];
    if (abs(luma(fg) - luma(bg)) > 0.15) break;
  }
  vec2 p = uv - 0.5;
  float m = 0.0;
  if (family == 0) {
    vec2 s = p - vec2(0.0, -0.05 + 0.1 * hashF(seed, 4));
    float disc = 1.0 - aastep(0.27, length(s));
    m = disc * (s.y > 0.0 ? 1.0 : aastep(0.42, fract(-s.y * 14.0)));
  } else if (family == 1) {
    float n = 4.0 + floor(hashF(seed, 5) * 6.0);
    float t = hashF(seed, 6) < 0.5 ? uv.y : (uv.x + uv.y) * 0.7071;
    m = aastep(0.5, fract(t * n));
  } else if (family == 2) {
    vec2 g = uv * 9.0;
    vec2 c = fract(g) - 0.5;
    vec2 cell = (floor(g) + 0.5) / 9.0;
    float r = 0.05 + 0.4 * clamp(1.0 - length(cell - vec2(hashF(seed, 7), hashF(seed, 8))), 0.0, 1.0);
    m = 1.0 - aastep(r, length(c));
  } else if (family == 3) {
    int shape = int(hashF(seed, 9) * 2.999);
    if (shape == 0) m = 1.0 - aastep(0.0, max(abs(p.x) + p.y * 0.6 - 0.25, -p.y - 0.25));
    else if (shape == 1) m = (1.0 - aastep(0.34, length(p + vec2(0.0, 0.2)))) * aastep(-0.2, p.y);
    else m = 1.0 - aastep(0.0, max(abs(p.x), abs(p.y)) - 0.22);
  } else {
    float ang = hashF(seed, 10) * PI;
    m = aastep(0.0, dot(p, vec2(cos(ang), sin(ang))));
  }
  vec3 c = mix(bg, fg, m);
  // A thin paper border.
  float edge = 1.0 - aastep(0.012, min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y)));
  return mix(c, vColor, edge);
}

// A VU meter's face (uv 0..1, VU_ASPECT wide for 1 high): an arc scale with
// ticks and a heavier red zone, and the needle at a seeded level, in the
// print color over the lit face, brightest low in the middle (its lamp).
// The needle sits at level 0..6 of the scale, seeded a little either way.
vec3 vuFace(vec2 uv, int level, int seed) {
  vec2 p = vec2((uv.x - 0.5) * VU_ASPECT, uv.y + 0.32);
  float r = length(p);
  float ang = atan(p.x, p.y);
  float span = 0.78;
  float inArc = 1.0 - aastep(span, abs(ang));
  float m = (1.0 - aastep(0.011, abs(r - 0.92))) * inArc;
  float t = ang / (span / 5.0);
  float tick = (1.0 - aastep(0.09, abs(fract(t + 0.5) - 0.5))) * aastep(0.92, r) * (1.0 - aastep(1.01, r)) * inArc;
  float red = aastep(span * 0.45, ang) * (1.0 - aastep(span, ang)) * aastep(0.93, r) * (1.0 - aastep(0.98, r));
  m = max(m, max(tick, red));
  float a = mix(-span, span, clamp((float(level) + 0.8 * (hashF(seed, 30) - 0.5)) / 6.0, 0.03, 0.97));
  vec2 dir = vec2(sin(a), cos(a));
  float across = abs(p.x * dir.y - p.y * dir.x);
  float along = dot(p, dir);
  float needle = (1.0 - aastep(0.009, across)) * aastep(0.36, along) * (1.0 - aastep(1.04, along));
  m = max(m, needle);
  vec3 face = vColor * (0.82 + 0.28 * (1.0 - smoothstep(0.0, 0.9, length(vec2((uv.x - 0.5) * VU_ASPECT, uv.y - 0.15)))));
  return mix(face, vColor2, m);
}

void main() {
  vec3 n = normalize(vNormal);
  int surf = vInfo.x >> 3;
  int variant = vInfo.x & 7;
  int mat = vInfo.y;
  int seed = vInfo.z;
  vec3 V = uOrtho > 0.5 ? -uViewDir : normalize(uEye - vWorld);
  vec3 base = vColor;
  if (surf == WOOD) base = wood(base, vUv, vGrain);
  else if (surf == LABEL) base = mix(vColor, vColor2, labelPrint(vUv / 0.05, variant, seed));
  else if (surf == SLEEVE) base = sleeveArt(vUv, variant, seed);
  else if (surf == VINYL) base = vColor * 0.55;
  else if (surf == VU) base = vuFace(vUv, variant, seed);
  float ao = mix(1.0, vAo, uAoStrength);
  vec3 c;
  if (mat == 3) {
    c = base;
  } else if (mat == 2) {
    c = base * ao;
  } else {
    float ndl = max(dot(n, uKeyDir), 0.0);
    float sh = ndl > 0.0 ? shadowAt(vWorld, n, ndl) : 0.0;
    float vis = ndl * mix(1.0 - uShadowDark, 1.0, sh);
    vec3 key = asLight(uKey) * uKeyStrength;
    vec3 direct = key * vis;
    // The soft terms: the window's fill, hemisphere ambient and the lamp.
    vec3 soft = asLight(mix(uKey, uEnv[2], 0.5)) * uFill * windowLight(vWorld, n);
    // Hemisphere ambient: each role as a light (its hue at full strength), the ground's bounce at 0.6 of the sky's.
    soft += mix(asLight(uGround) * 0.6, asLight(uSky), 0.5 + 0.5 * n.y) * uAmbient;
    if (uLampStrength > 0.0) {
      vec3 d = uLampPos - vWorld;
      float dist = length(d);
      float win = clamp(1.0 - pow(dist / uLampReach, 4.0), 0.0, 1.0);
      // A cone's soft edge: full inside, fading over the outer third of its half-angle's cosine range.
      float spot = uLampCone < -0.5 ? 1.0 : smoothstep(uLampCone, mix(uLampCone, 1.0, 0.3), dot(-d / max(dist, 1e-4), uLampDir));
      soft += uLampColor * uLampStrength * max(dot(n, d / max(dist, 1e-4)), 0.0) * win * win * spot * 0.1 / (dist * dist + 0.01);
    }
    // Clamp the sum, then the poster steps. The steps come from the light
    // alone: the occlusion darkens the soft terms after, so contact shading
    // stays a smooth gradient (banding the per-vertex AO would stair-step
    // along the mesh's triangles).
    vec3 sum = direct + soft;
    vec3 fit = min(sum, vec3(1.5)) / max(sum, vec3(1e-4));
    direct *= fit;
    soft *= fit;
    vec3 light = direct + soft;
    float L = max(light.r, max(light.g, light.b));
    float steps = mat == 1 ? 3.0 : uBands;
    float Lb = L;
    if (steps >= 3.0) Lb = band(L, steps);
    light = (direct + soft * ao) * (Lb / max(L, 1e-4));
    c = base * light;
    // Gloss, metal and vinyl: reflections and highlights over the shaded color.
    vec3 H = normalize(uKeyDir + V);
    vec3 R = reflect(-V, n);
    float fres = 0.04 + 0.96 * pow(1.0 - max(dot(n, V), 0.0), 5.0);
    if (surf == METAL) {
      c = base * light * 0.35 + env(R) * mix(vec3(0.75), base, 0.35) + key * pow(max(dot(n, H), 0.0), 70.0) * vis;
    } else if (surf == GLOSS) {
      c += env(R) * fres * 0.5 + key * pow(max(dot(n, H), 0.0), 60.0) * vis * 0.3;
    } else if (surf == VINYL) {
      float r = length(vUv);
      float fw = max(fwidth(r), 1e-6);
      // Track gaps: smooth rings at seeded radii across the grooved band.
      float gap = 0.0;
      for (int g = 0; g < 6; g++) {
        if (g >= variant) break;
        float at = mix(0.064, 0.142, (float(g) + 0.5 + 0.6 * (hashF(seed, 20 + g) - 0.5)) / float(variant));
        gap = max(gap, 1.0 - smoothstep(0.0008, 0.0008 + 1.5 * fw, abs(r - at)));
      }
      float smooth_ = max(gap, max(aastep(0.146, r), 1.0 - aastep(0.06, r)));
      // Fine grooves, fading out as they crowd under a pixel (no moire at any size).
      float grooves = (0.5 + 0.5 * sin(r * 12566.0)) * (1.0 - smoothstep(0.15, 0.4, fw / 0.0005));
      vec3 t = normalize(vec3(-vUv.y, 0.0, vUv.x) + 1e-6);
      float th = dot(t, H);
      float aniso = pow(sqrt(max(1.0 - th * th, 0.0)), 36.0);
      float iso = pow(max(dot(n, H), 0.0), 300.0);
      float sheen = mix(aniso * (0.82 + 0.18 * grooves), iso * 1.6, smooth_);
      c = c * (1.0 - 0.25 * smooth_) + env(R) * fres * mix(0.35, 0.6, smooth_) + key * sheen * vis * 2.0;
    }
    // Split-tone: shadows lean toward shade, lights toward tint (at the shaded color's own lightness).
    float t = clamp(Lb / 1.1, 0.0, 1.0);
    c = mix(c, uShade, uWarmth * (1.0 - t) * 0.35);
    c = mix(c, asLight(uTint) * luma(c) / max(luma(asLight(uTint)), 1e-3), uWarmth * t * 0.3);
  }
  c += (hash01(ivec2(gl_FragCoord.xy) + ivec2(7919, 104729)) - 0.5) / 255.0;
  float a = uOpacity;
  outColor = vec4(clamp(c, 0.0, 1.0) * a, a);
}
`
