// terrain3d's hours (day, golden, blue): the light params' validation, the
// guarantee that day is untouched (its spec, hash and job are what they were
// before hours existed), the shadow bake's cost term, and the bake itself
// (deterministic, bounded, its early exits exact). Drawing needs a browser:
// scripts/gl-determinism.cjs covers the pixels.
import { describe, expect, it } from "vitest"
import { COST } from "../src/wallpaper/cost"
import { derivePalette } from "../src/wallpaper/palette"
import { defaultGeometry, renderSpec } from "../src/wallpaper/render"
import { describeCatalog, legacySpecFile, rasterCost, sceneJsonSchema, specHash, validateSpec } from "../src/wallpaper/spec"
import { legacySceneHash } from "../src/wallpaper/grain"
import { jobKey, type TerrainJob } from "../src/wallpaper/gl/jobs"
import { HOUR_LIGHT, LIGHT_KEYS } from "../src/wallpaper/gl/light"
import { terrainOverdraw } from "../src/wallpaper/gl/prims"
import { halfHfov, horizonShadow, SHADOW_STEPS, terrainMesh } from "../src/wallpaper/gl/terrain"
import { HEIGHT_FOG_GLSL, heightFog } from "../src/wallpaper/gl/fog"

const dark = derivePalette({ background: "#141615", foreground: "#f1efea", accent: "#fd8c60", polarity: "dark" })
const minimal = (layers: unknown[]) => ({ version: 1, seed: 1, layers })
const layer = (l: object) => validateSpec(minimal([{ type: "terrain3d", ...l }]))
const jobOf = (l: object): TerrainJob => renderSpec(layer(l).spec!, dark, defaultGeometry()).gl.jobs[0] as TerrainJob

describe("terrain3d hours: validation", () => {
  it("refuses a light param without a lit hour, in one sentence naming the fix", () => {
    for (const k of LIGHT_KEYS) {
      const v = (k === "key" || k === "fill" || k === "bounce" || k === "sunGlow" ? "glow" : 0.5) as unknown
      for (const hour of [undefined, "day"]) {
        const r = layer(hour ? { hour, [k]: v } : { [k]: v })
        expect(r.spec, k).toBeNull()
        expect(r.errors, k).toEqual([`layers[0]: ${k} needs hour "golden" or "blue" (hour "day" is the one-light shading, tinted by lit)`])
      }
    }
    expect(layer({ shadows: 1, fogSun: 0.2 }).errors).toEqual(['layers[0]: shadows, fogSun need hour "golden" or "blue" (hour "day" is the one-light shading, tinted by lit)'])
  })
  it("accepts its own normalized spec again, unchanged, for every hour (the lab validates a composed spec twice)", () => {
    for (const l of [{}, { hour: "day" }, { hour: "golden" }, { hour: "blue", fogSun: 0.1, lit: "accent" }, { hour: "golden", shadows: 0, key: "sun" }]) {
      const once = layer(l).spec!
      const twice = validateSpec(once)
      expect(twice.errors, JSON.stringify(l)).toEqual([])
      expect(twice.spec, JSON.stringify(l)).toEqual(once)
    }
    // Whole scenes too: a lit hour under a sun with a style chain, a blue hour, a day wireframe.
    const scenes = {
      golden: { version: 1, grain: 0, layers: [{ type: "sky" }, { type: "sun", x: "focus", y: 0.45, r: 90 }, { type: "terrain3d", hour: "golden", shadows: 0.8, detail: 96 }], style: [{ type: "film", bloom: 0.4, grain: 0 }] },
      blue: { version: 1, layers: [{ type: "sky" }, { type: "terrain3d", shape: "snowfield", hour: "blue", keyLine: 0.3, detail: 96 }] },
      day: { version: 1, layers: [{ type: "terrain3d", style: "wireframe", detail: 96 }] },
    }
    for (const [name, raw] of Object.entries(scenes)) {
      const once = validateSpec(raw).spec!
      expect(once, name).not.toBeNull()
      expect(validateSpec(once).spec, name).toEqual(once)
    }
  })
  it("refuses an unknown hour, bad ranges and hex colors, without piling cross-param refusals on top", () => {
    const bad: [object, string][] = [
      [{ hour: "dusk", shadows: 1 }, "layers[0].hour: must be one of day, golden, blue"],
      [{ hour: "golden", keyStrength: 7 }, "layers[0].keyStrength: must be 0 to 6"],
      [{ hour: "golden", keyLine: 1 }, "layers[0].keyLine: must be 0 to 0.95"],
      [{ hour: "golden", shadows: -0.1 }, "layers[0].shadows: must be 0 to 1"],
      [{ hour: "golden", fogHeight: NaN }, "layers[0].fogHeight: must be a finite number"],
      [{ hour: "blue", key: "#ff0000" }, "layers[0].key: must be a role"],
      [{ hour: "blue", sunGlow: "none" }, "layers[0].sunGlow: must be a role"],
    ]
    for (const [l, msg] of bad) {
      const r = layer(l)
      expect(r.spec, msg).toBeNull()
      expect(r.errors, msg).toHaveLength(1)
      expect(r.errors[0], msg).toContain(msg)
    }
  })
  it("keeps the light params the spec left out out of the normalized spec, and the ones it named in", () => {
    const l = layer({ hour: "golden", fogSun: 0.2, key: { mix: ["sun", "glow"], t: 0.3 } }).spec!.layers[0]!
    expect(l.hour).toBe("golden")
    expect(l.fogSun).toBe(0.2)
    expect(l.key).toEqual({ mix: ["sun", "glow"], t: 0.3 })
    for (const k of LIGHT_KEYS.filter((k) => k !== "fogSun" && k !== "key")) expect(Object.hasOwn(l, k), k).toBe(false)
  })
})

