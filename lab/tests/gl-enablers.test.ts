// What every shader program shares, beyond its own field: density output
// and the add blend, drawing below the output size (`resolution`), and the
// sun and horizon a program is lit from. The GLSL itself (gnoiseD and fbmD
// against finite differences, valid premultiplied pixels, the bake's
// plus-lighter composite) needs a browser: scripts/gl-determinism.cjs.
import { describe, expect, it } from "vitest"
import { COST } from "../src/wallpaper/cost"
import { derivePalette } from "../src/wallpaper/palette"
import { composition, defaultGeometry, renderSpec, sunLayer } from "../src/wallpaper/render"
import { describeCatalog, hashForm, rasterCost, sceneJsonSchema, specHash, validateSpec } from "../src/wallpaper/spec"
import { jobKey, type GlJob, type ShaderJob } from "../src/wallpaper/gl/jobs"
import { bitmapSize, shaderEvals } from "../src/wallpaper/gl/prims"
import { BLENDS, fragmentSource, PRELUDE, PROGRAM_DEFS, PROGRAMS, programSource } from "../src/wallpaper/gl/programs"
import { FOG_FIXTURE } from "./fixtures/gl-programs"

const dark = derivePalette({ background: "#141615", foreground: "#f1efea", accent: "#fd8c60", polarity: "dark" })
const minimal = (layers: unknown[]) => ({ version: 1, seed: 1, layers })
const spec = (layers: unknown[]) => {
  const v = validateSpec(minimal(layers))
  if (!v.spec) throw new Error(v.errors.join("; "))
  return v.spec
}
const geo = defaultGeometry()
const shaderJob = (layers: unknown[], size?: { w: number; h: number }) => renderSpec(spec(layers), dark, geo, size).gl.jobs.find((j) => j.kind === "shader") as ShaderJob
const fakeUrl = (job: GlJob) => `data:image/webp;base64,${jobKey(job)}`
const refused = (layer: object, msg: string) => {
  const r = validateSpec(minimal([layer]))
  expect(r.spec, msg).toBeNull()
  expect(r.errors.join("\n"), msg).toContain(msg)
}

