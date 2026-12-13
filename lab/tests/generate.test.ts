// The wallpaper generator (src/generate.ts, the Generate tab and
// lab.generateScene): styles, terrain, seeds against the shipped looks, the
// refusals it must show as reasons, keeping a variant, and exporting slot B.
import { nextTick } from "vue"
import { afterEach, beforeAll, beforeEach, describe, expect, it } from "vitest"
import { RASTER_CEILING_MS, resetRefusals, setBitmapStore, setRasterBackend, type BitmapStore } from "../src/scene/raster"
import { NO_WEBGL, setGlDrawer } from "../src/wallpaper/gl/bitmaps"
import { LIGHT_KEYS } from "../src/wallpaper/gl/light"
import { specFile, type SceneSpec } from "../src/wallpaper/spec"
import { addFixtureSceneLook, addSceneLook, SCENE_LOOK, SECOND_SCENE_LOOK } from "./scene-look"

const saved = new Map<string, string>()
;(globalThis as { localStorage?: unknown }).localStorage = {
  getItem: (k: string) => saved.get(k) ?? null,
  setItem: (k: string, v: string) => void saved.set(k, v),
  removeItem: (k: string) => void saved.delete(k),
}

let g: typeof import("../src/generate")
let d: typeof import("../src/design")
let st: typeof import("../src/state")
let lab: typeof import("../src/agent").lab
let presets: typeof import("../src/tokens/presets")
let loop: typeof import("../src/critique/loop")
beforeAll(async () => {
  const w = globalThis as unknown as { window?: unknown; document?: unknown }
  w.window ??= globalThis
  w.document ??= {}
  st = await import("../src/state")
  d = await import("../src/design")
  g = await import("../src/generate")
  lab = (await import("../src/agent")).lab
  presets = await import("../src/tokens/presets")
  loop = await import("../src/critique/loop")
  // The shipped looks wear photos: two catalog looks that wear scenes stand in.
  addSceneLook(SCENE_LOOK)
  addSceneLook(SECOND_SCENE_LOOK)
  // The lab ships no library scene: the scenes these tests need (a pixel
  // filter, a flat subject, WebGL terrain) come as looks' own.
  for (const scene of ["pixel-dusk", "flat-planet", "snowfield"]) addFixtureSceneLook(scene)
})

beforeEach(async () => {
  st.state.drafts = {}
  st.applyPreset(SCENE_LOOK, "a", { fresh: true })
  st.state.compare = null
  await nextTick()
})
afterEach(() => setGlDrawer(null))

const sceneOf = (name: string) => presets.presetByName(name)!.look.lab!["wallpaper-scene"]! as SceneSpec
const types = (s: SceneSpec) => s.layers.map((l) => l.type)
const ok = <T extends { ok: boolean }>(r: T) => {
  expect(r.ok, JSON.stringify(r)).toBe(true)
  return r as Extract<T, { ok: true }>
}

describe("start scenes", () => {
  it("lists the slot's own scene and each look's, marking WebGL and terrain", () => {
    const list = g.startScenes("a")
    expect(list.some((s) => s.origin === "library")).toBe(false)
    expect(list[0]).toMatchObject({ value: "current", origin: "current" })
    expect(list.some((s) => s.origin === "look" && s.value === SECOND_SCENE_LOOK)).toBe(true)
    const terrain = list.filter((s) => s.terrain)
    expect(terrain.length).toBeGreaterThan(0)
    expect(terrain.every((s) => s.gl)).toBe(true)
    expect(new Set(list.map((s) => s.value)).size).toBe(list.length)
  })
  it("refuses slot b's own scene while compare is off, and an unknown name", () => {
    expect(g.startSpec("current", "b")).toMatchObject({ ok: false, error: "no look B: turn compare on first" })
    expect(g.startSpec("nope", "a")).toMatchObject({ ok: false })
    expect(g.startSpec(42, "a")).toMatchObject({ ok: false })
  })
  it("hands back a copy: changing it leaves the look's scene alone", () => {
    const s = g.startSpec(SECOND_SCENE_LOOK, "a") as SceneSpec
    s.layers.length = 0
    expect(sceneOf(SECOND_SCENE_LOOK).layers.length).toBeGreaterThan(0)
  })
})

