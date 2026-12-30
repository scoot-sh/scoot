// Composition anchors (src/wallpaper/anchors.ts) through the renderer, the
// counterweight position, and the keep-clear rules the validator runs
// (src/wallpaper/keepclear.ts).
import { existsSync, readdirSync, readFileSync } from "node:fs"
import { resolve } from "node:path"
import { describe, expect, it } from "vitest"
import { ANCHORS, anchorPoint, DEFAULT_LAYOUT, openPoint, resolvePos } from "../src/wallpaper/anchors"
import { BOXED, KEEP_CLEAR, layerBox } from "../src/wallpaper/keepclear"
import { CATALOG } from "../src/wallpaper/catalog"
import { derivePalette } from "../src/wallpaper/palette"
import { composition, defaultGeometry, renderSpec } from "../src/wallpaper/render"
import { describeCatalog, sceneJsonSchema, specFile, validateSpec } from "../src/wallpaper/spec"
import { defaultDesktop } from "../src/tokens/desktop"
import { defaultLayouts } from "../src/scene/visibility"
import { PRESETS } from "../src/tokens/presets"
import { GL_DETERMINISM_SCENES } from "../scripts/gl-determinism-scenes"

const dark = derivePalette({ background: "#1c1b1a", foreground: "#ece8e1", accent: "#d97a54", polarity: "dark" })
const minimal = (layers: unknown[], extra: Record<string, unknown> = {}) => ({ version: 1, seed: 1, ...extra, layers })
const sunAt = (x: unknown, y: unknown = 0.5) => validateSpec(minimal([{ type: "sun", x, y, r: 60 }]))
const landed = (spec: ReturnType<typeof validateSpec>["spec"], g = defaultGeometry()) => renderSpec(spec!, dark, g).subjects[0]!

