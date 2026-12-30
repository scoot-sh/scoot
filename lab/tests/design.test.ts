// Whole-look actions are atomic: a refused or failing spec changes nothing,
// in the store or in what the page saves, and a bad spec saved by an
// earlier build falls back cleanly at load.
import { nextTick } from "vue"
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest"
import { addSceneLook, SCENE_LOOK } from "./scene-look"
import { RASTER_CEILING_MS, resetRefusals, setBitmapStore, setRasterBackend, type BitmapStore } from "../src/scene/raster"

// A localStorage the store can save to (node has none).
const saved = new Map<string, string>()
;(globalThis as { localStorage?: unknown }).localStorage = {
  getItem: (k: string) => saved.get(k) ?? null,
  setItem: (k: string, v: string) => void saved.set(k, v),
  removeItem: (k: string) => void saved.delete(k),
}

// renderFor, failing for a spec named "boom": a render that fails after validation.
vi.mock("../src/scene/wallpaper", async (orig) => {
  const m = await orig<typeof import("../src/scene/wallpaper")>()
  return {
    ...m,
    renderFor: (t: Parameters<typeof m.renderFor>[0], spec: { name?: string }, size?: { w: number; h: number }) => {
      const r = m.renderFor(t, spec, size)
      return r && spec?.name === "boom" ? { ...r, errors: ["layers[0] (sky): boom"] } : r
    },
  }
})

type Design = typeof import("../src/design")
type State = typeof import("../src/state")
let d: Design
let st: State
const KEY = "scoot-lab:v1"
const heavyWater = { version: 1, layers: [{ type: "halftone", step: 6 }, ...Array.from({ length: 12 }, () => ({ type: "water" }))] }
const sky = (name?: string) => ({ version: 1, ...(name ? { name } : {}), layers: [{ type: "sky" }, { type: "sun" }] })

beforeAll(async () => {
  st = await import("../src/state")
  d = await import("../src/design")
  addSceneLook()
})
beforeEach(async () => {
  st.state.drafts = {}
  st.applyPreset(SCENE_LOOK, "a", { fresh: true })
  st.state.compare = null
  await nextTick()
})

const snapshot = () => JSON.stringify({ look: st.state.look, desktop: st.state.desktop, base: st.state.basePreset, drafts: st.state.drafts })

describe("composeWallpaper", () => {
  it("refuses a heavy layer under many water layers, fast, and changes nothing", async () => {
    const before = snapshot()
    const stored = saved.get(KEY)
    const t0 = performance.now()
    const r = await d.composeWallpaper(heavyWater)
    expect(performance.now() - t0).toBeLessThan(2000)
    expect(r.ok).toBe(false)
    await nextTick()
    expect(snapshot()).toBe(before)
    expect(saved.get(KEY)).toBe(stored)
  })
  it("a refusal at validation writes nothing back: no save, no new state objects", async () => {
    await nextTick()
    const look = st.state.look
    const desktop = st.state.desktop
    const writes = vi.spyOn(globalThis.localStorage as Storage, "setItem")
    try {
      expect((await d.composeWallpaper(heavyWater)).ok).toBe(false)
      expect((await d.composeWallpaper({ version: 1, layers: Array.from({ length: 9 }, () => ({ type: "blob", rx: 2400, ry: 2400, blur: 300 })) })).ok).toBe(false)
      await nextTick()
      expect(st.state.look).toBe(look)
      expect(st.state.desktop).toBe(desktop)
      expect(writes).not.toHaveBeenCalled()
    } finally {
      writes.mockRestore()
    }
  })
  it("a spec that fails to render leaves the look and storage unchanged", async () => {
    await nextTick()
    const before = snapshot()
    const stored = saved.get(KEY)
    const r = await d.composeWallpaper(sky("boom"))
    expect(r.ok).toBe(false)
    expect((r as { errors?: string[] }).errors?.join()).toContain("boom")
    await nextTick()
    expect(snapshot()).toBe(before)
    expect(saved.get(KEY)).toBe(stored)
  })
  it("a good spec takes and is saved", async () => {
    const r = await d.composeWallpaper(sky())
    expect(r.ok).toBe(true)
    await nextTick()
    expect(st.state.look.wallpaper?.image).toMatch(/^wallpaper-[0-9a-f]{8}\.webp$/)
    expect(JSON.parse(saved.get(KEY)!).look.lab["wallpaper-scene"].layers).toHaveLength(2)
  })
})

