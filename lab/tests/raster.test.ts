// The guards behind the raster cost model: a timed raster with a hard
// ceiling (a spec that passes it is recorded and never drawn again), and the
// IndexedDB bitmap cache a reload paints from. The browser is mocked: a
// clock, a draw that advances it, and a minimal IndexedDB.
import { afterEach, beforeEach, describe, expect, it } from "vitest"
import { heavyMs, idbStore, markHeavy, RASTER_CEILING_MS, rasterBoth, rasterScene, resetHeavy, setBitmapStore, setRasterBackend, type BitmapStore } from "../src/scene/raster"

const saved = new Map<string, string>()
;(globalThis as { localStorage?: unknown }).localStorage = {
  getItem: (k: string) => saved.get(k) ?? null,
  setItem: (k: string, v: string) => void saved.set(k, v),
  removeItem: (k: string) => void saved.delete(k),
}

let clock = 0
let drawMs = 0
let draws = 0
let decodes = 0
const later = (fn: () => void) => setTimeout(fn, 0)

beforeEach(() => {
  resetHeavy()
  saved.clear()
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
  resetHeavy()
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
  it("shows a raster under the ceiling and records nothing", async () => {
    setBitmapStore({ get: async () => null, put: async () => {} })
    drawMs = RASTER_CEILING_MS
    const r = await rasterScene(spec, "live:a", "<svg/>", 1920, 1080, 0, "image/png")
    expect(r.url).toMatch(/^blob:/)
    expect(r.ms).toBe(RASTER_CEILING_MS)
    expect(heavyMs(spec)).toBeUndefined()
  })
  it("drops a raster past the ceiling, records the spec with the ms, and never draws it again", async () => {
    const puts: string[] = []
    setBitmapStore({ get: async () => null, put: async (k) => void puts.push(k) })
    drawMs = RASTER_CEILING_MS + 1
    const r = await rasterScene(spec, "live:a", "<svg/>", 1920, 1080, 0, "image/png")
    expect(r).toMatchObject({ url: null, heavy: true })
    expect(heavyMs(spec)).toBe(RASTER_CEILING_MS + 1)
    expect(puts).toEqual([])
    const again = await rasterScene(spec, "baked:a", "<svg/>", 1920, 1080, 0.04, "image/webp")
    expect(again).toMatchObject({ url: null, heavy: true })
    expect(draws).toBe(1)
    expect(decodes).toBe(1)
    // From one draw, both bitmaps: refused the same way.
    const both = await rasterBoth({ ...spec, seed: 4 }, { live: "live:b", baked: "baked:b" }, "<svg/>", 1920, 1080, 0.04)
    expect(both).toMatchObject({ live: null, baked: null, heavy: true })
  })
  it("keeps the record across a reload (localStorage), and survives a corrupt or blocked store", async () => {
    markHeavy(spec, 2345.6)
    expect(JSON.parse(saved.get("scoot-lab:heavy-scenes")!)).toEqual([[expect.any(String), 2346]])
    // A fresh page reads it back.
    const raw = saved.get("scoot-lab:heavy-scenes")!
    resetHeavy()
    saved.set("scoot-lab:heavy-scenes", raw)
    expect(heavyMs(spec)).toBe(2346)
    // Junk in the store: an empty record, no throw.
    resetHeavy()
    saved.set("scoot-lab:heavy-scenes", "{not json")
    expect(heavyMs(spec)).toBeUndefined()
    saved.set("scoot-lab:heavy-scenes", JSON.stringify([["x", "y"], 3, null]))
    resetHeavy()
    saved.set("scoot-lab:heavy-scenes", JSON.stringify([["x", "y"], 3, null]))
    expect(heavyMs(spec)).toBeUndefined()
    // A store that throws on every call: recording still holds for this page.
    const ls = (globalThis as { localStorage?: unknown }).localStorage
    ;(globalThis as { localStorage?: unknown }).localStorage = {
      getItem: () => {
        throw new Error("blocked")
      },
      setItem: () => {
        throw new Error("blocked")
      },
      removeItem: () => {
        throw new Error("blocked")
      },
    }
    try {
      resetHeavy()
      markHeavy(spec, 3000)
      expect(heavyMs(spec)).toBe(3000)
    } finally {
      ;(globalThis as { localStorage?: unknown }).localStorage = ls
    }
  })
})

describe("the bitmap cache (IndexedDB, mocked)", () => {
  it("caches a raster and paints the next request (a reload) from it without drawing", async () => {
    const idb = fakeIdb()
    setBitmapStore(idbStore(() => idb.factory))
    const first = await rasterScene(spec, "live:k", "<svg/>", 1920, 1080, 0, "image/png")
    expect(first).toMatchObject({ cached: false })
    await settle()
    expect(idb.data.has("live:k")).toBe(true)
    // A reload: a new store over the same database.
    setBitmapStore(idbStore(() => idb.factory))
    const second = await rasterScene(spec, "live:k", "<svg/>", 1920, 1080, 0, "image/png")
    expect(second).toMatchObject({ cached: true, ms: 0 })
    expect(second.url).toBe(first.url)
    expect(draws).toBe(1)
    // A different size or palette is a different key: drawn.
    await rasterScene(spec, "live:other", "<svg/>", 1280, 800, 0, "image/png")
    expect(draws).toBe(2)
  })
  it("fills both keys from one compose draw", async () => {
    const idb = fakeIdb()
    setBitmapStore(idbStore(() => idb.factory))
    const r = await rasterBoth(spec, { live: "live:k", baked: "baked:k" }, "<svg/>", 1920, 1080, 0.05)
    expect(r.heavy).toBe(false)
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
      const r = await rasterScene({ ...spec, seed: 100 + i }, `live:${i}`, "<svg/>", 1920, 1080, 0, "image/png")
      expect(r.url, `store ${i}`).toMatch(/^blob:/)
      expect(r.cached).toBe(false)
      await settle()
    }
    expect(draws).toBe(stores.length)
  })
})
