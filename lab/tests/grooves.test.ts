// The grooves shader program (the groove sun): its params exist only for
// that program, are ranged and refused with the reason, leave every other
// shader layer's normalized form (and hash) as it was, cost by the disc's
// box, resolve to a disc job, scissor to the disc's box on the output, and
// make the layer a focal subject. Drawing needs a browser:
// scripts/grooves-alias.cjs checks the grooves across output sizes, and
// scripts/gl-determinism.cjs the bytes.
import { describe, expect, it } from "vitest"
import { isSubject, PRIMITIVE_BY_TYPE } from "../src/wallpaper/catalog"
import { CANVAS, COST } from "../src/wallpaper/cost"
import { derivePalette } from "../src/wallpaper/palette"
import { defaultGeometry, renderSpec } from "../src/wallpaper/render"
import { describeCatalog, legacySpecFile, rasterCost, sceneJsonSchema, specHash, usesGl, validateSpec } from "../src/wallpaper/spec"
import { discRect, jobKey, type ShaderJob } from "../src/wallpaper/gl/jobs"
import { discShare, GROOVES_EXAMPLE } from "../src/wallpaper/gl/prims"
import { fragmentSource, PROGRAM_EVALS, PROGRAM_PARAMS, PROGRAMS } from "../src/wallpaper/gl/programs"

const dark = derivePalette({ background: "#141615", foreground: "#f1efea", accent: "#fd8c60", polarity: "dark" })
const minimal = (layers: unknown[]) => ({ version: 1, seed: 1, layers })
const spec = (layers: unknown[]) => validateSpec(minimal(layers)).spec!
const GROOVES_KEYS = PROGRAM_PARAMS.grooves
const shader = PRIMITIVE_BY_TYPE.get("shader")!
const jobOf = (layer: object, size?: { w: number; h: number }) => renderSpec(spec([layer]), dark, defaultGeometry(), size).gl.jobs[0] as ShaderJob

