// The style chain's runner: a planned chain (plan.ts) drawn on the one
// shared three.js renderer the GL layers use (gl/draw.ts), so a scene never
// holds a second WebGL context.
//
// The raster's exact bytes (getImageData) go up as a DataTexture, every pass
// is a RawShaderMaterial (GLSL ES 3.00) full-screen triangle into an RGBA8
// render target, and the result comes back with readPixels into the same
// ImageData, which goes back on the canvas. Texture rows run top-down
// everywhere (the upload, every target and the readback agree), so nothing
// flips. A target goes back to the pool once its last reader has drawn: a
// point-wise chain holds the input texture and one target; a two-pass
// convolution stage holds two.
//
// The input texture and the targets are kept between runs (at the sizes
// the last run used; any other size is freed): allocating them per run left
// each run's memory to the GPU process's deferred frees, and ten 4K runs in
// a row grew the browser by 450 MB where one grew it by 200 MB. A new pass's
// 4 x 4 warm-up uses targets of its own and leaves the kept ones alone.
//
// A pass whose GLSL fails to compile or link draws nothing and throws
// nothing in WebGL, so after a pass's first draw the runner checks that its
// program linked, and throws a sentence naming the pass's stages (the
// material dropped, so a retry compiles it again) rather than read back
// zeros or a pooled target's old pixels.
//
// Deterministic as the GL layers are: no clock, no random input, no
// blending, no color management (NoColorSpace textures, raw shaders), the
// same bytes on every run in one browser build. Browser only: the page
// imports it lazily (three.js loads with it), and scripts/bake.cjs bundles
// it into the bake's page.

import {
  BufferAttribute,
  BufferGeometry,
  DataTexture,
  GLSL3,
  LinearFilter,
  Mesh,
  NoBlending,
  NoColorSpace,
  OrthographicCamera,
  RawShaderMaterial,
  RGBAFormat,
  Scene,
  UnsignedByteType,
  WebGLRenderTarget,
  type IUniform,
  type Texture,
  type WebGLRenderer,
} from "three"
import { getRenderer, programError } from "../gl/draw.ts"
import { FULLSCREEN_VERTEX } from "../gl/programs.ts"
import { declaredUniforms } from "./glsl.ts"
import { planChain, type Plan } from "./plan.ts"
import type { StyleJob } from "./types.ts"

/** Compiled passes kept between runs, by fragment source (each a few kB of GLSL). */
const MATERIALS_MAX = 24

let owner: WebGLRenderer | null = null
const materials = new Map<string, RawShaderMaterial>()
/** Materials whose program has linked (checked after their first draw). */
let linked = new WeakSet<RawShaderMaterial>()
let triangle: BufferGeometry | null = null
const camera = new OrthographicCamera(-1, 1, 1, -1, 0, 1)
/** Free render targets, by size ("w x h"). */
const pool = new Map<string, WebGLRenderTarget[]>()
/** The input texture, reused while the size holds. */
let input: DataTexture | null = null
/** What the input texture holds between runs (so it keeps no caller's pixels alive). */
const NO_PIXELS = new Uint8Array(4)
/** Kept targets and input textures made so far (scripts/style-check.cjs checks the warm-up makes none). */
let targetsMade = 0
let inputsMade = 0

function dropTargets() {
  for (const list of pool.values()) for (const t of list) t.dispose()
  pool.clear()
  input?.dispose()
  input = null
}

/** The renderer, with this module's caches dropped if it changed (a lost context made a new one). */
function renderer(): WebGLRenderer {
  const r = getRenderer()
  if (r !== owner) {
    for (const m of materials.values()) m.dispose()
    materials.clear()
    linked = new WeakSet()
    triangle?.dispose()
    triangle = null
    dropTargets()
    owner = r
  }
  return r
}

function material(fragment: string): RawShaderMaterial {
  const have = materials.get(fragment)
  if (have) {
    // Most recently used last.
    materials.delete(fragment)
    materials.set(fragment, have)
    return have
  }
  const uniforms: Record<string, IUniform> = {}
  for (const name of declaredUniforms(fragment)) uniforms[name] = { value: null }
  const m = new RawShaderMaterial({ glslVersion: GLSL3, vertexShader: FULLSCREEN_VERTEX, fragmentShader: fragment, uniforms, depthTest: false, depthWrite: false, transparent: false, blending: NoBlending })
  while (materials.size >= MATERIALS_MAX) {
    const [k, old] = materials.entries().next().value as [string, RawShaderMaterial]
    old.dispose()
    materials.delete(k)
  }
  materials.set(fragment, m)
  return m
}

/** What the runner keeps between runs: compiled passes, and how many kept targets and input textures it has made. */
export function chainCache(): { passes: number; targetsMade: number; inputsMade: number } {
  return { passes: materials.size, targetsMade, inputsMade }
}

