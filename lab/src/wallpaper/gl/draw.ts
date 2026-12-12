// The WebGL renderer behind the shader, terrain3d and scene3d layers: three.js with
// raw GLSL ES 3.00 materials (three manages the context, programs, buffers
// and the camera; every pixel's math is ours, in programs.ts and below).
// One renderer and one canvas serve every job, so a scene never holds more
// than one WebGL context. Browser only: the lab imports this lazily
// (bitmaps.ts), and scripts/wallpapers.cjs bundles it into its page.
//
// Deterministic: no clock, no Math.random; the drawing buffer is preserved
// for the readback; MSAA is fixed at the context's default; colors go in as
// the hex the scene resolved (sRGB, no color management), so a job draws the
// same pixels every time in one browser build.

import {
  BufferAttribute,
  BufferGeometry,
  GLSL3,
  Matrix2,
  Mesh,
  NearestFilter,
  NoColorSpace,
  OrthographicCamera,
  PerspectiveCamera,
  RawShaderMaterial,
  RGBAFormat,
  Scene,
  UnsignedByteType,
  Vector2,
  Vector3,
  Vector4,
  WebGLRenderer,
  WebGLRenderTarget,
  type IUniform,
  type ShaderMaterial,
} from "three"
import { clip } from "../../clip.ts"
import { AURORA, CAUSTICS, CLOUDS, FULLSCREEN_VERTEX, MIST, NEBULA, PRELUDE, PROGRAM_DEFS, programSource, type ProgramDef } from "./programs.ts"
import { pitchFor, terrainMesh } from "./terrain.ts"
import { HEIGHT_FOG_GLSL } from "./fog.ts"
import { discRect, type GlJob, type Scene3dJob, type ShaderJob, type TerrainJob } from "./jobs.ts"
import { dropScene3d, drawScene3d, drawScene3dId, scene3dMaterials, sealCracks } from "./scene3d/draw.ts"

/** The encoding of a job's bitmap: lossy WebP at this quality, alpha kept (lossless). */
export const BITMAP_QUALITY = 0.95

let renderer: WebGLRenderer | null = null
let lost = false
// By fragment source: a program's blend variants (and a test fixture's) are separate programs.
const shaderMaterials = new Map<string, RawShaderMaterial>()
// By variant: facets, whether it is a golden or blue hour's lit shader, and the shape's coloring.
const terrainMaterials = new Map<string, RawShaderMaterial>()
let idMaterial: RawShaderMaterial | null = null
let triangle: BufferGeometry | null = null
// Programs drawn once already (their pipeline is compiled), by kind and variant.
const warmed = new Set<string>()
/**
 * The G-buffer ID draws' render targets, by size ("w x h"), most recently
 * used last: a job and its warm-up's tiny one are reused draw after draw
 * instead of made and freed each time. At most ID_TARGETS_MAX are kept.
 */
const idTargets = new Map<string, WebGLRenderTarget>()
const ID_TARGETS_MAX = 2
/** ID targets made so far (gl-determinism.cjs checks a repeat draw makes none). */
let idTargetsMade = 0

function dropIdTargets() {
  for (const t of idTargets.values()) t.dispose()
  idTargets.clear()
}

/** A pooled ID render target of w x h: no multisampling, nearest-sampled, with a depth buffer. */
function idTarget(w: number, h: number): WebGLRenderTarget {
  const key = `${w}x${h}`
  const have = idTargets.get(key)
  if (have) {
    idTargets.delete(key)
    idTargets.set(key, have)
    return have
  }
  while (idTargets.size >= ID_TARGETS_MAX) {
    const [k, old] = idTargets.entries().next().value as [string, WebGLRenderTarget]
    old.dispose()
    idTargets.delete(k)
  }
  const t = new WebGLRenderTarget(w, h, { type: UnsignedByteType, format: RGBAFormat, colorSpace: NoColorSpace, depthBuffer: true, stencilBuffer: false, samples: 0, generateMipmaps: false, minFilter: NearestFilter, magFilter: NearestFilter })
  idTargetsMade++
  idTargets.set(key, t)
  return t
}

/** What the GL layers' renderer keeps between draws: its pooled ID targets, and how many it has made. */
export function glCache(): { idTargets: number; idTargetsMade: number } {
  return { idTargets: idTargets.size, idTargetsMade }
}

function dropRenderer() {
  for (const m of shaderMaterials.values()) m.dispose()
  for (const m of terrainMaterials.values()) m.dispose()
  shaderMaterials.clear()
  terrainMaterials.clear()
  idMaterial?.dispose()
  idMaterial = null
  warmed.clear()
  dropIdTargets()
  dropScene3d()
  triangle?.dispose()
  triangle = null
  try {
    renderer?.dispose()
  } catch {
    /* already gone */
  }
  renderer = null
}

/** The shared renderer (the GL layers' and the style chain's, chain/run.ts), made on first use; throws a sentence when the browser has no WebGL2. */
export function getRenderer(): WebGLRenderer {
  if (renderer && !lost) return renderer
  dropRenderer()
  lost = false
  const canvas = document.createElement("canvas")
  canvas.width = 1
  canvas.height = 1
  const probe = canvas.getContext("webgl2", { alpha: true, antialias: true, premultipliedAlpha: true, preserveDrawingBuffer: true, powerPreference: "low-power" })
  if (!probe) throw new Error("this browser has no WebGL2 (shader, terrain3d and scene3d layers and style chains need it)")
  canvas.addEventListener("webglcontextlost", (e) => {
    e.preventDefault()
    lost = true
  })
  try {
    renderer = new WebGLRenderer({ canvas, context: probe, alpha: true, antialias: true, premultipliedAlpha: true, preserveDrawingBuffer: true })
  } catch (e) {
    throw new Error(`WebGL2 failed to start: ${(e as Error)?.message ?? String(e)}`)
  }
  renderer.setPixelRatio(1)
  renderer.autoClear = true
  renderer.setClearColor(0x000000, 0)
  // Our shaders write sRGB values directly: no tone mapping or color conversion.
  renderer.toneMapping = 0
  return renderer
}

