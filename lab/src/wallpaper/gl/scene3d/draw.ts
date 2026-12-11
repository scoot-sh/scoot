// Draw a scene3d job with three.js: the merged geometry (build.ts) in one
// color pass, after one depth pass from the key light into a 2048 depth
// texture (compared in hardware: each PCF tap is a bilinear comparison).
// The camera and the light's camera are our own matrices (view.ts), passed
// as uniforms, so the drawn pixels and the projected anchors share one
// projection. The shadow camera is fitted to the props, the desk and where
// the window's light lands, never to the view frustum, so it is the same
// for every output size.
//
// Browser only: gl/draw.ts calls it, with the shared renderer.

import {
  BufferAttribute,
  BufferGeometry,
  DepthTexture,
  DoubleSide,
  GLSL3,
  LessEqualCompare,
  LinearFilter,
  Matrix4,
  Mesh,
  OrthographicCamera,
  RawShaderMaterial,
  Scene,
  UnsignedIntType,
  Vector3,
  WebGLRenderTarget,
  type IUniform,
  type WebGLRenderer,
} from "three"
import { buildScene } from "./build.ts"
import type { Scene3dJob } from "./job.ts"
import { add, cross, dot, norm, scale, sub, type Vec3 } from "./mesh.ts"
import { DEPTH_FRAGMENT, DEPTH_VERTEX, ID_FRAGMENT, ID_VERTEX, SCENE_FRAGMENT, SCENE_VERTEX } from "./shaders.ts"
import { keyDirection, nodeCorners, shadowOutside, solveView, type SceneModel } from "./view.ts"

export const SHADOW_SIZE = 2048

let colorMaterial: RawShaderMaterial | null = null
let depthMaterial: RawShaderMaterial | null = null
let shadowTarget: WebGLRenderTarget | null = null
let idMaterial: RawShaderMaterial | null = null

/** Free the pass's materials and shadow map (the renderer is going away). */
export function dropScene3d() {
  colorMaterial?.dispose()
  depthMaterial?.dispose()
  idMaterial?.dispose()
  shadowTarget?.depthTexture?.dispose()
  shadowTarget?.dispose()
  colorMaterial = null
  depthMaterial = null
  idMaterial = null
  shadowTarget = null
}

/** The pass's materials built so far (for the compile check after a warm-up draw). */
export function scene3dMaterials(): RawShaderMaterial[] {
  return [colorMaterial, depthMaterial, idMaterial].filter((m): m is RawShaderMaterial => m !== null)
}

const UNIFORMS = [
  "uSeed",
  "uView",
  "uProj",
  "uEye",
  "uViewDir",
  "uOrtho",
  "uKeyDir",
  "uKey",
  "uKeyStrength",
  "uSoftness",
  "uShadowDark",
  "uShadowMap",
  "uShadowMat",
  "uShadowTexel",
  "uShadowBias",
  "uShadowDepth",
  "uShadowOn",
  "uShadowOutside",
  "uFill",
  "uWin",
  "uHasWin",
  "uSky",
  "uGround",
  "uAmbient",
  "uLampPos",
  "uLampDir",
  "uLampCone",
  "uLampColor",
  "uLampStrength",
  "uLampReach",
  "uAoStrength",
  "uBands",
  "uWarmth",
  "uShade",
  "uTint",
  "uEnv",
  "uArt",
  "uOpacity",
]