describe("styles", () => {
  it("own leaves the scene as it is", () => {
    const s = sceneOf(SCENE_LOOK)
    expect(g.restyle(s, "own")).toBe(s)
  })
  it("duotone, lineart and pixel replace the scene's own filters with theirs, so styles never stack", () => {
    const pixelDusk = g.startSpec("pixel-dusk", "a") as SceneSpec
    expect(types(pixelDusk)).toContain("pixelate")
    for (const [style, filter] of [["duotone", "duotone"], ["lineart", "outline"], ["pixel", "pixelate"]] as const) {
      const r = g.restyle(pixelDusk, style) as SceneSpec
      expect(types(r).filter((t) => ["duotone", "pixelate", "outline"].includes(String(t))), style).toEqual([filter])
      expect(r.layers.at(-1)!.type, style).toBe(filter)
      const v = lab.validateWallpaper(r)
      expect(v.ok, `${style}: ${JSON.stringify(v)}`).toBe(true)
    }
  })
  it("flat keeps the subjects over two flat fills", () => {
    const r = g.restyle(sceneOf(SCENE_LOOK), "flat") as SceneSpec
    expect(types(r).slice(0, 2)).toEqual(["fill", "fill"])
    expect(types(r).slice(2).every((t) => ["sun", "crescent", "emblem", "peak", "spires", "building", "skyline", "bridge", "shadowed"].includes(String(t)))).toBe(true)
    expect(r.name).toMatch(/\(flat\)$/)
    expect(lab.validateWallpaper(r).ok).toBe(true)
  })
  it("flat refuses a scene with no subject, saying why", () => {
    const r = g.restyle({ version: 1, seed: 1, grain: 0, horizon: 0.7, pin: {}, layers: [{ type: "sky" }, { type: "ridges" }] } as SceneSpec, "flat")
    expect(r).toMatchObject({ ok: false })
    expect((r as { error: string }).error).toContain("has none")
  })
  it("names each style's recipe from the catalog", () => {
    for (const s of g.STYLES) expect(g.styleRecipe(s).length, s).toBeGreaterThan(10)
    expect(g.styleRecipe("pixel")).toContain("pixelate")
  })
})

describe("terrain shape and hour", () => {
  const terrain = (extra: Record<string, unknown>): SceneSpec => ({ version: 1, seed: 1, grain: 0, horizon: 0.7, pin: {}, layers: [{ type: "sky" }, { type: "terrain3d", ...extra }] }) as SceneSpec
  it("a new shape drops the params another shape owns and the amp", () => {
    const r = g.relight(terrain({ shape: "dunes", wind: 30, wavelength: 10, amp: 2 }), { shape: "mesas" })
    expect(r.layers[1]).toEqual({ type: "terrain3d", shape: "mesas" })
  })
  it("mountains carries no shape key; the same shape changes nothing", () => {
    expect(g.relight(terrain({ shape: "mesas", terraces: 4 }), { shape: "mountains" }).layers[1]).toEqual({ type: "terrain3d" })
    expect(g.relight(terrain({ shape: "dunes", amp: 2 }), { shape: "dunes" }).layers[1]).toEqual({ type: "terrain3d", shape: "dunes", amp: 2 })
  })
  it("hour day drops the light params it refuses", () => {
    const lit = Object.fromEntries(LIGHT_KEYS.map((k) => [k, 0.5]))
    expect(g.relight(terrain({ hour: "golden", ...lit }), { hour: "day" }).layers[1]).toEqual({ type: "terrain3d" })
    expect(g.relight(terrain({}), { hour: "blue" }).layers[1]).toEqual({ type: "terrain3d", hour: "blue" })
  })
  it("generateScene refuses shape and hour for a scene without terrain", () => {
    expect(g.generateScene({ from: SECOND_SCENE_LOOK, hour: "golden" })).toMatchObject({ ok: false, error: expect.stringContaining("no") })
  })
  it("every terrain scene takes every shape and hour", () => {
    setGlDrawer(async () => ({ url: "data:,", ms: 0 }), true)
    const terrains = g.startScenes("a").filter((x) => x.terrain && x.origin === "look")
    expect(terrains.length).toBeGreaterThan(0)
    for (const s of terrains)
      for (const shape of ["mountains", "dunes", "mesas", "snowfield"])
        for (const hour of ["day", "golden", "blue"]) {
          const r = g.generateScene({ from: s.value, shape, hour })
          // A combination may cost more than the budget; then the reason names it.
          if (!r.ok) expect((r as { errors?: string[] }).errors?.join(" ") ?? "", `${s.value} ${shape} ${hour}`).toMatch(/budget|too slow|too heavy/)
        }
  })
})