/** Whether this browser can draw GL layers (makes the shared context once). */
export function glAvailable(): boolean {
  try {
    getRenderer()
    return true
  } catch {
    return false
  }
}

/** What three keeps for a material once drawn: its program, and the compiler's logs when checkShaderErrors is on (the default). */
interface DrawnProgram {
  program?: WebGLProgram
  diagnostics?: { programLog?: string; vertexShader?: { log?: string }; fragmentShader?: { log?: string } }
}

/**
 * Why a material's program failed to compile or link (the log's first error
 * line), or null when it linked. Call it after the material's first draw:
 * three compiles a program there, and a program that fails draws nothing
 * without throwing. Throws when the context was lost.
 */
export function programError(r: WebGLRenderer, m: RawShaderMaterial): string | null {
  const gl = r.getContext()
  if (gl.isContextLost()) throw new Error("the WebGL context was lost while compiling")
  const drawn = (r.properties.get(m) as { currentProgram?: DrawnProgram } | undefined)?.currentProgram
  if (!drawn?.program) return "it was not compiled"
  if (gl.getProgramParameter(drawn.program, gl.LINK_STATUS) === true) return null
  const d = drawn.diagnostics
  const log = [d?.fragmentShader?.log, d?.vertexShader?.log, d?.programLog].find((l) => !!l) ?? ""
  const lines = log.split("\n").map((l) => l.trim())
  const line = lines.find((l) => /error/i.test(l)) ?? lines.find((l) => l) ?? "no log"
  return clip(line, 160)
}

const rgb = (hex: string): [number, number, number] => {
  const n = parseInt(hex.slice(1), 16)
  return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255]
}
const vec = (hex: string) => new Vector3(...rgb(hex))
/** A hex color in linear light (the sRGB transfer function undone), for the lit hours' shader. */
const srgbToLinear = (c: number) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4)
const linear = (hex: string) => new Vector3(...rgb(hex).map(srgbToLinear))
/**
 * A light's color as a hue at unit luminance (linear Rec. 709 Y): the role
 * picks the light's color and the layer's strengths its brightness, so a
 * dark palette's sky lights the land as much as a light one's. A near-black
 * role (Y under 0.02) stays dim instead of blowing up.
 */
const lightHue = (hex: string) => {
  const v = linear(hex)
  return v.multiplyScalar(1 / Math.max(0.2126 * v.x + 0.7152 * v.y + 0.0722 * v.z, 0.02))
}

/** A material for a fragment source; `disc` adds the grooves program's disc uniforms. */
function shaderMaterial(source: string, disc: boolean): RawShaderMaterial {
  let m = shaderMaterials.get(source)
  if (!m) {
    const uniforms: Record<string, IUniform> = {}
    for (const k of ["uSeed", "uRes", "uK", "uKy", "uW", "uH", "uColors", "uCount", "uScale", "uWarp", "uOctaves", "uRot", "uContrast", "uLines", "uLineWidth", "uTop", "uBottom", "uFeather", "uLeft", "uRight", "uSun", "uHorizon", "uDensity", "uDropSize", "uStreaks", "uOpacity", "uSwell", "uGlint", "uShininess", "uHaze", "uCoverage", "uSoftness", "uLining", "uThickness", "uFloor", "uRise", "uFog", "uWisp", "uCurtains", "uHem", "uFold", "uAuroraHeight", "uRays", "uNebula", "uReach", "uDust", "uStars", "uStarSize", "uBright", "uMoonAt", "uMoon", "uPhase", "uMaria", "uCells", "uNets", "uDispersion"]) uniforms[k] = { value: 0 }
    if (disc) for (const k of ["uDisc", "uLabel", "uLabelR", "uGrooves", "uTracks", "uSheen", "uSheenDir"]) uniforms[k] = { value: 0 }
    m = new RawShaderMaterial({ glslVersion: GLSL3, vertexShader: FULLSCREEN_VERTEX, fragmentShader: source, uniforms, depthTest: false, depthWrite: false, transparent: false })
    shaderMaterials.set(source, m)
  }
  return m
}

/** The fragment source a shader job draws with: its program's, or a test fixture's. */
function shaderSource(job: ShaderJob, fixture?: ProgramDef): string {
  const def = fixture ?? (Object.prototype.hasOwnProperty.call(PROGRAM_DEFS, job.program) ? PROGRAM_DEFS[job.program] : undefined)
  if (!def) throw new Error(`no shader program named ${String(job.program).slice(0, 40)}`)
  return programSource(def, job.blend)
}

