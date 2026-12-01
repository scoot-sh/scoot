// The style chain in the page: a styled scene's raster runs the chain over
// the drawn canvas before the grain (both bitmaps show it), its time counts
// toward the hard ceiling, a chain that cannot run changes nothing, and a
// browser without WebGL2 refuses a styled scene with one sentence. The
// browser is mocked (raster.test.ts's way); scripts/style-check.cjs runs the
// real passes.
import { nextTick } from "vue"
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it } from "vitest"
import { RASTER_CEILING_MS, rasterBoth, rasterScene, resetRefusals, setBitmapStore, setRasterBackend, type BitmapStore, type RasterBackend } from "../src/scene/raster"
import { NO_WEBGL, setGlDrawer } from "../src/wallpaper/gl/bitmaps"
import type { StyleJob } from "../src/wallpaper/chain/types"
import { registerFixtureStages } from "./chain/fixture-stages"

const saved = new Map<string, string>()
;(globalThis as { localStorage?: unknown }).localStorage = {
  getItem: (k: string) => saved.get(k) ?? null,
  setItem: (k: string, v: string) => void saved.set(k, v),
  removeItem: (k: string) => void saved.delete(k),
}

let off: () => void
let d: typeof import("../src/design")
let st: typeof import("../src/state")
let lab: typeof import("../src/agent").lab
beforeAll(async () => {
  off = registerFixtureStages()
  const g = globalThis as unknown as { window?: unknown; document?: unknown }
  g.window ??= globalThis
  g.document ??= {}
  st = await import("../src/state")
  d = await import("../src/design")
  lab = (await import("../src/agent")).lab
})
afterAll(() => off())

const job: StyleJob = { w: 4, h: 2, W: 1920, H: 960, bar: 0, stages: [], gbuffer: null }
const styledScene = { version: 1, seed: 3, grain: 0, layers: [{ type: "sky" }, { type: "sun" }], style: [{ type: "invert", amount: 0.5 }] }
const snapshot = () => JSON.stringify({ look: st.state.look, desktop: st.state.desktop })

let clock = 0
let order: string[] = []
let styled: StyleJob[] = []
let styleMs = 0
let styleFails: string | null = null
const cached = new Map<string, Blob>()
const mem: BitmapStore = { get: async (k) => cached.get(k) ?? null, put: async (k, b) => void cached.set(k, b) }
const fake = (over: Partial<RasterBackend> = {}): RasterBackend => ({
  available: () => true,
  now: () => clock,
  decode: async () => ({}),
  draw: () => (order.push("draw"), (clock += 100), {}),
  styler: async () => (_canvas, j) => {
    order.push("style")
    if (styleFails) throw new Error(styleFails)
    styled.push(j)
    return { ms: styleMs }
  },
  encode: async (_c, grain, type) => (order.push(`encode ${type} ${grain}`), new Blob([`${type} ${grain}`], { type })),
  url: (b) => `blob:${b.size}`,
  ...over,
})

beforeEach(async () => {
  clock = 0
  order = []
  styled = []
  styleMs = 50
  styleFails = null
  cached.clear()
  resetRefusals()
  setBitmapStore(mem)
  setRasterBackend(fake())
  st.state.drafts = {}
  st.applyPreset("afterglow", "a", { fresh: true })
  st.state.compare = null
  await nextTick()
})
afterEach(() => {
  setRasterBackend(null)
  setBitmapStore(null)
  setGlDrawer(null)
  resetRefusals()
})