const makeTarget = (w: number, h: number) =>
  new WebGLRenderTarget(w, h, {
    type: UnsignedByteType,
    format: RGBAFormat,
    colorSpace: NoColorSpace,
    depthBuffer: false,
    stencilBuffer: false,
    generateMipmaps: false,
    // Bilinear for tapUv (a pass at another scale); tap() reads exact texels whatever the filter.
    minFilter: LinearFilter,
    magFilter: LinearFilter,
  })

const sized = (n: number, scale: number) => Math.max(1, Math.ceil(n * scale))

function makeInput(pixels: Uint8Array, w: number, h: number): DataTexture {
  const t = new DataTexture(pixels, w, h, RGBAFormat, UnsignedByteType)
  t.colorSpace = NoColorSpace
  t.minFilter = LinearFilter
  t.magFilter = LinearFilter
  t.generateMipmaps = false
  t.flipY = false
  t.premultiplyAlpha = false
  t.unpackAlignment = 4
  t.needsUpdate = true
  return t
}

/** The input texture for these pixels: the kept one when the size matches (re-uploaded), else a new one. */
function inputFor(pixels: Uint8Array, w: number, h: number): DataTexture {
  if (input && input.image.width === w && input.image.height === h) {
    input.image.data = pixels
    input.needsUpdate = true
    return input
  }
  input?.dispose()
  input = makeInput(pixels, w, h)
  inputsMade++
  return input
}

/** The sentence for a pass that did not compile, naming its stages. */
function compileFailure(job: StyleJob, slots: readonly { stage: number }[], why: string): Error {
  const names = slots.map(({ stage }) => `style[${stage}] \`${job.stages[stage]?.type ?? "?"}\``).join(", ")
  return new Error(`the style pass for ${names} did not compile: ${why}`)
}

/**
 * Run a planned chain over `pixels` (RGBA, w x h, rows top-down), in place.
 * Throws a sentence when it cannot (no WebGL2, a size over the GPU's limit,
 * a lost context, a stage whose uniforms do not match its GLSL, a pass that
 * does not compile). `warm` (a new pass's 4 x 4 compile run) uses its own
 * input and targets, freed after, and leaves the kept ones as they were.
 */
function runPlan(r: WebGLRenderer, plan: Plan, job: StyleJob, pixels: Uint8Array, w: number, h: number, warm = false) {
  const max = r.capabilities.maxTextureSize
  if (w > max || h > max) throw new Error(`${w}x${h} is larger than this WebGL's ${max} px limit`)
  if (plan.gbuffer) throw new Error("a style stage reads the G-buffer, which this build does not draw")
  if (!triangle) {
    triangle = new BufferGeometry()
    triangle.setAttribute("position", new BufferAttribute(new Float32Array([-1, -1, 0, 3, -1, 0, -1, 3, 0]), 3))
  }
  // Each buffer's last reader, so its target is freed right after.
  const lastUse = new Map<number, number>()
  plan.passes.forEach((p, i) => {
    for (const [, b] of p.inputs) lastUse.set(b, i)
  })
  const source = warm ? makeInput(pixels, w, h) : inputFor(pixels, w, h)
  const buffers = new Map<number, WebGLRenderTarget>()
  const tex = (b: number): Texture => {
    if (b === 0) return source
    const t = buffers.get(b)
    if (!t) throw new Error(`style pass reads buffer ${b}, which is gone`)
    return t.texture
  }
  // The sizes this run draws at: the pool keeps those, and frees the rest after.
  const sizes = new Set<string>()
  const take = (tw: number, th: number) => {
    if (warm) return makeTarget(tw, th)
    const k = `${tw}x${th}`
    sizes.add(k)
    const kept = pool.get(k)?.pop()
    if (kept) return kept
    targetsMade++
    return makeTarget(tw, th)
  }
  const give = (t: WebGLRenderTarget) => {
    if (warm) return t.dispose()
    const k = `${t.width}x${t.height}`
    const list = pool.get(k)
    if (list) list.push(t)
    else pool.set(k, [t])
  }
  const mesh = new Mesh(triangle)
  mesh.frustumCulled = false
  const scene = new Scene()
  scene.add(mesh)
  // Every stage uniform some pass declared: one no pass declares is a stage's typo.
  const used = new Set<string>()
  const autoClear = r.autoClear
  const before = r.getRenderTarget()
  let ok = false
  try {
    // Every pass writes every pixel with blending off: nothing to clear.
    r.autoClear = false
    plan.passes.forEach((pass, i) => {
      const m = material(pass.fragment)
      const u = m.uniforms
      // Every declared uniform is set on every run: a cached material must
      // never draw with a value left over from another scene.
      const given = new Set<string>()
      const set = (name: string, value: unknown) => {
        const slot = u[name]
        if (!slot) throw new Error(`style uniform ${name} is not declared in its pass's GLSL`)
        slot.value = value
        given.add(name)
      }
      const tw = sized(w, pass.scale)
      const th = sized(h, pass.scale)
      set("uK", (w / job.W) as number)
      set("uRes", [tw, th])
      set("uScale", pass.scale)
      set("uBar", job.bar)
      for (const [name, b] of pass.inputs) set(name, tex(b))
      for (const { prefix, stage } of pass.slots) {
        const s = job.stages[stage]
        if (!s) throw new Error(`style pass names stage ${stage}, which the job lacks`)
        set(`${prefix}mix`, s.mix)
        set(`${prefix}quiet`, s.quiet)
        set(`${prefix}region`, s.region ? [s.region[0], s.region[1], s.region[2], 1] : [0, 0, 0, 0])
        set(`${prefix}seed`, s.seed >>> 0)
        // A stage's pass declares the uniforms it uses; another pass of it may use others.
        for (const [k, v] of Object.entries(s.uniforms)) {
          if (!(`${prefix}${k}` in u)) continue
          set(`${prefix}${k}`, v)
          used.add(`${stage}:${k}`)
        }
      }
      const missing = Object.keys(u).filter((k) => !given.has(k))
      if (missing.length) throw new Error(`style uniform ${missing.join(", ")} is declared but not given a value`)
      const out = take(tw, th)
      buffers.set(pass.out, out)
      mesh.material = m
      r.setRenderTarget(out)
      r.render(scene, camera)
      if (!linked.has(m)) {
        const why = programError(r, m)
        if (why) {
          materials.delete(pass.fragment)
          m.dispose()
          throw compileFailure(job, pass.slots, why)
        }
        linked.add(m)
      }
      // Give back what no later pass reads.
      for (const [b, last] of lastUse) {
        if (last !== i || b === plan.out) continue
        const t = buffers.get(b)
        if (t) give(t)
        buffers.delete(b)
      }
    })
    job.stages.forEach((s, i) => {
      for (const k of Object.keys(s.uniforms)) if (!used.has(`${i}:${k}`)) throw new Error(`style[${i}] ${s.type}: uniform ${k} is not declared in its GLSL`)
    })
    const result = buffers.get(plan.out)
    if (!result) throw new Error("the style chain drew nothing")
    r.readRenderTargetPixels(result, 0, 0, w, h, pixels)
    if (r.getContext().isContextLost()) throw new Error("the WebGL context was lost while styling")
    ok = true
  } finally {
    r.setRenderTarget(before)
    r.autoClear = autoClear
    if (warm) {
      // Its own targets and input only: the kept ones stay as they were.
      for (const t of buffers.values()) t.dispose()
      source.dispose()
    } else if (ok) {
      source.image.data = NO_PIXELS
      for (const t of buffers.values()) give(t)
      for (const [k, list] of pool)
        if (!sizes.has(k)) {
          for (const t of list) t.dispose()
          pool.delete(k)
        }
    } else {
      // After a failure nothing is kept: the next run starts clean.
      source.image.data = NO_PIXELS
      for (const t of buffers.values()) t.dispose()
      dropTargets()
    }
    buffers.clear()
  }
}