function drawShader(r: WebGLRenderer, job: ShaderJob, source: string) {
  // grooves draws only its disc's box (scissored), and nothing without a disc on the output.
  const rect = job.program === "grooves" ? discRect(job) : null
  if (job.program === "grooves" && !rect) return
  const m = shaderMaterial(source, job.program === "grooves")
  const colors = new Float32Array(15)
  job.colors.slice(0, 5).forEach((c, i) => colors.set(rgb(c), i * 3))
  const u = m.uniforms
  const set = (k: string, v: unknown) => (u[k]!.value = v)
  set("uSeed", job.seed >>> 0)
  set("uRes", [job.w, job.h])
  set("uK", job.w / job.W)
  set("uKy", job.h / job.H)
  set("uW", job.W)
  set("uH", job.H)
  set("uColors", colors)
  set("uCount", Math.min(5, job.colors.length))
  set("uScale", job.scale)
  set("uWarp", job.warp)
  set("uOctaves", job.octaves)
  // The angle's turn and the stretch, folded into one matrix here rather than per pixel.
  const a = (job.angle * Math.PI) / 180
  const s = Math.sqrt(job.stretch)
  set("uRot", new Matrix2().set(Math.cos(a) / s, -Math.sin(a) / s, Math.sin(a) * s, Math.cos(a) * s))
  set("uContrast", job.contrast)
  set("uLines", job.lines)
  set("uLineWidth", job.lineWidth)
  set("uTop", job.top)
  set("uBottom", job.bottom)
  set("uFeather", job.feather)
  set("uLeft", job.left ?? 0)
  set("uRight", job.right ?? job.W)
  set("uHorizon", job.horizon)
  set("uDensity", job.density ?? 0)
  set("uDropSize", job.size ?? 1)
  set("uStreaks", job.streaks ?? 0)
  set("uOpacity", job.opacity)
  if (job.disc) {
    const d = job.disc
    const a = (d.sheenAngle * Math.PI) / 180
    set("uDisc", new Vector4(d.x, d.y, d.r, 1 - d.tilt))
    set("uLabel", vec(d.label))
    set("uLabelR", d.labelR)
    set("uGrooves", d.grooves)
    set("uTracks", d.tracks)
    set("uSheen", d.sheen)
    // Counterclockwise on screen, in the shader's y-down design space.
    set("uSheenDir", new Vector2(Math.cos(a), -Math.sin(a)))
  }
  set("uSun", [job.sun[0], job.sun[1]])
  set("uSwell", job.swell ?? 1)
  set("uGlint", job.glint ?? 0)
  set("uShininess", job.shininess ?? 400)
  set("uHaze", job.haze ?? 0)
  set("uCoverage", job.coverage ?? CLOUDS.coverage)
  set("uSoftness", job.softness ?? CLOUDS.softness)
  set("uLining", job.lining ?? CLOUDS.lining)
  set("uThickness", job.thickness ?? CLOUDS.thickness)
  set("uFloor", job.floor ?? job.horizon)
  set("uRise", job.rise ?? MIST.rise)
  set("uFog", job.fog ?? MIST.fog)
  set("uWisp", job.wisp ?? MIST.wisp)
  set("uCurtains", job.curtains ?? AURORA.curtains)
  set("uHem", job.hem ?? job.H)
  set("uFold", job.fold ?? AURORA.fold)
  set("uAuroraHeight", job.height ?? AURORA.height)
  set("uRays", job.rays ?? AURORA.rays)
  // Every nebula job carries its own; another program's draw reads none of these.
  set("uNebula", job.center ?? [0, 0])
  set("uReach", job.reach ?? NEBULA.reach)
  set("uDust", job.dust ?? NEBULA.dust)
  set("uStars", job.stars ?? NEBULA.stars)
  set("uStarSize", job.starSize ?? NEBULA.starSize)
  set("uBright", job.bright ?? NEBULA.bright)
  set("uMoonAt", job.moonAt ?? [0, 0])
  set("uMoon", job.moon ?? NEBULA.moon)
  set("uPhase", job.phase ?? NEBULA.phase)
  set("uMaria", job.maria ?? NEBULA.maria)
  // Every caustics job carries its own; another program's draw reads none of these.
  set("uCells", job.cells ?? CAUSTICS.cells)
  set("uNets", job.nets ?? CAUSTICS.nets)
  set("uDispersion", job.dispersion ?? CAUSTICS.dispersion)
  if (!triangle) {
    triangle = new BufferGeometry()
    triangle.setAttribute("position", new BufferAttribute(new Float32Array([-1, -1, 0, 3, -1, 0, -1, 3, 0]), 3))
  }
  const mesh = new Mesh(triangle, m)
  mesh.frustumCulled = false
  const scene = new Scene()
  scene.add(mesh)
  if (rect) {
    // GL's scissor counts y up from the bottom.
    r.setScissor(rect.x, job.h - rect.y - rect.h, rect.w, rect.h)
    r.setScissorTest(true)
  }
  try {
    r.render(scene, new OrthographicCamera(-1, 1, 1, -1, 0, 1))
  } finally {
    if (rect) r.setScissorTest(false)
  }
}

const TERRAIN_VERTEX = `
in vec3 position;
in vec3 normal;
uniform mat4 modelViewMatrix;
uniform mat4 projectionMatrix;
out vec3 vWorld;
out vec3 vNormal;
out float vDist;
void main() {
  vWorld = position;
  vNormal = normal;
  vec4 mv = modelViewMatrix * vec4(position, 1.0);
  vDist = -mv.z;
  gl_Position = projectionMatrix * mv;
}
`

const LINES_GLSL = `// Anti-aliased lines of \`width\` px where \`x\` crosses a whole number, fading
// out where they would crowd closer than a few px (no moire far away).
float lines(vec2 x, float width) {
  vec2 fw = max(fwidth(x), vec2(1e-5));
  vec2 d = abs(fract(x - 0.5) - 0.5) / fw;
  vec2 l = (1.0 - smoothstep(width * 0.5 - 0.5, width * 0.5 + 0.5, d)) * (1.0 - smoothstep(0.12, 0.4, fw));
  return max(l.x, l.y);
}
`

/**
 * A shape's own coloring, a define on top of the land's ramp (none for
 * mountains and dunes, whose shaders are the original source): STRATA for
 * mesas with strata (bands of color up the cliffs), DRIFT for a snowfield.
 */
type ShapeVariant = "" | "STRATA" | "DRIFT"
const shapeVariant = (job: TerrainJob): ShapeVariant =>
  job.shape?.kind === "mesas" && job.shape.strata > 0 ? "STRATA" : job.shape?.kind === "snowfield" ? "DRIFT" : ""