describe("the generated spec and its refusals", () => {
  it("validates the result and reports its cost; applies nothing", async () => {
    const before = JSON.stringify(st.state.look)
    const r = ok(g.generateScene({ from: "current", style: "duotone", seed: 99 }))
    expect(r.spec.seed).toBe(99)
    expect(r.raster).toBeGreaterThan(0)
    expect(r.twin).toBeNull()
    await nextTick()
    expect(JSON.stringify(st.state.look)).toBe(before)
  })
  it("checks its arguments", () => {
    for (const o of [{}, { from: SECOND_SCENE_LOOK, spec: {} }, { from: SECOND_SCENE_LOOK, style: "watercolor" }, { from: SECOND_SCENE_LOOK, seed: -1 }, { from: SECOND_SCENE_LOOK, seed: 1.5 }, { from: SECOND_SCENE_LOOK, slot: "c" }, { from: SECOND_SCENE_LOOK, shape: "cliffs" }])
      expect(g.generateScene(o as never).ok, JSON.stringify(o)).toBe(false)
    expect(g.generateScene("x" as never).ok).toBe(false)
  })
  it("a scene over the raster budget is refused with the budget as the reason", () => {
    const W = { type: "water", y: 0.3, mirror: 1, ripple: 2 }
    const heavy = { version: 1, layers: [...Array.from({ length: 22 }, () => ({ type: "pattern", step: 4, size: 30, fade: "center" })), W, W] }
    const r = g.generateScene({ spec: heavy })
    expect(r.ok).toBe(false)
    expect((r as { errors: string[] }).errors.join(" ")).toContain("the budget is")
  })
  it("a keep-clear refusal is the reason, not a silent failure", () => {
    const r = g.generateScene({ spec: { version: 1, layers: [{ type: "sky" }, { type: "sun", x: 0.8, y: 0.02, r: 120 }] } })
    expect(r.ok).toBe(false)
    expect((r as { errors: string[] }).errors.join(" ")).toMatch(/bar/)
  })
  it("a WebGL-only scene without WebGL2 says so", () => {
    setGlDrawer(async () => ({ url: "data:,", ms: 0 }), false)
    const gl = g.startScenes("a").find((s) => s.gl && s.origin === "look")!
    expect(g.generateScene({ from: gl.value })).toEqual({ ok: false, error: NO_WEBGL })
    expect(g.generateScene({ from: SECOND_SCENE_LOOK }).ok).toBe(true)
  })
})

describe("seeds against the shipped looks", () => {
  it("a variant on a shipped look's own scene and seed is that look's wallpaper", () => {
    const seed = sceneOf(SCENE_LOOK).seed
    expect(ok(g.generateScene({ from: SCENE_LOOK, seed })).twin).toBe(SCENE_LOOK)
    expect(ok(g.generateScene({ from: SCENE_LOOK, seed: seed + 1 })).twin).toBeNull()
    // Restyled, it is a new picture whatever the seed.
    expect(ok(g.generateScene({ from: SCENE_LOOK, seed, style: "duotone" })).twin).toBeNull()
    // The name is not the picture: renamed, the same scene is still the look's.
    expect(g.shippedTwin({ ...sceneOf(SCENE_LOOK), name: "Mine" })).toBe(SCENE_LOOK)
  })
  it("shuffle never deals a shipped look's seed for its scene, nor a seed twice", () => {
    const spec = sceneOf(SCENE_LOOK)
    // A rigged source: the first draws land on the look's own seed.
    const twin = (spec.seed - 0.5) / (g.SHUFFLE_MAX - 1)
    const draws = [twin, twin, 0.5, 0.5, 0.25, 0.75, 0.1]
    // Unrigged, the first draw would deal exactly that seed.
    expect(g.shuffleSeeds({ ...spec, layers: [...spec.layers, { type: "duotone" }] }, 1, () => twin)).toEqual([spec.seed])
    let i = 0
    const seeds = g.shuffleSeeds(spec, 4, () => draws[i++ % draws.length]!)
    expect(seeds).not.toContain(spec.seed)
    expect(new Set(seeds).size).toBe(seeds.length)
    expect(seeds.length).toBe(4)
  })
  it("shuffle ends with fewer seeds rather than hang on a source that repeats", () => {
    expect(g.shuffleSeeds(sceneOf(SECOND_SCENE_LOOK), 8, () => 0.3)).toHaveLength(1)
    expect(g.shuffleSeeds(sceneOf(SECOND_SCENE_LOOK), 0)).toEqual([])
  })
  it("a run of seeds stays within 0 to the largest seed", () => {
    expect(g.seedRun(5, 4)).toEqual([5, 6, 7, 8])
    expect(g.seedRun(g.SEED_MAX, 4)).toEqual([g.SEED_MAX - 3, g.SEED_MAX - 2, g.SEED_MAX - 1, g.SEED_MAX])
    expect(g.seedRun(-3, 2)).toEqual([0, 1])
    expect(g.seedRun(Number.NaN, 1)).toEqual([0])
    expect(g.seedRun(1, 99)).toHaveLength(8)
  })
})

