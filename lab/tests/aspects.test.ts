// The aspect matrix (src/wallpaper/aspects.ts, spec.ts `outputs`): the
// rule that picks an output's bake, checked against the cases scootbg's
// tests read too; a scene's `outputs` validated, its keep-clear rules run at
// every aspect it lists, left out of the hash, and `fit: "horizontal"`
// keeping a terrain3d layer's horizontal field of view.
import { readFileSync } from "node:fs"
import { describe, expect, it } from "vitest"
import { aspectFile, bakeSize, nearestAspect, parseAspects, type Aspect } from "../src/wallpaper/aspects"
import { derivePalette } from "../src/wallpaper/palette"
import { defaultGeometry, renderSpec } from "../src/wallpaper/render"
import { aspectVisibility, specHash, validateSpec } from "../src/wallpaper/spec"

const read = (rel: string) => readFileSync(new URL(rel, import.meta.url), "utf8")
const dark = derivePalette({ background: "#1c1b1a", foreground: "#ece8e1", accent: "#d97a54", polarity: "dark" })

const cases = JSON.parse(read("../../crates/scootbg/src/aspect/cases.json")) as {
  parse: { text: string; aspects?: [number, number][]; error?: string }[]
  nearest: { name: string; aspects: string; output: [number, number]; pick: number }[]
  files: { image: string; aspect: [number, number]; file: string }[]
}

const list = (text: string): Aspect[] => {
  const p = parseAspects(text)
  if ("error" in p) throw new Error(p.error)
  return p.aspects
}

describe("the aspect rule, shared with scootbg", () => {
  for (const c of cases.parse)
    it(`parses ${JSON.stringify(c.text)}`, () => {
      const p = parseAspects(c.text)
      if (c.error) expect("error" in p && p.error).toContain(c.error)
      else expect("aspects" in p && p.aspects.map((a) => [a.w, a.h])).toEqual(c.aspects)
    })
  for (const c of cases.nearest) it(c.name, () => expect(nearestAspect(list(c.aspects), c.output[0], c.output[1])).toBe(c.pick))
  for (const c of cases.files) it(`names ${c.file}`, () => expect(aspectFile(c.image, { w: c.aspect[0], h: c.aspect[1] })).toBe(c.file))
})

describe("bake sizes", () => {
  it("bakes each shipped aspect at about 1.33x its common panel", () => {
    expect(list("16:9,16:10,21:9,9:16").map(bakeSize)).toEqual([
      [2560, 1440],
      [2560, 1600],
      [3440, 1440],
      [1440, 2560],
    ])
  })
  it("bakes another aspect at 1440 on its short side", () => {
    expect(bakeSize({ w: 4, h: 3 })).toEqual([1920, 1440])
    expect(bakeSize({ w: 3, h: 4 })).toEqual([1440, 1920])
  })
})

const scene = (extra: Record<string, unknown> = {}, sunY = 0.5, r = 120) => ({
  version: 1,
  seed: 3,
  layers: [
    { type: "sky", stops: [[0, "sky-top"], [1, "horizon"]] },
    { type: "sun", x: "focus", y: sunY, r },
  ],
  ...extra,
})