// After the ramp and the mountains' snow line: n, ht, slope and base are set.
const SHAPE_GLSL = `#ifdef STRATA
  // Mesas: bands by height, each its own tone between low and high, the
  // palest turning toward line; one pixel of blend where bands meet, so
  // they never alias. Full on the cliffs, a hint on the benches and caps.
  float sb = ht * uStrata;
  float i0 = floor(sb);
  float tone = mix(hash01(ivec2(int(i0), 4111)), hash01(ivec2(int(i0) + 1, 4111)), smoothstep(1.0 - max(fwidth(sb), 1e-4), 1.0, sb - i0));
  vec3 band = mix(mix(uLow, uHigh, tone), uLine, 0.7 * smoothstep(0.72, 0.9, tone));
  base = mix(base, band, 0.8 * mix(0.3, 1.0, smoothstep(0.12, 0.4, slope)));
#endif
#ifdef DRIFT
  // Snowfield: snow on every gentle slope, the hollows partway toward low, steep scarps toward high.
  base = mix(mix(uSnow, uLow, 0.6 * (1.0 - smoothstep(0.0, 0.5, ht))), uHigh, smoothstep(0.35, 0.6, slope));
#endif
`
const defines = (facets: boolean, shape: ShapeVariant) => `${facets ? "#define FACETS\n" : ""}${shape ? `#define ${shape}\n` : ""}`
/** The shape's lines: none for mountains and dunes, so their shaders are the original source. */
const shapeGlsl = (shape: ShapeVariant) => (shape ? SHAPE_GLSL : "")

const TERRAIN_FRAGMENT = (facets: boolean, shape: ShapeVariant) => `${defines(facets, shape)}${PRELUDE}
uniform vec3 uLow;
uniform vec3 uHigh;
uniform vec3 uSnow;
uniform float uHasSnow;
uniform vec3 uLine;
uniform vec3 uLit;
uniform vec3 uFog;
uniform float uFogD;
uniform float uTop;
uniform float uDepth;
uniform float uGrid;
uniform float uLineWidth;
uniform float uOpacity;
uniform vec3 uLightDir;
uniform int uStyle;
${shape === "STRATA" ? "uniform float uStrata;\n" : ""}in vec3 vWorld;
in vec3 vNormal;
in float vDist;
out vec4 outColor;

${LINES_GLSL}
void main() {
#ifdef FACETS
  vec3 n = normalize(cross(dFdx(vWorld), dFdy(vWorld)));
  if (n.y < 0.0) n = -n;
#else
  vec3 n = normalize(vNormal);
#endif
  float ht = clamp(vWorld.y / max(uTop, 1e-3), 0.0, 1.0);
  vec3 base = mix(uLow, uHigh, smoothstep(0.0, 1.0, ht));
  float slope = 1.0 - n.y;
  if (uHasSnow > 0.5) base = mix(base, uSnow, smoothstep(0.5, 0.72, ht) * (1.0 - smoothstep(0.3, 0.55, slope)));
${shapeGlsl(shape)}  float diff = max(dot(n, uLightDir), 0.0);
  vec3 c = base * mix(vec3(0.42), vec3(0.3) + 0.9 * uLit, diff);
  if (uStyle == 1) {
    // Wireframe: a world-aligned grid, lit like a neon trace over a dim fill.
    // Offset half a cell: no line runs straight up the middle of the screen.
    float l = lines(vWorld.xz / uGrid + 0.5, uLineWidth);
    c = mix(base * mix(0.72, 1.0, diff), uLine, l);
  } else if (uStyle == 2) {
    // Contour: a line every \`grid\` units of height.
    float l = lines(vec2(vWorld.y / uGrid, 0.5), uLineWidth);
    c = mix(c, uLine, l * 0.9);
  }
  float f = 1.0 - exp(-pow(vDist / uDepth * uFogD * 2.6, 2.0));
  c = mix(c, uFog, f);
  float a = uOpacity * (1.0 - smoothstep(0.88 * uDepth, uDepth, vDist));
  c += (hash01(ivec2(gl_FragCoord.xy) + ivec2(7919, 104729)) - 0.5) / 255.0;
  outColor = vec4(clamp(c, 0.0, 1.0) * a, a);
}
`

// The golden and blue hours: the same land and styles, lit by three lights
// in linear light with one gamma at the end. Every color uniform but the
// day-only uLit arrives linear. vShadow is the baked share of the key light
// (terrain.ts: horizonShadow).
const TERRAIN_VERTEX_LIT = `
in vec3 position;
in vec3 normal;
in float shadow;
uniform mat4 modelViewMatrix;
uniform mat4 projectionMatrix;
out vec3 vWorld;
out vec3 vNormal;
out float vDist;
out float vShadow;
void main() {
  vWorld = position;
  vNormal = normal;
  vShadow = shadow;
  vec4 mv = modelViewMatrix * vec4(position, 1.0);
  vDist = -mv.z;
  gl_Position = projectionMatrix * mv;
}
`

