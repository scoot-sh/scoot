// terrain3d's shapes (mountains, dunes, mesas, snowfield): the guarantee
// that mountains are untouched (spec, hash, job and mesh pinned bit for bit
// from before shapes existed), the shape params' validation, the height
// functions' pieces and their band-limiting, determinism and bounds at the
// params' extremes, the cost terms, and the shadow bake over every shape.
// Drawing needs a browser: scripts/gl-determinism.cjs and
// scripts/terrain-light-check.cjs cover the pixels.
import { describe, expect, it } from "vitest"
import { createHash } from "node:crypto"
import { COST } from "../src/wallpaper/cost"
import { derivePalette } from "../src/wallpaper/palette"
import { defaultGeometry, renderSpec } from "../src/wallpaper/render"
import { describeCatalog, legacySpecFile, rasterCost, sceneJsonSchema, validateSpec } from "../src/wallpaper/spec"
import { legacySceneHash } from "../src/wallpaper/grain"
import { jobKey, type TerrainJob } from "../src/wallpaper/gl/jobs"
import { terrainOverdraw, terrainSteepness } from "../src/wallpaper/gl/prims"
import { duneProfile, REPOSE, SHAPE_KEYS, SHAPE_PARAMS, SHAPES, shapeHeight, shapeNoiseEvals, slipShare, smoothMin, terrace } from "../src/wallpaper/gl/shapes"
import { gradientNoise, terrainMesh } from "../src/wallpaper/gl/terrain"

const dark = derivePalette({ background: "#141615", foreground: "#f1efea", accent: "#fd8c60", polarity: "dark" })
const minimal = (layers: unknown[]) => ({ version: 1, seed: 1, layers })
const layer = (l: object) => validateSpec(minimal([{ type: "terrain3d", ...l }]))
const jobOf = (l: object): TerrainJob => renderSpec(layer(l).spec!, dark, defaultGeometry()).gl.jobs[0] as TerrainJob
/** Small terrain scenes: mountains at each hour, and one per other shape. */
const SCENES: Record<string, Record<string, unknown>> = {
  "mountains-golden": { version: 1, seed: 2, layers: [{ type: "sky" }, { type: "sun", x: "focus", y: 0.45, r: 90 }, { type: "terrain3d", hour: "golden", shadows: 0.8, detail: 96 }] },
  "mountains-blue": { version: 1, seed: 3, layers: [{ type: "terrain3d", hour: "blue", ridged: 0.9, detail: 96 }] },
  "mountains-day": { version: 1, seed: 4, layers: [{ type: "terrain3d", style: "wireframe", detail: 96 }] },
  dunes: { version: 1, seed: 5, layers: [{ type: "sky" }, { type: "terrain3d", shape: "dunes", wind: 30, hour: "golden", detail: 96 }] },
  mesas: { version: 1, seed: 6, layers: [{ type: "sky" }, { type: "terrain3d", shape: "mesas", strata: 4, detail: 96 }] },
  snowfield: { version: 1, seed: 7, layers: [{ type: "sky" }, { type: "terrain3d", shape: "snowfield", hour: "blue", detail: 96 }] },
}
const scene = (name: string) => SCENES[name]!
const sha = (a: ArrayBufferView) => createHash("sha256").update(Buffer.from(a.buffer, a.byteOffset, a.byteLength)).digest("hex").slice(0, 16)
const sceneJob = (name: string) => renderSpec(validateSpec(scene(name)).spec!, dark, defaultGeometry()).gl.jobs[0] as TerrainJob
/** A valid value for each shape param, and the shape that takes it. */
const SAMPLE: Record<string, number> = { wind: -30, wavelength: 12, crest: 0.4, terraces: 3, ledge: 0.5, cap: 0.6, strata: 4 }