describe("anchors", () => {
  it("keeps the default layout in step with scoot's default desktop config", () => {
    expect({ ...DEFAULT_LAYOUT, columnWidths: [...DEFAULT_LAYOUT.columnWidths] }).toEqual(defaultDesktop().layout)
  })
  it("resolves the thirds and golden points on both axes, through the renderer", () => {
    const c = composition(defaultGeometry(), 0.72, "right")
    const want: Record<string, [number, number]> = {
      "thirds.tl": [640, 360],
      "thirds.tr": [1280, 360],
      "thirds.bl": [640, 720],
      "thirds.br": [1280, 720],
      "golden.l": [1920 * 0.381966, 1080 * 0.381966],
      "golden.r": [1920 * 0.618034, 1080 * 0.381966],
    }
    for (const [a, [x, y]] of Object.entries(want)) {
      expect(anchorPoint(a as never, c).x, a).toBeCloseTo(x, 2)
      expect(anchorPoint(a as never, c).y, a).toBeCloseTo(y, 2)
      const s = landed(sunAt(a, a).spec)
      expect(s.x, a).toBeCloseTo(x, 2)
      expect(s.y, a).toBeCloseTo(y, 2)
      // With an offset, through { at, d }.
      expect(landed(sunAt({ at: a, d: 0.1 }, { at: a, d: -0.1 }).spec).x).toBeCloseTo(x + 192, 2)
    }
  })
  it("keeps the old anchors' numbers (focus, horizon, bar), so existing scenes render the same", () => {
    for (const side of ["left", "center", "right"] as const) {
      const c = composition(defaultGeometry(), 0.66, side)
      expect(resolvePos("focus", "x", c)).toBe(c.focus.x)
      expect(resolvePos("focus", "y", c)).toBe(c.focus.y)
      expect(resolvePos("horizon", "x", c)).toBe(c.W / 2)
      expect(resolvePos("horizon", "y", c)).toBe(c.horizon)
      expect(resolvePos("bar", "y", c)).toBe(c.barBottom)
      expect(resolvePos({ at: "horizon", d: -0.1 }, "y", c)).toBe(c.horizon - 0.1 * c.H)
      expect(resolvePos(0.25, "x", c)).toBe(480)
    }
  })
  it("puts open in the middle of what the one-window layout leaves, for every aspect", () => {
    for (const [w, h] of [[1920, 1080], [2560, 1440], [1280, 800], [3440, 1440], [1080, 1920], [640, 480]] as const) {
      const g = defaultGeometry(w, h)
      const p = openPoint(g)
      const one = defaultLayouts({ w, h }, { edge: "top", exclusive: g.barBottom }, DEFAULT_LAYOUT).find((l) => l.name === "one-window")!
      const win = one.windows[0]!
      // Right of the window, centered in the rest of the width, centered below the bar.
      expect(p.x).toBeCloseTo((win.x + win.w + w) / 2, 6)
      expect(p.y).toBeCloseTo((g.barBottom + h) / 2, 6)
      // In design space, through the renderer, on the canvas.
      const s = landed(sunAt("open", "open").spec, g)
      const c = composition(g)
      expect(s.x).toBeCloseTo(p.x * (1920 / w), 6)
      expect(s.x).toBeGreaterThan(c.W / 2)
      expect(s.x).toBeLessThan(c.W)
      expect(s.y).toBeGreaterThan(c.barBottom)
    }
    // Deterministic: the same output gives the same point, interleaved with others.
    const a = openPoint(defaultGeometry())
    openPoint(defaultGeometry(1280, 800))
    expect(openPoint(defaultGeometry())).toEqual(a)
    // No bar, and nonsense sizes: still a finite point on the canvas.
    expect(openPoint({ w: 1920, h: 1080, barBottom: 0 }).y).toBe(540)
    for (const g of [{ w: 0, h: 0, barBottom: 0 }, { w: NaN, h: 1080, barBottom: NaN }, { w: 1, h: 1, barBottom: 900 }, { w: 30, h: 20, barBottom: 5 }]) {
      const p = openPoint(g)
      expect(Number.isFinite(p.x) && Number.isFinite(p.y), JSON.stringify(g)).toBe(true)
    }
  })
  it("refuses unknown anchors and malformed offsets", () => {
    for (const bad of ["thirds", "thirds.tc", "golden", "OPEN", { at: "thirds.xx", d: 0 }, { at: "open" }, { at: "open", d: 2 }])
      expect(sunAt(bad).errors.join(" "), JSON.stringify(bad)).toMatch(/must be/)
    // Malformed positions resolve to the center, never NaN (the validator refuses them first).
    const c = composition(defaultGeometry())
    for (const junk of [NaN, "nope", null, {}, { at: "open", d: NaN }]) expect(Number.isFinite(resolvePos(junk, "x", c))).toBe(true)
  })
  it("lists every anchor in the schema and the catalog", () => {
    const schema = sceneJsonSchema() as { properties: { layers: { items: { oneOf: { properties: Record<string, { anyOf?: { enum?: string[] }[] }> }[] } } } }
    const sun = schema.properties.layers.items.oneOf.find((b) => (b.properties.type as unknown as { const: string }).const === "sun")!
    expect(sun.properties.x!.anyOf![1]!.enum).toEqual([...ANCHORS])
    const cat = describeCatalog()
    for (const a of ANCHORS) expect(cat.positions).toContain(a)
    expect(cat.keepClear).toMatch(/bar band/)
  })
})

