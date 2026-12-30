// The guards behind the raster cost model: a timed compose raster with a
// hard ceiling (an in-memory refusal for the page session; the paint never
// refuses), and the IndexedDB bitmap cache a reload paints from, which a
// hung IndexedDB cannot stall. The browser is mocked: a clock, a draw that
// advances it, and a minimal IndexedDB.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"

const saved = new Map<string, string>()
;(globalThis as { localStorage?: unknown }).localStorage = {
  getItem: (k: string) => saved.get(k) ?? null,
  setItem: (k: string, v: string) => void saved.set(k, v),
  removeItem: (k: string) => void saved.delete(k),
}
// An earlier build's persistent list of slow specs, which loading clears.
saved.set("scoot-lab:heavy-scenes", JSON.stringify([["6941e240", 4416]]))
const { idbStore, RASTER_CEILING_MS, rasterBoth, rasterScene, refuse, refusedMs, resetRefusals, setBitmapStore, setRasterBackend } = await import("../src/scene/raster")
type BitmapStore = import("../src/scene/raster").BitmapStore

let clock = 0
let drawMs = 0
let draws = 0
let decodes = 0
const later = (fn: () => void) => setTimeout(fn, 0)

beforeEach(() => {
  resetRefusals()
  draws = 0
  decodes = 0
  drawMs = 100
  setRasterBackend({
    available: () => true,
    now: () => clock,
    decode: async () => (decodes++, {}),
    draw: () => {
      draws++
      clock += drawMs
      return {}
    },
    encode: async (_c, grain, type) => new Blob([`${type} ${grain}`], { type }),
    url: (b) => `blob:${b.size}`,
  })
})
afterEach(() => {
  setRasterBackend(null)
  setBitmapStore(null)
  resetRefusals()
})

/** A minimal IndexedDB: one database, one out-of-line-key store, requests that complete with their transaction. */
function fakeIdb() {
  const data = new Map<IDBValidKey, unknown>()
  let opens = 0
  const db = {
    createObjectStore: () => ({}),
    transaction: () => {
      const tx: { oncomplete?: () => void; onerror?: () => void; onabort?: () => void; objectStore: () => unknown } = {
        objectStore: () => ({
          get: (k: IDBValidKey) => ({ result: data.get(k) }),
          put: (v: unknown, k: IDBValidKey) => (data.set(k, v), { result: k }),
          delete: (k: IDBValidKey) => (data.delete(k), { result: undefined }),
          getAllKeys: () => ({ result: [...data.keys()] }),
          getAll: () => ({ result: [...data.values()] }),
        }),
      }
      later(() => tx.oncomplete?.())
      return tx
    },
  }
  const factory = {
    open: () => {
      opens++
      const req: { result: unknown; onupgradeneeded?: () => void; onsuccess?: () => void } = { result: db }
      later(() => {
        req.onupgradeneeded?.()
        req.onsuccess?.()
      })
      return req
    },
  }
  return { data, factory: factory as unknown as IDBFactory, opens: () => opens }
}

const spec = { version: 1, seed: 3, layers: [{ type: "sky" }] }
const settle = () => new Promise((r) => setTimeout(r, 5))