describe("terrain3d shapes: mountains are untouched", () => {
  it("draws a mountains scene's mesh and shadow bake bit for bit, at each hour (pinned: a shape param never reaches mountains)", () => {
    // [scene, spec hash, job key, positions, shadow].
    const pins: [string, string, string, string, string | null][] = [
      ["mountains-golden", "f6da1e0b", "terrain3d-1920x1080-ee46ffd3", "cef55f4d4276f9bf", "fb08ad1a6bb471d5"],
      ["mountains-blue", "7f6e0715", "terrain3d-1920x1080-ee75ea0f", "2daef500d44de5a1", "65a6a9bf0692d89c"],
      ["mountains-day", "9360ae52", "terrain3d-1920x1080-97f63e52", "8af6a5bfd904f0e1", null],
    ]
    for (const [name, hash, key, positions, shadow] of pins) {
      const job = sceneJob(name)
      const m = terrainMesh(job)
      // Pinned as the order-sensitive hashes (spec.ts legacySpecFile,
      // grain.ts legacySceneHash); specHash and jobKey sort keys now.
      expect(legacySpecFile(scene(name)), name).toBe(`wallpaper-${hash}.webp`)
      expect(`${job.kind}-${job.w}x${job.h}-${legacySceneHash(job)}`, name).toBe(key)
      expect(sha(m.positions), name).toBe(positions)
      expect(m.shadow ? sha(m.shadow) : null, name).toBe(shadow)
    }
  })
  it("leaves shape and every shape param out of a mountains spec and job; naming mountains draws the same job", () => {
    const l = layer({}).spec!.layers[0]!
    for (const k of ["shape", ...SHAPE_KEYS]) expect(Object.hasOwn(l, k), k).toBe(false)
    const job = jobOf({})
    expect(Object.hasOwn(job, "shape")).toBe(false)
    expect(jobKey(jobOf({ shape: "mountains" }))).toBe(jobKey(job))
    expect(jobKey(jobOf({ shape: "mountains", hour: "golden" }))).toBe(jobKey(jobOf({ hour: "golden" })))
  })
})