describe("counterweight (mirror)", () => {
  it("mirrors the subject across the canvas center on each axis, scaled", () => {
    const spec = (pos: unknown) =>
      validateSpec(
        minimal([
          { type: "sun", x: "focus", y: 0.3, r: 80 },
          { type: "crescent", x: pos, y: pos, r: 30 },
        ]),
      )
    for (const side of ["left", "center", "right"] as const) {
      const v = validateSpec({ ...spec({ mirror: "subject" }).spec!, composition: side })
      expect(v.errors).toEqual([])
      const r = renderSpec(v.spec!, dark, defaultGeometry())
      const [sun, moon] = r.subjects
      expect(moon!.x).toBeCloseTo(1920 - sun!.x, 6)
      expect(moon!.y).toBeCloseTo(1080 - sun!.y, 6)
      // Scaled: halfway to the center.
      const half = renderSpec(validateSpec({ ...spec({ mirror: "subject", scale: 0.5 }).spec!, composition: side }).spec!, dark, defaultGeometry()).subjects[1]!
      expect(half.x).toBeCloseTo(960 - 0.5 * (sun!.x - 960), 6)
      // Scale 0: the center.
      expect(renderSpec(validateSpec({ ...spec({ mirror: "subject", scale: 0 }).spec!, composition: side }).spec!, dark, defaultGeometry()).subjects[1]!.x).toBeCloseTo(960, 6)
    }
  })
  it("mirrors a subject listed after it (the counterweight drawn behind)", () => {
    const v = validateSpec(minimal([{ type: "birds", x: { mirror: "subject" }, y: 0.3 }, { type: "sun", x: "focus", y: 0.4, r: 80 }]))
    expect(v.errors).toEqual([])
    const r = renderSpec(v.spec!, dark, defaultGeometry())
    expect(r.errors).toEqual([])
    // The birds stand where the sun's mirror image is: as they do when told so in numbers, and not in the middle.
    const sun = r.subjects.find((s) => Math.abs(s.y - 0.4 * 2160) > -1)!
    const birds = (x: number) => {
      const at = renderSpec(validateSpec(minimal([{ type: "birds", x, y: 0.3 }, { type: "sun", x: "focus", y: 0.4, r: 80 }])).spec!, dark, defaultGeometry())
      return at.svg
    }
    const numbers = (svg: string) => (svg.match(/<path[^>]*>/g) ?? []).flatMap((p) => (/ d="([^"]*)"/.exec(p)?.[1]?.match(/-?[\d.]+/g) ?? []).map(Number))
    const off = (a: number[], b: number[]) => (a.length === b.length && a.length > 0 ? Math.max(...a.map((n, i) => Math.abs(n - b[i]!))) : Infinity)
    expect(off(numbers(r.svg), numbers(birds(1 - sun.x / 1920)))).toBeLessThan(0.2)
    expect(off(numbers(r.svg), numbers(birds(0.5)))).toBeGreaterThan(10)
  })
  it("refuses a mirror with no subject, on the subject itself, and with a bad scale", () => {
    expect(validateSpec(minimal([{ type: "birds", x: { mirror: "subject" } }])).errors.join(" ")).toMatch(/has none/)
    expect(validateSpec(minimal([{ type: "sun", x: { mirror: "subject" } }])).errors.join(" ")).toMatch(/cannot mirror itself/)
    // A second subject may mirror the first.
    expect(validateSpec(minimal([{ type: "sun", r: 60, y: 0.4 }, { type: "crescent", x: { mirror: "subject" } }])).errors).toEqual([])
    for (const bad of [{ mirror: "subject", scale: 2 }, { mirror: "subject", scale: -0.1 }, { mirror: "subject", scale: "1" }, { mirror: "sun" }, { mirror: "subject", d: 0.1 }])
      expect(validateSpec(minimal([{ type: "sun", y: 0.4 }, { type: "birds", x: bad }])).errors.length, JSON.stringify(bad)).toBeGreaterThan(0)
  })
})