function materials(): { color: RawShaderMaterial; depth: RawShaderMaterial; target: WebGLRenderTarget } {
  if (!colorMaterial) {
    const uniforms: Record<string, IUniform> = {}
    for (const k of UNIFORMS) uniforms[k] = { value: null }
    colorMaterial = new RawShaderMaterial({ glslVersion: GLSL3, vertexShader: SCENE_VERTEX, fragmentShader: SCENE_FRAGMENT, uniforms, side: DoubleSide, depthTest: true, depthWrite: true, transparent: false })
  }
  if (!depthMaterial) depthMaterial = new RawShaderMaterial({ glslVersion: GLSL3, vertexShader: DEPTH_VERTEX, fragmentShader: DEPTH_FRAGMENT, uniforms: { uLight: { value: new Matrix4() } }, side: DoubleSide, colorWrite: false })
  if (!shadowTarget) {
    const depth = new DepthTexture(SHADOW_SIZE, SHADOW_SIZE, UnsignedIntType)
    depth.compareFunction = LessEqualCompare
    depth.minFilter = LinearFilter
    depth.magFilter = LinearFilter
    shadowTarget = new WebGLRenderTarget(SHADOW_SIZE, SHADOW_SIZE, { depthTexture: depth, depthBuffer: true })
  }
  return { color: colorMaterial, depth: depthMaterial, target: shadowTarget }
}

