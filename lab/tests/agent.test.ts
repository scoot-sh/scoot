// The agent bridge's argument checks.
import { beforeAll, describe, expect, it } from "vitest"
import { state } from "../src/state"
import { GAP_BY_ID } from "../src/fidelity"
import { addSceneLook, SCENE_LOOK } from "./scene-look"

// agent.ts publishes itself on `window` and registers WebMCP tools on
// `document`; the node test environment has neither.
let lab: typeof import("../src/agent").lab
// The WebMCP tools the bridge registers, by name.
const tools = new Map<string, { execute: (i: Record<string, unknown>) => unknown }>()
beforeAll(async () => {
  addSceneLook()
  const g = globalThis as unknown as { window?: unknown; document?: Record<string, unknown> }
  g.window ??= globalThis
  g.document ??= {}
  g.document.modelContext = { registerTool: async (t: { name: string; execute: (i: Record<string, unknown>) => unknown }) => void tools.set(t.name, t) }
  lab = (await import("../src/agent")).lab
})

describe("agent bridge", () => {
  it("setPhoto takes a test-set id or an image link, refuses anything else, and clears", () => {
    expect(lab.setPhoto("foggy")).toEqual({ ok: true, photo: "foggy (Cody Chan)" })
    expect(state.photo?.url).toMatch(/^https:\/\/images\.unsplash\.com\//)
    expect(lab.setPhoto("javascript:alert(1)").ok).toBe(false)
    expect(lab.setPhoto(42 as unknown as string).ok).toBe(false)
    expect(state.photo?.name).toBe("foggy (Cody Chan)")
    expect(lab.setPhoto(null)).toEqual({ ok: true, photo: null })
    expect(state.photo).toBeNull()
  })

  it("setBarLayout refuses anything but example, all or default", () => {
    expect(lab.setBarLayout("default")).toEqual({ ok: true })
    expect(state.barLayout).toBe("default")
    expect(lab.setBarLayout("all")).toEqual({ ok: true })
    expect(state.barLayout).toBe("all")
    expect(lab.setBarLayout("sideways" as "all").ok).toBe(false)
    expect(state.barLayout).toBe("all")
  })

  it("importLook returns errors for malformed files, never throws", () => {
    const r = lab.importLook('schema = 1\nname = "x"\ncredits = "me"\n')
    expect(r.ok).toBe(false)
    expect(r.errors.length).toBeGreaterThan(0)
  })

  it("setAuthKit shows the kit, refuses a bad value, and the report and reduced-motion calls answer", () => {
    expect(lab.setAuthKit({ view: "greeter", state: "checking" }).ok).toBe(true)
    expect(state.surfaces.authkit).toBe(true)
    expect(lab.setAuthKit({ state: "melted" }).ok).toBe(false)
    expect(lab.setAuthKit("lock" as unknown as Record<string, unknown>).ok).toBe(false)
    expect(lab.authKitReport().ok).toBe(true)
    expect(lab.setReducedMotion("on" as unknown as boolean).ok).toBe(false)
    expect(lab.setReducedMotion(true)).toEqual({ ok: true })
    expect(state.reducedMotion).toBe(true)
    lab.setReducedMotion(false)
    lab.toggleSurface("authkit", false)
  })

  it("setAuthKit closes an open greeter, which would hide the kit, so its gaps are really drawn", async () => {
    const { AUTH_GAPS, drawnGaps } = await import("../src/state")
    const fidelity = state.fidelity
    state.fidelity = "aspirational"
    const authDrawn = () => drawnGaps(state.look).filter((id) => AUTH_GAPS.includes(id))
    expect(lab.setGreeter({ open: true, users: "typed" }).ok).toBe(true)
    // A refused call changes nothing, the greeter included.
    expect(lab.setAuthKit({ view: "nope" }).ok).toBe(false)
    expect(state.surfaces.greeter).toBe(true)
    expect(lab.setAuthKit({ view: "lock" }).ok).toBe(true)
    expect(state.surfaces.greeter).toBe(false)
    expect(state.surfaces.authkit).toBe(true)
    expect(authDrawn()).toContain("auth-password-field")
    // Reopened over the kit, the greeter hides it: only the auth-* gaps the greeter draws itself claim to be drawn.
    lab.setGreeter({ open: true })
    // The avatar only with a user list, which this typed name is not.
    const greeters = AUTH_GAPS.filter((id) => id !== "auth-avatar" && GAP_BY_ID.get(id)?.surfaces.includes("greeter"))
    expect(greeters.length).toBeGreaterThan(0)
    expect(authDrawn()).toEqual(greeters)
    lab.setGreeter({ open: false })
    lab.toggleSurface("authkit", false)
    state.fidelity = fidelity
  })

  it("setBadges, setOutput and toggleSurface refuse bad arguments", () => {
    expect(lab.setBadges("false" as unknown as boolean).ok).toBe(false)
    expect(lab.setBadges(false)).toEqual({ ok: true })
    expect(state.badges).toBe(false)
    lab.setBadges(true)
    expect(lab.setOutput("toString" as "1920x1080").ok).toBe(false)
    expect(lab.setOutput("__proto__" as "1920x1080").ok).toBe(false)
    expect(state.output).toBe("1920x1080")
    expect(lab.toggleSurface("agent", "yes" as unknown as boolean).ok).toBe(false)
    expect(lab.toggleSurface("constructor" as "agent").ok).toBe(false)
  })
})

describe("agent bridge: the greeter", () => {
  it("setGreeter opens it, sets a state and returns what it shows; a bad key changes nothing", () => {
    const r = lab.setGreeter({ open: true, variant: "hero", scenario: "failed", users: "list" }) as { ok: boolean; view: { messages: { text: string }[] } }
    expect(r.ok).toBe(true)
    expect(state.surfaces.greeter).toBe(true)
    expect(state.greet.variant).toBe("hero")
    expect(r.view.messages[0]!.text).toBe("That password didn't work. Try again.")
    expect(lab.setGreeter({ scenario: "typing", variant: "nope" } as never).ok).toBe(false)
    expect(state.greet.scenario).toBe("failed")
    // The old names are not the API: the field states are canonical, scenarios are presets.
    expect(lab.setGreeter({ scenario: "error" } as never).ok).toBe(false)
    expect(lab.setGreeter({ state: "typing" } as never).ok).toBe(false)
    expect(lab.setGreeter("x" as never).ok).toBe(false)
    expect(lab.setGreeter({ open: false })).toMatchObject({ ok: true, open: false })
    expect(state.surfaces.greeter).toBe(false)
    expect(lab.describeGreeter().variants[0]).toMatchObject({ name: "editorial", default: true })
  })

  it("describeGreeter().current round-trips through setGreeter", () => {
    lab.setGreeter({ open: true, variant: "card", scenario: "otp", users: "list", user: "sam", caps: true, sessionOpen: true, session: 2, confirm: "poweroff", lockoutSeconds: 30, pam: ["note"] })
    const before = JSON.parse(JSON.stringify(state.greet))
    const current = lab.describeGreeter().current
    expect(current).toMatchObject({ scenario: "otp", open: true })
    lab.setGreeter({ scenario: "idle", variant: "editorial", users: "typed", confirm: null, pam: null })
    const r = lab.setGreeter(current) as { ok: boolean; scenario?: string; view: { fields: { id: string; state: string; echo: boolean; prompt: string }[] } }
    expect(r.ok).toBe(true)
    expect(r.scenario).toBe("otp")
    expect(r.view.fields.find((f) => f.id === "secret")).toMatchObject({ state: "typing", echo: true, prompt: "Verification code" })
    expect(JSON.parse(JSON.stringify(state.greet))).toEqual(before)
    lab.setGreeter({ open: false, scenario: "idle", variant: "editorial", users: "typed", caps: false, sessionOpen: false, session: 0, confirm: null, lockoutSeconds: 600, pam: null })
  })

  it("Escape backs out of the greeter one level at a time, before a hidden lock", async () => {
    const { handleKey } = await import("../src/keyboard")
    const esc = { key: "Escape", altKey: false, metaKey: false, ctrlKey: false, shiftKey: false } as KeyboardEvent
    state.surfaces.lock = true
    state.surfaces.launcher = true
    lab.setGreeter({ open: true, confirm: "poweroff", sessionOpen: true })
    expect(handleKey(esc)).toBe(true)
    expect(state.greet.confirm).toBeNull()
    expect(state.greet.sessionOpen).toBe(true)
    handleKey(esc)
    expect(state.greet.sessionOpen).toBe(false)
    expect(state.surfaces.greeter).toBe(true)
    handleKey(esc)
    expect(state.surfaces.greeter).toBe(false)
    expect(state.surfaces.launcher).toBe(true)
    expect(state.surfaces.lock).toBe(true)
    // Then the desktop's own order: the launcher, then the lock (scootlock's mock).
    handleKey(esc)
    expect(state.surfaces.launcher).toBe(false)
    expect(state.surfaces.lock).toBe(true)
    handleKey(esc)
    expect(state.surfaces.lock).toBe(false)
    expect(handleKey(esc)).toBe(false)
  })

  it("registers the greeter's WebMCP tools", () => {
    expect(tools.has("lab_set_greeter")).toBe(true)
    expect(tools.has("lab_describe_greeter")).toBe(true)
    expect((tools.get("lab_set_greeter")!.execute({ confirm: "restart" }) as { ok: boolean }).ok).toBe(true)
    expect(state.greet.confirm).toBe("restart")
    lab.setGreeter({ confirm: null, variant: "editorial", scenario: "idle", users: "typed" })
  })
})

describe("agent bridge: never throws", () => {
  // From a look with a scene (the shipped looks wear photos, which a generated look never inherits).
  const harbor = () => lab.generateLook({ seeds: { base: "#101418", accent: "#7aa2f7", contrast: 70 }, name: "harbor", title: "Harbor", from: SCENE_LOOK })

  it("seed and token setters refuse bad input with { ok: false }", async () => {
    for (const r of [
      await lab.generateFromSeeds({ base: "zz", accent: "#ff0000" }),
      await lab.generateFromSeeds({ base: "#101010", accent: "#ff0000", contrast: Number.NaN }),
      await lab.generateFromSeeds(null as never),
      lab.setTokens(null as never),
      lab.setTokens([] as never),
      lab.importLook(42 as never),
    ])
      expect(r.ok).toBe(false)
  })

  it("scene refuses workspace indexes that are not whole numbers in range", () => {
    const before = state.activeWorkspace
    for (const bad of [1.5, true, "1", -1, 99, Number.NaN])
      expect(lab.scene("workspace", bad as never).ok, String(bad)).toBe(false)
    expect(state.activeWorkspace).toBe(before)
    expect(lab.scene("workspace", 1).ok).toBe(true)
    expect(state.activeWorkspace).toBe(1)
    expect(lab.scene("sideways" as never).ok).toBe(false)
    lab.scene("workspace", 0)
  })

  it("composeWallpaper validates, applies and reports subjects", async () => {
    expect((await lab.composeWallpaper({ version: 1, layers: [{ type: "volcano" }] })).ok).toBe(false)
    expect((await lab.composeWallpaper("not json" as never)).ok).toBe(false)
    const r = await lab.composeWallpaper({ version: 1, seed: 7, layers: [{ type: "sky" }, { type: "sun" }, { type: "ridges" }] })
    expect(r.ok).toBe(true)
    if (r.ok) {
      expect(r.file).toMatch(/^wallpaper-[0-9a-f]{8}\.webp$/)
      expect(state.look.wallpaper?.image).toBe(r.file)
      expect(state.look.lab?.["wallpaper-scene"]?.layers).toHaveLength(3)
    }
  })

  it("generateLook builds a named look from seeds and a spec; refuses bad names", () => {
    expect(lab.generateLook({ seeds: { base: "#101418", accent: "#7aa2f7" }, name: "Bad Name" }).ok).toBe(false)
    expect(lab.generateLook({ seeds: { base: "#101418", accent: "#7aa2f7" }, name: "afterglow" }).ok).toBe(false)
    expect(lab.generateLook({ seeds: { base: "#101418", accent: "#7aa2f7" }, name: "ok-name", wallpaperSpec: { version: 1, layers: [] } }).ok).toBe(false)
    const r = harbor()
    expect(r.ok).toBe(true)
    expect(state.look.name).toBe("harbor")
    expect(state.look.polarity).toBe("dark")
    expect(state.look.lab?.["wallpaper-scene"]).toBeTruthy()
  })

  it("critique returns machine-readable checks (the pixel check needs a browser)", async () => {
    expect(harbor().ok).toBe(true)
    const r = await lab.critique()
    expect(r.ok).toBe(true)
    if (r.ok) {
      expect(r.look).toBe("harbor")
      expect(r.wallpaper.scene).toBe(true)
      expect(r.wallpaper.bar.note).toContain("browser")
      expect(r.wallpaper.subjects.length).toBeGreaterThan(0)
      expect(Object.keys(r.gaps.costs)).toEqual(["free", "cheap", "moderate", "expensive"])
      expect(Array.isArray(r.issues)).toBe(true)
    }
    expect((await lab.critique("c" as never)).ok).toBe(false)
  })

  it("exportLook returns look.toml, the scene JSON and look.nix", () => {
    expect(harbor().ok).toBe(true)
    const r = lab.exportLook()
    expect(r.ok).toBe(true)
    if (r.ok) {
      expect(r.toml).toContain('name = "harbor"')
      expect(JSON.parse(r.scene!).version).toBe(1)
      expect(r.nix).toContain('programs.scoot.look = lib.mkDefault "harbor";')
    }
    lab.applyLook(SCENE_LOOK, "a", { fresh: true })
  })

  it("setNotifications and the wallpaper catalog actions", () => {
    expect(lab.setNotifications(0).ok).toBe(false)
    expect(lab.setNotifications(2).ok).toBe(true)
    expect(state.notifyCount).toBe(2)
    expect(lab.setNotifyFan("yes" as unknown as boolean).ok).toBe(false)
    expect(lab.setNotifyFan(true).ok).toBe(true)
    expect(state.notifyFan).toBe(true)
    expect(lab.setNotifyFan(false).ok).toBe(true)
    expect(lab.setNotifyHover(9).ok).toBe(false)
    expect(lab.setNotifyHover(0).ok).toBe(true)
    expect(state.notifyHover).toBe(0)
    expect(lab.setNotifyHover(-1).ok).toBe(true)
    expect(state.notifyFan).toBe(false)
    expect(lab.describeCatalog().primitives.length).toBeGreaterThan(20)
    expect(lab.validateWallpaper({ version: 1, layers: [{ type: "sky" }] }).ok).toBe(true)
    expect((lab.wallpaperSchema() as { title: string }).title).toBe("scoot wallpaper scene")
  })
})

describe("agent bridge: tokens, scenes and the wallpaper file", () => {
  it("describeTokens lists every path setToken takes, with types and fallbacks", () => {
    const d = lab.describeTokens() as ReturnType<typeof import("../src/tokens/describe").describeTokens>
    const paths = [...d.look, ...d.apps, ...d.lab, ...d.desktop].map((x) => x.path)
    for (const p of ["palette.accent", "fonts.ui", "apps.scootbar.bar.padding", "lab.hairline", "desktop.layout.gap", "terminal.colors.3"]) expect(paths, p).toContain(p)
    expect(d.palette.find((r) => r.role === "selection-text")!.fallback).toBe("accent-fg")
    expect(d.fonts.bundled).toContain("Inter")
    // Each listed look and desktop path is one setToken knows.
    for (const p of paths.filter((x) => !x.startsWith("terminal."))) expect(lab.setToken(p, "\u0000").error ?? "", p).not.toMatch(/unknown token|not a token path|not a desktop setting|unknown lab token|not a themable key/)
  })
  it("setToken and setTokens warn about fonts the lab does not bundle", () => {
    const r = lab.setToken("fonts.ui", "Comic Neue")
    expect(r.ok).toBe(true)
    expect((r as { warnings?: string[] }).warnings?.[0]).toContain("not bundled")
    expect((lab.setToken("fonts.ui", "Inter") as { warnings?: string[] }).warnings).toBeUndefined()
    expect((lab.setToken("fonts.mono", "JetBrainsMono Nerd Font") as { warnings?: string[] }).warnings).toBeDefined()
    expect((lab.setToken("fonts.mono", "JetBrains Mono Nerd Font") as { warnings?: string[] }).warnings).toBeUndefined()
    const many = lab.setTokens({ "fonts.sans": "Papyrus", "palette.accent": "#ff7a59" }) as { ok: boolean; warnings?: string[] }
    expect(many.ok).toBe(true)
    expect(many.warnings).toHaveLength(1)
  })
  it("lab_wallpaper_file refuses an offset that is not a whole number, instead of reading 0", async () => {
    const run = (i: Record<string, unknown>) => Promise.resolve(tools.get("lab_wallpaper_file")!.execute(i)) as Promise<{ ok: boolean; error?: string }>
    for (const offset of ["5", null, 1.5, -1, {}]) {
      const r = await run({ offset })
      expect(r.ok).toBe(false)
      expect(r.error).toContain("offset must be a whole number")
    }
    // Omitted is the first chunk: past the argument checks (node has no canvas).
    expect((await run({})).error).toBe("needs a browser")
  })

  it("errors echo at most 64 characters of what they were given", () => {
    const long = "x".repeat(5000)
    const e1 = (lab.presetScene(long) as { error: string }).error
    expect(e1).toContain(`no scene for ${"x".repeat(64)}…;`)
    // The echo is bounded; the rest lists the looks that wear a scene.
    expect(e1.replace(/; looks with one: .*$/, "").length).toBeLessThan(100)
    expect(e1).not.toContain("x".repeat(65))
    expect((lab.applyLook(long) as { error: string }).error.length).toBeLessThan(100)
    const e2 = lab.setTokens({ [`palette.${long}`]: "#000000" })
    expect(JSON.stringify(e2).length).toBeLessThan(400)
    const v = lab.validateWallpaper({ version: 1, pin: { [long]: "#000000" }, layers: [{ type: "sky", [long]: 1 }] }) as { errors: string[] }
    expect(v.errors).toHaveLength(2)
    for (const e of v.errors) expect(e.length).toBeLessThan(140)
  })

  it("presetScene returns a copy of a look's scene, and refuses names without one", () => {
    const r = lab.presetScene(SCENE_LOOK) as { ok: true; scene: { layers: unknown[] } }
    expect(r.ok).toBe(true)
    r.scene.layers.length = 0
    expect((lab.presetScene(SCENE_LOOK) as typeof r).scene.layers.length).toBeGreaterThan(0)
    for (const bad of ["toString", "nope", 3]) expect(lab.presetScene(bad as string).ok).toBe(false)
  })
  it("presetScene and listScenes know only looks' own scenes: no library, and the refusal says to compose a scene first", () => {
    const e = (lab.presetScene("dune-sea") as { ok: false; error: string }).error
    expect(e).not.toMatch(/library/)
    expect(e).toContain("compose a scene into the slot first")
    const listed = lab.listScenes() as { ok: true; scenes: { name: string; origin: string }[] }
    expect(listed.scenes.length).toBeGreaterThan(0)
    expect(listed.scenes.every((s) => s.origin === "look")).toBe(true)
  })
  it("wallpaperFile refuses bad chunk arguments", async () => {
    for (const o of [{ offset: -1 }, { offset: 1.5 }, { length: 0 }, { length: 2_000_000 }, { width: 4000 }, { type: "gif" }])
      expect((await lab.wallpaperFile(o as never)).ok, JSON.stringify(o)).toBe(false)
  })
  it("exportLook says how to get the wallpaper file's bytes", async () => {
    expect((await lab.composeWallpaper({ version: 1, layers: [{ type: "sky" }, { type: "sun" }] })).ok).toBe(true)
    const b = lab.exportLook() as { ok: true; wallpaper: string; wallpaperFile: { name: string; options: { type: string; width: number } } }
    expect(b.wallpaperFile.name).toBe(b.wallpaper)
    expect(b.wallpaperFile.options).toEqual({ type: "webp", width: 1920 })
  })
  it("exportLook reports the wallpaper file's real size: 1920 wide at the output's aspect", async () => {
    expect((await lab.composeWallpaper({ version: 1, layers: [{ type: "sky" }, { type: "sun" }] })).ok).toBe(true)
    const was = state.output
    try {
      for (const [output, height] of [["1920x1080", 1080], ["1280x800", 1200]] as const) {
        state.output = output
        const b = lab.exportLook() as { ok: true; wallpaperFile: { width: number; height: number; options: { width: number }; how: string } }
        expect([b.wallpaperFile.width, b.wallpaperFile.height], output).toEqual([1920, height])
        expect(b.wallpaperFile.options.width).toBe(1920)
        expect(b.wallpaperFile.how).toContain(`at the ${output} output gives 1920x${height}`)
      }
    } finally {
      state.output = was
    }
  })
})

describe("agent bridge: the critique loop", () => {
  const spec = { version: 1, seed: 3, layers: [{ type: "sky" }, { type: "sun", x: "focus" }, { type: "ridges" }] }
  it("critique reports image metrics only where a browser can draw them", async () => {
    const r = await lab.critique()
    expect(r.ok).toBe(true)
    if (r.ok) expect(r.wallpaper.image).toBeNull()
  })
  it("preview refuses bad arguments, and needs a browser past them", async () => {
    for (const o of [{ width: 100 }, { width: 700 }, { width: 480.5 }, { width: "480" }, { layout: "three" }, { slot: "c" }, [] as never, "x" as never])
      expect((await lab.preview(o as never)).ok, JSON.stringify(o)).toBe(false)
    expect(await lab.preview()).toEqual({ ok: false, error: "needs a browser" })
    expect(await lab.preview({ width: 320, layout: "empty" })).toEqual({ ok: false, error: "needs a browser" })
    const tool = tools.get("lab_preview")!
    expect(await tool.execute({ width: 640 })).toEqual({ ok: false, error: "needs a browser" })
  })
  it("sweep refuses bad arguments before it draws anything", async () => {
    const bad: unknown[] = [
      {},
      { spec },
      { spec: "json", seeds: [1] },
      { spec, seeds: [1], param: { key: "grain", values: [0] } },
      { spec, seeds: [] },
      { spec, seeds: [1, 2, 3, 4, 5, 6, 7, 8, 9] },
      { spec, seeds: [1.5] },
      { spec, seeds: [-1] },
      { spec, seeds: [2 ** 31] },
      { spec, param: { key: "layers", values: [1] } },
      { spec, param: { key: "grain", values: [] } },
      { spec, param: { key: "grain", values: Array(9).fill(0) } },
      { spec, param: { layer: 9, key: "r", values: [100] } },
      { spec, param: { layer: "volcano", key: "r", values: [100] } },
      { spec, param: { layer: 1, key: "__proto__", values: [{}] } },
      { spec, param: { layer: 1, key: "type", values: ["sky"] } },
      { spec, param: { layer: true, key: "r", values: [1] } },
      { spec, seeds: [1], width: 1000 },
      { spec, seeds: [1], images: "no" },
      { spec, seeds: [1], layout: "grid" },
      { spec, seeds: [1], slot: "c" },
    ]
    for (const o of bad) expect((await lab.sweep(o as never)).ok, JSON.stringify(o)).toBe(false)
    // Valid arguments get as far as the canvas.
    expect(await lab.sweep({ spec, seeds: [1, 2] })).toEqual({ ok: false, error: "needs a browser" })
    expect(await tools.get("lab_sweep")!.execute({ spec, param: { layer: "sun", key: "r", values: [80, 120] } })).toEqual({ ok: false, error: "needs a browser" })
  })
  it("sweep's variants set exactly one thing and leave the spec alone", async () => {
    const { sweepVariants } = await import("../src/critique/loop")
    const frozen = JSON.stringify(spec)
    const seeds = sweepVariants({ spec, seeds: [4, 5] })
    if (!seeds.ok) throw new Error(seeds.error)
    expect(seeds.variants.map((v) => (v.spec as { seed: number }).seed)).toEqual([4, 5])
    expect(seeds.variants.map((v) => v.set)).toEqual([{ seed: 4 }, { seed: 5 }])
    const byType = sweepVariants({ spec, param: { layer: "sun", key: "r", values: [80, 120] } })
    if (!byType.ok) throw new Error(byType.error)
    expect(byType.describe).toBe("layers[1] (sun).r")
    expect(byType.variants.map((v) => (v.spec as typeof spec).layers[1])).toEqual([
      { type: "sun", x: "focus", r: 80 },
      { type: "sun", x: "focus", r: 120 },
    ])
    const top = sweepVariants({ spec, param: { key: "composition", values: ["left", "center", "right"] } })
    if (!top.ok) throw new Error(top.error)
    expect(top.variants.map((v) => (v.spec as { composition: string }).composition)).toEqual(["left", "center", "right"])
    // A value the validator will refuse is still a variant: the sweep reports it per variant.
    const odd = sweepVariants({ spec, param: { layer: 1, key: "r", values: [-5] } })
    expect(odd.ok).toBe(true)
    expect(JSON.stringify(spec)).toBe(frozen)
  })
  it("both tools are registered with their schemas", () => {
    for (const name of ["lab_preview", "lab_sweep"]) expect(tools.has(name), name).toBe(true)
  })
})

describe("agent bridge: the sweep's response cap", () => {
  it("keeps previews in variant order while they fit, drops the rest and says which", async () => {
    const { capPreviews } = await import("../src/critique/loop")
    type Sweep = import("../src/critique/loop").Sweep
    const variant = (index: number, chars: number) => ({ index, seed: index, ok: true as const, raster: 1, elements: 1, ms: 1, metrics: null, bar: null, subjects: [], issues: [], preview: "A".repeat(chars) })
    const sweep = (): Sweep => ({
      ok: true as const,
      axis: "seeds" as const,
      varies: "seed",
      width: 480,
      height: 270,
      layout: "one-window" as const,
      mime: "image/png" as const,
      budget: { passes: 68, ms: 20000 },
      ms: 1,
      variants: [variant(0, 300_000), variant(1, 300_000), { index: 2, seed: 2, ok: false as const, error: "refused" }, variant(3, 300_000), variant(4, 300_000)],
    })
    const r = sweep()
    expect(capPreviews(r, 1_000_000)).toEqual([4])
    expect(JSON.stringify(r).length).toBeLessThanOrEqual(1_000_000)
    expect(r.variants.map((v) => ("preview" in v ? v.preview!.length : 0))).toEqual([300_000, 300_000, 0, 300_000, 0])
    expect((r.variants[4] as { previewDropped?: true }).previewDropped).toBe(true)
    expect(r.previews?.dropped).toEqual([4])
    expect(r.previews?.reason).toContain("the preview of variant 4 was left out")
    // Everything fits: nothing is dropped and no note is added.
    const small = sweep()
    expect(capPreviews(small, 2_000_000)).toEqual([])
    expect(small.previews).toBeUndefined()
    // A tight cap drops every preview but keeps the metrics.
    const none = sweep()
    expect(capPreviews(none, 10_000)).toEqual([0, 1, 3, 4])
    expect(JSON.stringify(none).length).toBeLessThanOrEqual(10_000)
  })
})

describe("lab.setLock", () => {
  it("leaves the lock and the surfaces unchanged on bad input, through the bridge and its WebMCP tool", () => {
    const before = JSON.stringify(state.lock)
    const open = state.surfaces.lock
    for (const bad of [{ state: "wrong" }, { variant: "swaylock", open: !open }, { user: "\u2066 " }, { layout: "us de" }, { chars: -1, open: !open }, null])
      expect(lab.setLock(bad as never).ok).toBe(false)
    expect(JSON.stringify(state.lock)).toBe(before)
    expect(state.surfaces.lock).toBe(open)
    expect((tools.get("lab_set_lock")!.execute({ state: "nope" }) as { ok: boolean }).ok).toBe(false)
    expect(JSON.stringify(state.lock)).toBe(before)
  })

  it("applies good input, and names what is drawn only while the lock is open", () => {
    const was = { lock: JSON.parse(JSON.stringify(state.lock)), open: state.surfaces.lock, fidelity: state.fidelity }
    try {
      state.fidelity = "aspirational"
      expect(lab.setLock({ open: false, state: "failed" })).toMatchObject({ ok: true, drawn: null, lock: { state: "failed", open: false } })
      expect(lab.setLock({ open: true })).toMatchObject({ ok: true, drawn: "scootlock" })
      state.fidelity = "native"
      expect(lab.setLock({})).toMatchObject({ ok: true, drawn: "scootlock" })
    } finally {
      Object.assign(state.lock, was.lock)
      state.surfaces.lock = was.open
      state.fidelity = was.fidelity
    }
  })
})