describe("the hard raster ceiling", () => {
  // A browser stand-in whose draw takes `drawMs` on a mocked clock.
  let clock = 0
  let drawMs = 0
  let draws = 0
  const cached = new Map<string, Blob>()
  const mem: BitmapStore = { get: async (k) => cached.get(k) ?? null, put: async (k, b) => void cached.set(k, b) }
  const spec = { version: 1, seed: 41, layers: [{ type: "sky" }, { type: "blob" }] }
  // Decodes wait for `gate` when it is set, so a test can act mid-compose.
  let gate: Promise<void> | null = null
  beforeEach(() => {
    resetRefusals()
    cached.clear()
    draws = 0
    gate = null
    setBitmapStore(mem)
    setRasterBackend({
      available: () => true,
      now: () => clock,
      decode: async () => (await gate, {}),
      draw: () => {
        draws++
        clock += drawMs
        return {}
      },
      encode: async () => new Blob(["bitmap"]),
      url: () => "blob:fake",
    })
  })
  afterEach(() => {
    setRasterBackend(null)
    setBitmapStore(null)
    resetRefusals()
  })

  it("rolls a compose back when its raster passes the ceiling, says how long it took, and refuses it at once after", async () => {
    drawMs = RASTER_CEILING_MS + 600
    await nextTick()
    const before = snapshot()
    const stored = saved.get(KEY)
    const r = await d.composeWallpaper(spec)
    expect(r.ok).toBe(false)
    expect((r as { error: string }).error).toContain(`took ${RASTER_CEILING_MS + 600} ms`)
    expect((r as { error: string }).error).toContain("refused for the rest of this page session")
    await nextTick()
    expect(snapshot()).toBe(before)
    expect(saved.get(KEY)).toBe(stored)
    expect(cached.size).toBe(0)
    // Refused for this page session (in memory, never in localStorage), so the next try never draws.
    expect([...saved.keys()].some((k) => k.includes("heavy"))).toBe(false)
    const again = await d.composeWallpaper(spec)
    expect(again.ok).toBe(false)
    expect((again as { error: string }).error).toContain(`took ${RASTER_CEILING_MS + 600} ms`)
    expect(draws).toBe(1)
    // generateLook refuses the same spec without drawing it.
    const g = d.generateLook({ seeds: { base: "#14161c", accent: "#e0a458" }, name: "too-heavy", wallpaperSpec: spec })
    expect(g.ok).toBe(false)
    expect(draws).toBe(1)
  })
  it("keeps a compose under the ceiling, from one draw that fills both bitmaps and the cache", async () => {
    drawMs = RASTER_CEILING_MS - 1
    const r = await d.composeWallpaper(spec)
    expect(r.ok).toBe(true)
    expect(draws).toBe(1)
    expect([...cached.keys()].map((k) => k.split(":")[0]).sort()).toEqual(["baked", "live"])
    await nextTick()
    expect(JSON.parse(saved.get(KEY)!).look.lab["wallpaper-scene"].seed).toBe(41)
  })
  it("discards a compose whose look changed while it rasterized", async () => {
    let open!: () => void
    gate = new Promise((r) => (open = r))
    const p = d.composeWallpaper({ ...spec, seed: 4242 })
    st.applyPreset("linen", "a", { fresh: true })
    await nextTick()
    const linen = JSON.stringify(st.state.look)
    open()
    const r = await p
    expect(r.ok).toBe(false)
    expect((r as { error: string }).error).toContain("the look changed while composing")
    expect(JSON.stringify(st.state.look)).toBe(linen)
  })
  it("returns an error, not a rejection, when rasterizing throws", async () => {
    gate = Promise.reject(new Error("decode failed"))
    gate.catch(() => {})
    const before = JSON.stringify(st.state.look)
    const r = await d.composeWallpaper({ ...spec, seed: 7 })
    expect(r.ok).toBe(false)
    expect((r as { error: string }).error).toContain("the scene failed to rasterize")
    expect(JSON.stringify(st.state.look)).toBe(before)
  })
  it("commits only the latest of two overlapping composes", async () => {
    let open!: () => void
    gate = new Promise((r) => (open = r))
    const a = d.composeWallpaper({ ...spec, seed: 1 })
    const b = d.composeWallpaper({ ...spec, seed: 2 })
    open()
    const [ra, rb] = await Promise.all([a, b])
    expect(ra.ok).toBe(false)
    expect((ra as { error: string }).error).toContain("a later compose replaced this one")
    expect(rb.ok).toBe(true)
    expect(st.state.look.lab?.["wallpaper-scene"]?.seed).toBe(2)
  })
})