const TERRAIN_FRAGMENT_LIT = (facets: boolean, shape: ShapeVariant) => `${defines(facets, shape)}${PRELUDE}
uniform vec3 uLow;
uniform vec3 uHigh;
uniform vec3 uSnow;
uniform float uHasSnow;
uniform vec3 uLine;
uniform vec3 uFog;
uniform float uFogD;
uniform float uTop;
uniform float uDepth;
uniform float uGrid;
uniform float uLineWidth;
uniform float uOpacity;
uniform vec3 uLightDir;
uniform int uStyle;
uniform vec3 uKey;
uniform vec3 uFill;
uniform vec3 uBounce;
uniform vec3 uBounceDir;
uniform vec3 uSunGlow;
uniform float uKeyStrength;
uniform float uPenumbra;
uniform float uShadows;
uniform float uKeyLine;
uniform float uFogHeight;
uniform float uFogSun;
uniform vec3 uCam;
${shape === "STRATA" ? "uniform float uStrata;\n" : ""}in vec3 vWorld;
in vec3 vNormal;
in float vDist;
in float vShadow;
out vec4 outColor;

${LINES_GLSL}
// The sky's share on a face (from above) and the bounce's (from the side away from the sun).
const float FILL = 0.3;
const float BOUNCE = 0.15;
// Height fog starts this far out, as a share of the land's depth.
const float FOG_START = 0.12;

${HEIGHT_FOG_GLSL}
vec3 toSrgb(vec3 c) {
  c = clamp(c, 0.0, 1.0);
  // pow's base floored above 0: pow(0, y) is left to the implementation, and mix would carry a NaN.
  return mix(c * 12.92, 1.055 * pow(max(c, vec3(1e-7)), vec3(1.0 / 2.4)) - 0.055, step(vec3(0.0031308), c));
}

void main() {
#ifdef FACETS
  vec3 n = normalize(cross(dFdx(vWorld), dFdy(vWorld)));
  if (n.y < 0.0) n = -n;
#else
  vec3 n = normalize(vNormal);
#endif
  float ht = clamp(vWorld.y / max(uTop, 1e-3), 0.0, 1.0);
  vec3 base = mix(uLow, uHigh, smoothstep(0.0, 1.0, ht));
  float slope = 1.0 - n.y;
  if (uHasSnow > 0.5) base = mix(base, uSnow, smoothstep(0.5, 0.72, ht) * (1.0 - smoothstep(0.3, 0.55, slope)));
${shapeGlsl(shape)}  // Key: the baked cast shadow, and below keyLine the sun has set. Each
  // channel falls off at its own rate, so a shadow's edge runs warm.
  float sh = mix(1.0, clamp(vShadow, 0.0, 1.0), uShadows);
  if (uKeyLine > 0.0) sh *= smoothstep(uKeyLine, min(uKeyLine + 0.1, 1.0), ht);
  vec3 tint = pow(vec3(max(sh, 1e-7)), vec3(1.0, 1.0 + 0.4 * uPenumbra, 1.0 + uPenumbra));
  float diff = max(dot(n, uLightDir), 0.0);
  vec3 light = uKey * (uKeyStrength * diff) * tint;
  light += uFill * (FILL * (0.55 + 0.45 * n.y));
  light += uBounce * (BOUNCE * clamp(dot(n, uBounceDir), 0.0, 1.0));
  vec3 c = base * light;
  if (uStyle == 1) {
    float l = lines(vWorld.xz / uGrid + 0.5, uLineWidth);
    c = mix(c, uLine, l);
  } else if (uStyle == 2) {
    float l = lines(vec2(vWorld.y / uGrid, 0.5), uLineWidth);
    c = mix(c, uLine, l * 0.9);
  }
  // Fog: by distance toward the horizon (day's), plus fog whose density
  // falls with height (e^(-b y), fog.ts), integrated along the ray from
  // FOG_START of the land's depth out to the point: it pools in the
  // valleys and thins on the peaks, and the land nearest the camera, which
  // stands in it, stays clear.
  vec3 ray = vWorld - uCam;
  float t = max(length(ray), 1e-4);
  vec3 rd = ray / t;
  float near = vDist / uDepth * uFogD * 2.6;
  float depth = near * near;
  float b = 4.0 / max(uTop, 1e-3);
  float t0 = min(FOG_START * uDepth, t);
  depth += uFogHeight * 3.0 / uDepth * heightFog(uCam.y, rd.y, t0, t, vWorld.y, b);
  float f = 1.0 - exp(-depth);
  // Toward the sun the fog scatters its light: it turns to sunGlow there.
  float sun = pow(max(dot(rd, uLightDir), 1e-7), 8.0);
  c = mix(c, mix(uFog, uSunGlow, uFogSun * sun), f);
  c = toSrgb(c);
  float a = uOpacity * (1.0 - smoothstep(0.88 * uDepth, uDepth, vDist));
  c += (hash01(ivec2(gl_FragCoord.xy) + ivec2(7919, 104729)) - 0.5) / 255.0;
  outColor = vec4(clamp(c, 0.0, 1.0) * a, a);
}
`

const TERRAIN_UNIFORMS = ["uSeed", "uLow", "uHigh", "uSnow", "uHasSnow", "uLine", "uLit", "uFog", "uFogD", "uTop", "uDepth", "uGrid", "uLineWidth", "uOpacity", "uLightDir", "uStyle"]
const TERRAIN_LIT_UNIFORMS = [...TERRAIN_UNIFORMS.filter((k) => k !== "uLit"), "uKey", "uFill", "uBounce", "uBounceDir", "uSunGlow", "uKeyStrength", "uPenumbra", "uShadows", "uKeyLine", "uFogHeight", "uFogSun", "uCam"]

/** A terrain material's variant: facets, the lit hours' shader, and the shape's coloring. */
const terrainVariant = (job: TerrainJob) => `${job.facets}:${!!job.light}:${shapeVariant(job)}`

function terrainMaterial(facets: boolean, lit: boolean, shape: ShapeVariant): RawShaderMaterial {
  const variant = `${facets}:${lit}:${shape}`
  let m = terrainMaterials.get(variant)
  if (!m) {
    const uniforms: Record<string, IUniform> = {}
    for (const k of lit ? TERRAIN_LIT_UNIFORMS : TERRAIN_UNIFORMS) uniforms[k] = { value: 0 }
    if (shape === "STRATA") uniforms.uStrata = { value: 0 }
    m = lit
      ? new RawShaderMaterial({ glslVersion: GLSL3, vertexShader: TERRAIN_VERTEX_LIT, fragmentShader: TERRAIN_FRAGMENT_LIT(facets, shape), uniforms, depthTest: true, depthWrite: true })
      : new RawShaderMaterial({ glslVersion: GLSL3, vertexShader: TERRAIN_VERTEX, fragmentShader: TERRAIN_FRAGMENT(facets, shape), uniforms, depthTest: true, depthWrite: true })
    terrainMaterials.set(variant, m)
  }
  return m
}