describe("the hard ceiling", () => {
  it("clears the old persistent list of slow specs on load", () => {
    expect(saved.has("scoot-lab:heavy-scenes")).toBe(false)
  })
  it("never refuses a paint raster, however slow: it completes, shows and caches", async () => {
    const puts: string[] = []
    setBitmapStore({ get: async () => null, put: async (k) => void puts.push(k) })
    drawMs = RASTER_CEILING_MS * 3
    const r = await rasterScene("live:a", "<svg/>", 1920, 1080, 0, "image/png")
    expect(r.url).toMatch(/^blob:/)
    expect(r.ms).toBe(RASTER_CEILING_MS * 3)
    await settle()
    expect(puts).toEqual(["live:a"])
    expect(refusedMs(spec)).toBeUndefined()
    // The next load paints the cached bitmap.
    expect((await rasterScene("live:a", "<svg/>", 1920, 1080, 0, "image/png")).url).toMatch(/^blob:/)
  })
  it("reports a compose raster past the ceiling as slow, caching nothing", async () => {
    const puts: string[] = []
    setBitmapStore({ get: async () => null, put: async (k) => void puts.push(k) })
    drawMs = RASTER_CEILING_MS + 1
    const both = await rasterBoth({ live: "live:b", baked: "baked:b" }, "<svg/>", 1920, 1080, 0.04)
    expect(both).toMatchObject({ live: null, baked: null, slow: true, ms: RASTER_CEILING_MS + 1 })
    await settle()
    expect(puts).toEqual([])
    drawMs = RASTER_CEILING_MS
    expect((await rasterBoth({ live: "live:c", baked: "baked:c" }, "<svg/>", 1920, 1080, 0.04)).slow).toBe(false)
  })
  it("refuses in memory only, by the normalized spec", () => {
    refuse(spec, 2345.6)
    expect(refusedMs(spec)).toBe(2346)
    // The same spec with its defaults filled in is the same scene.
    expect(refusedMs({ ...spec, grain: 0.04, horizon: 0.72 })).toBe(2346)
    expect(saved.has("scoot-lab:heavy-scenes")).toBe(false)
    resetRefusals()
    expect(refusedMs(spec)).toBeUndefined()
  })
})

describe("a hung IndexedDB", () => {
  const hangs = { open: () => ({}) } as unknown as IDBFactory
  it("times out an open that never settles, then stops using IndexedDB", async () => {
    vi.useFakeTimers()
    try {
      const store = idbStore(() => hangs, 30)
      const first = store.get("live:x")
      await vi.advanceTimersByTimeAsync(30)
      expect(await first).toBeNull()
      // Off for the session: the next calls wait for nothing, on a clock that stands still.
      expect(await store.get("live:y")).toBeNull()
      await store.put("live:y", new Blob(["x"]))
      expect(vi.getTimerCount()).toBe(0)
    } finally {
      vi.useRealTimers()
    }
  })
  it("times out a get whose transaction never completes", async () => {
    const stuck = {
      open: () => {
        const req: { result: unknown; onsuccess?: () => void } = { result: { transaction: () => ({ objectStore: () => ({ get: () => ({}) }) }) } }
        later(() => req.onsuccess?.())
        return req
      },
    } as unknown as IDBFactory
    const store = idbStore(() => stuck, 30)
    expect(await store.get("k")).toBeNull()
  })
  it("paints anyway: a raster through a hung store draws and shows, and the next paint does not wait", async () => {
    let asks = 0
    const counted = { open: () => (asks++, {}) } as unknown as IDBFactory
    setBitmapStore(idbStore(() => counted, 30))
    const first = await rasterScene("live:h1", "<svg/>", 1920, 1080, 0, "image/png")
    expect(first.url).toMatch(/^blob:/)
    vi.useFakeTimers()
    // The clock stands still: a paint that waited for the store would never end.
    const second = await rasterScene("live:h2", "<svg/>", 1920, 1080, 0, "image/png").finally(() => vi.useRealTimers())
    expect(second.url).toMatch(/^blob:/)
    expect(asks).toBe(1)
    expect(draws).toBe(2)
  })
  it("uses a short timeout by default", async () => {
    vi.useFakeTimers()
    try {
      const store = idbStore(() => hangs)
      const p = store.get("k")
      await vi.advanceTimersByTimeAsync(400)
      expect(await p).toBeNull()
    } finally {
      vi.useRealTimers()
    }
  })
})

