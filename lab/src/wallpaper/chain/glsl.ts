// The GLSL every style pass shares: the prelude (precision, the pass's
// uniforms, the seeded hash, texture taps) and the two weights the runner
// applies for every stage (its region, and the bar band's quiet).
//
// Determinism, as the shader layer's: no time, no random input, an integer
// PCG hash (the same one as gl/programs.ts) seeded per stage, constant loop
// bounds, highp. Pure: the strings are data.

/** How far below the bar band its quiet fades out, in design px. */
export const QUIET_FEATHER = 24

/**
 * Prepended to every pass. What a stage's GLSL may use from it:
 *
 * - `uK` (output px per design px), `uRes` (this pass's size in px),
 *   `uScale` (this pass's scale: 1, 0.5 or 0.25);
 * - `tap(s, ip)`: one texel, exact, clamped to the edge;
 *   `tapUv(s, uv)`: bilinear, clamped (for a pass at another scale);
 * - `sHash(ip, seed)` (uint) and `sHash01(ip, seed)` (0..1): the PCG hash,
 *   seeded (pass the stage's `$seed`);
 * - `luma(c)`: Rec. 709 luma of an sRGB color.
 */
export const CHAIN_PRELUDE = `
precision highp float;
precision highp int;
precision highp sampler2D;
uniform float uK;
uniform vec2 uRes;
uniform float uScale;
uniform float uBar;
out vec4 outColor;

uint sPcg(uint v) {
  uint s = v * 747796405u + 2891336453u;
  uint w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
  return (w >> 22u) ^ w;
}
uint sHash(ivec2 i, uint seed) { return sPcg((uint(i.x) * 1597334677u) ^ (uint(i.y) * 3812015801u) ^ seed); }
float sHash01(ivec2 i, uint seed) { return float(sHash(i, seed)) / 4294967295.0; }
vec4 tap(sampler2D s, ivec2 ip) { return texelFetch(s, clamp(ip, ivec2(0), textureSize(s, 0) - 1), 0); }
vec4 tapUv(sampler2D s, vec2 uv) { return texture(s, uv); }
float luma(vec3 c) { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }

// A stage's region: (top, bottom, feather, on) in design px; 1 inside, 0 outside.
float sRegionW(vec2 p, vec4 r) {
  if (r.w < 0.5) return 1.0;
  float top = r.z > 0.0 ? smoothstep(r.x, r.x + r.z, p.y) : step(r.x, p.y);
  float bottom = r.z > 0.0 ? 1.0 - smoothstep(r.y - r.z, r.y, p.y) : step(p.y, r.y);
  return top * bottom;
}
// The quiet weight: 1 - quiet inside the bar band, 1 below it (a ${QUIET_FEATHER} px fade).
float sQuietW(vec2 p, float quiet) {
  if (uBar <= 0.0) return 1.0;
  return 1.0 - quiet * (1.0 - smoothstep(uBar, uBar + ${QUIET_FEATHER}.0, p.y));
}
`

/**
 * Added to a pass that reads the G-buffer (a stage that declares
 * `gbuffer`, or one scoped to layers). The G-buffer is the scene's
 * structure map at the output's full resolution (gbuffer.ts), sampled
 * exactly (nearest); what a stage's GLSL may use from it:
 *
 * - `gTexel(ip)`: the raw texel at a full-resolution pixel, clamped to the edge;
 * - `gId(ip)`: the layer's ID (its index in the spec + 1; 0 where no solid
 *   layer is), decoded by rounding R;
 * - `gDepth(ip)`: pseudo-depth, 0 far .. 1 near (G);
 * - `gSub(ip)`: the sub-index inside the layer (a ridge band, a tree), B;
 * - `gCover(ip)`: coverage, 0 or 1 (A);
 * - `gKey(ip)`: ID and sub-index in one int (ID * 256 + sub);
 * - `gEdge(ip, r)`: 1 where any of the 8 pixels `r` px away holds another
 *   layer or sub-index, else 0; `gLayerEdge(ip, r)`: another layer only;
 * - `gAt(uv)`: the full-resolution pixel under a pass's `uv` (a pass at
 *   half or quarter scale reads the G-buffer through it).
 */