// The G-buffer's terrain (chain/idmap.ts): the layer's ID, and its true
// view depth (linear: the distance along the view axis) mapped from g1 at
// the camera to g0 at the far end, inside the layer's depth step. Land
// counts where its color draw is over half opaque (its alpha fades out from
// 0.88 to 1 of the depth, so up to 0.94).
const TERRAIN_ID_FRAGMENT = `
precision highp float;
uniform float uR;
uniform float uG0;
uniform float uG1;
uniform float uDepth;
in float vDist;
out vec4 outColor;
void main() {
  if (vDist > 0.94 * uDepth) discard;
  float d = clamp(vDist / uDepth, 0.0, 1.0);
  outColor = vec4(uR / 255.0, floor(mix(uG1, uG0, d) + 0.5) / 255.0, 0.0, 1.0);
}
`

function terrainIdMaterial(): RawShaderMaterial {
  if (!idMaterial) {
    const uniforms: Record<string, IUniform> = {}
    for (const k of ["uR", "uG0", "uG1", "uDepth"]) uniforms[k] = { value: 0 }
    idMaterial = new RawShaderMaterial({ glslVersion: GLSL3, vertexShader: TERRAIN_VERTEX, fragmentShader: TERRAIN_ID_FRAGMENT, uniforms, depthTest: true, depthWrite: true })
  }
  return idMaterial
}

/** The meshes of the last terrains drawn (a scene holds at most 2 GL layers), by what shapes them. */
const MESHES_MAX = 2
const meshes = new Map<string, ReturnType<typeof terrainMesh>>()

/**
 * A job's mesh: the one kept from an earlier draw with the same shape (a
 * terrain's G-buffer ID job follows its color job and shares its land),
 * else built and kept (unless `keep` is false: a warm-up draw must not evict
 * a scene's mesh). Only the fields terrainMesh reads key it.
 */
function meshFor(job: TerrainJob, keep: boolean) {
  // A golden or blue hour's baked shadow (terrain.ts horizonShadow) also reads the sun's direction, and a
  // shape (dunes, mesas, snowfield) reshapes the land.
  const shadowed = !!job.light && job.light.shadows > 0
  const key = JSON.stringify([job.seed, job.w, job.h, job.W, job.fov, job.depth, job.amp, job.scale, job.octaves, job.ridged, job.plains, job.valley, job.valleyAt, job.detail, shadowed ? [job.azimuth, job.elevation] : null, job.shape ?? null])
  const have = meshes.get(key)
  if (have) {
    meshes.delete(key)
    meshes.set(key, have)
    return have
  }
  const mesh = terrainMesh(job)
  if (!keep) return mesh
  while (meshes.size >= MESHES_MAX) meshes.delete(meshes.keys().next().value as string)
  meshes.set(key, mesh)
  return mesh
}

/** Draw a terrain job: its land in color (the canvas), or, for an ID job, its IDs (into the bound render target). */
function drawTerrain(r: WebGLRenderer, job: TerrainJob, keep = true) {
  const mesh = meshFor(job, keep)
  const geometry = new BufferGeometry()
  try {
    geometry.setAttribute("position", new BufferAttribute(mesh.positions, 3))
    geometry.setIndex(new BufferAttribute(mesh.indices, 1))
    const scene = new Scene()
    if (job.id) {
      const m = terrainIdMaterial()
      m.uniforms.uR!.value = job.id.r
      m.uniforms.uG0!.value = job.id.g0
      m.uniforms.uG1!.value = job.id.g1
      m.uniforms.uDepth!.value = job.depth
      const object = new Mesh(geometry, m as ShaderMaterial)
      object.frustumCulled = false
      scene.add(object)
      r.render(scene, terrainCamera(job, mesh))
      return
    }
    geometry.computeVertexNormals()
    const light = job.light
    if (light) geometry.setAttribute("shadow", new BufferAttribute(mesh.shadow ?? new Float32Array(mesh.positions.length / 3).fill(1), 1))
    const shape = shapeVariant(job)
    const m = terrainMaterial(job.facets, !!light, shape)
    const u = m.uniforms
    const set = (k: string, v: unknown) => (u[k]!.value = v)
    const az = (job.azimuth * Math.PI) / 180
    const el = (job.elevation * Math.PI) / 180
    // Day's colors go in as sRGB, as they always have; a lit hour's in linear light.
    const color = light ? linear : vec
    set("uSeed", job.seed >>> 0)
    set("uLow", color(job.low))
    set("uHigh", color(job.high))
    set("uSnow", color(job.snow ?? job.high))
    set("uHasSnow", job.snow ? 1 : 0)
    set("uLine", color(job.line))
    if (!light) set("uLit", vec(job.lit))
    set("uFog", color(job.fogColor))
    set("uFogD", job.fog)
    set("uTop", Math.max(mesh.top, 1e-3))
    set("uDepth", job.depth)
    set("uGrid", job.grid)
    set("uLineWidth", job.lineWidth)
    set("uOpacity", job.opacity)
    set("uLightDir", new Vector3(Math.sin(az) * Math.cos(el), Math.sin(el), -Math.cos(az) * Math.cos(el)).normalize())
    set("uStyle", job.style === "wireframe" ? 1 : job.style === "contour" ? 2 : 0)
    if (shape === "STRATA" && job.shape?.kind === "mesas") set("uStrata", job.shape.strata)
    if (light) {
      set("uKey", lightHue(light.key))
      set("uFill", lightHue(light.fill))
      set("uBounce", lightHue(light.bounce))
      set("uSunGlow", linear(light.sunGlow))
      // Level, away from the sun; none when the sun is overhead.
      const away = new Vector3(-Math.sin(az), 0, Math.cos(az))
      set("uBounceDir", el < Math.PI / 2 - 1e-3 ? away : new Vector3(0, 0, 0))
      set("uKeyStrength", light.keyStrength)
      set("uPenumbra", light.penumbra)
      set("uShadows", light.shadows)
      set("uKeyLine", light.keyLine)
      set("uFogHeight", light.fogHeight)
      set("uFogSun", light.fogSun)
    }
    const camera = terrainCamera(job, mesh)
    if (light) set("uCam", camera.position.clone())
    const object = new Mesh(geometry, m)
    object.frustumCulled = false
    scene.add(object)
    r.render(scene, camera)
  } finally {
    geometry.dispose()
  }
}