describe("terrain3d shapes: validation", () => {
  it("refuses a shape param the layer's shape does not use, in one sentence naming the fix", () => {
    for (const k of SHAPE_KEYS)
      for (const shape of [undefined, ...SHAPES]) {
        const takes = (SHAPE_PARAMS[k].shapes as readonly string[]).includes(shape ?? "mountains")
        const r = layer(shape ? { shape, [k]: SAMPLE[k] } : { [k]: SAMPLE[k] })
        if (takes) {
          expect(r.errors, `${k} ${shape}`).toEqual([])
          continue
        }
        const wants = SHAPE_PARAMS[k].shapes.map((s) => `"${s}"`).join(" or ")
        expect(r.errors, `${k} ${shape}`).toEqual([`layers[0]: ${k} needs shape ${wants} (this layer's shape is "${shape ?? "mountains"}")`])
      }
    expect(layer({ shape: "snowfield", wavelength: 5, crest: 0.2, cap: 0.5 }).errors).toEqual([
      'layers[0]: wavelength, crest need shape "dunes"; cap needs shape "mesas" (this layer\'s shape is "snowfield")',
    ])
  })
  it("reports a shape refusal and a light refusal together", () => {
    expect(layer({ wind: 10, fogSun: 0.2 }).errors).toEqual([
      'layers[0]: wind needs shape "dunes" or "snowfield" (this layer\'s shape is "mountains"); fogSun needs hour "golden" or "blue" (hour "day" is the one-light shading, tinted by lit)',
    ])
  })
  it("refuses an unknown shape and out-of-range shape params, without piling cross-param refusals on top", () => {
    const bad: [object, string][] = [
      [{ shape: "canyon", wind: 3 }, "layers[0].shape: must be one of mountains, dunes, mesas, snowfield"],
      [{ shape: "dunes", wavelength: 1 }, "layers[0].wavelength: must be 2 to 40"],
      [{ shape: "dunes", crest: 1.5 }, "layers[0].crest: must be 0 to 1"],
      [{ shape: "dunes", wind: 200 }, "layers[0].wind: must be -180 to 180"],
      [{ shape: "mesas", terraces: 2.5 }, "layers[0].terraces: must be a whole number"],
      [{ shape: "mesas", terraces: 0 }, "layers[0].terraces: must be 1 to 12"],
      [{ shape: "mesas", ledge: 0 }, "layers[0].ledge: must be 0.05 to 1"],
      [{ shape: "mesas", cap: NaN }, "layers[0].cap: must be a finite number"],
      [{ shape: "mesas", strata: 25 }, "layers[0].strata: must be 0 to 24"],
    ]
    for (const [l, msg] of bad) {
      const r = layer(l)
      expect(r.spec, msg).toBeNull()
      expect(r.errors, msg).toHaveLength(1)
      expect(r.errors[0], msg).toContain(msg)
    }
  })
  it("accepts its own normalized spec again, unchanged, for every shape (the lab validates a composed spec twice)", () => {
    const cases = [{ shape: "dunes" }, { shape: "dunes", wind: 90, crest: 0 }, { shape: "mesas", strata: 0, hour: "golden" }, { shape: "snowfield", wind: -10, hour: "blue" }, { shape: "mountains" }]
    for (const l of cases) {
      const once = layer(l).spec!
      expect(once, JSON.stringify(l)).not.toBeNull()
      expect(validateSpec(once).spec, JSON.stringify(l)).toEqual(once)
    }
    for (const name of ["dunes", "mesas", "snowfield"]) {
      const once = validateSpec(scene(name)).spec!
      expect(once, name).not.toBeNull()
      expect(validateSpec(once).spec, name).toEqual(once)
    }
  })
  it("keeps the shape params the spec left out out of the normalized spec, and fills them in the job", () => {
    const l = layer({ shape: "mesas", cap: 0.6 }).spec!.layers[0]!
    expect(l.cap).toBe(0.6)
    for (const k of ["terraces", "ledge", "strata"]) expect(Object.hasOwn(l, k), k).toBe(false)
    expect(jobOf({ shape: "mesas", cap: 0.6 }).shape).toEqual({ kind: "mesas", terraces: SHAPE_PARAMS.terraces.default, ledge: SHAPE_PARAMS.ledge.default, cap: 0.6, strata: SHAPE_PARAMS.strata.default })
    expect(jobOf({ shape: "dunes" }).shape).toEqual({ kind: "dunes", wind: 20, wavelength: 9, crest: 0.7 })
    expect(jobOf({ shape: "snowfield", wind: 5 }).shape).toEqual({ kind: "snowfield", wind: 5 })
  })
  it("fills amp per shape when the spec leaves it out, into the normalized spec, and keeps a named one", () => {
    const amp = (l: object) => layer(l).spec!.layers[0]!.amp
    expect(amp({})).toBe(9)
    expect(amp({ shape: "mountains" })).toBe(9)
    expect(amp({ shape: "mesas" })).toBe(9)
    expect(amp({ shape: "dunes" })).toBe(1.8)
    expect(amp({ shape: "snowfield" })).toBe(3.5)
    expect(amp({ shape: "dunes", amp: 4 })).toBe(4)
    for (const shape of SHAPES) {
      const once = layer({ shape }).spec!
      expect(validateSpec(once).spec, shape).toEqual(once)
    }
    // The default dune keeps its slip face at the angle of repose: its share stays under the symmetric 0.5.
    expect(slipShare(1.8, SHAPE_PARAMS.wavelength.default, SHAPE_PARAMS.crest.default)).toBeLessThan(0.5)
    expect(slipShare(1.8 * 1.25, SHAPE_PARAMS.wavelength.default, SHAPE_PARAMS.crest.default)).toBe(0.5)
  })
  it("documents the shapes for an agent and in the schema", () => {
    expect(describeCatalog().shapes).toContain('"mesas"')
    const t = (sceneJsonSchema() as { properties: { layers: { items: { oneOf: { properties: Record<string, { default?: unknown; description: string; enum?: string[] }> }[] } } } }).properties.layers.items.oneOf.find((p) => (p.properties.type as unknown as { const: string }).const === "terrain3d")!
    expect(t.properties.shape!.enum).toEqual([...SHAPES])
    expect(t.properties.shape!.default).toBeUndefined()
    expect(t.properties.cap!.description).toContain("mesas only; left out: 0.45")
    expect(t.properties.wind!.description).toContain("dunes and snowfield only")
  })
})