describe("terrain3d hours: day is untouched", () => {
  it("leaves hour and every light param out of a day spec, so its hash and job are what they were", () => {
    const l = layer({}).spec!.layers[0]!
    for (const k of ["hour", ...LIGHT_KEYS]) expect(Object.hasOwn(l, k), k).toBe(false)
    const job = jobOf({})
    // Naming hour "day" draws the same job.
    expect(jobKey(jobOf({ hour: "day" }))).toBe(jobKey(job))
    expect(Object.hasOwn(job, "light")).toBe(false)
    expect(terrainMesh(job).shadow).toBeNull()
  })
  it("names a day scene by a pinned hash and job key, so an hour's params never reach it", () => {
    // The order-sensitive hashes (legacySpecFile, legacySceneHash) and the
    // canonical (key-sorted) ones of today, pinned side by side.
    const day = { version: 1, seed: 4, layers: [{ type: "sky" }, { type: "sun", x: "focus", y: 0.45, r: 90 }, { type: "terrain3d", style: "wireframe", amp: 8, detail: 120 }] }
    const job = renderSpec(validateSpec(day).spec!, dark, defaultGeometry()).gl.jobs[0]!
    expect(legacySpecFile(day)).toBe("wallpaper-e16aecfd.webp")
    expect(legacySceneHash(job)).toBe("a044c89b")
    expect(specHash(day)).toBe("66d785c3")
    expect(jobKey(job)).toBe("terrain3d-1920x1080-faa76ac9")
  })
})