const rgb = (hex: string): Vector3 => {
  const n = parseInt(hex.slice(1), 16)
  return new Vector3(((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255)
}
const mat4 = (m: Float64Array) => new Matrix4().fromArray(Array.from(m))
const vec3 = (v: Vec3) => new Vector3(v[0], v[1], v[2])

/** The window opening's corners in the world, in the order the fill's form factor reads them (null with none). */
export function windowCorners(m: SceneModel): Vec3[] | null {
  const w = m.set.window
  if (!w || !m.set.wall) return null
  const z = m.set.wall.z
  return [
    [w.x - w.w / 2, w.y - w.h / 2, z],
    [w.x + w.w / 2, w.y - w.h / 2, z],
    [w.x + w.w / 2, w.y + w.h / 2, z],
    [w.x - w.w / 2, w.y + w.h / 2, z],
  ]
}

/**
 * The key light's shadow camera, fitted (deterministically) around what
 * can catch its light: every node's bounds, where those bounds' shadows
 * land on the surface below them, and where the window's corners land
 * along the light (the patch it lights). Outside that, a point is lit
 * (no wall) or in the wall's shade (uShadowOutside). Null when there is
 * nothing to fit.
 */
export function shadowCamera(m: SceneModel, L: Vec3): { matrix: Float64Array; texel: number; bias: number; depth: number } | null {
  const pts: Vec3[] = []
  const plane = m.set.desk ? m.set.desk.y : 0
  const land = (p: Vec3, y: number): Vec3 => sub(p, scale(L, (p[1] - y) / L[1]))
  for (const n of m.nodes)
    for (const c of nodeCorners(n)) {
      pts.push(c)
      if (L[1] > 0.02) pts.push(land(c, n.at[1]))
    }
  const win = windowCorners(m)
  if (win && L[1] > 0.02) for (const c of win) pts.push(land(c, plane))
  if (!pts.length && m.set.desk) {
    const d = m.set.desk
    for (const sx of [-0.5, 0.5]) for (const sz of [-0.5, 0.5]) pts.push([d.x + sx * d.w, d.y, d.z + sz * d.d])
  }
  if (!pts.length) return null
  // Light space: looking along -L from far back.
  const dir = scale(L, -1)
  const up: Vec3 = Math.abs(dir[1]) > 0.999 ? [0, 0, -1] : [0, 1, 0]
  const r = norm(cross(dir, up))
  const u = cross(r, dir)
  let x0 = Infinity
  let x1 = -Infinity
  let y0 = Infinity
  let y1 = -Infinity
  let c: Vec3 = [0, 0, 0]
  for (const p of pts) c = add(c, scale(p, 1 / pts.length))
  const eye = add(c, scale(L, 15))
  let far = 0
  for (const p of pts) {
    const q = sub(p, eye)
    x0 = Math.min(x0, dot(r, q))
    x1 = Math.max(x1, dot(r, q))
    y0 = Math.min(y0, dot(u, q))
    y1 = Math.max(y1, dot(u, q))
    far = Math.max(far, dot(dir, q))
  }
  const pad = 0.03
  x0 -= pad
  x1 += pad
  y0 -= pad
  y1 += pad
  far += 1
  const near = 0.1
  // Ortho projection onto [0, 1] texture space and depth: bias * proj * view.
  const view = [r[0], u[0], -dir[0], 0, r[1], u[1], -dir[1], 0, r[2], u[2], -dir[2], 0, -dot(r, eye), -dot(u, eye), dot(dir, eye), 1]
  const sx = 1 / (x1 - x0)
  const sy = 1 / (y1 - y0)
  const sz = 1 / (far - near)
  // x' = (x - x0) sx, y' = (y - y0) sy, z' = (-z_view - near) sz, all in 0..1.
  const proj = [sx, 0, 0, 0, 0, sy, 0, 0, 0, 0, -sz, 0, -x0 * sx, -y0 * sy, -near * sz, 1]
  const out = new Float64Array(16)
  for (let col = 0; col < 4; col++)
    for (let row = 0; row < 4; row++) {
      let s = 0
      for (let k = 0; k < 4; k++) s += proj[k * 4 + row]! * view[col * 4 + k]!
      out[col * 4 + row] = s
    }
  // A fixed depth bias of 1.5 mm; the shader adds a normal offset of 1.5
  // texels and a slope term for the PCF kernel's reach (uShadowDepth: per meter).
  return { matrix: out, texel: Math.max(x1 - x0, y1 - y0) / SHADOW_SIZE, bias: 0.0015 * sz, depth: sz }
}

/** Texture space (0..1) to clip space (-1..1): what the depth pass renders with. */
function toClip(m: Float64Array): Float64Array {
  const out = new Float64Array(16)
  for (let col = 0; col < 4; col++) for (let row = 0; row < 3; row++) out[col * 4 + row] = 2 * m[col * 4 + row]! - m[col * 4 + 3]!
  for (let col = 0; col < 4; col++) out[col * 4 + 3] = m[col * 4 + 3]!
  return out
}

/** Draw a scene3d job onto the renderer's canvas (already sized and cleared). */
export function drawScene3d(r: WebGLRenderer, job: Scene3dJob) {
  const { color, depth, target } = materials()
  const m = job.model
  const buffers = buildScene(job)
  const geometry = new BufferGeometry()
  const dummy = new OrthographicCamera(-1, 1, 1, -1, 0, 1)
  try {
    geometry.setAttribute("position", new BufferAttribute(buffers.position, 3))
    geometry.setAttribute("normal", new BufferAttribute(buffers.normal, 3))
    geometry.setAttribute("aUv", new BufferAttribute(buffers.uv, 2))
    geometry.setAttribute("aColor", new BufferAttribute(buffers.color, 3))
    geometry.setAttribute("aColor2", new BufferAttribute(buffers.color2, 3))
    geometry.setAttribute("aInfo", new BufferAttribute(buffers.info, 4))
    geometry.setAttribute("aAo", new BufferAttribute(buffers.ao, 1))
    geometry.setIndex(new BufferAttribute(buffers.index, 1))
    const L = keyDirection(m)
    const shadow = shadowCamera(m, L)
    if (shadow) {
      depth.uniforms.uLight!.value = mat4(toClip(shadow.matrix))
      const scene = new Scene()
      const mesh = new Mesh(geometry, depth)
      mesh.frustumCulled = false
      scene.add(mesh)
      r.setRenderTarget(target)
      r.clear()
      r.render(scene, dummy)
      // Back on the default framebuffer (the finally does it too, if this throws).
      r.setRenderTarget(null)
    }
    const view = solveView(m, job.W / job.H, job.anchorX === null ? null : (job.anchorX / job.W) * 2 - 1)
    const l = job.light
    const win = windowCorners(m)
    const u = color.uniforms
    const set = (k: string, v: unknown) => (u[k]!.value = v)
    set("uSeed", job.seed >>> 0)
    set("uView", mat4(view.view))
    set("uProj", mat4(view.proj))
    set("uEye", vec3(view.eye))
    set("uViewDir", vec3(view.dir))
    set("uOrtho", view.ortho ? 1 : 0)
    set("uKeyDir", vec3(L))
    set("uKey", rgb(l.key))
    set("uKeyStrength", l.strength)
    set("uSoftness", l.softness)
    set("uShadowDark", l.shadow)
    set("uShadowMap", target.depthTexture)
    set("uShadowMat", mat4(shadow?.matrix ?? new Float64Array(16)))
    set("uShadowTexel", shadow?.texel ?? 0)
    set("uShadowBias", shadow?.bias ?? 0)
    set("uShadowDepth", shadow?.depth ?? 0)
    set("uShadowOn", shadow ? 1 : 0)
    // Outside the fitted map: in the wall's shade when the light comes from behind a wall, lit otherwise.
    set("uShadowOutside", shadowOutside(m, L))
    set("uFill", win ? l.fill : 0)
    set("uWin", (win ?? [[0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0]]).map(vec3))
    set("uHasWin", win ? 1 : 0)
    set("uSky", rgb(l.sky))
    set("uGround", rgb(l.ground))
    set("uAmbient", l.ambient)
    set("uLampPos", vec3(l.lamp?.at ?? [0, 0, 0]))
    set("uLampDir", vec3(l.lamp?.dir ?? [0, -1, 0]))
    set("uLampCone", l.lamp?.cone ?? -1)
    set("uLampColor", rgb(l.lamp?.color ?? "#000000"))
    set("uLampStrength", l.lamp?.strength ?? 0)
    set("uLampReach", l.lamp?.reach ?? 1)
    set("uAoStrength", l.ao)
    set("uBands", l.bands)
    set("uWarmth", l.warmth)
    set("uShade", rgb(l.shade))
    set("uTint", rgb(l.tint))
    set("uEnv", l.env.map(rgb))
    set("uArt", job.colors.art.map(rgb))
    set("uOpacity", job.opacity)
    const scene = new Scene()
    const mesh = new Mesh(geometry, color)
    mesh.frustumCulled = false
    scene.add(mesh)
    r.render(scene, dummy)
  } finally {
    r.setRenderTarget(null)
    geometry.dispose()
  }
}

/**
 * The nearest and farthest view depth (the distance along the view axis)
 * of any vertex: what the ID draw maps from g1 to g0. Never under 0 or
 * empty: with no geometry it spans [0, 1], and at one depth (a wall facing
 * the camera) one unit from it, so the whole room takes g1 (the near end,
 * as a flat layer does).
 */
export function viewDepthSpan(position: Float32Array, view: Float64Array): [number, number] {
  let near = Infinity
  let far = -Infinity
  for (let i = 0; i < position.length; i += 3) {
    const z = -(view[2]! * position[i]! + view[6]! * position[i + 1]! + view[10]! * position[i + 2]! + view[14]!)
    if (z < near) near = z
    if (z > far) far = z
  }
  if (!(far >= near)) return [0, 1]
  near = Math.max(0, near)
  return far > near ? [near, far] : [near, near + 1]
}

/**
 * Draw a scene3d ID job (chain/idmap.ts) into the bound render target: the
 * same geometry and camera as its color draw (built without the AO bake),
 * one flat shader, no shadow pass. The window's glass is a hole in the
 * wall, so it draws nothing there.
 */
export function drawScene3dId(r: WebGLRenderer, job: Scene3dJob) {
  const id = job.id
  if (!id) throw new Error("drawScene3dId needs an ID job")
  if (!idMaterial) {
    const uniforms: Record<string, IUniform> = {}
    for (const k of ["uView", "uProj", "uR", "uG0", "uG1", "uNear", "uFar"]) uniforms[k] = { value: null }
    idMaterial = new RawShaderMaterial({ glslVersion: GLSL3, vertexShader: ID_VERTEX, fragmentShader: ID_FRAGMENT, uniforms, side: DoubleSide, depthTest: true, depthWrite: true, transparent: false })
  }
  const m = job.model
  const buffers = buildScene(job, false)
  const geometry = new BufferGeometry()
  const dummy = new OrthographicCamera(-1, 1, 1, -1, 0, 1)
  try {
    geometry.setAttribute("position", new BufferAttribute(buffers.position, 3))
    geometry.setIndex(new BufferAttribute(buffers.index, 1))
    const view = solveView(m, job.W / job.H, job.anchorX === null ? null : (job.anchorX / job.W) * 2 - 1)
    const [near, far] = viewDepthSpan(buffers.position, view.view)
    const u = idMaterial.uniforms
    u.uView!.value = mat4(view.view)
    u.uProj!.value = mat4(view.proj)
    u.uR!.value = id.r
    u.uG0!.value = id.g0
    u.uG1!.value = id.g1
    u.uNear!.value = near
    u.uFar!.value = far
    const scene = new Scene()
    const mesh = new Mesh(geometry, idMaterial)
    mesh.frustumCulled = false
    scene.add(mesh)
    r.render(scene, dummy)
  } finally {
    geometry.dispose()
  }
}

/**
 * Seal the cracks a mesh's T-junctions leave in a scene3d ID raster (RGBA,
 * top row first), in place. The color draw's multisampling covers those
 * pixels, so without this they keep the IDs under the room. A crack is one
 * pixel thin: an uncovered pixel is filled when both its neighbors along
 * one axis are covered (left and right, or up and down) and every uncovered
 * pixel among its 8 neighbors lies on the other axis, along the crack (a
 * vertical crack's pixels above and below it). It takes the nearer of the
 * two covered neighbors (the higher G; ties: left, then up). Coverage is
 * read from a snapshot taken before any fill, so the result does not
 * depend on the scan order. A hole two pixels wide stays open, whichever
 * way it runs (the window's glass, a diagonal sliver). Returns how many
 * pixels it filled.
 */
export function sealCracks(px: Uint8Array, w: number, h: number): number {
  const cov = new Uint8Array(w * h)
  for (let q = 0; q < w * h; q++) cov[q] = px[q * 4 + 3] !== 0 ? 1 : 0
  const open = (x: number, y: number) => x >= 0 && y >= 0 && x < w && y < h && cov[y * w + x] === 0
  /** Whether every uncovered 8-neighbor of (x, y) lies on its row (dy 0) or its column (dx 0). */
  const alongOnly = (x: number, y: number, row: boolean) => {
    for (let dy = -1; dy <= 1; dy++)
      for (let dx = -1; dx <= 1; dx++) {
        if ((!dx && !dy) || !open(x + dx, y + dy)) continue
        if (row ? dy !== 0 : dx !== 0) return false
      }
    return true
  }
  let n = 0
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++) {
      const q = y * w + x
      if (cov[q]) continue
      let a = -1
      let b = -1
      // Covered left and right: a vertical crack, open only up and down.
      if (x > 0 && x < w - 1 && cov[q - 1] && cov[q + 1] && alongOnly(x, y, false)) {
        a = q - 1
        b = q + 1
      } else if (y > 0 && y < h - 1 && cov[q - w] && cov[q + w] && alongOnly(x, y, true)) {
        a = q - w
        b = q + w
      } else continue
      const best = (px[b * 4 + 1]! > px[a * 4 + 1]! ? b : a) * 4
      const i = q * 4
      px[i] = px[best]!
      px[i + 1] = px[best + 1]!
      px[i + 2] = px[best + 2]!
      px[i + 3] = px[best + 3]!
      n++
    }
  return n
}
