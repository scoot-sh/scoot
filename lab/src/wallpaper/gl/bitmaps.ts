// The page's WebGL bitmaps: drawn on demand, one at a time (one shared
// renderer), and kept by job key so a scene renders again without drawing
// again. three.js loads with the first GL layer (a separate chunk), so a
// page that never draws one never downloads it.
//
// Nothing here throws. A browser without WebGL2 is found once and
// remembered: every later call answers at once with the same sentence.
//
// Draws run one at a time on a chain. A draw that never settles (a lost
// context whose toBlob never calls back) fails after GL_DRAW_TIMEOUT_MS and
// releases the chain, so it cannot block every later draw in the page; its
// late result, if any, is dropped. setGlDrawer starts a fresh chain.

import { jobKey, type GlJob, type GlSource } from "./jobs.ts"

/** What draws a job (tests swap it in): its data URL and how long the draw blocked. */
export type GlDrawer = (job: GlJob) => Promise<{ url: string; ms: number }>

/** The sentence a scene gets when the browser has no WebGL2. */
export const NO_WEBGL = "this scene has a shader, terrain3d or scene3d layer or a style chain, which needs WebGL2, and this browser has none (or it is turned off); the shipped wallpapers are WebP files and still show"

const BITMAPS_MAX = 12
/**
 * How long one draw may take before it fails and the next one runs. A real
 * draw blocks far less (the raster ceiling is 2 s, the 4K bake's draws a few
 * seconds on SwiftShader): this only catches one that never ends.
 */
export const GL_DRAW_TIMEOUT_MS = 30_000
const bitmaps = new Map<string, string>()
const failed = new Map<string, string>()
const listeners = new Set<() => void>()
let drawer: GlDrawer | null = null
let support: boolean | undefined
let queue: Promise<unknown> = Promise.resolve()
const inflight = new Map<string, Promise<number>>()
let timeoutMs = GL_DRAW_TIMEOUT_MS
/** Bumped by setGlDrawer: a draw from an older chain keeps nothing it finishes with. */
let generation = 0

/**
 * Swap the drawer (tests); null restores the real one. `supported` overrides
 * the WebGL2 probe, `timeout` the per-draw limit (GL_DRAW_TIMEOUT_MS). Starts
 * a fresh draw chain: a draw still pending on the old one blocks nothing.
 */
export function setGlDrawer(d: GlDrawer | null, supported?: boolean, timeout?: number) {
  drawer = d
  support = d ? (supported ?? true) : undefined
  timeoutMs = d && timeout !== undefined && timeout > 0 ? timeout : GL_DRAW_TIMEOUT_MS
  generation++
  queue = Promise.resolve()
  bitmaps.clear()
  failed.clear()
  inflight.clear()
}

/** `p`, or a rejection once `ms` pass without it settling. */
function withTimeout<T>(p: Promise<T>, ms: number): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error(`the draw did not finish in ${Math.round(ms / 1000)} s`)), ms)
    p.then(
      (v) => (clearTimeout(timer), resolve(v)),
      (e) => (clearTimeout(timer), reject(e)),
    )
  })
}

/**
 * Whether this page can draw GL layers: true, false (a browser without
 * WebGL2), or undefined (no browser at all: Node, the tests; nothing is
 * drawn there, as with any raster).
 */
export function glSupport(): boolean | undefined {
  if (support !== undefined) return support
  if (typeof document === "undefined") return undefined
  try {
    const c = document.createElement("canvas")
    const gl = c.getContext("webgl2")
    support = !!gl
    gl?.getExtension("WEBGL_lose_context")?.loseContext()
  } catch {
    support = false
  }
  return support
}

/** A job's bitmap, if the page has it. */
export const bitmapFor: GlSource = (job) => {
  const k = jobKey(job)
  const url = bitmaps.get(k)
  if (url === undefined) return null
  // Most recently used last.
  bitmaps.delete(k)
  bitmaps.set(k, url)
  return url
}

/** Why a job's bitmap could not be drawn, if it failed this session. */
export const bitmapError = (job: GlJob): string | undefined => failed.get(jobKey(job))

/** Call `fn` whenever a bitmap lands or a draw fails (a paint waiting on it renders again); returns the unsubscribe. */
export function onBitmaps(fn: () => void): () => void {
  listeners.add(fn)
  return () => listeners.delete(fn)
}

function notify() {
  for (const fn of listeners) {
    try {
      fn()
    } catch {
      /* a listener's failure is its own */
    }
  }
}

async function realDrawer(): Promise<GlDrawer> {
  const m = await import("./draw.ts")
  return m.drawJob
}

/** Draw one job (queued behind any other), keep its bitmap; the ms it blocked, or throws. */
function drawOne(job: GlJob): Promise<number> {
  const k = jobKey(job)
  const running = inflight.get(k)
  if (running) return running
  const gen = generation
  const run = async () => {
    if (gen !== generation) throw new Error("the page's GL drawer changed before this draw ran")
    if (bitmaps.has(k)) return 0
    const draw = async () => (drawer ?? (await realDrawer()))(job)
    const { url, ms } = await withTimeout(draw(), timeoutMs)
    // setGlDrawer ran while this drew: its result belongs to nothing now.
    if (gen !== generation) return ms
    while (bitmaps.size >= BITMAPS_MAX) bitmaps.delete(bitmaps.keys().next().value as string)
    bitmaps.set(k, url)
    notify()
    return ms
  }
  // One draw at a time, whatever the one before did.
  const p = queue.then(run, run)
  queue = p.catch(() => undefined)
  inflight.set(k, p)
  const done = () => {
    if (inflight.get(k) === p) inflight.delete(k)
  }
  p.then(done, done)
  return p
}

export interface Ensured {
  ok: boolean
  /** How long the draws blocked the page, summed (0 when every bitmap was there). */
  ms: number
  error?: string
}

/** Draw every job the page has no bitmap for yet, in order. */
export async function ensureBitmaps(jobs: readonly GlJob[]): Promise<Ensured> {
  if (!jobs.length) return { ok: true, ms: 0 }
  const s = glSupport()
  if (s === false) return { ok: false, ms: 0, error: NO_WEBGL }
  if (s === undefined) return { ok: false, ms: 0, error: "needs a browser" }
  let ms = 0
  for (const job of jobs) {
    if (bitmaps.has(jobKey(job))) continue
    const known = failed.get(jobKey(job))
    if (known) return { ok: false, ms, error: known }
    const gen = generation
    try {
      ms += await drawOne(job)
    } catch (e) {
      const why = `the GL layer failed to draw: ${String((e as Error)?.message ?? e).slice(0, 160)}`
      // A failure from a chain setGlDrawer has replaced is not the new drawer's to remember.
      if (gen !== generation) return { ok: false, ms, error: why }
      failed.set(jobKey(job), why)
      notify()
      return { ok: false, ms, error: why }
    }
  }
  return { ok: true, ms }
}