describe("the bitmap cache (IndexedDB, mocked)", () => {
  it("caches a raster and paints the next request (a reload) from it without drawing", async () => {
    const idb = fakeIdb()
    setBitmapStore(idbStore(() => idb.factory))
    const first = await rasterScene("live:k", "<svg/>", 1920, 1080, 0, "image/png")
    expect(first).toMatchObject({ cached: false })
    await settle()
    expect(idb.data.has("live:k")).toBe(true)
    // A reload: a new store over the same database.
    setBitmapStore(idbStore(() => idb.factory))
    const second = await rasterScene("live:k", "<svg/>", 1920, 1080, 0, "image/png")
    expect(second).toMatchObject({ cached: true, ms: 0 })
    expect(second.url).toBe(first.url)
    expect(draws).toBe(1)
    // A different size or palette is a different key: drawn.
    await rasterScene("live:other", "<svg/>", 1280, 800, 0, "image/png")
    expect(draws).toBe(2)
  })
  it("fills both keys from one compose draw", async () => {
    const idb = fakeIdb()
    setBitmapStore(idbStore(() => idb.factory))
    const r = await rasterBoth({ live: "live:k", baked: "baked:k" }, "<svg/>", 1920, 1080, 0.05)
    expect(r.slow).toBe(false)
    expect(r.live).not.toBeNull()
    expect(r.baked).not.toBeNull()
    await settle()
    expect([...idb.data.keys()].sort()).toEqual(["baked:k", "live:k"])
    expect(draws).toBe(1)
  })
  it("keeps only the newest bitmaps", async () => {
    const idb = fakeIdb()
    const store = idbStore(() => idb.factory)
    for (let i = 0; i < 30; i++) {
      await store.put(`k${i}`, new Blob([String(i)]))
      await new Promise((r) => setTimeout(r, 1))
    }
    await settle()
    expect(idb.data.size).toBe(24)
    expect(idb.data.has("k29")).toBe(true)
    expect(idb.data.has("k0")).toBe(false)
  })
  it("falls back to drawing when IndexedDB is missing, throws or fails", async () => {
    const stores: BitmapStore[] = [
      idbStore(() => undefined),
      idbStore(() => {
        throw new Error("SecurityError")
      }),
      idbStore(() => ({ open: () => {
        throw new Error("InvalidStateError")
      } }) as unknown as IDBFactory),
      idbStore(() => {
        const f = { open: () => {
          const req: { onerror?: () => void } = {}
          later(() => req.onerror?.())
          return req
        } }
        return f as unknown as IDBFactory
      }),
      idbStore(() => {
        // A database whose transactions throw.
        return { open: () => {
          const req: { result: unknown; onsuccess?: () => void } = { result: { transaction: () => {
            throw new Error("closing")
          } } }
          later(() => req.onsuccess?.())
          return req
        } } as unknown as IDBFactory
      }),
      { get: async () => {
        throw new Error("boom")
      }, put: async () => {
        throw new Error("boom")
      } },
    ]
    for (const [i, s] of stores.entries()) {
      setBitmapStore(s)
      const r = await rasterScene(`live:${i}`, "<svg/>", 1920, 1080, 0, "image/png")
      expect(r.url, `store ${i}`).toMatch(/^blob:/)
      expect(r.cached).toBe(false)
      await settle()
    }
    expect(draws).toBe(stores.length)
  })
})

describe("grain in strips", () => {
  it("gives the same pixels as grain all at once (the export grains a strip per task)", async () => {
    const { addGrainPixels } = await import("../src/wallpaper/grain")
    const w = 37
    const h = 23
    const whole = new Uint8ClampedArray(w * h * 4).fill(128)
    addGrainPixels(whole, 0.1)
    const strips = new Uint8ClampedArray(w * h * 4).fill(128)
    let seed: number | undefined
    for (let y = 0; y < h; y += 5) {
      const part = strips.subarray(y * w * 4, Math.min(h, y + 5) * w * 4)
      seed = addGrainPixels(part, 0.1, seed)
    }
    expect(strips).toEqual(whole)
  })
})