describe("one parameter", () => {
  it("lists composition, horizon, grain and each layer's numeric and enum params", () => {
    const c = g.paramChoices(sceneOf(SCENE_LOOK))
    expect(c.slice(0, 3).map((x) => x.id)).toEqual(["composition", "horizon", "grain"])
    expect(c.some((x) => x.param.layer !== undefined)).toBe(true)
    // Every listed choice makes a sweep lab.sweep takes.
    const { sweepVariants } = loop
    for (const x of c) expect(sweepVariants({ spec: sceneOf(SCENE_LOOK), param: { ...x.param, values: g.spreadValues(x, 2) } }).ok, x.id).toBe(true)
  })
  it("spreads values over a range, ends included, and dedupes whole numbers", () => {
    expect(g.spreadValues({ id: "h", label: "", param: { key: "horizon" }, range: { min: 0.4, max: 0.8, int: false } }, 3)).toEqual([0.4, 0.6, 0.8])
    expect(g.spreadValues({ id: "n", label: "", param: { key: "n", layer: 0 }, range: { min: 1, max: 3, int: true } }, 8)).toEqual([1, 2, 3])
    expect(g.spreadValues({ id: "c", label: "", param: { key: "composition" }, range: { options: ["left", "center", "right"] } }, 2)).toEqual(["left", "center"])
  })
  it("parses typed values and refuses none or too many", () => {
    expect(g.parseValues("1, 2.5, .5, left")).toEqual([1, 2.5, 0.5, "left"])
    expect(typeof g.parseValues(" , ")).toBe("string")
    expect(typeof g.parseValues("1,2,3,4,5,6,7,8,9")).toBe("string")
  })
})

describe("lab.sweep's palette", () => {
  it("is checked like generateFromSeeds' seeds, before anything draws", async () => {
    const spec = sceneOf(SECOND_SCENE_LOOK)
    expect(await lab.sweep({ spec, seeds: [1], palette: { base: "nope", accent: "#e8b04a" } })).toEqual({ ok: false, error: "palette.base must be #rrggbb" })
    expect(await lab.sweep({ spec, seeds: [1], palette: { base: "#1b2a2f", accent: "#e8b04a", contrast: 5 } })).toEqual({ ok: false, error: "palette.contrast must be a number 30 to 100" })
    // A good palette goes on to the next check (this runtime has no canvas).
    expect(await lab.sweep({ spec, seeds: [1], palette: { base: "#1b2a2f", accent: "#e8b04a" } })).toEqual({ ok: false, error: "needs a browser" })
  })
  it("seededLook repaints a copy and leaves the look alone", () => {
    const before = JSON.stringify(st.state.look)
    const look = d.seededLook({ base: "#1b2a2f", accent: "#e8b04a" }, st.state.look)
    expect(look.palette.background).toBe("#1b2a2f")
    expect(look.wallpaper).toEqual({ ...st.state.look.wallpaper, fill: look.palette.background, glow: look.palette.accent })
    expect(JSON.stringify(st.state.look)).toBe(before)
  })
})

describe("keeping a variant", () => {
  let clock = 0
  let drawMs = 100
  const cached = new Map<string, Blob>()
  const mem: BitmapStore = { get: async (k) => cached.get(k) ?? null, put: async (k, b) => void cached.set(k, b) }
  beforeEach(() => {
    resetRefusals()
    cached.clear()
    drawMs = 100
    setBitmapStore(mem)
    setRasterBackend({ available: () => true, now: () => clock, decode: async () => ({}), draw: () => ((clock += drawMs), {}), encode: async () => new Blob(["bitmap"]), url: () => "blob:fake" })
  })
  afterEach(() => {
    setRasterBackend(null)
    setBitmapStore(null)
    resetRefusals()
  })
  const spec = () => ok(g.generateScene({ from: SECOND_SCENE_LOOK, style: "duotone", seed: 4242 })).spec

  it("composes the variant into the slot, repainted from the seeds first", async () => {
    const r = await g.keepVariant(spec(), "a", { base: "#1b2a2f", accent: "#e8b04a", contrast: 60 })
    expect(r.ok, JSON.stringify(r)).toBe(true)
    await nextTick()
    expect(st.state.look.palette.background).toBe("#1b2a2f")
    expect(st.state.look.lab?.["wallpaper-scene"]?.seed).toBe(4242)
    expect(st.state.look.wallpaper?.image).toBe((r as { file: string }).file)
  })
  it("over the 2 s ceiling nothing changes, the seeds' repaint included, and the reason says so", async () => {
    drawMs = RASTER_CEILING_MS + 1
    const before = JSON.stringify(st.state.look)
    const r = await g.keepVariant(spec(), "a", { base: "#1b2a2f", accent: "#e8b04a" })
    expect(r.ok).toBe(false)
    expect((r as { error: string }).error).toContain(`${RASTER_CEILING_MS} ms ceiling`)
    await nextTick()
    expect(JSON.stringify(st.state.look)).toBe(before)
  })
  it("slot b needs compare on, and keeps into slot b alone", async () => {
    expect(await g.keepVariant(spec(), "b")).toMatchObject({ ok: false, error: "no look B: turn compare on first" })
    lab.compare("linen")
    const a = JSON.stringify(st.state.look)
    const r = await g.keepVariant(spec(), "b")
    expect(r.ok, JSON.stringify(r)).toBe(true)
    await nextTick()
    expect(st.state.compare?.look.lab?.["wallpaper-scene"]?.seed).toBe(4242)
    expect(JSON.stringify(st.state.look)).toBe(a)
  })
})