/**
 * Run a job's chain over RGBA pixels (w x h, rows top-down) in place, timed.
 * A pass's first use in a page session compiles it on a 4 x 4 run first
 * (`compileMs`, outside `ms`), as a GL layer's first draw does.
 */
export function runChain(pixels: Uint8Array, w: number, h: number, job: StyleJob): { ms: number; compileMs: number } {
  if (!(Number.isInteger(w) && Number.isInteger(h) && w > 0 && h > 0)) throw new Error(`the style chain cannot run at ${w}x${h}`)
  if (pixels.length !== w * h * 4) throw new Error(`the style chain got ${pixels.length} bytes for ${w}x${h}`)
  const r = renderer()
  const plan = planChain(job.stages, w / job.W)
  let compileMs = 0
  if (plan.passes.some((p) => !materials.has(p.fragment))) {
    const t = performance.now()
    for (const p of plan.passes) material(p.fragment)
    runPlan(r, plan, job, new Uint8Array(4 * 4 * 4), 4, 4, true)
    compileMs = performance.now() - t
  }
  const t0 = performance.now()
  runPlan(r, plan, job, pixels, w, h)
  return { ms: performance.now() - t0, compileMs }
}

/**
 * Run a job's chain over a 2D canvas in place (the raster, before its
 * grain): the canvas's pixels out, through the chain, and back. The timing
 * covers the read and the write.
 */
export function styleCanvas(canvas: HTMLCanvasElement, job: StyleJob): { ms: number; compileMs: number } {
  const w = canvas.width
  const h = canvas.height
  if (w !== job.w || h !== job.h) throw new Error(`the style chain is for ${job.w}x${job.h}, the canvas is ${w}x${h}`)
  const ctx = canvas.getContext("2d")
  if (!ctx) throw new Error("no 2d context to style")
  const t = performance.now()
  const im = ctx.getImageData(0, 0, w, h)
  const read = performance.now() - t
  const { ms, compileMs } = runChain(new Uint8Array(im.data.buffer, im.data.byteOffset, im.data.byteLength), w, h, job)
  const t1 = performance.now()
  ctx.putImageData(im, 0, 0)
  return { ms: read + ms + (performance.now() - t1), compileMs }
}
