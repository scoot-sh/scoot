// Rasterizing a scene for the page, and the two guards behind the raster
// cost model (wallpaper/cost.ts):
//
// - lab.composeWallpaper rasterizes before it changes anything and times the
//   draw. One that passes RASTER_CEILING_MS changes nothing, and that spec is
//   refused at once for the rest of this page session (compose and
//   generateLook). The paint never refuses: a slow paint raster just
//   completes, and the cache makes the next load fast;
// - a scene's style chain runs over the drawn canvas before the grain, and
//   its time counts toward the ceiling (its passes' first compile does not),
//   its G-buffer's draw included;
// - every bitmap is cached in IndexedDB, keyed by the scene (its style chain
//   included), palette, size and renderer, so a reload paints the cached bitmap instead of
//   rasterizing. Each IndexedDB call races a short timeout; a store that is
//   missing, throws, fails or hangs reads as a miss, and after a timeout the
//   page stops using it for the session.
//
// Nothing here throws.

import { addGrainPixels } from "../wallpaper/grain.ts"
import { specHash } from "../wallpaper/spec.ts"
import { svgDataUrl } from "../wallpaper/render.ts"
import type { StyleJob } from "../wallpaper/chain/types.ts"

/** The longest one raster may block the page before its spec is refused, in ms. */
export const RASTER_CEILING_MS = 2000

export type BitmapType = "image/png" | "image/webp"

/**
 * Runs a style chain over a drawn canvas in place; the ms it blocked (a
 * first compile left out). `ids` is the chain's decoded ID-mode SVG (its
 * G-buffer) or null. Throws a sentence when it cannot.
 */
export type Styler = (canvas: unknown, job: StyleJob, ids: unknown) => { ms: number }

/** What drawing a scene needs from the browser; tests swap it out. */
export interface RasterBackend {
  available: () => boolean
  now: () => number
  /** Decode the SVG (off the critical path: this part does not block). */
  decode: (svg: string) => Promise<unknown>
  /** Draw it at w x h and force the draw: the part that blocks the page, and the part timed. */
  draw: (img: unknown, w: number, h: number) => unknown
  /** Load the style chain's runner (three.js), before any clock starts; absent: styled scenes cannot be drawn. */
  styler?: () => Promise<Styler>
  /** Add grain and encode. */
  encode: (canvas: unknown, grain: number, type: BitmapType) => Promise<Blob | null>
  url: (blob: Blob) => string
}

const browser: RasterBackend = {
  available: () => typeof document !== "undefined" && typeof Image !== "undefined" && typeof URL.createObjectURL === "function",
  now: () => performance.now(),
  decode: async (svg) => {
    const img = new Image()
    img.src = svgDataUrl(svg)
    await img.decode()
    return img
  },
  draw: (img, w, h) => {
    const c = document.createElement("canvas")
    c.width = w
    c.height = h
    const ctx = c.getContext("2d")
    if (!ctx) return null
    ctx.drawImage(img as HTMLImageElement, 0, 0, w, h)
    // A one-pixel readback forces the draw, so the timing covers it.
    ctx.getImageData(0, 0, 1, 1)
    return c
  },
  styler: async () => {
    const m = await import("../wallpaper/chain/run.ts")
    return (canvas, job, ids) => m.styleCanvas(canvas as HTMLCanvasElement, job, (ids as HTMLImageElement | null) ?? null)
  },
  encode: async (canvas, grain, type) => {
    const c = canvas as HTMLCanvasElement | null
    if (!c) return null
    // Let a frame through between the raster and the grain pass.
    await new Promise((r) => setTimeout(r, 0))
    if (grain > 0) {
      const ctx = c.getContext("2d")
      if (!ctx) return null
      const im = ctx.getImageData(0, 0, c.width, c.height)
      addGrainPixels(im.data, grain)
      ctx.putImageData(im, 0, 0)
    }
    return new Promise<Blob | null>((res) => c.toBlob(res, type, 0.9))
  },
  url: (blob) => URL.createObjectURL(blob),
}

let backend: RasterBackend = browser

/** Swap the backend (tests); null restores the browser's. */
export function setRasterBackend(b: RasterBackend | null) {
  backend = b ?? browser
}

/** Whether this runtime can draw an SVG to a canvas and hand out blob URLs. */
export const canRaster = () => {
  try {
    return backend.available()
  } catch {
    return false
  }
}

// --- refused: specs whose compose raster passed the ceiling, this session -----------

const refused = new Map<string, number>()
const REFUSED_MAX = 64