describe("terrain3d shapes: the pieces of the height", () => {
  it("duneProfile runs 0 at the troughs to 1 at the crest, continuously, for every crest and slip", () => {
    for (const crest of [0, 0.3, 0.7, 1])
      for (const slip of [0.06, 0.2, 0.5]) {
        expect(duneProfile(0, crest, slip)).toBe(0)
        expect(duneProfile(1 - slip, crest, slip)).toBeCloseTo(1, 12)
        expect(duneProfile(1 - 1e-12, crest, slip)).toBeCloseTo(0, 9)
        let last = 0
        for (let i = 0; i <= 2000; i++) {
          const v = duneProfile(i / 2000 - 1e-15 * (i === 2000 ? 1 : 0), crest, slip)
          expect(v).toBeGreaterThanOrEqual(-1e-12)
          expect(v).toBeLessThanOrEqual(1 + 1e-12)
          // No jump: neighbors 1/2000 apart differ by at most the steepest slope's step (2 / slip).
          if (i) expect(Math.abs(v - last)).toBeLessThanOrEqual((2 / slip) * (1 / 2000) + 1e-9)
          last = v
        }
      }
  })
  it("slipShare keeps a slip face at the angle of repose until the dune is too tall for its wavelength", () => {
    // Its steepest slope: (1.5 + 0.5 crest) height / (slip lambda), at most REPOSE while the share is free.
    for (const [h, lambda, crest] of [
      [1, 20, 0.7],
      [0.5, 9, 0],
      [2, 30, 1],
    ] as const) {
      const s = slipShare(h, lambda, crest)
      expect(((1.5 + 0.5 * crest) * h) / (s * lambda)).toBeCloseTo(REPOSE, 9)
    }
    expect(slipShare(0, 9, 0.7)).toBe(0.06)
    expect(slipShare(40, 2, 1)).toBe(0.5)
  })
  it("terrace steps from 0 to 1 in k flat treads, continuous and never decreasing", () => {
    for (const k of [1, 3, 12])
      for (const ledge of [0.05, 0.3, 1]) {
        expect(terrace(0, k, ledge)).toBe(0)
        expect(terrace(1, k, ledge)).toBe(1)
        let last = 0
        for (let i = 0; i <= 4000; i++) {
          const v = terrace(i / 4000, k, ledge)
          expect(v).toBeGreaterThanOrEqual(last - 1e-12)
          expect(v - last).toBeLessThanOrEqual(1 / k / (ledge / k) / 4000 * 1.5 + 1e-9)
          last = v
        }
        // A tread is flat: the first (1 - ledge) of each step holds its level.
        if (ledge < 1) expect(terrace((0.5 * (1 - ledge)) / k, k, ledge)).toBe(0)
      }
  })
  it("smoothMin is min away from the knee, never above it, and exactly min at k 0", () => {
    expect(smoothMin(0.2, 1, 0.1)).toBe(0.2)
    expect(smoothMin(3, 1, 0.1)).toBe(1)
    expect(smoothMin(1, 1, 0.2)).toBeCloseTo(0.95, 12)
    expect(smoothMin(0.97, 1, 0)).toBe(0.97)
    for (let a = 0.5; a < 1.5; a += 0.01) expect(smoothMin(a, 1, 0.3)).toBeLessThanOrEqual(Math.min(a, 1))
  })
})