export const GBUFFER_PRELUDE = `
uniform highp sampler2D uG;
vec4 gTexel(ivec2 ip) { return texelFetch(uG, clamp(ip, ivec2(0), textureSize(uG, 0) - 1), 0); }
int gId(ivec2 ip) { return int(gTexel(ip).r * 255.0 + 0.5); }
float gDepth(ivec2 ip) { return gTexel(ip).g; }
int gSub(ivec2 ip) { return int(gTexel(ip).b * 255.0 + 0.5); }
float gCover(ivec2 ip) { return gTexel(ip).a; }
int gKey(ivec2 ip) { vec4 t = gTexel(ip); return int(t.r * 255.0 + 0.5) * 256 + int(t.b * 255.0 + 0.5); }
ivec2 gAt(vec2 uv) { return ivec2(uv * vec2(textureSize(uG, 0))); }
const ivec2 G_DIRS[8] = ivec2[8](ivec2(-1, 0), ivec2(1, 0), ivec2(0, -1), ivec2(0, 1), ivec2(-1, -1), ivec2(1, -1), ivec2(-1, 1), ivec2(1, 1));
float gEdge(ivec2 ip, int r) {
  int k = gKey(ip);
  for (int i = 0; i < 8; i++) if (gKey(ip + G_DIRS[i] * r) != k) return 1.0;
  return 0.0;
}
float gLayerEdge(ivec2 ip, int r) {
  int k = gId(ip);
  for (int i = 0; i < 8; i++) if (gId(ip + G_DIRS[i] * r) != k) return 1.0;
  return 0.0;
}
// A stage's layer scope: 1 where the pixel's ID is in the mask (bit id of 256), else 0.
float sScopeW(ivec2 ip, uint m[8]) {
  int id = gId(ip);
  return float((m[id >> 5] >> uint(id & 31)) & 1u);
}
`

/** The uniforms the runner declares for each stage in a pass (prefixed). */
export const slotUniforms = (prefix: string) => `uniform float ${prefix}mix;\nuniform float ${prefix}quiet;\nuniform vec4 ${prefix}region;\nuniform uint ${prefix}seed;\n`

/** A stage's GLSL with its `$` names given this pass's prefix. */
export const renamed = (glsl: string, prefix: string) => glsl.replace(/\$/g, prefix)

/** Every uniform a fragment source declares (arrays by their name). */
export function declaredUniforms(source: string): string[] {
  const out = new Set<string>()
  for (const m of source.matchAll(/\buniform\s+(?:(?:highp|mediump|lowp)\s+)?\w+\s+(\w+)/g)) out.add(m[1]!)
  return [...out]
}

const QUALIFIER = /^(?:uniform|const|in|out|inout|flat|smooth|invariant|highp|mediump|lowp)\s+/

/**
 * The names a GLSL source declares at its top level (uniforms, globals,
 * functions, structs, #defines), in order, repeats kept (an overload
 * repeats its name). The registry holds a stage to `$` names with it; a
 * merged pass's names must not repeat more than its stages' own do.
 */
export function globalNames(source: string): string[] {
  const names: string[] = []
  let s = source.replace(/\/\*[\s\S]*?\*\//g, " ").replace(/\/\/[^\n]*/g, "")
  s = s.replace(/^[ \t]*#[^\n]*/gm, (line) => {
    const m = /^\s*#\s*define\s+([$\w]+)/.exec(line)
    if (m) names.push(m[1]!)
    return ""
  })
  // The top level only: every body and parameter list collapsed, innermost first.
  for (let prev = ""; prev !== s; ) {
    prev = s
    s = s.replace(/\{[^{}]*\}/g, ";").replace(/\([^()]*\)/g, "()")
  }
  for (let st of s.split(";")) {
    st = st.trim()
    if (!st || /^precision\b/.test(st)) continue
    while (QUALIFIER.test(st)) st = st.replace(QUALIFIER, "")
    const struct = /^struct\s+([$\w]+)/.exec(st)
    if (struct) {
      names.push(struct[1]!)
      continue
    }
    const decl = /^[$\w]+(?:\s*\[[^\]]*\])?\s+([$\w]+)/.exec(st)
    if (!decl) continue
    names.push(decl[1]!)
    // A list (`float $a, $b = 1.0;`): each name after a comma.
    for (const m of st.slice(decl[0].length).matchAll(/,\s*([$\w]+)/g)) names.push(m[1]!)
  }
  return names
}
