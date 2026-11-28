// Rasterizing a scene for the page, and the two guards behind the raster
// cost model (wallpaper/cost.ts), so a misestimate can never brick the page:
//
// - every raster is timed. One that passes RASTER_CEILING_MS marks its spec
//   too heavy (by the spec's hash, kept in localStorage): composeWallpaper
//   refuses it from then on without drawing it, and the paint never draws it
//   again (the plain fill shows instead). composeWallpaper rasterizes before
//   it changes anything, so a refused scene leaves the look as it was;
// - every bitmap is cached in IndexedDB, keyed by the scene, palette and
//   size, so a reload paints the cached bitmap instead of rasterizing.
//
// Both stores are per-viewer conveniences: when localStorage or IndexedDB is
// missing, blocked or full, the page works without them. Nothing here throws.

import { sceneHash } from "../wallpaper/grain.ts"
import { addGrainPixels } from "../wallpaper/grain.ts"
import { svgDataUrl } from "../wallpaper/render.ts"

/** The longest one raster may block the page before its spec is refused, in ms. */
export const RASTER_CEILING_MS = 2000

export type BitmapType = "image/png" | "image/webp"

/** What drawing a scene needs from the browser; tests swap it out. */
export interface RasterBackend {
  available: () => boolean
  now: () => number
  /** Decode the SVG (off the critical path: this part does not block). */
  decode: (svg: string) => Promise<unknown>
  /** Draw it at w x h and force the draw: the part that blocks the page, and the part timed. */
  draw: (img: unknown, w: number, h: number) => unknown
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

// --- too heavy: specs whose raster passed the ceiling ------------------------------

const HEAVY_KEY = "scoot-lab:heavy-scenes"
const HEAVY_MAX = 64
let heavy: Map<string, number> | null = null

function storage(): Storage | null {
  try {
    return typeof localStorage === "undefined" ? null : localStorage
  } catch {
    return null
  }
}

function heavyMap(): Map<string, number> {
  if (heavy) return heavy
  heavy = new Map()
  try {
    const raw = JSON.parse(storage()?.getItem(HEAVY_KEY) ?? "[]") as unknown
    if (Array.isArray(raw))
      for (const e of raw.slice(-HEAVY_MAX)) if (Array.isArray(e) && typeof e[0] === "string" && typeof e[1] === "number" && Number.isFinite(e[1])) heavy.set(e[0], e[1])
  } catch {
    /* unreadable: start empty */
  }
  return heavy
}

/** The hash a spec is recorded under. */
export const specKey = (spec: unknown) => sceneHash(spec)

/** The ms a spec's raster took when it passed the ceiling, or undefined when it never has. */
export function heavyMs(spec: unknown): number | undefined {
  return heavyMap().get(specKey(spec))
}

/** Record a spec as too heavy to rasterize. */
export function markHeavy(spec: unknown, ms: number) {
  const m = heavyMap()
  const k = specKey(spec)
  m.delete(k)
  m.set(k, Math.round(ms))
  while (m.size > HEAVY_MAX) m.delete(m.keys().next().value as string)
  try {
    storage()?.setItem(HEAVY_KEY, JSON.stringify([...m]))
  } catch {
    /* full or blocked: the in-memory record still holds for this page */
  }
}

/** Forget every heavy record (tests). */
export function resetHeavy() {
  heavy = null
  try {
    storage()?.removeItem(HEAVY_KEY)
  } catch {
    /* blocked */
  }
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

/** A store over an IndexedDB factory; every failure reads as a miss or a no-op. */
export function idbStore(factory: () => IDBFactory | undefined): BitmapStore {
  let db: Promise<IDBDatabase | null> | null = null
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
      await run("readwrite", (s) => {
        for (const { k } of aged.slice(0, aged.length - CACHE_MAX)) s.delete(k)
      }, undefined)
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
  /** A blob URL of the bitmap, or null when it could not be made (or was refused). */
  url: string | null
  /** How long the draw blocked the page, in ms (0 from the cache). */
  ms: number
  /** Whether the bitmap came from the cache. */
  cached: boolean
  /** Set when the draw passed RASTER_CEILING_MS: the spec is now recorded as too heavy. */
  heavy?: boolean
}

/** Draw once, timed; mark the spec too heavy when the draw passes the ceiling. */
async function draw(spec: unknown, svg: string, w: number, h: number): Promise<{ canvas: unknown; ms: number } | null> {
  const img = await backend.decode(svg)
  const t = backend.now()
  const canvas = backend.draw(img, w, h)
  const ms = backend.now() - t
  if (ms > RASTER_CEILING_MS) markHeavy(spec, ms)
  return { canvas, ms }
}

/**
 * One bitmap of a scene's SVG at w x h, for the paint: from the cache when
 * it is there, else drawn (timed) and cached. A spec recorded as too heavy is
 * never drawn; one whose draw passes the ceiling is recorded and not shown.
 */
export async function rasterScene(spec: unknown, key: string, svg: string, w: number, h: number, grain: number, type: BitmapType): Promise<Raster> {
  if (heavyMs(spec) !== undefined) return { url: null, ms: 0, cached: false, heavy: true }
  const hit = await safely(() => store.get(key), null)
  if (hit) return { url: backend.url(hit), ms: 0, cached: true }
  const d = await draw(spec, svg, w, h)
  if (!d || d.ms > RASTER_CEILING_MS) return { url: null, ms: d?.ms ?? 0, cached: false, heavy: !!d }
  const blob = await backend.encode(d.canvas, grain, type)
  if (!blob) return { url: null, ms: d.ms, cached: false }
  void safely(() => store.put(key, blob), undefined)
  return { url: backend.url(blob), ms: d.ms, cached: false }
}

/**
 * Both bitmaps of a scene from one draw, before a compose commits it: the
 * live one (no grain, PNG) and the baked WebP (with grain). Null urls and
 * `heavy` when the draw passed the ceiling (nothing is cached then).
 */
export async function rasterBoth(spec: unknown, keys: { live: string; baked: string }, svg: string, w: number, h: number, grain: number): Promise<{ live: string | null; baked: string | null; ms: number; heavy: boolean }> {
  const d = await draw(spec, svg, w, h)
  if (!d) return { live: null, baked: null, ms: 0, heavy: false }
  if (d.ms > RASTER_CEILING_MS) return { live: null, baked: null, ms: d.ms, heavy: true }
  const live = await backend.encode(d.canvas, 0, "image/png")
  // The grain pass changes the canvas, so it runs after the clean encode.
  const baked = await backend.encode(d.canvas, grain, "image/webp")
  if (live) void safely(() => store.put(keys.live, live), undefined)
  if (baked) void safely(() => store.put(keys.baked, baked), undefined)
  return { live: live ? backend.url(live) : null, baked: baked ? backend.url(baked) : null, ms: d.ms, heavy: false }
}