describe("density programs and the add blend", () => {
  it("the noise programs write color, rain, grooves, clouds, mist and aurora their own coverage; the blend is a layer param, normal by default", () => {
    for (const p of PROGRAMS) expect(PROGRAM_DEFS[p].output, p).toBe(p === "rain" || p === "grooves" || p === "clouds" || p === "mist" || p === "aurora" ? "density" : "color")
    expect(spec([{ type: "shader" }]).layers[0]!.blend).toBe("normal")
    expect(BLENDS).toEqual(["normal", "add"])
    refused({ type: "shader", blend: "screen" }, "layers[0].blend: must be one of normal, add")
  })
  it("leaves a color program's normal source exactly as it was: no new define, the same main", () => {
    for (const p of PROGRAMS.filter((p) => PROGRAM_DEFS[p].output === "color")) {
      const src = fragmentSource(p)
      expect(src, p).not.toMatch(/#define (DENSITY|ADDITIVE)/)
      expect(src.startsWith(p === "contours" ? "#define DERIVATIVES\n" + PRELUDE : PRELUDE), p).toBe(true)
      expect(src, p).toContain("vec3 c = shade(p);")
    }
  })
  it("compiles add and density as their own variants of the same main", () => {
    expect(fragmentSource("warp", "add")).toMatch(/^#define ADDITIVE\n/)
    const fog = programSource(FOG_FIXTURE)
    expect(fog).toMatch(/^#define DENSITY\n/)
    expect(fog).toContain("vec4 shadeA(vec2 p)")
    expect(programSource(FOG_FIXTURE, "add")).toMatch(/^#define DENSITY\n#define ADDITIVE\n/)
    // The fixture follows the programs' rules: constant loop bounds, no time.
    for (const loop of fog.match(/for \(int [a-z] = 0; [a-z] < [^;]+;/g) ?? []) expect(loop).toMatch(/< \d+;$/)
    expect(fog).not.toMatch(/uTime|iTime|random\(/)
  })
  it("embeds an add layer with plus-lighter, a normal one plain, and a mirror copies the blend", () => {
    const normal = renderSpec(spec([{ type: "sky" }, { type: "shader" }]), dark, geo, undefined, undefined, fakeUrl).svg
    expect(normal).toMatch(/<use href="#gl\d+"\/>/)
    expect(normal).not.toContain("mix-blend-mode")
    const add = renderSpec(spec([{ type: "sky" }, { type: "shader", program: "mesh", octaves: 1, blend: "add", bottom: "horizon", resolution: 0.5 }, { type: "water", mirror: 0.5 }]), dark, geo, undefined, undefined, fakeUrl)
    expect(add.errors).toEqual([])
    expect(add.svg.match(/<use href="#gl\d+" style="mix-blend-mode:plus-lighter"\/>/g)).toHaveLength(2)
    expect((add.gl.jobs[0] as ShaderJob).blend).toBe("add")
  })
  it("refuses a shadow right after an add layer, which would paint its light instead of adding it", () => {
    const add = { type: "shader", program: "mesh", octaves: 1, blend: "add", resolution: 0.5 }
    const r = validateSpec(minimal([{ type: "sky" }, add, { type: "shadowed" }]))
    expect(r.spec).toBeNull()
    expect(r.errors).toEqual(['layers[2]: shadowed cannot follow a shader with blend "add": the shadow isolates that layer, so its light would be painted over the scene instead of added (use blend "normal", or shadow another layer)'])
    // A normal shader, or another layer between them, is fine.
    expect(validateSpec(minimal([{ type: "sky" }, { ...add, blend: "normal" }, { type: "shadowed" }])).errors).toEqual([])
    expect(validateSpec(minimal([{ type: "sky" }, add, { type: "sun" }, { type: "shadowed" }])).errors).toEqual([])
  })
  it("reads design px per axis: the bitmap's width and height round separately", () => {
    expect(fragmentSource("warp")).toContain("vec2 p = vec2(gl_FragCoord.x / uK, (uRes.y - gl_FragCoord.y) / uKy);")
    const job = shaderJob([{ type: "shader", resolution: 0.25 }], { w: 1366, h: 768 })
    // 1366 x 0.25 rounds up and 768 x 0.25 is exact: the two scales differ.
    expect(job.w / job.W).not.toBe(job.h / job.H)
  })
  it("charges add for its blended composite", () => {
    const cost = (l: object) => rasterCost(spec([l]).layers)
    expect(cost({ type: "shader", blend: "add" }) - cost({ type: "shader" })).toBeCloseTo(COST.add, 9)
  })
})

describe("resolution", () => {
  it("takes 1, 0.5 or 0.25 and refuses anything else in one sentence", () => {
    for (const r of [1, 0.5, 0.25]) expect(validateSpec(minimal([{ type: "shader", resolution: r }])).errors, String(r)).toEqual([])
    for (const r of [0.3, 0.75, 2, 0, -1, "0.5"]) refused({ type: "shader", resolution: r }, "layers[0].resolution: must be")
    refused({ type: "shader", resolution: 0.3 }, "must be one of 1, 0.5, 0.25")
    expect(spec([{ type: "shader" }]).layers[0]!.resolution).toBe(1)
  })
  it("draws the bitmap at that share of the output, keeps design px and line widths on the output", () => {
    const full = shaderJob([{ type: "shader", program: "contours", lineWidth: 2 }], { w: 2560, h: 1440 })
    const half = shaderJob([{ type: "shader", program: "contours", lineWidth: 2, resolution: 0.5 }], { w: 2560, h: 1440 })
    expect(full).toMatchObject({ w: 2560, h: 1440 })
    expect(half).toMatchObject({ w: 1280, h: 720, W: full.W, H: full.H, top: full.top, bottom: full.bottom, feather: full.feather })
    // Bitmap px: half as many, so the line is as wide on the output once stretched.
    expect(half.lineWidth).toBeCloseTo(full.lineWidth / 2, 9)
    expect(jobKey(half)).not.toBe(jobKey(full))
  })
  it("never sizes a bitmap below 1 px, and treats an unknown share as 1", () => {
    expect(bitmapSize({ w: 1, h: 1 }, 0.25)).toEqual({ w: 1, h: 1 })
    expect(bitmapSize({ w: 3, h: 2 }, 0.25)).toEqual({ w: 1, h: 1 })
    expect(bitmapSize({ w: 1921, h: 1081 }, 0.5)).toEqual({ w: 961, h: 541 })
    expect(bitmapSize({ w: 1920, h: 1080 }, 0.3)).toEqual({ w: 1920, h: 1080 })
    expect(bitmapSize({ w: 1920, h: 1080 }, Number.NaN)).toEqual({ w: 1920, h: 1080 })
  })
  it("stretches the bitmap over the whole canvas whatever its size", () => {
    const r = renderSpec(spec([{ type: "shader", resolution: 0.25 }]), dark, geo, undefined, undefined, fakeUrl)
    expect(r.svg).toMatch(new RegExp(`<image id="gl\\d+" href="[^"]+" x="0" y="0" width="${r.comp.W}" height="${r.comp.H}" preserveAspectRatio="none"/>`))
  })
  it("scales the draw by resolution squared and keeps the bitmap's fixed part", () => {
    const layer = { type: "shader", program: "warp", octaves: 6 }
    const cost = (r: number) => rasterCost(spec([{ ...layer, resolution: r }]).layers) - COST.base - 2 * COST.element
    const evals = shaderEvals(spec([layer]).layers[0]!)
    expect(cost(1)).toBeCloseTo(COST.gl + COST.shaderEval * evals, 9)
    expect(cost(0.5)).toBeCloseTo(COST.gl + COST.shaderEval * evals * 0.25, 9)
    expect(cost(0.25)).toBeCloseTo(COST.gl + COST.shaderEval * evals * 0.0625, 9)
  })
})

describe("the sun and the horizon", () => {
  const comp = composition(geo, 0.72, "right")
  it("follows the scene's first sun or crescent layer by default, before or after the shader", () => {
    const sun = { type: "sun", x: 0.3, y: { at: "horizon", d: -0.2 } }
    for (const layers of [
      [{ type: "shader" }, sun],
      [sun, { type: "shader" }],
      [sun, { type: "crescent", x: 0.9, y: 0.3 }, { type: "shader" }],
    ]) {
      const job = shaderJob(layers)
      expect(job.sun[0], JSON.stringify(layers)).toBeCloseTo(0.3 * comp.W, 6)
      expect(job.sun[1], JSON.stringify(layers)).toBeCloseTo(comp.horizon - 0.2 * comp.H, 6)
    }
    const moon = shaderJob([{ type: "crescent", x: 0.9, y: 0.3 }, { type: "shader" }])
    expect(moon.sun).toEqual([0.9 * comp.W, 0.3 * comp.H])
    // A sun placed by a composition anchor resolves through the same resolver.
    const thirds = shaderJob([{ type: "sun", x: "thirds.tr", y: "thirds.tr" }, { type: "shader" }])
    expect(thirds.sun[0]).toBeCloseTo((2 * comp.W) / 3, 6)
    expect(thirds.sun[1]).toBeCloseTo(comp.H / 3, 6)
    // A sun emblem counts, with the emblem's own defaults (x and y at the focus); another emblem does not.
    expect(shaderJob([{ type: "emblem", kind: "planet", x: 0.1, y: 0.5, size: 60 }, { type: "emblem", kind: "sun" }, { type: "shader" }]).sun).toEqual([comp.focus.x, comp.focus.y])
  })
  it("stands where a default sun would with neither: the focus, 12% of the height above the horizon", () => {
    const job = shaderJob([{ type: "shader" }])
    expect(job.sun[0]).toBeCloseTo(comp.focus.x, 6)
    expect(job.sun[1]).toBeCloseTo(comp.horizon - 0.12 * comp.H, 6)
    expect(job.horizon).toBeCloseTo(comp.horizon, 6)
    expect(sunLayer([])).toEqual({ x: "focus", y: { at: "horizon", d: -0.12 } })
    // A left composition moves it with the focus.
    const left = renderSpec({ ...spec([{ type: "shader" }]), composition: "left" }, dark, geo).gl.jobs[0] as ShaderJob
    expect(left.sun[0]).toBeCloseTo(composition(geo, 0.72, "left").focus.x, 6)
  })
  it("takes a position, the sun anchor with an offset, or the horizon instead", () => {
    const job = shaderJob([{ type: "sun", x: 0.3 }, { type: "shader", sunX: { at: "sun", d: 0.1 }, sunY: "horizon" }])
    expect(job.sun[0]).toBeCloseTo(0.4 * comp.W, 6)
    expect(job.sun[1]).toBeCloseTo(comp.horizon, 6)
    expect(shaderJob([{ type: "shader", sunX: 0.25, sunY: 0.5 }]).sun).toEqual([0.25 * comp.W, 0.5 * comp.H])
    // The job changes with the sun, so a moved sun draws again.
    expect(jobKey(shaderJob([{ type: "sun", x: 0.3 }, { type: "shader" }]))).not.toBe(jobKey(shaderJob([{ type: "sun", x: 0.4 }, { type: "shader" }])))
  })
  it("is an anchor only where a param takes it", () => {
    refused({ type: "glow", x: "sun" }, "layers[0].x: must be a number, one of focus, horizon, bar, open, thirds.tl, thirds.tr, thirds.bl, thirds.br, golden.l, golden.r, or a scene3d layer's anchor")
    refused({ type: "sun", y: { at: "sun", d: 0.1 } }, "layers[0].y: must be a fraction, an anchor (focus, horizon, bar, open, thirds.tl, thirds.tr, thirds.bl, thirds.br, golden.l, golden.r, or a scene3d layer's")
    refused({ type: "shader", sunX: "moon" }, "layers[0].sunX: must be a number, one of focus, horizon, bar, open, thirds.tl, thirds.tr, thirds.bl, thirds.br, golden.l, golden.r, sun, or a scene3d layer's anchor")
    refused({ type: "shader", sunY: { at: "sun", d: 2 } }, "layers[0].sunY: must be a fraction, an anchor (focus, horizon, bar, open, thirds.tl, thirds.tr, thirds.bl, thirds.br, golden.l, golden.r, sun, or a scene3d layer's")
  })
})

describe("the agent's view", () => {
  it("lists the new params with their help, ranges and the sun anchor in the schema", () => {
    const shader = describeCatalog().primitives.find((p) => p.type === "shader")!
    for (const k of ["blend", "resolution", "sunX", "sunY"]) expect(shader.params[k]?.help, k).toBeTruthy()
    expect(shader.params.resolution).toMatchObject({ kind: "number", default: 1, steps: [1, 0.5, 0.25] })
    expect(describeCatalog().gl).toMatch(/resolution/)
    expect(describeCatalog().gl).toMatch(/add/)
    expect(describeCatalog().positions).toMatch(/sun/)
    const schema = JSON.stringify(sceneJsonSchema())
    expect(schema).toContain('"enum":[1,0.5,0.25]')
    expect(schema).toContain('"enum":["focus","horizon","bar","open","thirds.tl","thirds.tr","thirds.bl","thirds.br","golden.l","golden.r","sun"]')
  })
})

describe("a scene's hash", () => {
  it("leaves the new params out at their defaults, so a scene keeps its file name", () => {
    // Canonical, key-sorted specHash pins: a warp scene that never names them, and a bare shader.
    const warpScene = { version: 1, seed: 2, layers: [{ type: "sky" }, { type: "shader", program: "warp", colors: ["sky-top", "horizon", "glow"], scale: 2, bottom: "horizon" }, { type: "sun", x: "focus", y: 0.5, r: 90 }] }
    expect(specHash(warpScene)).toBe("a5939aa5")
    expect(specHash({ version: 1, layers: [{ type: "shader" }] })).toBe("8ccc6992")
    const explicit = { version: 1, layers: [{ type: "shader", blend: "normal", resolution: 1, sunX: "sun", sunY: "sun" }] }
    expect(specHash(explicit)).toBe("8ccc6992")
    for (const change of [{ blend: "add" }, { resolution: 0.5 }, { sunX: 0.2 }, { sunY: { at: "sun", d: 0 } }])
      expect(specHash({ version: 1, layers: [{ type: "shader", ...change }] }), JSON.stringify(change)).not.toBe("8ccc6992")
    // The spec itself keeps them: only the hash leaves them out.
    expect(validateSpec(explicit).spec!.layers[0]).toMatchObject({ blend: "normal", resolution: 1, sunX: "sun", sunY: "sun" })
    expect(hashForm("not a spec")).toBe("not a spec")
  })
})