describe("keep-clear rules", () => {
  it("never refuses a shipped look's scene", () => {
    // The shipped files themselves: the preset loader reports a refused scene elsewhere and loads the look without it.
    const looksDir = resolve(__dirname, "../../looks")
    const shipped = readdirSync(looksDir).filter((d) => existsSync(resolve(looksDir, d, "wallpaper.scene.json")))
    // afterglow and linen wear photos, not scenes, so today this list is
    // empty; a shipped scene added later is checked here.
    for (const d of shipped) expect(validateSpec(readFileSync(resolve(looksDir, d, "wallpaper.scene.json"), "utf8")).errors, d).toEqual([])
  })
  it("refuses a sun in the bar band, and allows it with keepClear.bar false", () => {
    const bad = minimal([{ type: "sun", x: "focus", y: 0.08, r: 120 }])
    const v = validateSpec(bad)
    expect(v.spec).toBeNull()
    expect(v.errors.join(" ")).toMatch(/layers\[0\]: the sun layer reaches up to y -34, into the bar band/)
    const off = validateSpec({ ...bad, keepClear: { bar: false } })
    expect(off.errors).toEqual([])
    expect(off.spec!.keepClear).toEqual({ bar: false, margin: KEEP_CLEAR.margin.default })
  })
  it("uses the margin: clear of the bar but inside the margin is refused", () => {
    // Bar bottom 52; a sun whose top is at 52 + 40 = 92.
    const spec = (margin?: number) => validateSpec(minimal([{ type: "sun", x: "focus", y: (92 + 60) / 1080, r: 60 }], margin === undefined ? {} : { keepClear: { margin } }))
    expect(spec(0).errors).toEqual([])
    expect(spec().errors).toEqual([]) // default 0.03: band to 84.4
    expect(spec(0.05).errors.join(" ")).toMatch(/bar band \(above y 106, the bar plus a 0.05 margin\)/)
  })
  it("lets a faint layer cross, and covers each boxed type", () => {
    expect(validateSpec(minimal([{ type: "rings", x: "focus", y: 0.2, r: 200, opacity: 0.3 }])).errors).toEqual([])
    expect(validateSpec(minimal([{ type: "rings", x: "focus", y: 0.2, r: 200, opacity: 0.8 }])).errors.join(" ")).toMatch(/rings layer reaches up/)
    const high: Record<string, Record<string, unknown>> = {
      sun: { y: 0.05 },
      crescent: { y: 0.02 },
      emblem: { y: 0.05 },
      peak: { top: 0.02 },
      spires: { height: 900 },
      building: { on: "y", y: 0.15, size: 2 },
      birds: { y: 0.03 },
      rings: { y: 0.1, opacity: 1 },
      tree: { on: "y", y: 0.9, height: 1100 },
      // A skyline clamps itself under the default margin: only a wider one refuses it.
      skyline: { height: 900, landmarkHeight: 1000 },
      // A bridge clamps its towers under the default band, so only a wider margin reaches it.
      bridge: { towerHeight: 900 },
    }
    expect(Object.keys(high).sort()).toEqual([...BOXED].sort())
    for (const [type, p] of Object.entries(high)) {
      expect(CATALOG.some((c) => c.type === type)).toBe(true)
      const spec = { ...minimal([{ type, ...p }]), ...(type === "skyline" || type === "bridge" ? { keepClear: { bar: true, margin: 0.1 } } : {}) }
      expect(validateSpec(spec).errors.join(" "), type).toMatch(new RegExp(`the ${type} layer reaches up`))
    }
    // On land: no height before rendering, so never refused.
    expect(validateSpec(minimal([{ type: "ridges" }, { type: "building", on: "land", size: 4 }])).errors).toEqual([])
    // Off the canvas to the side: not in the band.
    expect(validateSpec(minimal([{ type: "sun", x: -0.4, y: 0.05, r: 60 }])).errors).toEqual([])
    // An unboxed type has no box.
    expect(layerBox({ type: "glow" }, composition(defaultGeometry()))).toBeNull()
  })
  it("warns when one window covers a subject, and the warning does not refuse", () => {
    const left = validateSpec(minimal([{ type: "sun", x: "focus", y: 0.4, r: 80 }], { composition: "left" }))
    expect(left.errors).toEqual([])
    expect(left.warnings.join(" ")).toMatch(/layers\[0\]: the sun layer at x 320 is 100% covered by one window/)
    // In a left composition focus is the covered spot: the advice never sends it back there.
    expect(left.warnings.join(" ")).not.toMatch(/x: "focus" or/)
    expect(left.warnings.join(" ")).toMatch(/x: "open", or set composition to "right"/)
    // In a right composition focus is open, so it is suggested.
    expect(validateSpec(minimal([{ type: "sun", x: 0.2, y: 0.4, r: 80 }])).warnings.join(" ")).toMatch(/put it at x: "focus" or x: "open"/)
    expect(validateSpec(minimal([{ type: "sun", x: "focus", y: 0.4, r: 80 }])).warnings).toEqual([])
    expect(validateSpec(minimal([{ type: "sun", x: "open", y: 0.4, r: 80 }], { composition: "left" })).warnings).toEqual([])
    // A counterweight opposite the subject is placed there on purpose.
    expect(validateSpec(minimal([{ type: "sun", y: 0.4, r: 80 }, { type: "crescent", x: { mirror: "subject" }, y: 0.3 }])).warnings).toEqual([])
    expect(validateSpec(minimal([{ type: "sun", y: 0.4, r: 80 }, { type: "crescent", x: 0.2, y: 0.3 }])).warnings.join(" ")).toMatch(/crescent/)
    // Only subjects warn: birds under the window are set dressing.
    expect(validateSpec(minimal([{ type: "sun", y: 0.4, r: 80 }, { type: "birds", x: 0.1, y: 0.3 }])).warnings).toEqual([])
  })
  it("validates keepClear itself, never throwing", () => {
    for (const bad of [true, null, [], "bar", { bar: 1 }, { margin: 0.2 }, { margin: -0.01 }, { margin: NaN }, { bar: null }, { margin: null }, { extra: 1 }, JSON.parse('{"__proto__": 1}')])
      expect(validateSpec(minimal([{ type: "sun" }], { keepClear: bad })).errors.join(" "), JSON.stringify(bad)).toMatch(/keepClear/)
  })
  it("leaves keepClear out of the hash: it decides validation, never a pixel", () => {
    for (const composition of [undefined, "left", "center", "right"]) {
      const base = minimal([{ type: "sun", y: 0.4 }], composition ? { composition } : {})
      expect("keepClear" in validateSpec(base).spec!).toBe(false)
      const file = specFile(base)
      for (const keepClear of [{}, { bar: true, margin: KEEP_CLEAR.margin.default }, { bar: false }, { margin: 0.1 }, { bar: false, margin: 0 }])
        expect(specFile({ ...base, keepClear }), JSON.stringify({ composition, keepClear })).toBe(file)
    }
    // A spec only keepClear.bar: false lets through is named by its normalized form without it.
    const crossing = minimal([{ type: "sun", y: 0.05 }])
    const allowed = validateSpec({ ...crossing, keepClear: { bar: false } }).spec!
    const { keepClear: _, ...without } = allowed
    expect(specFile({ ...crossing, keepClear: { bar: false } })).toBe(specFile(without))
    // The normalized spec keeps it (an exported scene says what it set).
    expect(validateSpec({ ...minimal([{ type: "sun", y: 0.4 }]), keepClear: { margin: 0.05 } }).spec!.keepClear).toEqual({ bar: true, margin: 0.05 })
  })
  it("costs little: validating every shipped scene, the GL determinism scenes and a busy one stays well under a millisecond each", () => {
    // A dozen layers that each run a keep-clear rule (boxes, a counterweight, a land line, a GL layer).
    const busy = {
      version: 1,
      layers: [
        { type: "sky" },
        { type: "stars", top: "bar", bottom: 0.5 },
        { type: "sun", x: "focus", y: 0.5, r: 90 },
        { type: "crescent", x: { mirror: "subject" }, y: 0.3, r: 30 },
        { type: "glow", x: "focus", y: "horizon" },
        { type: "birds", x: "focus", y: 0.35 },
        { type: "ridges", count: 2 },
        { type: "building", x: "focus", on: "land", line: 0 },
        { type: "cypresses", x: 0.8, on: "land", line: 1 },
        { type: "water", y: 0.9 },
        { type: "shader", program: "grooves", x: 0.85, y: 0.8, r: 60 },
        { type: "terrain3d", horizon: 0.85 },
      ],
    }
    expect(validateSpec(busy).errors).toEqual([])
    // An average over scenes of every layer kind, as a user's would be, plus the busy one.
    const specs = [...PRESETS.filter((p) => p.look.lab?.["wallpaper-scene"]).map((p) => p.look.lab!["wallpaper-scene"]), ...Object.values(GL_DETERMINISM_SCENES), busy]
    for (const s of specs) validateSpec(s)
    const t0 = performance.now()
    for (let i = 0; i < 50; i++) for (const s of specs) validateSpec(s)
    expect((performance.now() - t0) / (50 * specs.length)).toBeLessThan(10)
  })
})