// An earlier build kept a persistent list of slow specs; it is gone (one slow
// raster on a loaded machine must never hide a wallpaper for good).
try {
  if (typeof localStorage !== "undefined") localStorage.removeItem("scoot-lab:heavy-scenes")
} catch {
  /* blocked: nothing to clear */
}

/** The ms a spec's compose raster took when it passed the ceiling this session, or undefined. */
export function refusedMs(spec: unknown): number | undefined {
  return refused.get(specHash(spec))
}

/** Refuse a spec for the rest of this page session. */
export function refuse(spec: unknown, ms: number) {
  const k = specHash(spec)
  refused.delete(k)
  refused.set(k, Math.round(ms))
  while (refused.size > REFUSED_MAX) refused.delete(refused.keys().next().value as string)
}

/** Forget every refusal (tests). */
export function resetRefusals() {
  refused.clear()
}

// --- the bitmap cache ------------------------------------------------------------

/** Where baked bitmaps persist across reloads. */
export interface BitmapStore {
  get: (key: string) => Promise<Blob | null>
  put: (key: string, blob: Blob) => Promise<void>
}

const DB = "scoot-lab"
const STORE = "bitmaps"
const CACHE_MAX = 24

/** How long one IndexedDB call may take before the page stops using IndexedDB for the session. */
export const IDB_TIMEOUT_MS = 300

/**
 * A store over an IndexedDB factory. Every failure reads as a miss or a
 * no-op, and every call (open, get, put) races IDB_TIMEOUT_MS: the first
 * timeout turns the store off for good, so a hung IndexedDB costs one wait.
 */
export function idbStore(factory: () => IDBFactory | undefined, timeoutMs = IDB_TIMEOUT_MS): BitmapStore {
  let db: Promise<IDBDatabase | null> | null = null
  let dead = false
  const timed = <T>(p: Promise<T>, fallback: T): Promise<T> =>
    dead
      ? Promise.resolve(fallback)
      : new Promise<T>((res) => {
          const t = setTimeout(() => {
            dead = true
            res(fallback)
          }, timeoutMs)
          p.then(
            (v) => (clearTimeout(t), res(v)),
            () => (clearTimeout(t), res(fallback)),
          )
        })
  const open = () =>
    (db ??= new Promise<IDBDatabase | null>((res) => {
      try {
        const f = factory()
        if (!f) return res(null)
        const req = f.open(DB, 1)
        req.onupgradeneeded = () => {
          try {
            req.result.createObjectStore(STORE)
          } catch {
            /* exists */
          }
        }
        req.onsuccess = () => res(req.result)
        req.onerror = () => res(null)
        req.onblocked = () => res(null)
      } catch {
        res(null)
      }
    }))
  const run = <T>(mode: IDBTransactionMode, fn: (s: IDBObjectStore) => IDBRequest<T> | void, fallback: T): Promise<T> =>
    timed(
      open().then(
        (d) =>
          new Promise<T>((res) => {
            if (!d) return res(fallback)
            try {
              const tx = d.transaction(STORE, mode)
              const req = fn(tx.objectStore(STORE))
              tx.oncomplete = () => res(req ? (req.result as T) : fallback)
              tx.onerror = () => res(fallback)
              tx.onabort = () => res(fallback)
            } catch {
              res(fallback)
            }
          }),
      ),
      fallback,
    )
  return {
    get: async (key) => {
      const v = await run<unknown>("readonly", (s) => s.get(key), null)
      const blob = v && typeof v === "object" ? (v as { blob?: unknown }).blob : null
      return typeof Blob !== "undefined" && blob instanceof Blob ? blob : null
    },
    put: async (key, blob) => {
      await run("readwrite", (s) => void s.put({ blob, t: Date.now() }, key), undefined)
      // Keep the newest CACHE_MAX bitmaps.
      const keys = await run<IDBValidKey[]>("readonly", (s) => s.getAllKeys(), [])
      if (keys.length <= CACHE_MAX) return
      const all = await run<unknown[]>("readonly", (s) => s.getAll(), [])
      const aged = keys.map((k, i) => ({ k, t: Number((all[i] as { t?: unknown } | undefined)?.t) || 0 })).sort((a, b) => a.t - b.t)
      await run(
        "readwrite",
        (s) => {
          for (const { k } of aged.slice(0, aged.length - CACHE_MAX)) s.delete(k)
        },
        undefined,
      )
    },
  }
}

let store: BitmapStore = idbStore(() => (typeof indexedDB === "undefined" ? undefined : indexedDB))

