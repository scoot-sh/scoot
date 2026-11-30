// The page with GL layers: a browser without WebGL2 gets one clear refusal
// from every entry point and nothing changes; with WebGL2, a compose draws
// the bitmaps first and counts their draws toward the hard raster ceiling.
import { nextTick } from "vue"
import { afterEach, beforeAll, beforeEach, describe, expect, it } from "vitest"
import { RASTER_CEILING_MS, resetRefusals, setBitmapStore, setRasterBackend, type BitmapStore } from "../src/scene/raster"
import { NO_WEBGL, setGlDrawer } from "../src/wallpaper/gl/bitmaps"
import type { GlJob } from "../src/wallpaper/gl/jobs"

const saved = new Map<string, string>()
;(globalThis as { localStorage?: unknown }).localStorage = {
  getItem: (k: string) => saved.get(k) ?? null,
  setItem: (k: string, v: string) => void saved.set(k, v),
  removeItem: (k: string) => void saved.delete(k),
}

let d: typeof import("../src/design")
let st: typeof import("../src/state")
let lab: typeof import("../src/agent").lab
beforeAll(async () => {
  // agent.ts publishes itself on `window` and registers WebMCP tools on `document`.
  const g = globalThis as unknown as { window?: unknown; document?: unknown }
  g.window ??= globalThis
  g.document ??= {}
  st = await import("../src/state")
  d = await import("../src/design")
  lab = (await import("../src/agent")).lab
})

const glScene = { version: 1, seed: 3, layers: [{ type: "sky" }, { type: "sun" }, { type: "terrain3d", detail: 64 }] }
const svgScene = { version: 1, seed: 3, layers: [{ type: "sky" }, { type: "sun" }] }
const snapshot = () => JSON.stringify({ look: st.state.look, desktop: st.state.desktop })
let drawn: GlJob[] = []
let glMs = 0

beforeEach(async () => {
  drawn = []
  glMs = 0
  st.state.drafts = {}
  st.applyPreset("afterglow", "a", { fresh: true })
  st.state.compare = null
  await nextTick()
})
afterEach(() => setGlDrawer(null))

describe("a browser without WebGL2", () => {
  beforeEach(() => setGlDrawer(async (j) => (drawn.push(j), { url: "data:,", ms: 0 }), false))
  it("is told by validateWallpaper, composeWallpaper and generateLook, and nothing changes", async () => {
    const before = snapshot()
    const v = lab.validateWallpaper(glScene)
    expect(v.ok).toBe(false)
    expect((v as { errors: string[] }).errors).toEqual([NO_WEBGL])
    const c = await d.composeWallpaper(glScene)
    expect(c).toMatchObject({ ok: false, error: NO_WEBGL })
    const g = d.generateLook({ seeds: { base: "#14161c", accent: "#e0a458", contrast: 60 }, name: "nogl", wallpaperSpec: glScene })
    expect(g).toMatchObject({ ok: false, error: NO_WEBGL })
    await nextTick()
    expect(snapshot()).toBe(before)
    expect(drawn).toEqual([])
  })
  it("still takes a scene without GL layers", async () => {
    expect(lab.validateWallpaper(svgScene).ok).toBe(true)
    expect((await d.composeWallpaper(svgScene)).ok).toBe(true)
  })
  it("lists the library's scenes and says this page has no WebGL", () => {
    const r = lab.listScenes()
    expect(r.webgl).toBe(false)
    expect(r.scenes.filter((s) => s.origin === "library" && s.gl).length).toBeGreaterThanOrEqual(2)
    const first = r.scenes.find((s) => s.origin === "library")!
    expect(lab.presetScene(first.name)).toMatchObject({ ok: true, origin: "library" })
  })
})

describe("composing a GL scene in a browser with WebGL2", () => {
  let clock = 0
  const cached = new Map<string, Blob>()
  const mem: BitmapStore = { get: async (k) => cached.get(k) ?? null, put: async (k, b) => void cached.set(k, b) }
  beforeEach(() => {
    resetRefusals()
    cached.clear()
    setBitmapStore(mem)
    setRasterBackend({
      available: () => true,
      now: () => clock,
      decode: async () => ({}),
      draw: () => ((clock += 100), {}),
      encode: async () => new Blob(["bitmap"]),
      url: () => "blob:fake",
    })
    setGlDrawer(async (j) => (drawn.push(j), { url: `data:image/webp;base64,${j.seed}`, ms: glMs }), true)
  })
  afterEach(() => {
    setRasterBackend(null)
    setBitmapStore(null)
    resetRefusals()
  })
  it("draws each GL layer once at the output size, then applies the scene", async () => {
    const r = await d.composeWallpaper(glScene)
    expect(r.ok).toBe(true)
    expect(drawn).toHaveLength(1)
    expect(drawn[0]).toMatchObject({ kind: "terrain3d", w: 1920, h: 1080 })
    await nextTick()
    expect(st.state.look.lab?.["wallpaper-scene"]?.layers).toHaveLength(3)
  })
  it("counts the GL draws toward the ceiling: over it, nothing changes and the spec is refused", async () => {
    glMs = RASTER_CEILING_MS
    const before = snapshot()
    const r = await d.composeWallpaper({ ...glScene, seed: 77 })
    expect(r.ok).toBe(false)
    expect((r as { error: string }).error).toContain("too slow to rasterize")
    await nextTick()
    expect(snapshot()).toBe(before)
  })
  it("reports a GL layer that fails to draw, and changes nothing", async () => {
    setGlDrawer(async () => {
      throw new Error("context lost")
    }, true)
    const before = snapshot()
    const r = await d.composeWallpaper({ ...glScene, seed: 78 })
    expect(r).toMatchObject({ ok: false })
    expect((r as { error: string }).error).toContain("context lost")
    await nextTick()
    expect(snapshot()).toBe(before)
  })
})