describe("grooves params", () => {
  it("exist only for program grooves: refused on another program, or with none named", () => {
    for (const [layer, got] of [
      [{ type: "shader", program: "warp", r: 200 }, '"warp"'],
      [{ type: "shader", r: 200 }, '"warp"'],
      [{ type: "shader", program: "mesh", sheen: 0.5, x: "focus" }, '"mesh"'],
    ] as const) {
      const r = validateSpec(minimal([layer]))
      expect(r.spec, JSON.stringify(layer)).toBeNull()
      expect(r.errors.join("\n")).toContain(`only for program grooves (this layer's program is ${got})`)
    }
  })
  it("are ranged, typed and refused with the reason", () => {
    const bad: [object, string][] = [
      [{ r: 39 }, "layers[0].r: must be 40 to 600"],
      [{ r: 601 }, "layers[0].r: must be 40 to 600"],
      [{ tilt: 0.61 }, "layers[0].tilt: must be 0 to 0.6"],
      [{ tilt: -0.1 }, "layers[0].tilt: must be 0 to 0.6"],
      [{ labelR: 0.51 }, "layers[0].labelR: must be 0 to 0.5"],
      [{ grooves: 161 }, "layers[0].grooves: must be 8 to 160"],
      [{ grooves: 7 }, "layers[0].grooves: must be 8 to 160"],
      [{ grooves: 40.5 }, "layers[0].grooves: must be a whole number"],
      [{ tracks: 7 }, "layers[0].tracks: must be 0 to 6"],
      [{ sheen: 1.2 }, "layers[0].sheen: must be 0 to 1"],
      [{ sheenAngle: 181 }, "layers[0].sheenAngle: must be -180 to 180"],
      [{ sheen: Number.NaN }, "layers[0].sheen: must be a finite number"],
      [{ label: "#ff0000" }, "layers[0].label: must be a role"],
      [{ x: "middle" }, "layers[0].x: must be a number, one of focus, horizon, bar"],
      [{ y: { at: "horizon", d: 2 } }, "layers[0].y: must be a fraction"],
      [{ clip: "horizon" }, "layers[0].clip: unknown param for shader"],
    ]
    for (const [extra, msg] of bad) {
      const r = validateSpec(minimal([{ type: "shader", program: "grooves", ...extra }]))
      expect(r.spec, msg).toBeNull()
      expect(r.errors.join("\n"), msg).toContain(msg)
    }
  })
  it("fill their defaults for grooves only, so every other shader layer normalizes as before", () => {
    const warp = spec([{ type: "shader", program: "warp" }]).layers[0]!
    for (const k of GROOVES_KEYS) expect(Object.hasOwn(warp, k), k).toBe(false)
    const grooves = spec([{ type: "shader", program: "grooves" }]).layers[0]!
    for (const k of GROOVES_KEYS) expect(grooves[k], k).toEqual(shader.params[k]!.default)
    // Pinned: a warp scene's spec hash, so a grooves param never reaches another program's hash.
    const warpScene = { version: 1, seed: 2, layers: [{ type: "sky" }, { type: "shader", program: "warp", colors: ["sky-top", "horizon", "glow"], scale: 2, bottom: "horizon" }, { type: "sun", x: "focus", y: 0.5, r: 90 }] }
    expect(specHash(warpScene)).toBe("a5939aa5")
    // And under the order-sensitive hash scheme a look's saved file name may still use.
    expect(legacySpecFile(warpScene)).toBe("wallpaper-62451fbb.webp")
  })
  it("quote a bad program clipped, however long", () => {
    const r = validateSpec(minimal([{ type: "shader", program: "x".repeat(5000), r: 200 }]))
    expect(r.spec).toBeNull()
    for (const e of r.errors) expect(e.length).toBeLessThan(400)
  })
  it("refuse prototype names as params, as every layer does", () => {
    const r = validateSpec(minimal([{ type: "shader", program: "grooves", toString: 1 }]))
    expect(r.errors.join()).toContain("layers[0].toString: unknown param")
  })
  it("are in the JSON Schema, allowed only under program grooves", () => {
    const branch = (sceneJsonSchema() as { properties: { layers: { items: { oneOf: { properties: { type: { const: string } }; allOf?: { if: unknown; else: { properties: Record<string, boolean> } }[] }[] } } } }).properties.layers.items.oneOf.find((b) => b.properties.type.const === "shader")!
    // One condition per program with params of its own (grooves, sea).
    const only = branch.allOf!.filter((c) => JSON.stringify(c.if) === JSON.stringify({ required: ["program"], properties: { program: { enum: ["grooves"] } } }))
    expect(only).toHaveLength(1)
    // x and y are the disc's center, and the nebula's (their own condition).
    expect(Object.keys(only[0]!.else.properties).sort()).toEqual(GROOVES_KEYS.filter((k) => k !== "x" && k !== "y").sort())
    const centered = branch.allOf!.filter((c) => JSON.stringify(c.if) === JSON.stringify({ required: ["program"], properties: { program: { enum: ["grooves", "nebula"] } } }))
    expect(centered).toHaveLength(1)
    expect(Object.keys(centered[0]!.else.properties).sort()).toEqual(["x", "y"])
  })
  it("are described for an agent: the program's params, its example, the subject condition", () => {
    const c = describeCatalog()
    const g = (c.programs as Record<string, { params: readonly string[]; example?: object }>).grooves!
    expect(g.params).toEqual(GROOVES_KEYS)
    expect(validateSpec(minimal([g.example])).errors).toEqual([])
    const p = c.primitives.find((x) => x.type === "shader")!
    // subject stays a boolean an agent can test; the condition is beside it.
    expect(p.subject).toBe(false)
    expect(p.subjectWhen).toEqual({ param: "program", is: ["grooves"] })
    expect(c.primitives.find((x) => x.type === "sun")).toMatchObject({ subject: true, subjectWhen: null })
    expect(p.params.r).toMatchObject({ min: 40, max: 600, only: { param: "program", is: ["grooves"] } })
  })
})

describe("grooves cost", () => {
  const cost = (l: object) => rasterCost(spec([l]).layers) - COST.base - 2 * COST.element
  it("is its shading over the disc's box only", () => {
    const r = 200
    expect(cost({ type: "shader", program: "grooves", r })).toBeCloseTo(COST.gl + COST.shaderEval * PROGRAM_EVALS.grooves.fixed * ((2 * r) / CANVAS.w) * ((2 * r) / CANVAS.h), 9)
    expect(cost({ type: "shader", program: "grooves", r: 400 })).toBeGreaterThan(cost({ type: "shader", program: "grooves", r: 200 }))
    expect(cost({ type: "shader", program: "grooves", r: 300, tilt: 0.5 })).toBeLessThan(cost({ type: "shader", program: "grooves", r: 300 }))
    // A band thinner than the disc cuts the box.
    expect(cost({ type: "shader", program: "grooves", r: 300, top: 0.5, bottom: 0.6 })).toBeLessThan(cost({ type: "shader", program: "grooves", r: 300 }))
    // Octaves draw nothing in grooves.
    expect(cost({ type: "shader", program: "grooves", octaves: 6 })).toBeCloseTo(cost({ type: "shader", program: "grooves", octaves: 1 }), 9)
  })
  it("never passes a full canvas, however large the disc", () => {
    expect(discShare({ r: 600, tilt: 0, top: 0, bottom: 1 })).toBeCloseTo((1200 / 1920) * 1, 9)
    expect(discShare({ r: 1e9, tilt: 0, top: "bar", bottom: "horizon" })).toBe(1)
    // Low enough to clear the bar band (keep-clear boxes the disc).
    expect(validateSpec(minimal([{ type: "shader", program: "grooves", r: 600, y: 0.9 }])).errors).toEqual([])
  })
})