describe("terrain3d shapes: the mesh", () => {
  const extremes: object[] = [
    {},
    { amp: 0 },
    { amp: 40, scale: 2, detail: 64 },
    { amp: 40, scale: 80, detail: 64 },
    { detail: 32, depth: 200, fov: 20, plains: 0, valley: 1 },
    { detail: 64, depth: 10, fov: 100, plains: 1, valley: 0, octaves: 8 },
    { detail: 64, octaves: 1, ridged: 0 },
  ]
  const shapeExtremes: Record<string, object[]> = {
    dunes: [{}, { wavelength: 2, crest: 1, wind: -180 }, { wavelength: 40, crest: 0, wind: 180 }, { wind: 90 }],
    mesas: [{}, { terraces: 1, ledge: 0.05, cap: 0.1, strata: 0 }, { terraces: 12, ledge: 1, cap: 1, strata: 24 }],
    snowfield: [{}, { wind: -90 }, { wind: 180 }],
  }
  it("is finite, never below 0 and at most about amp, at every shape's extremes", () => {
    for (const [shape, params] of Object.entries(shapeExtremes))
      for (const p of params)
        for (const e of extremes) {
          // The budget refuses some of these as specs; the mesh must still hold up for any job.
          const job = { ...jobOf({ shape, detail: 48, ...p }), ...e } as TerrainJob
          const { positions, top } = terrainMesh(job)
          const label = JSON.stringify({ shape, ...e, ...p })
          let ok = true
          for (let v = 1; v < positions.length; v += 3) if (!(Number.isFinite(positions[v]!) && positions[v]! >= -0.05 * job.amp - 1e-6 && positions[v]! <= 1.06 * job.amp + 1e-6)) ok = false
          expect(ok, label).toBe(true)
          expect(Number.isFinite(top), label).toBe(true)
        }
  })
  it("is deterministic and follows the seed, and each shape builds its own land", () => {
    const keys = new Set<string>()
    for (const shape of SHAPES) {
      const a = terrainMesh(jobOf({ shape, detail: 80 }))
      const b = terrainMesh(jobOf({ shape, detail: 80 }))
      expect(sha(a.positions), shape).toBe(sha(b.positions))
      const j = jobOf({ shape, detail: 80 })
      expect(sha(terrainMesh({ ...j, seed: j.seed + 1 }).positions), shape).not.toBe(sha(a.positions))
      keys.add(sha(a.positions))
    }
    expect(keys.size).toBe(SHAPES.length)
  })
  it("names each shape scene by its mesh (a change to a shape's land is a deliberate re-pin)", () => {
    const pins: Record<string, string> = { dunes: "", mesas: "", snowfield: "" }
    for (const name of Object.keys(pins)) pins[name] = sha(terrainMesh(sceneJob(name)).positions)
    expect(pins).toEqual(SCENE_PINS)
  })
  it("terraces mesas where the grid holds a step, and fades them to the plain land where it does not", () => {
    const shape = { kind: "mesas", terraces: 4, ledge: 0.1, cap: 0.5, strata: 0 } as const
    const scale = 12
    const amp = 6
    // A land of known height: (m^1.6 / cap) runs 0..1 along x.
    const land = (sx: number) => (Math.min(Math.max(sx / 10, 0), 1) * 0.5) ** (1 / 1.6)
    const h = shapeHeight(shape, { seed: 1, amp, scale, octaves: 1 }, (sx) => land(sx), gradientNoise)
    // h climbs 1 / (scale cap) a unit: a step spans scale cap / k.
    const tread = (scale * shape.cap) / shape.terraces
    for (let i = 1; i < 100; i++) {
      const x = (i / 100) * 10 * scale * 0.98
      const plain = Math.min(land(x / scale) ** 1.6 / shape.cap, 1)
      // A fine grid: terraced, the cliff at least three steps wide, the rim rounded over three.
      const fine = { dist: 5, spacing: 0.01, rise: 1, carve: 1 }
      const cliff = Math.max(shape.ledge, (3 * fine.spacing) / tread)
      const capped = smoothMin(plain, 1, (3 * fine.spacing) / (scale * shape.cap))
      expect(h(x, -5, fine)).toBeCloseTo(amp * terrace(capped, shape.terraces, cliff), 9)
      // A grid step past 0.7 of a tread: no terraces at all.
      const coarse = { dist: 60, spacing: 0.75 * tread, rise: 1, carve: 1 }
      const rim = smoothMin(plain, 1, Math.min(0.3, (3 * coarse.spacing) / (scale * shape.cap)))
      expect(h(x, -60, coarse)).toBeCloseTo(amp * rim, 9)
    }
  })
  it("casts shadows on every shape under a low sun", () => {
    for (const shape of SHAPES) {
      const amp = shape === "dunes" || shape === "snowfield" ? 3 : 9
      const s = terrainMesh(jobOf({ shape, amp, hour: "golden", elevation: 6, azimuth: 70, detail: 100 })).shadow!
      expect(s.every((v) => v >= 0 && v <= 1), shape).toBe(true)
      expect(s.some((v) => v < 0.05), shape).toBe(true)
      expect(s.some((v) => v > 0.95), shape).toBe(true)
    }
  })
})