describe("rasterizing a styled scene", () => {
  it("runs the chain after the draw and before the grain, for both bitmaps", async () => {
    const r = await rasterBoth({ live: "l", baked: "b" }, "<svg/>", 4, 2, 0.05, 0, job)
    expect(r).toMatchObject({ slow: false, ms: 150 })
    expect(order).toEqual(["draw", "style", "encode image/png 0", "encode image/webp 0.05"])
    expect(styled).toEqual([job])
    expect([...cached.keys()].sort()).toEqual(["b", "l"])
  })
  it("leaves a scene without a chain alone", async () => {
    await rasterScene("k", "<svg/>", 4, 2, 0, "image/png")
    expect(order).toEqual(["draw", "encode image/png 0"])
  })
  it("counts the chain's time toward the ceiling", async () => {
    styleMs = RASTER_CEILING_MS - 99
    const r = await rasterBoth({ live: "l", baked: "b" }, "<svg/>", 4, 2, 0, 0, job)
    expect(r).toMatchObject({ slow: true, live: null, baked: null })
    expect(cached.size).toBe(0)
  })
  it("reports a chain that fails, and caches nothing", async () => {
    styleFails = "context lost"
    const r = await rasterBoth({ live: "l", baked: "b" }, "<svg/>", 4, 2, 0, 0, job)
    expect(r).toMatchObject({ live: null, baked: null, slow: false, error: "the style chain failed: context lost" })
    expect(await rasterScene("k", "<svg/>", 4, 2, 0, "image/png", job)).toMatchObject({ url: null })
    expect(cached.size).toBe(0)
  })
  it("reports a runner that cannot load, or a page that has none, before drawing", async () => {
    setRasterBackend(
      fake({
        styler: async () => {
          throw new Error("chunk failed")
        },
      }),
    )
    expect(await rasterBoth({ live: "l", baked: "b" }, "<svg/>", 4, 2, 0, 0, job)).toMatchObject({ error: "the style chain could not load: chunk failed" })
    setRasterBackend(fake({ styler: undefined }))
    expect(await rasterBoth({ live: "l", baked: "b" }, "<svg/>", 4, 2, 0, 0, job)).toMatchObject({ error: "this page cannot run a style chain" })
    expect(order).toEqual([])
  })
})

describe("composing a styled scene", () => {
  beforeEach(() => setGlDrawer(async () => ({ url: "data:,", ms: 0 }), true))
  it("runs the chain the renderer resolved, then applies the scene", async () => {
    const r = await d.composeWallpaper(styledScene)
    expect(r.ok).toBe(true)
    expect(styled).toHaveLength(1)
    expect(styled[0]).toMatchObject({ w: 1920, h: 1080, stages: [{ type: "invert", params: { amount: 0.5 }, seed: 3 + 7919 }] })
    await nextTick()
    expect(st.state.look.lab?.["wallpaper-scene"]?.style).toEqual([{ type: "invert", mix: 1, quiet: 0.6, amount: 0.5 }])
  })
  it("changes nothing when the chain fails", async () => {
    styleFails = "context lost"
    const before = snapshot()
    const r = await d.composeWallpaper({ ...styledScene, seed: 80 })
    expect(r).toMatchObject({ ok: false, error: "the style chain failed: context lost" })
    await nextTick()
    expect(snapshot()).toBe(before)
  })
  it("refuses it over the ceiling for the session, and changes nothing", async () => {
    styleMs = RASTER_CEILING_MS
    const before = snapshot()
    const r = await d.composeWallpaper({ ...styledScene, seed: 81 })
    expect((r as { error: string }).error).toContain("too slow to rasterize")
    await nextTick()
    expect(snapshot()).toBe(before)
  })
})

describe("a browser without WebGL2", () => {
  beforeEach(() => setGlDrawer(async () => ({ url: "data:,", ms: 0 }), false))
  it("is told by validateWallpaper, composeWallpaper and generateLook, and nothing changes", async () => {
    const before = snapshot()
    expect(lab.validateWallpaper(styledScene)).toMatchObject({ ok: false, errors: [NO_WEBGL] })
    expect(await d.composeWallpaper(styledScene)).toMatchObject({ ok: false, error: NO_WEBGL })
    expect(d.generateLook({ seeds: { base: "#14161c", accent: "#e0a458", contrast: 60 }, name: "nostyle", wallpaperSpec: styledScene })).toMatchObject({ ok: false, error: NO_WEBGL })
    await nextTick()
    expect(snapshot()).toBe(before)
    expect(order).toEqual([])
  })
})