describe("terrain3d hours: the job", () => {
  it("resolves a lit hour's preset to hex, a named param overriding it", () => {
    const g = jobOf({ hour: "golden" }).light!
    expect(g).toMatchObject({ hour: "golden", ...Object.fromEntries(Object.entries(HOUR_LIGHT.golden).filter(([, v]) => typeof v === "number")) })
    for (const k of ["key", "fill", "bounce", "sunGlow"] as const) expect(g[k]).toMatch(/^#[0-9a-f]{6}$/)
    const b = jobOf({ hour: "blue", keyLine: 0.3, fill: "white" }).light!
    expect(b.keyLine).toBe(0.3)
    expect(b.fill).toBe("#ffffff")
    expect(b.fogHeight).toBe(HOUR_LIGHT.blue.fogHeight)
    expect(jobKey(jobOf({ hour: "golden" }))).not.toBe(jobKey(jobOf({ hour: "blue" })))
  })
  it("documents the hours for an agent and in the schema", () => {
    expect(describeCatalog().light).toContain('"golden" and "blue"')
    const t = (sceneJsonSchema() as { properties: { layers: { items: { oneOf: { properties: Record<string, { default?: unknown; description: string }> }[] } } } }).properties.layers.items.oneOf.find((p) => (p.properties.type as unknown as { const: string }).const === "terrain3d")!
    // A param that can be left out has no single default: its help says what decides it.
    expect(t.properties.hour!.default).toBeUndefined()
    expect(t.properties.keyLine!.description).toContain("left out: the hour's (golden 0, blue 0.6)")
  })
})

describe("terrain3d hours: cost", () => {
  // The score of a day layer's normalized params with the hour's keys added (valid or not: a price, not a verdict).
  const cost = (detail: number, light: object = {}) => rasterCost([{ ...layer({ detail }).spec!.layers[0]!, ...light }])
  it("charges the lit raster for a lit hour, and the shadow bake per vertex when it casts shadows, both times the overdraw", () => {
    for (const detail of [32, 220, 300])
      for (const steep of [{}, { amp: 20, scale: 8 }]) {
        const day = cost(detail, steep)
        const n = (detail + 1) ** 2
        const over = terrainOverdraw({ ...layer({ detail }).spec!.layers[0]!, ...steep })
        expect(cost(detail, { ...steep, hour: "golden" }) - day).toBeCloseTo(over * (COST.terrainLight + n * COST.terrainShadow), 9)
        expect(cost(detail, { ...steep, hour: "blue" }) - day).toBeCloseTo(over * (COST.terrainLight + n * COST.terrainShadow), 9)
        expect(cost(detail, { ...steep, hour: "golden", shadows: 0 }) - day).toBeCloseTo(over * COST.terrainLight, 9)
        expect(cost(detail, { ...steep, hour: "day" })).toBeCloseTo(day, 9)
      }
  })
  it("refuses a lit terrain at a detail the day one could afford when the shadow bake tips it over", () => {
    const heavy = { detail: 330, octaves: 8, ridged: 1 }
    expect(layer(heavy).errors).toEqual([])
    const r = layer({ ...heavy, hour: "golden" })
    expect(r.spec).toBeNull()
    expect(r.errors.join()).toContain("too slow to rasterize")
    expect(layer({ detail: 300, octaves: 8, ridged: 1, hour: "golden", shadows: 0 }).errors).toEqual([])
  })
})

/** The march without its early exits (but the grid edges): what horizonShadow must equal. */
function referenceShadow(positions: Float32Array, job: TerrainJob, top: number): Float32Array {
  const n = job.detail
  const out = new Float32Array((n + 1) ** 2).fill(1)
  const tanEl = Math.tan((job.elevation * Math.PI) / 180)
  if (!(top > 0) || job.elevation >= 89.9) return out
  const maxDist = Math.min(job.depth, top / Math.max(tanEl, 0.02))
  const az = (job.azimuth * Math.PI) / 180
  const tanHalf = Math.tan(halfHfov(job.fov, job.w / job.h))
  const height = (r: number, c: number) => positions[(r * (n + 1) + c) * 3 + 1]!
  for (let v = 0; v < out.length; v++) {
    const [x, h, z] = [positions[v * 3]!, positions[v * 3 + 1]!, positions[v * 3 + 2]!]
    let res = 1
    for (let i = 0; i < SHADOW_STEPS; i++) {
      const s = maxDist * ((i + 1) / SHADOW_STEPS) ** 2
      const dist = -(z - Math.cos(az) * s)
      if (dist < 0.2 || dist > job.depth) break
      const rf = Math.sqrt((dist - 0.2) / (job.depth - 0.2)) * n
      const halfW = (dist + 2) * tanHalf * 1.25 + 2
      const cf = ((x + Math.sin(az) * s + halfW) / (2 * halfW)) * n
      if (!(cf >= 0 && cf <= n)) break
      const r0 = Math.min(Math.floor(rf), n - 1)
      const c0 = Math.min(Math.floor(cf), n - 1)
      const h0 = height(r0, c0) + (height(r0, c0 + 1) - height(r0, c0)) * (cf - c0)
      const h1 = height(r0 + 1, c0) + (height(r0 + 1, c0 + 1) - height(r0 + 1, c0)) * (cf - c0)
      res = Math.min(res, (8 * (h + s * tanEl - (h0 + (h1 - h0) * (rf - r0)))) / s)
    }
    const t = Math.max(res, 0)
    out[v] = t * t * (3 - 2 * t)
  }
  return out
}

describe("terrain3d hours: the shadow bake", () => {
  it("is deterministic, one value per vertex in 0..1, and only for a lit hour with shadows", () => {
    const a = terrainMesh(jobOf({ hour: "golden", detail: 120 }))
    const b = terrainMesh(jobOf({ hour: "golden", detail: 120 }))
    expect(a.shadow).not.toBeNull()
    expect(a.shadow!.length).toBe(121 ** 2)
    expect(Buffer.from(a.shadow!.buffer).equals(Buffer.from(b.shadow!.buffer))).toBe(true)
    expect(a.shadow!.every((s) => s >= 0 && s <= 1)).toBe(true)
    // Some land is in shadow and some is not, at a low sun.
    expect(a.shadow!.some((s) => s < 0.05)).toBe(true)
    expect(a.shadow!.some((s) => s > 0.95)).toBe(true)
    const other = jobOf({ hour: "golden", detail: 120 })
    expect(Buffer.from(terrainMesh({ ...other, seed: other.seed + 1 }).shadow!.buffer).equals(Buffer.from(a.shadow!.buffer))).toBe(false)
    expect(terrainMesh(jobOf({ hour: "golden", shadows: 0 })).shadow).toBeNull()
    // The bake never moves the land: positions are day's.
    expect(Buffer.from(a.positions.buffer).equals(Buffer.from(terrainMesh(jobOf({ detail: 120 })).positions.buffer))).toBe(true)
  })
  it("gives what marching every step gives, bit for bit on these cases (its early exits change nothing but the last bit of a double, at most)", () => {
    const cases = [
      { azimuth: 55, elevation: 8 },
      { azimuth: -130, elevation: 2, amp: 20, scale: 6 },
      { azimuth: 0, elevation: 45, depth: 200 },
      { azimuth: 90, elevation: 0, amp: 0.5 },
      { azimuth: 180, elevation: 20, fov: 100, plains: 0 },
    ]
    for (const c of cases) {
      const job = jobOf({ hour: "golden", detail: 64, ...c })
      const m = terrainMesh(job)
      expect(Buffer.from(m.shadow!.buffer).equals(Buffer.from(referenceShadow(m.positions, job, m.top).buffer)), JSON.stringify(c)).toBe(true)
    }
  })
  it("lights everything when nothing can cast a shadow: flat land, or a sun overhead", () => {
    expect(terrainMesh(jobOf({ hour: "golden", amp: 0, detail: 40 })).shadow!.every((s) => s === 1)).toBe(true)
    expect(terrainMesh(jobOf({ hour: "golden", elevation: 90, detail: 40 })).shadow!.every((s) => s === 1)).toBe(true)
  })
  it("shades the side of a wall away from the sun, and lights the sunny side and land past its shadow", () => {
    const job = jobOf({ hour: "golden", amp: 0, detail: 200, azimuth: 90, elevation: 10 })
    const { positions } = terrainMesh(job)
    // A wall 3 high from x = 0 to 2, the sun low in the +x direction.
    for (let v = 0; v < positions.length / 3; v++) if (positions[v * 3]! >= 0 && positions[v * 3]! <= 2) positions[v * 3 + 1] = 3
    const shadow = horizonShadow(positions, job, 3)
    // The row nearest 40 units out; its vertex nearest each x.
    const n = job.detail
    let row = 0
    for (let r = 0; r <= n; r++) if (Math.abs(-positions[(r * (n + 1)) * 3 + 2]! - 40) < Math.abs(-positions[(row * (n + 1)) * 3 + 2]! - 40)) row = r
    const at = (x: number) => {
      let best = row * (n + 1)
      for (let c = 0; c <= n; c++) if (Math.abs(positions[(row * (n + 1) + c) * 3]! - x) < Math.abs(positions[best * 3]! - x)) best = row * (n + 1) + c
      return shadow[best]!
    }
    expect(at(-1)).toBe(0)
    expect(at(-8)).toBe(0)
    // Past 3 / tan(10 deg) = 17 units (plus the soft edge), the ray clears it.
    expect(at(-40)).toBe(1)
    expect(at(6)).toBe(1)
  })
})

describe("terrain3d hours: the height fog", () => {
  // The camera as draw.ts places it: `height` above the highest ground of
  // the grid's first three rows, mid-column.
  const cameraY = (job: TerrainJob, positions: Float32Array) => {
    const n = job.detail
    let ground = 0
    for (let row = 0; row <= Math.min(2, n); row++) ground = Math.max(ground, positions[(row * (n + 1) + (n >> 1)) * 3 + 1]!)
    return job.height + ground
  }
  // Every vertex of the job's mesh, seen from the camera, as the shader integrates it.
  const optical = (job: TerrainJob, fog: typeof heightFog) => {
    const { positions, top } = terrainMesh({ ...job, light: undefined })
    const camY = cameraY(job, positions)
    const b = Math.fround(4 / Math.max(Math.max(top, 1e-3), 1e-3))
    const out: number[] = []
    for (let v = 0; v < positions.length / 3; v++) {
      const [x, y, z] = [positions[v * 3]!, positions[v * 3 + 1]!, positions[v * 3 + 2]!]
      const t = Math.max(Math.hypot(x, y - camY, z), 1e-4)
      out.push(fog(camY, (y - camY) / t, Math.min(0.12 * job.depth, t), t, y, b))
    }
    return out
  }
  // The form the review caught: e^(-b cam.y) times (e^(-k t0) - e^(-k t)) / k, in float32.
  const split: typeof heightFog = (camY, rdY, t0, t, _y1, b) => {
    const f = Math.fround
    const k = f(b * rdY)
    const seg = Math.abs(k) > 1e-5 ? f(f(f(Math.exp(f(-k * t0))) - f(Math.exp(f(-k * t)))) / k) : f(t - t0)
    return f(f(Math.exp(f(-b * camY))) * seg)
  }
  const extremes = [
    { amp: 0 },
    { amp: 0.05 },
    { amp: 0.3, height: 6 },
    { amp: 1, height: 20, horizon: 0.2 },
    { amp: 40, scale: 80, height: 0.1 },
    { amp: 0.05, height: 20, depth: 200, fov: 20 },
    { amp: 9, height: 0.1, depth: 10, fov: 100, horizon: 1.5 },
  ]
  it("is finite and never negative for every vertex over the params' extremes (golden and blue alike: the hour does not enter it)", () => {
    for (const e of extremes) {
      const fogs = optical(jobOf({ hour: "golden", detail: 32, ...e }), heightFog)
      expect(fogs.every((x) => Number.isFinite(x) && x >= 0), JSON.stringify(e)).toBe(true)
    }
  })
  it("matches the closed form's value where the split form did not overflow", () => {
    const job = jobOf({ hour: "golden", detail: 32 })
    const a = optical(job, heightFog)
    const b = optical(job, split)
    for (let i = 0; i < a.length; i++) expect(a[i]!).toBeCloseTo(b[i]!, 3)
  })
  it("is the overflow the split form hit on low land under a high camera (the case that drew the land black)", () => {
    const bad = optical(jobOf({ hour: "golden", detail: 32, amp: 1, height: 20, horizon: 0.2 }), split)
    expect(bad.some((x) => !Number.isFinite(x))).toBe(true)
  })
  it("only ever takes e^ of minus b times a height, so no exponential can pass 1", () => {
    const exps = HEIGHT_FOG_GLSL.match(/exp\([^;]*?\)\)?/g) ?? []
    expect(exps.length).toBe(2)
    for (const e of exps) expect(e).toMatch(/^exp\(-b \* (h0|max\(y1, 0\.0\))\)$/)
  })
})