describe("a scene's outputs", () => {
  it("validates and keeps its aspects and fit", () => {
    const v = validateSpec(scene({ outputs: { aspects: ["16:9", "16:10", "21:9", "9:16"], fit: "horizontal" } }))
    expect(v.errors).toEqual([])
    expect(v.spec?.outputs).toEqual({ aspects: ["16:9", "16:10", "21:9", "9:16"], fit: "horizontal" })
  })
  it("leaves its aspects out of the hash, so the base keeps its file name and manifest", () => {
    expect(specHash(scene({ outputs: { aspects: ["16:9", "21:9"] } }))).toBe(specHash(scene()))
    expect(specHash(scene({ outputs: { aspects: ["16:9", "21:9"], fit: "vertical" } }))).toBe(specHash(scene()))
  })
  it("keeps fit: horizontal in the hash, which changes the other aspects' pixels", () => {
    expect(specHash(scene({ outputs: { aspects: ["16:9", "9:16"], fit: "horizontal" } }))).not.toBe(specHash(scene()))
  })
  it("refuses malformed outputs by name", () => {
    const errs = (outputs: unknown) => validateSpec(scene({ outputs })).errors.join("\n")
    expect(errs("16:9,21:9")).toMatch(/outputs: must be/)
    expect(errs({ aspects: "16:9,21:9" })).toMatch(/outputs\.aspects: must be/)
    expect(errs({ aspects: ["16:9", "21x9"] })).toMatch(/outputs\.aspects: .*W:H/)
    expect(errs({ aspects: ["16:9", "32:18"] })).toMatch(/outputs\.aspects: .*same shape/)
    expect(errs({ aspects: ["21:9", "16:9"] })).toMatch(/outputs\.aspects\[0\]: .*16:9/)
    expect(errs({ aspects: ["16:9"], fit: "diagonal" })).toMatch(/outputs\.fit: /)
    expect(errs({ aspects: ["16:9"], extra: 1 })).toMatch(/outputs\.extra: unknown key/)
  })
  it("runs the keep-clear rules at every aspect it lists, naming the aspect", () => {
    // High enough to clear the bar at 16:9, too high once the canvas is 21:9 (shorter).
    const high = 0.3
    expect(validateSpec(scene({}, high, 200)).errors).toEqual([])
    const v = validateSpec(scene({ outputs: { aspects: ["16:9", "21:9"] } }, high, 200))
    expect(v.errors.join("\n")).toMatch(/at 21:9/)
    expect(v.errors.join("\n")).toMatch(/bar band/)
  })
})

describe("fit", () => {
  const terrain = (fit?: "horizontal" | "vertical") => {
    const v = validateSpec({
      version: 1,
      seed: 3,
      layers: [
        { type: "sky", stops: [[0, "sky-top"], [1, "horizon"]] },
        { type: "terrain3d", style: "solid", horizon: "horizon", amp: 6, fov: 50 },
      ],
      ...(fit ? { outputs: { aspects: ["16:9", "9:16"], fit } } : {}),
    })
    if (!v.spec) throw new Error(v.errors.join("; "))
    return v.spec
  }
  const fovAt = (fit: "horizontal" | "vertical" | undefined, w: number, h: number) => {
    const r = renderSpec(terrain(fit), dark, defaultGeometry(w, h), { w, h })
    const job = r.gl.jobs.find((j) => j.kind === "terrain3d") as { fov: number } | undefined
    if (!job) throw new Error("no terrain job")
    return job.fov
  }
  it("keeps the vertical field of view by default, at every shape", () => {
    expect(fovAt(undefined, 1080, 1920)).toBe(50)
    expect(fovAt("vertical", 1080, 1920)).toBe(50)
  })
  it("with horizontal, keeps the 16:9 frame's horizontal field of view", () => {
    expect(fovAt("horizontal", 1920, 1080)).toBeCloseTo(50, 6)
    const portrait = fovAt("horizontal", 1080, 1920)
    expect(portrait).toBeGreaterThan(50)
    // The horizontal span matches 16:9's: tan(h/2) is tan(v/2) times the aspect.
    const span = (v: number, aspect: number) => Math.tan(((v * Math.PI) / 180) / 2) * aspect
    // (The design canvas rounds its height to a whole pixel: close, not exact.)
    expect(span(portrait, 1080 / 1920)).toBeCloseTo(span(50, 16 / 9), 3)
  })
})

describe("the lab desktop's wallpaper at each output", () => {
  // As scootbg picks natively: the file nearest the output's shape.
  it("is afterglow's file nearest the output's shape", async () => {
    const { state } = await import("../src/state")
    const { presetByName } = await import("../src/tokens/presets")
    const { wallpaperFor } = await import("../src/scene/theme")
    const p = presetByName("afterglow")!
    const was = state.output
    try {
      for (const [output, file] of [["1920x1080", "wallpaper.webp"], ["1280x800", "wallpaper.16x10.webp"], ["2560x1080", "wallpaper.21x9.webp"]] as const) {
        state.output = output
        expect(p.assets[file], file).toBeTruthy()
        expect(wallpaperFor(p.look, p.look.wallpaper!.image!, "afterglow"), output).toBe(p.assets[file])
      }
      // A look without aspects shows its image at every output.
      state.output = "2560x1080"
      const plain = { ...p.look, wallpaper: { ...p.look.wallpaper!, aspects: undefined } }
      expect(wallpaperFor(plain, "wallpaper.webp", "afterglow")).toBe(p.assets["wallpaper.webp"])
    } finally {
      state.output = was
    }
  })
})