describe("terrain3d shapes: cost", () => {
  const cost = (l: object) => rasterCost([layer(l).spec!.layers[0]!])
  it("charges each shape's noise evaluations per vertex", () => {
    expect(shapeNoiseEvals("mountains", 5, 0.6)).toBe(10)
    expect(shapeNoiseEvals("mesas", 5, 0)).toBe(5)
    expect(shapeNoiseEvals("dunes", 5, 0.6)).toBe(7)
    expect(shapeNoiseEvals("snowfield", 5, 0.6)).toBe(5)
    for (const detail of [64, 220]) {
      const n = (detail + 1) ** 2
      // Same steepness (amp / scale = amp / wavelength = 0.5, under 0.7: no overdraw), so only the noise differs.
      const base = cost({ detail, amp: 4.5, scale: 9, ridged: 0, octaves: 5 })
      expect(cost({ detail, amp: 4.5, scale: 9, ridged: 0, octaves: 5, shape: "snowfield" })).toBeCloseTo(base, 9)
      expect(cost({ detail, amp: 4.5, scale: 9, ridged: 0, octaves: 5, shape: "dunes" }) - base).toBeCloseTo(2 * n * COST.terrainNoise, 9)
    }
  })
  it("prices steepness by each shape's feature size: wavelength for dunes, caps at amp for mesas", () => {
    const p = (l: object) => layer({ detail: 64, ...l }).spec!.layers[0]!
    expect(terrainSteepness(p({ amp: 9, scale: 14 }))).toBeCloseTo(9 / 14, 12)
    expect(terrainSteepness(p({ amp: 9, scale: 14, shape: "snowfield" }))).toBeCloseTo(9 / 14, 12)
    expect(terrainSteepness(p({ amp: 9, scale: 14, shape: "mesas" }))).toBeCloseTo(9 / 14 / 0.6, 12)
    expect(terrainSteepness(p({ amp: 9, scale: 14, shape: "dunes" }))).toBeCloseTo(9 / 9, 12)
    expect(terrainSteepness(p({ amp: 9, scale: 14, shape: "dunes", wavelength: 3 }))).toBeCloseTo(3, 12)
    expect(terrainOverdraw(p({ amp: 9, scale: 14, shape: "dunes", wavelength: 3 }))).toBeCloseTo(1 + COST.terrainSteep * 2.3, 12)
  })
  it("keeps the shape scenes inside the budget", () => {
    for (const name of ["dunes", "mesas", "snowfield"]) {
      const v = validateSpec(scene(name))
      expect(v.errors, name).toEqual([])
      expect(v.raster, name).toBeLessThanOrEqual(8.5)
    }
  })
})

// The shape scenes' meshes (positions' SHA-256 prefix).
const SCENE_PINS: Record<string, string> = { dunes: "5b22fc0062fa30a7", mesas: "3d115867764f0ec5", snowfield: "c7ac8988dba0647f" }