/** The terrain's camera: low over the ground in front of it, pitched to put the horizon where the job says. */
function terrainCamera(job: TerrainJob, mesh: { positions: Float32Array }): PerspectiveCamera {
  const camera = new PerspectiveCamera(job.fov, job.w / job.h, 0.05, job.depth * 1.2)
  // Never inside a hill: stand the camera on the ground in front of it.
  let ground = 0
  const n = job.detail
  for (let row = 0; row <= Math.min(2, n); row++) ground = Math.max(ground, mesh.positions[(row * (n + 1) + (n >> 1)) * 3 + 1]!)
  camera.position.set(0, job.height + ground, 0)
  camera.rotation.set(pitchFor(job.horizon / job.H, job.fov), 0, 0, "YXZ")
  return camera
}

function drawAt(r: WebGLRenderer, job: GlJob, source: string, keep = true) {
  // Resizing reallocates the drawing buffer (and its multisampled copy): only when the size changes.
  const c = r.domElement
  if (c.width !== job.w || c.height !== job.h) r.setSize(job.w, job.h, false)
  r.clear()
  if (job.kind === "shader") drawShader(r, job, source)
  else if (job.kind === "terrain3d") drawTerrain(r, job, keep)
  else drawScene3d(r, job)
  const gl = r.getContext()
  // A one-pixel readback forces the draw, so the timing covers it.
  gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4))
  if (lost || gl.isContextLost()) throw new Error("the WebGL context was lost while drawing")
}

/** A tiny job that compiles the same programs as `job` (a scene3d one: a bare desk, which still runs the shadow pass). */
function warmup(job: GlJob): GlJob {
  if (job.kind === "shader") {
    // A grooves disc moved onto the tiny canvas, so the scissor never skips the draw that should compile it.
    const small: ShaderJob = { ...job, w: 4, h: 4 }
    if (job.disc) Object.assign(small, { top: 0, bottom: job.H, disc: { ...job.disc, x: job.W / 2, y: job.H / 2, r: job.W } })
    return small
  }
  if (job.kind === "terrain3d") return { ...job, w: 4, h: 4, detail: 2 }
  const desk = { x: 0, z: 0, w: 0.4, d: 0.3, y: 0.75, thick: 0.03, grain: 0, legs: false }
  return { ...job, w: 4, h: 4, anchorX: null, model: { ...job.model, nodes: [], subject: -1, set: { desk, wall: null, floor: false, window: null }, key: { from: "angle", azimuth: 0, elevation: 45 } }, colors: { ...job.colors, nodes: [] } }
}

/** A G-buffer ID job: a terrain3d's or a scene3d's, with its `id` set. */
export type IdJob = (TerrainJob | Scene3dJob) & { id: NonNullable<TerrainJob["id"]> }

/** Whether a job draws the G-buffer's ID bitmap (drawIdJobSync) rather than color. */
export const isIdJob = (job: GlJob): job is IdJob => job.kind !== "shader" && !!job.id

/** The tiny job an ID job's program compiles on: a terrain3d's at detail 2, a scene3d's a bare desk (warmup). */
function idWarmup(job: IdJob): IdJob {
  if (job.kind === "terrain3d") return { ...job, w: 4, h: 4, detail: 2 }
  return { ...(warmup(job) as Scene3dJob), id: job.id }
}

/**
 * Draw an ID job (a terrain3d's or a scene3d's G-buffer bitmap) into a
 * pooled render target (idTarget): no multisampling, so an edge pixel is one ID,
 * never a blend. Returns its pixels top row first (A 255 where land or a
 * room is, 0 elsewhere), timed like drawJobSync.
 */
export function drawIdJobSync(job: IdJob): { pixels: Uint8Array<ArrayBuffer>; ms: number; compileMs: number } {
  const r = getRenderer()
  const max = r.capabilities.maxTextureSize
  if (job.w > max || job.h > max) throw new Error(`${job.w}x${job.h} is larger than this WebGL's ${max} px limit`)
  const draw = (j: IdJob, keep: boolean) => {
    const target = idTarget(j.w, j.h)
    const before = r.getRenderTarget()
    try {
      r.setRenderTarget(target)
      r.clear()
      if (j.kind === "terrain3d") drawTerrain(r, j, keep)
      else drawScene3dId(r, j)
      const raw = new Uint8Array(j.w * j.h * 4)
      r.readRenderTargetPixels(target, 0, 0, j.w, j.h, raw)
      if (lost || r.getContext().isContextLost()) throw new Error("the WebGL context was lost while drawing")
      // GL rows run bottom-up: flip to the top-down order of every other bitmap.
      const rows = new Uint8Array(raw.length)
      const stride = j.w * 4
      for (let y = 0; y < j.h; y++) rows.set(raw.subarray((j.h - 1 - y) * stride, (j.h - y) * stride), y * stride)
      // The room's mesh has T-junctions: their one-pixel cracks are the room's, as its color draw shows them.
      if (j.kind === "scene3d") sealCracks(rows, j.w, j.h)
      return rows
    } finally {
      r.setRenderTarget(before)
    }
  }
  let compileMs = 0
  const variant = `${job.kind}:id`
  if (!warmed.has(variant)) {
    const t = performance.now()
    // Its own tiny mesh, not kept: caching it would evict a scene terrain's mesh (MESHES_MAX is 2).
    draw(idWarmup(job), false)
    // A program that failed to compile draws nothing and throws nothing: say so (the next draw retries).
    if (job.kind === "scene3d") {
      let why: string | null = null
      for (const m of scene3dMaterials()) why ??= programError(r, m)
      if (why) {
        dropScene3d()
        throw new Error(`the scene3d ID program did not compile: ${why}`)
      }
    }
    compileMs = performance.now() - t
    warmed.add(variant)
  }
  const t0 = performance.now()
  const pixels = draw(job, true)
  return { pixels, ms: performance.now() - t0, compileMs }
}