describe("the aspect files the lab bundles", () => {
  // Exactly those some lab output picks: a portrait bake (afterglow's
  // 9:16, 705 KB) would ship in dist and never show.
  it("are the files some lab output shows, for every shipped look", async () => {
    const { OUTPUTS } = await import("../src/state")
    const { PRESETS } = await import("../src/tokens/presets")
    for (const p of PRESETS.filter((p) => p.origin === "shipped")) {
      const bundled = Object.keys(p.assets).filter((f) => /\.\d+x\d+\.[a-z]+$/.test(f))
      const text = p.look.wallpaper?.aspects
      const image = p.look.wallpaper?.image
      const shown = new Set<string>()
      if (text && image) {
        const parsed = parseAspects(text)
        if ("error" in parsed) throw new Error(parsed.error)
        for (const o of Object.values(OUTPUTS)) {
          const i = nearestAspect(parsed.aspects, o.w, o.h)
          if (i > 0) shown.add(aspectFile(image, parsed.aspects[i]!))
        }
      }
      expect(bundled.sort(), p.name).toEqual([...shown].sort())
    }
  })
})

describe("the one-window rule at each shape", () => {
  const sunAt = (x: unknown, y: number, extra: Record<string, unknown> = {}, more: unknown[] = []) => ({
    version: 1,
    seed: 3,
    layers: [{ type: "sky", stops: [[0, "sky-top"], [1, "horizon"]] }, { type: "sun", x, y, r: 20 }, ...more],
    ...extra,
  })
  const covered = (w: string[]) => w.filter((m) => m.includes("covered by"))

  it("warns for a shape whose window covers a subject 16:9 leaves clear", () => {
    // Below the window's bottom edge at 16:9; a 9:16 column reaches lower.
    const v = validateSpec(sunAt(0.3, 0.99, { outputs: { aspects: ["16:9", "9:16"] } }))
    expect(v.errors).toEqual([])
    expect(covered(v.warnings)).toEqual([expect.stringMatching(/^layers\[1\]: at 9:16: the sun layer .* covered by one window/)])
    expect(covered(validateSpec(sunAt(0.3, 0.99)).warnings)).toEqual([])
  })

  it("names a subject every shape covers once, at 16:9", () => {
    const v = validateSpec(sunAt(0.3, 0.5, { outputs: { aspects: ["16:9", "16:10", "21:9", "9:16"] } }))
    expect(covered(v.warnings)).toHaveLength(1)
    expect(covered(v.warnings)[0]).not.toMatch(/: at \d+:\d+: /)
  })

  it("keeps a counterweight exempt at every shape", () => {
    // The sun in the right third; a crescent mirrored into the left one, under the window.
    const spec = sunAt("focus", 0.5, { outputs: { aspects: ["16:9", "21:9", "9:16"] } }, [{ type: "crescent", x: { mirror: "subject" }, y: 0.3, r: 40 }])
    const v = validateSpec(spec)
    expect(v.errors).toEqual([])
    expect(covered(v.warnings)).toEqual([])
    const shapes = aspectVisibility(v.spec!)
    expect(shapes.map((a) => a.aspect)).toEqual(["16:9", "21:9", "9:16"])
    for (const a of shapes) expect(a.subjects.map((s) => s.type), a.aspect).toEqual(["sun"])
  })

  it("lists, per shape, the default layouts that hide each subject", () => {
    const shapes = aspectVisibility(validateSpec(sunAt(0.3, 0.99, { outputs: { aspects: ["16:9", "9:16"] } })).spec!)
    expect(shapes.map((a) => [a.aspect, a.subjects[0]!.hidden_in.includes("one-window")])).toEqual([
      ["16:9", false],
      ["9:16", true],
    ])
  })
})