describe("a grooves job", () => {
  it("carries the disc, anchors in design px and the label in hex; other programs carry none", () => {
    const r = renderSpec(spec([{ ...GROOVES_EXAMPLE }]), dark, defaultGeometry())
    const job = r.gl.jobs[0] as ShaderJob
    expect(job.program).toBe("grooves")
    expect(job.disc).toMatchObject({ r: 210, tilt: 0.12, labelR: 0.32, grooves: 48, tracks: 4, sheen: 0.55, sheenAngle: 35 })
    expect(job.disc!.x).toBeCloseTo(r.comp.focus.x, 6)
    expect(job.disc!.y).toBeCloseTo(r.comp.horizon, 6)
    expect(job.bottom).toBeCloseTo(r.comp.horizon, 6)
    expect(job.disc!.label).toMatch(/^#[0-9a-f]{6}$/)
    expect(job.colors).toHaveLength(3)
    expect("disc" in jobOf({ type: "shader", program: "warp" })).toBe(false)
  })
  it("keys by the disc: moving it is another bitmap", () => {
    expect(jobKey(jobOf({ type: "shader", program: "grooves", r: 200 }))).not.toBe(jobKey(jobOf({ type: "shader", program: "grooves", r: 201 })))
  })
  it("is a focal subject, half as wide as its radius; a warp layer is not", () => {
    const r = renderSpec(spec([{ type: "sky" }, { type: "shader", program: "grooves", r: 230 }, { type: "shader", program: "warp", octaves: 1 }]), dark, defaultGeometry())
    expect(r.subjects).toHaveLength(1)
    expect(r.subjects[0]).toMatchObject({ layer: 1, type: "shader", half: 230 })
    expect(isSubject(shader, { program: "warp" })).toBe(false)
    expect(isSubject(shader, { program: "grooves" })).toBe(true)
  })
})

describe("the disc's scissor box", () => {
  const job = (o: Partial<ShaderJob["disc"]> = {}, frame: Partial<ShaderJob> = {}): ShaderJob => {
    const j = jobOf({ type: "shader", program: "grooves" })
    return { ...j, ...frame, disc: { ...j.disc!, ...o } }
  }
  it("bounds the disc with 2 px for its edge, in output px", () => {
    const j = job({ x: 1000, y: 500, r: 100, tilt: 0 })
    expect(discRect(j)).toEqual({ x: 898, y: 398, w: 204, h: 204 })
    expect(discRect(job({ x: 1000, y: 500, r: 100, tilt: 0.5 }))).toEqual({ x: 898, y: 448, w: 204, h: 104 })
  })
  it("scales with the output: 4K is twice 1080p", () => {
    const j = { ...job({ x: 1000, y: 500, r: 100, tilt: 0 }), w: 3840, h: 2160, bottom: 2000 }
    expect(discRect(j)).toEqual({ x: 1798, y: 798, w: 404, h: 404 })
  })
  it("is cut to the output's edges and to the band", () => {
    expect(discRect(job({ x: 1900, y: 40, r: 100, tilt: 0 }))).toEqual({ x: 1798, y: 0, w: 122, h: 142 })
    expect(discRect({ ...job({ x: 1000, y: 500, r: 100, tilt: 0 }), top: 450, bottom: 520 })).toEqual({ x: 898, y: 448, w: 204, h: 74 })
  })
  it("is null when nothing of the disc is on the output or in the band", () => {
    expect(discRect(job({ x: -500, y: 500, r: 100 }))).toBeNull()
    expect(discRect(job({ x: 1000, y: 2000, r: 100 }))).toBeNull()
    expect(discRect({ ...job({ x: 1000, y: 500, r: 100, tilt: 0 }), top: 700, bottom: 300 })).toBeNull()
    expect(discRect({ ...job({ x: 1000, y: 500, r: 100, tilt: 0 }), top: 650, bottom: 1080 })).toBeNull()
    expect(discRect({ ...jobOf({ type: "shader", program: "warp" }) })).toBeNull()
  })
})

describe("the grooves program", () => {
  const src = fragmentSource("grooves")
  it("reads derivatives (every pixel shaded, the coverage its own) and measures one px by rho's gradient length", () => {
    expect(src).toMatch(/^#define DERIVATIVES\n#define DENSITY\n/)
    expect(src).toContain("length(vec2(dFdx(rho), dFdy(rho)))")
    expect(src).not.toMatch(/fwidth\(rho\)/)
    // Other programs are untouched by the coverage path.
    expect(fragmentSource("warp")).not.toContain("#define DENSITY")
  })
  it("fades its grooves to their mean between a 4 and a 2 px pitch", () => {
    expect(src).toContain("1.0 - smoothstep(0.25, 0.5, aa * uGrooves)")
  })
})

describe("a grooves record as a scene's sun", () => {
  it("is the scene's only subject, in the right third", () => {
    const scene = spec([{ type: "sky" }, { type: "shader", program: "grooves", x: "focus", y: 0.55, r: 160 }, { type: "waves", top: 0.8, bottom: 0.95 }])
    expect(usesGl(scene)).toBe(true)
    const r = renderSpec(scene, dark, defaultGeometry())
    expect(r.subjects.map((x) => x.type)).toEqual(["shader"])
    expect(r.subjects[0]!.x).toBeGreaterThan(r.comp.open.x0)
  })
})

describe("the grooves docs", () => {
  it("show GROOVES_EXAMPLE as the catalog's grooves example, and the schema says how to see the grooves", () => {
    const grooves = describeCatalog().programs.grooves
    expect(grooves).toBeDefined()
    expect(grooves!.example).toEqual(GROOVES_EXAMPLE)
    const shader = (sceneJsonSchema() as { properties: { layers: { items: { oneOf: { description: string; properties: { type: { const: string } } }[] } } } }).properties.layers.items.oneOf.find((b) => b.properties.type.const === "shader")!
    expect(shader.description).toContain("give the disc about r / 4 grooves or fewer to see them (48 at r 200)")
  })
})

describe("a grooves record under the keep-clear rules and counterweights", () => {
  const disc = (o: object) => ({ type: "shader", program: "grooves", ...o })
  it("is refused for reaching into the bar band, like a sun", () => {
    const r = validateSpec(minimal([disc({ y: 0.05, r: 200 })]))
    expect(r.spec).toBeNull()
    expect(r.errors.join(" ")).toMatch(/layers\[0\]: the shader layer reaches up to y -/)
    // Squashed by its tilt, the same disc a little lower clears the band.
    expect(validateSpec(minimal([disc({ y: 0.3, r: 200, tilt: 0.6 })])).errors).toEqual([])
    // Another program is a field, never boxed.
    expect(validateSpec(minimal([{ type: "shader", program: "warp", top: 0, bottom: 0.2 }])).errors).toEqual([])
  })
  it("gets the one-window warning when the first window covers it", () => {
    const r = validateSpec(minimal([disc({ x: 0.2, y: 0.5, r: 60 })]))
    expect(r.spec).not.toBeNull()
    expect(r.warnings.join(" ")).toMatch(/layers\[0\]: the shader layer at x 384 is 100% covered by one window/)
    expect(validateSpec(minimal([disc({ x: "focus", y: 0.5, r: 60 })])).warnings).toEqual([])
  })
  it("is the subject a counterweight mirrors", () => {
    const r = validateSpec(minimal([disc({ y: 0.5 }), { type: "glow", x: { mirror: "subject" } }]))
    expect(r.errors).toEqual([])
    expect(r.spec).not.toBeNull()
    // A warp layer is no subject: the same counterweight has none to mirror.
    const none = validateSpec(minimal([{ type: "shader", program: "warp" }, { type: "glow", x: { mirror: "subject" } }]))
    expect(none.errors.join(" ")).toContain("a shader with program grooves")
    // A record placed at the focus is the subject a counterweight mirrors.
    expect(validateSpec(minimal([{ type: "sky" }, disc({ x: "focus", y: 0.55, r: 160 }), { type: "glow", x: { mirror: "subject" }, opacity: 0.2 }])).errors).toEqual([])
  })
})

describe("every shader program's source", () => {
  it("has balanced preprocessor blocks, at most one #else each (a merge once doubled one and blanked every shader)", () => {
    for (const program of PROGRAMS) {
      const depth: number[] = []
      for (const line of fragmentSource(program).split("\n").map((l) => l.trim())) {
        if (line.startsWith("#ifdef") || line.startsWith("#ifndef")) depth.push(0)
        else if (line.startsWith("#else")) {
          expect(depth.length, program).toBeGreaterThan(0)
          expect(++depth[depth.length - 1]!, program).toBe(1)
        } else if (line.startsWith("#endif")) expect(depth.pop(), program).not.toBeUndefined()
      }
      expect(depth, program).toEqual([])
    }
  })
})