/** RGBA pixels (top row first) as a lossless PNG data URL: an ID bitmap must keep every value. */
export function encodePng(pixels: Uint8Array<ArrayBuffer>, w: number, h: number): Promise<string> {
  const c = document.createElement("canvas")
  c.width = w
  c.height = h
  const ctx = c.getContext("2d")
  if (!ctx) return Promise.reject(new Error("no 2d context for the ID bitmap"))
  ctx.putImageData(new ImageData(new Uint8ClampedArray(pixels.buffer, pixels.byteOffset, pixels.byteLength), w, h), 0, 0)
  return new Promise((resolve, reject) => {
    c.toBlob((blob) => {
      c.width = c.height = 0
      if (!blob) return reject(new Error("the ID bitmap could not be encoded"))
      const fr = new FileReader()
      fr.onload = () => (typeof fr.result === "string" ? resolve(fr.result) : reject(new Error("the ID bitmap could not be read")))
      fr.onerror = () => reject(new Error("the ID bitmap could not be read"))
      fr.readAsDataURL(blob)
    }, "image/png")
  })
}

/**
 * Draw a job on the shared canvas at its bitmap size, timed: the part that
 * blocks the page. A program's first use in a session compiles it on a tiny
 * draw first (`compileMs`), a fixed cost outside the scene's estimate.
 * Returns the canvas, valid until the next draw.
 */
export function drawJobSync(job: GlJob, fixture?: ProgramDef): { canvas: HTMLCanvasElement; ms: number; compileMs: number } {
  const r = getRenderer()
  const max = r.capabilities.maxTextureSize
  if (job.w > max || job.h > max) throw new Error(`${job.w}x${job.h} is larger than this WebGL's ${max} px limit`)
  if (isIdJob(job)) throw new Error("an ID job draws with drawIdJobSync")
  let compileMs = 0
  const source = job.kind === "shader" ? shaderSource(job, fixture) : ""
  const variant = job.kind === "shader" ? `shader:${source}` : job.kind === "terrain3d" ? `terrain:${terrainVariant(job)}` : "scene3d"
  if (!warmed.has(variant)) {
    const t = performance.now()
    drawAt(r, warmup(job), source, false)
    // A program that failed to compile draws nothing and throws nothing: drop it (the next draw retries) and say so.
    // Each cache's own key: shaderMaterials by source, terrainMaterials by terrainVariant, scene3d's pair as one.
    if (job.kind === "shader") {
      const m = shaderMaterials.get(source)
      const why = m ? programError(r, m) : null
      if (why) {
        m!.dispose()
        shaderMaterials.delete(source)
        throw new Error(`the ${job.program} shader program did not compile: ${why}`)
      }
    } else if (job.kind === "terrain3d") {
      const key = terrainVariant(job)
      const m = terrainMaterials.get(key)
      const why = m ? programError(r, m) : null
      if (why) {
        m!.dispose()
        terrainMaterials.delete(key)
        throw new Error(`the terrain3d program did not compile: ${why}`)
      }
    } else {
      let why: string | null = null
      for (const m of scene3dMaterials()) why ??= programError(r, m)
      if (why) {
        dropScene3d()
        throw new Error(`the scene3d program did not compile: ${why}`)
      }
    }
    compileMs = performance.now() - t
    warmed.add(variant)
  }
  const t0 = performance.now()
  drawAt(r, job, source)
  return { canvas: r.domElement, ms: performance.now() - t0, compileMs }
}

/** The canvas's pixels as a WebP data URL (encoded off the main thread). */
export function encodeCanvas(canvas: HTMLCanvasElement): Promise<string> {
  return new Promise((resolve, reject) => {
    canvas.toBlob(
      (blob) => {
        if (!blob) return reject(new Error("the GL bitmap could not be encoded"))
        const fr = new FileReader()
        fr.onload = () => (typeof fr.result === "string" ? resolve(fr.result) : reject(new Error("the GL bitmap could not be read")))
        fr.onerror = () => reject(new Error("the GL bitmap could not be read"))
        fr.readAsDataURL(blob)
      },
      "image/webp",
      BITMAP_QUALITY,
    )
  })
}

/** Draw a job and encode it: its data URL, and how long the draw (and a first compile) blocked the page. */
export async function drawJob(job: GlJob, fixture?: ProgramDef): Promise<{ url: string; ms: number; compileMs: number }> {
  if (isIdJob(job)) {
    const { pixels, ms, compileMs } = drawIdJobSync(job)
    return { url: await encodePng(pixels, job.w, job.h), ms, compileMs }
  }
  const { canvas, ms, compileMs } = drawJobSync(job, fixture)
  // toBlob snapshots the canvas when called, so the next job may draw at once.
  const url = await encodeCanvas(canvas)
  return { url, ms, compileMs }
}

/** Raw RGBA of a job (the determinism check), top row first. */
export function jobPixels(job: GlJob, fixture?: ProgramDef): Uint8Array {
  if (isIdJob(job)) return drawIdJobSync(job).pixels
  const { canvas } = drawJobSync(job, fixture)
  const gl = getRenderer().getContext()
  const px = new Uint8Array(canvas.width * canvas.height * 4)
  gl.readPixels(0, 0, canvas.width, canvas.height, gl.RGBA, gl.UNSIGNED_BYTE, px)
  return px
}