describe("generateLook", () => {
  const seeds = { base: "#14161c", accent: "#e0a458", contrast: 65 }
  it("is atomic: a failing wallpaper leaves slot A, the base preset and drafts as they were", async () => {
    st.state.look.title = "edited dusk" // a draft to keep
    await nextTick()
    const before = snapshot()
    const stored = saved.get(KEY)
    const r = d.generateLook({ seeds, name: "harbor", wallpaperSpec: sky("boom") })
    expect(r.ok).toBe(false)
    await nextTick()
    expect(snapshot()).toBe(before)
    expect(saved.get(KEY)).toBe(stored)
  })
  it("refuses the B1 spec before touching anything", () => {
    const before = snapshot()
    expect(d.generateLook({ seeds, name: "harbor", wallpaperSpec: heavyWater }).ok).toBe(false)
    expect(snapshot()).toBe(before)
  })
  it("says what it inherited, and starts clean with from: null", () => {
    const r = d.generateLook({ seeds, name: "harbor" }) as Extract<ReturnType<Design["generateLook"]>, { ok: true }>
    expect(r.ok).toBe(true)
    expect(r.inherited.from).toBe("afterglow")
    // afterglow wears a photo: a generated look never inherits it, so it starts on a color.
    expect(r.inherited.wallpaper).toBe("none")
    expect(st.state.look.wallpaper?.image).toBeUndefined()
    expect(st.state.look.wallpaper?.color).toBe(st.state.look.palette.background)
    const scened = d.generateLook({ seeds, name: "harbor", from: SCENE_LOOK }) as typeof r
    expect(scened.inherited.wallpaper).toBe("base scene")
    expect(r.note).toContain("from: null")
    const clean = d.generateLook({ seeds, name: "harbor", base: null }) as typeof r
    expect(clean.ok).toBe(true)
    expect(clean.from).toBeNull()
    expect(clean.inherited.lab).toEqual([])
    expect(clean.inherited.apps).toEqual([])
    expect(clean.inherited.wallpaper).toBe("none")
    expect(st.state.look.lab?.["wallpaper-scene"]).toBeUndefined()
    expect(st.state.look.name).toBe("harbor")
    expect(d.generateLook({ seeds, name: "harbor", from: SCENE_LOOK, base: "linen" }).ok).toBe(false)
  })
})

describe("a bad spec saved by an earlier build", () => {
  it("falls back cleanly at load: the look comes back without the scene", () => {
    const look = JSON.parse(JSON.stringify(st.state.look))
    look.title = "restored"
    look.lab = { ...(look.lab ?? {}), "wallpaper-scene": heavyWater }
    st.restoreState(JSON.stringify({ look, basePreset: SCENE_LOOK, desktop: st.state.desktop, fidelity: "aspirational", drafts: {} }))
    expect(st.state.look.title).toBe("restored")
    expect(st.state.look.lab?.["wallpaper-scene"]).toBeUndefined()
  })
  it("drops a scene the old blur-only model let through and this one prices over the budget", () => {
    // The reviewer's B-2b spec: valid before (2.3 passes), 7 s to compose.
    const W = { type: "water", y: 0.3, mirror: 1, ripple: 2 }
    const pattern22 = { version: 1, layers: [...Array.from({ length: 22 }, () => ({ type: "pattern", step: 4, size: 30, fade: "center" })), W, W] }
    const look = JSON.parse(JSON.stringify(st.state.look))
    look.title = "restored-heavy"
    look.lab = { ...(look.lab ?? {}), "wallpaper-scene": pattern22 }
    st.restoreState(JSON.stringify({ look, basePreset: SCENE_LOOK, desktop: st.state.desktop, fidelity: "aspirational", drafts: {} }))
    expect(st.state.look.title).toBe("restored-heavy")
    expect(st.state.look.lab?.["wallpaper-scene"]).toBeUndefined()
  })
})