/** Swap the cache (tests); null restores IndexedDB. */
export function setBitmapStore(s: BitmapStore | null) {
  store = s ?? idbStore(() => (typeof indexedDB === "undefined" ? undefined : indexedDB))
}

const safely = async <T>(p: () => Promise<T>, fallback: T): Promise<T> => {
  try {
    return await p()
  } catch {
    return fallback
  }
}

// --- rasterizing --------------------------------------------------------------------

export interface Raster {
  /** A blob URL of the bitmap, or null when it could not be made. */
  url: string | null
  /** How long the draw blocked the page, in ms (0 from the cache). */
  ms: number
  /** Whether the bitmap came from the cache. */
  cached: boolean
}

/** Draw once, then run the style chain over it, timed; `error` (and no canvas) when the chain cannot run. */
async function draw(svg: string, w: number, h: number, style: StyleJob | null): Promise<{ canvas: unknown; ms: number; error?: string }> {
  const img = await backend.decode(svg)
  let styler: Styler | undefined
  if (style) {
    try {
      styler = await backend.styler?.()
    } catch (e) {
      return { canvas: null, ms: 0, error: `the style chain could not load: ${String((e as Error)?.message ?? e).slice(0, 160)}` }
    }
    if (!styler) return { canvas: null, ms: 0, error: "this page cannot run a style chain" }
  }
  // The chain's G-buffer: the scene in ID mode, decoded off the critical path like the scene.
  let ids: unknown = null
  if (style?.gbuffer)
    try {
      ids = await backend.decode(style.gbuffer.svg)
    } catch (e) {
      return { canvas: null, ms: 0, error: `the style chain's ID map could not be decoded: ${String((e as Error)?.message ?? e).slice(0, 160)}` }
    }
  const t = backend.now()
  const canvas = backend.draw(img, w, h)
  let ms = backend.now() - t
  if (style && styler && canvas) {
    try {
      ms += styler(canvas, style, ids).ms
    } catch (e) {
      return { canvas: null, ms, error: `the style chain failed: ${String((e as Error)?.message ?? e).slice(0, 160)}` }
    }
  }
  return { canvas, ms }
}

/** A cached bitmap, or null (a miss, or no usable cache). */
export const cachedBitmap = (key: string) => safely(() => store.get(key), null)

/**
 * One bitmap of a scene's SVG at w x h (its style chain run over it), for
 * the paint: from the cache when it is there, else drawn and cached. The
 * paint never refuses a scene; a chain that cannot run gives no bitmap.
 */
export async function rasterScene(key: string, svg: string, w: number, h: number, grain: number, type: BitmapType, style: StyleJob | null = null): Promise<Raster> {
  const hit = await cachedBitmap(key)
  if (hit) return { url: backend.url(hit), ms: 0, cached: true }
  const d = await draw(svg, w, h, style)
  if (d.error) return { url: null, ms: d.ms, cached: false }
  const blob = await backend.encode(d.canvas, grain, type)
  if (!blob) return { url: null, ms: d.ms, cached: false }
  void safely(() => store.put(key, blob), undefined)
  return { url: backend.url(blob), ms: d.ms, cached: false }
}

/**
 * Both bitmaps of a scene from one timed draw, before a compose commits it:
 * the live one (no grain, PNG) and the baked WebP (with grain). `slow` with
 * null urls when the draw passed RASTER_CEILING_MS (nothing is cached; the
 * caller refuses the spec). `spentMs` is time the scene already blocked the
 * page before this draw (its GL layers' draws), counted toward the ceiling.
 * The style chain runs before either encode (both bitmaps show it), and its
 * time counts too; `error` when it cannot run.
 */
export async function rasterBoth(
  keys: { live: string; baked: string },
  svg: string,
  w: number,
  h: number,
  grain: number,
  spentMs = 0,
  style: StyleJob | null = null,
): Promise<{ live: string | null; baked: string | null; ms: number; slow: boolean; error?: string }> {
  const d = await draw(svg, w, h, style)
  if (d.error) return { live: null, baked: null, ms: d.ms, slow: false, error: d.error }
  if (d.ms + spentMs > RASTER_CEILING_MS) return { live: null, baked: null, ms: d.ms, slow: true }
  const live = await backend.encode(d.canvas, 0, "image/png")
  // The grain pass changes the canvas, so it runs after the clean encode.
  const baked = await backend.encode(d.canvas, grain, "image/webp")
  if (live) void safely(() => store.put(keys.live, live), undefined)
  if (baked) void safely(() => store.put(keys.baked, baked), undefined)
  return { live: live ? backend.url(live) : null, baked: baked ? backend.url(baked) : null, ms: d.ms, slow: false }
}