describe("exporting slot b", () => {
  it("renders slot b's own scene, not slot a's", async () => {
    lab.compare(SECOND_SCENE_LOOK)
    const asked: unknown[] = []
    const file = (async (o: unknown) => (asked.push(o), { ok: true, name: "x.webp", type: "webp", dataUrl: "data:image/webp;base64,AAAA", width: 1920, height: 1080 })) as typeof d.wallpaperFile
    const b = await d.wallpaperBytes("b", file)
    expect(b.ok, JSON.stringify(b)).toBe(true)
    expect(asked).toEqual([{ type: "webp", width: 1920, slot: "b" }])
    expect((b as { name: string }).name).toBe(st.state.compare!.look.wallpaper!.image)
    await d.wallpaperBytes("a", file)
    expect(asked[1]).toMatchObject({ slot: "a" })
  })
})

describe("a seeded look carries none of its base look's colors", () => {
  const hexes = (text: string) => new Set((text.match(/#[0-9a-fA-F]{6}\b/g) ?? []).map((h) => h.toLowerCase()))
  it("the wallpaper's fill and glow follow the seeds", () => {
    const look = d.seededLook({ base: "#1b2a2f", accent: "#e8b04a" }, st.state.look)
    expect(look.wallpaper?.fill).toBe(look.palette.background)
    expect(look.wallpaper?.glow).toBe(look.palette.accent)
  })
  // afterglow and linen wear photos: an image is kept as it is, never redrawn (the next test).
  const shipped = () => presets.PRESETS.filter((p) => p.origin === "shipped" && p.look.lab?.["wallpaper-scene"])
  const pinsOf = (spec: SceneSpec | undefined) => Object.values(spec?.pin ?? {}).map((h) => String(h).toLowerCase())
  it("for every shipped look: seeded and exported with no Keep, the bundle ships the scene redrawn, not the base's file", async () => {
    expect(shipped().length).toBeGreaterThan(0)
    for (const base of shipped()) {
      st.applyPreset(base.name, "a", { fresh: true })
      const scene = base.look.lab?.["wallpaper-scene"] as SceneSpec | undefined
      expect(scene, `${base.name} ships a scene`).toBeDefined()
      // A look that sets a cursor accent and body hex of its own (no shipped look does yet).
      const bp = base.look.palette
      st.state.look.cursor = { ...st.state.look.cursor, accent: bp.accent!, body: bp.foreground! }
      const before = d.exportBundle("a") as { ok: true; wallpaper: string }
      // The base names its shipped file, which the stage shows as it is.
      expect(before.wallpaper, base.name).toBe(base.look.wallpaper?.image)
      expect(d.showsScene(st.state.look, base.name), base.name).toBe(true)
      const r = await lab.generateFromSeeds({ base: "#1b2a2f", accent: "#e8b04a", contrast: 65 })
      expect(r.ok, JSON.stringify(r)).toBe(true)
      expect((r as { wallpaper: { ok: boolean } }).wallpaper.ok, base.name).toBe(true)
      await nextTick()
      expect(st.state.look.cursor.accent, base.name).toBe(st.state.look.palette.accent)
      expect(st.state.look.cursor.body, base.name).toBe(st.state.look.palette.foreground)
      const b = d.exportBundle("a") as { ok: true; toml: string; scene: string; wallpaper: string; wallpaperFile: { name: string } | null }
      // Rendered from the slot's scene in the seeded palette, never the base's baked file.
      expect(b.wallpaper, base.name).not.toBe(before.wallpaper)
      expect(b.wallpaperFile?.name, base.name).toBe(b.wallpaper)
      const exported = JSON.parse(b.scene) as SceneSpec
      expect(Object.keys(exported.pin ?? {}), base.name).toEqual([])
      // Named for the look once it is not the base's own picture (a pinned scene unpinned
      // is another picture; an unpinned one is still the base's scene, under the base's name).
      if (Object.keys(scene!.pin ?? {}).length) {
        expect(exported.name, base.name).toBe(st.state.look.title)
        expect(exported.description, base.name).toBeUndefined()
      } else expect(exported.name, base.name).toBe(scene!.name)
      expect(b.wallpaper, base.name).toBe(specFile(exported))
      const theirs = new Set([...hexes(base.source), ...pinsOf(scene)])
      expect([...hexes(b.toml), ...hexes(b.scene)].filter((h) => theirs.has(h)), base.name).toEqual([])
    }
  })
  it("a renamed look names its exported scene, and the file follows the name", async () => {
    await lab.generateFromSeeds({ base: "#1b2a2f", accent: "#e8b04a" })
    expect(lab.setTokens({ name: "my-look", title: "My look" }).ok).toBe(true)
    const b = d.exportBundle("a") as { ok: true; toml: string; scene: string; wallpaper: string; wallpaperFile: { name: string } }
    const exported = JSON.parse(b.scene) as SceneSpec
    expect(exported.name).toBe("My look")
    expect(exported.description).toBeUndefined()
    expect(b.wallpaper).toBe(specFile(exported))
    expect(b.wallpaperFile.name).toBe(b.wallpaper)
    expect(b.toml).toContain(`image = "${b.wallpaper}"`)
    // The slot itself is untouched: only the export is named.
    expect(st.state.look.wallpaper?.image).toBe(specFile(st.state.look.lab!["wallpaper-scene"]!))
  })
  it("a shipped look exported as it is keeps its scene's own name and description", () => {
    const b = d.exportBundle("a") as { ok: true; scene: string; wallpaper: string }
    expect(JSON.parse(b.scene)).toMatchObject({ name: sceneOf(SCENE_LOOK).name, description: sceneOf(SCENE_LOOK).description })
    expect(b.wallpaper).toBe("wallpaper.webp")
  })
  it("an uploaded photo on a scene look is kept, says so, and is what the export ships", async () => {
    const jpeg = "data:image/jpeg;base64,/9j/4AAQSkZJRg=="
    st.state.uploads["beach.jpg"] = jpeg
    expect(lab.setTokens({ "wallpaper.image": "beach.jpg" }).ok).toBe(true)
    expect(st.state.look.lab?.["wallpaper-scene"]).toBeDefined()
    expect(d.showsScene(st.state.look, SCENE_LOOK)).toBe(false)
    const r = await lab.generateFromSeeds({ base: "#1b2a2f", accent: "#e8b04a" })
    expect(r).toMatchObject({ ok: true, wallpaper: null })
    expect((r as { wallpaperNote: string }).wallpaperNote).toMatch(/beach\.jpg is an image, not a scene, so it is kept/)
    expect(st.state.look.wallpaper?.image).toBe("beach.jpg")
    expect(st.state.look.palette.background).toBe("#1b2a2f")
    const b = d.exportBundle("a") as { ok: true; wallpaper: string; wallpaperFile: unknown }
    expect(b.wallpaper).toBe("beach.jpg")
    // The photo's own bytes, not the scene rendered under the photo's name.
    expect(b.wallpaperFile).toBeNull()
    const bytes = await d.wallpaperBytes("a", (async () => ({ ok: false, error: "the scene must not render" })) as never)
    expect(bytes.ok, JSON.stringify(bytes)).toBe(true)
    expect((bytes as { data: Uint8Array }).data).toEqual(Uint8Array.from(atob(jpeg.split(",")[1]!), (c) => c.charCodeAt(0)))
  })
  it("a photo uploaded under the base file's name is not the base's scene", () => {
    st.state.uploads["wallpaper.webp"] = "data:image/webp;base64,AAAA"
    try {
      expect(d.showsScene(st.state.look, SCENE_LOOK)).toBe(false)
    } finally {
      delete st.state.uploads["wallpaper.webp"]
    }
    expect(d.showsScene(st.state.look, SCENE_LOOK)).toBe(true)
  })
  it("a solid-color wallpaper stays a solid color, in the new background, and is not replaced by the scene", async () => {
    expect(lab.setTokens({ "wallpaper.color": "#336699" }).ok).toBe(true)
    expect(d.showsScene(st.state.look, SCENE_LOOK)).toBe(false)
    const r = await lab.generateFromSeeds({ base: "#1b2a2f", accent: "#e8b04a" })
    expect(r).toMatchObject({ ok: true, wallpaper: null })
    expect((r as { wallpaperNote: string }).wallpaperNote).toMatch(/solid color, so it stays one/)
    expect(st.state.look.wallpaper?.color).toBe("#1b2a2f")
    expect(st.state.look.wallpaper?.image).toBeUndefined()
    const b = d.exportBundle("a") as { ok: true; toml: string; wallpaperFile: unknown }
    expect(b.wallpaperFile).toBeNull()
    expect(b.toml).not.toContain("#336699")
  })
  it('a cursor accent of "none" stays none', () => {
    const look = d.seededLook({ base: "#1b2a2f", accent: "#e8b04a" }, { ...st.state.look, cursor: { ...st.state.look.cursor, accent: "none", body: "#f4f1ea" } })
    expect(look.cursor.accent).toBe("none")
    // A light body on a dark look stays on the light side.
    expect(look.cursor.body).toBe(look.palette.foreground)
  })
  it("a redraw that is refused keeps the old picture, repaints the colors, and gives the reason", async () => {
    setGlDrawer(async () => ({ url: "data:,", ms: 0 }), true)
    const gl = g.startScenes("a").find((s) => s.gl && s.origin === "look")!
    const spec = ok(g.generateScene({ from: gl.value })).spec
    expect((await d.composeWallpaper(spec, "a")).ok).toBe(true)
    setGlDrawer(async () => ({ url: "data:,", ms: 0 }), false)
    const image = st.state.look.wallpaper?.image
    expect(image).toBe(specFile(spec))
    const r = await lab.generateFromSeeds({ base: "#1b2a2f", accent: "#e8b04a" })
    expect(r.ok).toBe(true)
    expect((r as { wallpaperNote: string }).wallpaperNote).toBe(`the wallpaper keeps its old picture: ${NO_WEBGL}`)
    expect(st.state.look.wallpaper?.image).toBe(image)
    expect(st.state.look.palette.background).toBe("#1b2a2f")
  })
  it("reseeding slots a and b at once redraws both", async () => {
    lab.compare(SCENE_LOOK)
    const [a, b] = await Promise.all([
      lab.generateFromSeeds({ base: "#1b2a2f", accent: "#e8b04a" }, "a"),
      lab.generateFromSeeds({ base: "#2a1b2f", accent: "#4ae8b0" }, "b"),
    ])
    expect((a as { wallpaper: { ok: boolean } | null }).wallpaper?.ok, JSON.stringify(a)).toBe(true)
    expect((b as { wallpaper: { ok: boolean } | null }).wallpaper?.ok, JSON.stringify(b)).toBe(true)
    for (const slot of ["a", "b"] as const) {
      const e = d.exportBundle(slot) as { ok: true; wallpaper: string; scene: string }
      expect(e.wallpaper, slot).not.toBe("wallpaper.webp")
      expect(JSON.parse(e.scene).pin ?? {}, slot).toEqual({})
    }
  })
  it("of two composes into one slot, only the later commits", async () => {
    const [first, second] = await Promise.all([d.composeWallpaper(sceneOf(SECOND_SCENE_LOOK), "a"), d.composeWallpaper(sceneOf(SECOND_SCENE_LOOK), "a")])
    expect(first).toMatchObject({ ok: false, error: "a later compose replaced this one; nothing changed" })
    expect(second.ok).toBe(true)
  })
  it("for every shipped look: the exported look.toml and a generated scene name no hex of the base's", async () => {
    for (const base of shipped()) {
      st.applyPreset(base.name, "a", { fresh: true })
      const theirs = new Set([...hexes(base.source), ...pinsOf(base.look.lab?.["wallpaper-scene"] as SceneSpec | undefined)])
      expect((await lab.generateFromSeeds({ base: "#1b2a2f", accent: "#e8b04a", contrast: 65 })).ok).toBe(true)
      const from = base.look.lab?.["wallpaper-scene"] ? "current" : "flat-planet"
      // The Generate tab's choice on a repainted look: its pins do not fit, so they drop.
      expect(g.pinsFit(from, "a"), base.name).toBe(false)
      const spec = ok(g.generateScene({ from, style: "own", pins: "drop", seed: 7 })).spec
      st.state.look.lab = { ...st.state.look.lab, "wallpaper-scene": spec }
      const b = d.exportBundle("a") as { ok: true; toml: string; scene: string }
      const left = [...hexes(b.toml), ...hexes(b.scene)].filter((h) => theirs.has(h))
      expect(left, base.name).toEqual([])
    }
  })
  it("a photo look's picture is kept as it is when seeded: only a scene can be redrawn", async () => {
    for (const name of ["afterglow", "linen"]) {
      st.applyPreset(name, "a", { fresh: true })
      const r = (await lab.generateFromSeeds({ base: "#1b2a2f", accent: "#e8b04a", contrast: 65 })) as { ok: boolean; wallpaper: unknown; wallpaperNote?: string }
      expect(r.ok, name).toBe(true)
      expect(r.wallpaper, name).toBeNull()
      expect(r.wallpaperNote, name).toMatch(/is an image, not a scene, so it is kept/)
      expect(st.state.look.wallpaper?.image, name).toBe("wallpaper.webp")
    }
  })
})

describe("pinned roles", () => {
  it("a restyled scene drops its look's pins; its own style keeps them unless asked", () => {
    expect(Object.keys(sceneOf(SCENE_LOOK).pin).length).toBeGreaterThan(0)
    expect(ok(g.generateScene({ from: SCENE_LOOK, style: "flat" })).spec.pin).toEqual({})
    expect(Object.keys(ok(g.generateScene({ from: SCENE_LOOK })).spec.pin).length).toBeGreaterThan(0)
    expect(ok(g.generateScene({ from: SCENE_LOOK, pins: "drop" })).spec.pin).toEqual({})
    expect(g.generateScene({ from: SCENE_LOOK, pins: "maybe" }).ok).toBe(false)
  })
  it("by default pins stay only where they fit: a given spec or a repainted slot drops them", async () => {
    const pinned = (o: object) => Object.keys(ok(g.generateScene(o)).spec.pin).length > 0
    expect(pinned({ from: SCENE_LOOK })).toBe(true)
    expect(pinned({ from: "current" })).toBe(true)
    expect(pinned({ spec: sceneOf(SCENE_LOOK) })).toBe(false)
    // One scene at a time: a spec with a from is refused, never drawn with from's pins decision.
    expect(g.generateScene({ spec: sceneOf(SCENE_LOOK), from: SCENE_LOOK })).toMatchObject({ ok: false, error: "give from or spec: one scene to start from" })
    expect(pinned({ from: SCENE_LOOK, slot: "b" }), "no slot b").toBe(false)
    expect(pinned({ spec: sceneOf(SCENE_LOOK), pins: "keep" })).toBe(true)
    await lab.generateFromSeeds({ base: "#1b2a2f", accent: "#e8b04a" })
    expect(pinned({ from: SCENE_LOOK })).toBe(false)
    expect(pinned({ from: SCENE_LOOK, pins: "keep" })).toBe(true)
  })
  it("pins fit only the palette they were chosen for", async () => {
    expect(g.pinsFit("current", "a")).toBe(true)
    expect(g.pinsFit(SCENE_LOOK, "a")).toBe(true)
    expect(g.pinsFit(SECOND_SCENE_LOOK, "a")).toBe(false)
    expect(g.pinsFit("current", "b")).toBe(false)
    await lab.generateFromSeeds({ base: "#1b2a2f", accent: "#e8b04a" })
    expect(g.pinsFit("current", "a")).toBe(false)
  })
})

describe("scene variants", () => {
  const scene = () => ({
    version: 1,
    seed: 3,
    layers: [
      { type: "sky", id: "sky", stops: [[0, "sky-top"], [1, "horizon"]] },
      { type: "sun", id: "sun", x: "focus", y: 0.5, r: 120 },
    ],
    variants: [{ name: "night", when: { time: "night" }, patch: { time: "night", layers: { sun: { r: 60 } } } }],
  })
  it("compose and sweep refuse a variant the scene does not have, by name", async () => {
    const c = await lab.composeWallpaper(scene(), "a", "dawn")
    expect(c.ok).toBe(false)
    expect(JSON.stringify(c)).toContain('no variant \\"dawn\\"')
    const s = await lab.sweep({ spec: scene(), seeds: [1], variant: "dawn" })
    expect(s.ok).toBe(false)
    expect(JSON.stringify(s)).toContain('no variant \\"dawn\\"')
  })
  it("a restyled scene leaves its variants behind: their patches name the old layers", () => {
    const r = g.restyle(lab.validateWallpaper(scene()).spec as SceneSpec, "duotone") as SceneSpec
    expect("variants" in r).toBe(false)
    expect(lab.validateWallpaper(r).ok).toBe(true)
  })
})
