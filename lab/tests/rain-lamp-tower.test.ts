// The rain program (its params, rectangle, cost and
// source), the window's exported corners, the lamp binding (light.lamp.on)
// and its cone, emissive parts, the wisp and tower primitives, and a room
// with rain on its glass and a lamp on. Drawing needs a browser:
// scripts/gl-determinism.cjs and scripts/raster-fuzz.cjs cover it.
import { describe, expect, it } from "vitest"
import { PRIMITIVE_BY_TYPE } from "../src/wallpaper/catalog"
import { derivePalette } from "../src/wallpaper/palette"
import { defaultGeometry, renderSpec } from "../src/wallpaper/render"
import { describeCatalog, legacySpecFile, rasterCost, validateSpec } from "../src/wallpaper/spec"
import { legacySceneHash } from "../src/wallpaper/grain"
import type { Scene3dJob, ShaderJob } from "../src/wallpaper/gl/jobs"
import { fragmentSource, PROGRAMS } from "../src/wallpaper/gl/programs"
import { shaderEvals } from "../src/wallpaper/gl/prims"
import { buildScene, MATERIALS } from "../src/wallpaper/gl/scene3d/build"
import { boundLight, nodeAnchors, sceneModel } from "../src/wallpaper/gl/scene3d/view"
import { buildProp, propLayout, PROPS } from "../src/wallpaper/gl/scene3d/props/index"
import { tower } from "../src/wallpaper/prims"

const dark = derivePalette({
  background: "#16161f",
  foreground: "#c0caf5",
  accent: "#7da6ff",
  polarity: "dark",
})
const geo = defaultGeometry(1920, 1080)
const minimal = (layers: unknown[], extra: object = {}) => ({
  version: 1,
  seed: 3,
  ...extra,
  layers,
})
const errorsOf = (spec: unknown) => validateSpec(spec).errors.join("\n")
const room = {
  type: "scene3d",
  camera: { eye: [0, 1.35, 2.4], look: [0, 0.95, 0] },
  set: {
    desk: {},
    wall: { z: -0.5 },
    window: { x: 0.2, y: 1.25, w: 1, h: 0.6, mullions: [1, 0] },
  },
}
const lampNode = {
  kind: "lamp",
  id: "lamp",
  at: [0.3, 0, -0.2],
  yaw: -30,
  params: { kind: "desk" },
}

describe("the rain program", () => {
  const rain = (extra: object = {}) => ({
    type: "shader",
    program: "rain",
    ...extra,
  })
  it("validates at its defaults and extremes, and refuses a right edge left of its left", () => {
    expect(errorsOf(minimal([rain()]))).toBe("")
    expect(
      errorsOf(
        minimal([
          rain({
            density: 1,
            size: 2.5,
            streaks: 48,
            left: 0.2,
            right: 0.8,
            top: 0.1,
            bottom: 0.5,
          }),
        ]),
      ),
    ).toBe("")
    expect(errorsOf(minimal([rain({ left: 0.7, right: 0.3 })]))).toContain("right must be right of left")
    expect(errorsOf(minimal([rain({ streaks: 49 })]))).toContain("streaks: must be 0 to 48")
    expect(errorsOf(minimal([rain({ glsl: "void main(){}" })]))).toContain("unknown")
  })
  it("costs by its rectangle's area, density and streaks; an anchored edge costs the whole axis", () => {
    const base = validateSpec(minimal([rain()])).spec!.layers[0]!
    const at = (p: object) => shaderEvals({ ...base, ...p })
    expect(at({ density: 1 })).toBeGreaterThan(at({ density: 0 }))
    expect(at({ streaks: 48 })).toBeGreaterThan(at({ streaks: 0 }))
    expect(at({ left: 0.5, right: 1 })).toBeLessThan(at({}))
    expect(at({ left: 0.5, right: 1, top: 0, bottom: 0.5 })).toBeCloseTo(1 + (at({}) - 1) / 4, 9)
    expect(at({ left: "set:window.tl" })).toBe(at({}))
    // The other programs keep their cost (left and right default to the whole width).
    const warp = validateSpec(minimal([{ type: "shader", program: "warp" }])).spec!.layers
    expect(rasterCost(warp)).toBeCloseTo(0.2 + 1.4 + 0.22 * (9 + 3 * 4), 3)
  })
  it("is its own program: premultiplied coverage, constant loops, no time; the others' sources do not gain it", () => {
    const src = fragmentSource("rain")
    expect(src.startsWith("#define DENSITY\n")).toBe(true)
    expect(src).toContain("vec4 shadeA(vec2 p)")
    expect(src).toMatch(/for \(int i = 0; i < 48; i\+\+\)/)
    // grooves (its disc), clouds, mist and aurora have their own coverage too; the other field programs do not.
    for (const p of PROGRAMS.filter((p) => p !== "rain" && p !== "grooves" && p !== "clouds" && p !== "mist" && p !== "aurora")) expect(fragmentSource(p)).not.toContain("#define DENSITY")
  })
  it("resolves its rectangle and the horizon into the job, so the bitmap is keyed by them", () => {
    const r = renderSpec(
      validateSpec(
        minimal([rain({ left: 0.25, right: 0.75, top: 0.1, bottom: 0.6 })], {
          horizon: 0.7,
        }),
      ).spec!,
      dark,
      geo,
    )
    const job = r.gl.jobs[0] as ShaderJob
    expect(job.program).toBe("rain")
    expect(job.left).toBeCloseTo(480, 9)
    expect(job.right).toBeCloseTo(1440, 9)
    expect(job.horizon).toBeCloseTo(r.comp.horizon, 9)
    expect([job.density, job.size, job.streaks]).toEqual([0.3, 1, 30])
    // Only rain carries its own params; every shader job carries the horizon (and the sun) a program may be lit by.
    for (const program of ["warp", "contours", "mesh"]) {
      const o = renderSpec(validateSpec(minimal([{ type: "shader", program }])).spec!, dark, geo)
      const other = o.gl.jobs[0] as ShaderJob
      for (const k of ["density", "size", "streaks"]) expect(Object.keys(other), program).not.toContain(k)
      expect(other.horizon, program).toBeCloseTo(o.comp.horizon, 9)
    }
  })
  it("is listed with a worked example that validates beside a scene3d window", () => {
    const c = describeCatalog()
    const ex = c.programs.rain!.example
    expect(ex.program).toBe("rain")
    expect(errorsOf(minimal([ex, room]))).toBe("")
  })
})

describe("rain's params leave older shader scenes alone", () => {
  it("names a warp shader scene by the file name and job key it had before rain existed", () => {
    const palette = derivePalette({ background: "#141615", foreground: "#f1efea", accent: "#fd8c60", polarity: "dark" })
    const warpScene = { version: 1, seed: 2, layers: [{ type: "sky" }, { type: "shader", program: "warp", colors: ["sky-top", "horizon", "glow"], scale: 2, bottom: "horizon" }, { type: "sun", x: "focus", y: 0.5, r: 90 }] }
    // Pinned as the order-sensitive hashes (spec.ts legacySpecFile,
    // grain.ts legacySceneHash); specHash and jobKey sort keys now.
    expect(legacySpecFile(warpScene)).toBe("wallpaper-62451fbb.webp")
    // The job (an in-memory bitmap key, scoped by the gl/ source hash across
    // reloads) carries every shader's blend, sun and horizon: rain's params
    // stay out of it.
    const job = renderSpec(validateSpec(warpScene).spec!, palette, defaultGeometry()).gl.jobs[0]!
    expect(`${job.kind}-${job.w}x${job.h}-${legacySceneHash(job)}`).toBe("shader-1920x1080-ee7735d9")
  })
  it("leaves left, right and rain's params out of a shader layer and job that never named them", () => {
    const l = validateSpec(minimal([{ type: "shader", program: "warp" }])).spec!.layers[0]!
    for (const k of ["left", "right", "density", "size", "streaks"]) expect(Object.hasOwn(l, k), k).toBe(false)
    const job = renderSpec(validateSpec(minimal([{ type: "shader", program: "warp", left: 0.25 }])).spec!, dark, geo).gl.jobs[0] as ShaderJob
    expect(job.left).toBeCloseTo(480, 9)
    for (const k of ["right", "density", "size", "streaks"]) expect(Object.hasOwn(job, k), k).toBe(false)
  })
})

describe("the window's corners", () => {
  it("export set:window.tl and set:window.br around the opening's center", () => {
    const spec = validateSpec(minimal([{ type: "glow", x: "set:window.tl", y: "set:window.br" }, room]))
    expect(spec.errors).toEqual([])
    const l = spec.spec!.layers[1]!
    const prim = PRIMITIVE_BY_TYPE.get("scene3d")!
    const r = renderSpec(spec.spec!, dark, geo)
    const a = prim.anchors!(l, {
      comp: r.comp,
      seed: spec.spec!.seed + 7919,
      x: () => r.comp.focus.x,
    })
    const [tl, br, c] = [a["set:window.tl"]!, a["set:window.br"]!, a["set:window"]!]
    expect(tl[0]).toBeLessThan(c[0])
    expect(tl[1]).toBeLessThan(c[1])
    expect(br[0]).toBeGreaterThan(c[0])
    expect(br[1]).toBeGreaterThan(c[1])
  })
  it("are refused without a window, and other names under set: are refused", () => {
    expect(errorsOf(minimal([{ type: "glow", x: "set:window.tl" }, { type: "scene3d" }]))).toContain('"set:window.tl" is not an anchor any scene3d layer exports')
    expect(errorsOf(minimal([{ type: "glow", x: "set:window.mid" }, room]))).toContain("layers[0].x: must be a number")
  })
})

describe("the lamp", () => {
  const withLamp = (lamp: object, nodes: unknown[] = [lampNode]) => minimal([{ ...room, nodes, light: { lamp } }])
  it("binds the point light to its bulb, pointing along its shade, with the cone as a cosine", () => {
    const spec = validateSpec(withLamp({ on: "lamp", cone: 60 }))
    expect(spec.errors).toEqual([])
    const job = renderSpec(spec.spec!, dark, geo).gl.jobs[0] as Scene3dJob
    const m = sceneModel(spec.spec!.layers[0]!, spec.spec!.seed)
    const bulb = nodeAnchors(m.nodes[0]!).bulb!
    for (let k = 0; k < 3; k++) expect(job.light.lamp!.at[k]).toBeCloseTo(bulb[k]!, 9)
    expect(Math.hypot(...job.light.lamp!.dir)).toBeCloseTo(1, 9)
    // The desk lamp's shade points down and toward its front.
    expect(job.light.lamp!.dir[1]).toBeLessThan(-0.5)
    expect(job.light.lamp!.cone).toBeCloseTo(0.5, 9)
    expect(boundLight(m, "lamp")).not.toBeNull()
  })
  it("without a binding sits at `at`, points down and lights every way at cone 0", () => {
    const job = renderSpec(validateSpec(withLamp({ at: [0.1, 1.1, 0] })).spec!, dark, geo).gl.jobs[0] as Scene3dJob
    expect(job.light.lamp).toMatchObject({
      at: [0.1, 1.1, 0],
      dir: [0, -1, 0],
      cone: -1,
    })
  })
  it("refuses a binding to a missing node or one that gives no light, naming the ones that do", () => {
    expect(errorsOf(withLamp({ on: "nope" }))).toContain('layers[0].light.lamp.on: "nope" is not a node that gives light (nodes that do: lamp)')
    expect(errorsOf(withLamp({ on: "mug" }, [{ kind: "mug", id: "mug" }]))).toContain("add a lamp node")
    expect(errorsOf(withLamp({ on: "Bad" }))).toContain("layers[0].light.lamp.on: must be a name")
  })
  it("draws its bulb and lit inside emissive whatever the node's material, its shade lit", () => {
    for (const material of ["lit", "toon"]) {
      const spec = validateSpec(minimal([{ ...room, nodes: [{ ...lampNode, material }] }]))
      const job = renderSpec(spec.spec!, dark, geo).gl.jobs[0] as Scene3dJob
      const b = buildScene(job)
      let emissive = 0
      for (let i = 0; i < b.info.length / 4; i++) if (b.info[i * 4 + 1] === MATERIALS.emissive) emissive++
      // Exactly the lamp's inside and bulb (parts 2 and 3); nothing else in the room glows.
      const n = sceneModel(spec.spec!.layers[0]!, spec.spec!.seed).nodes[0]!
      const def = PROPS.find((d) => d.kind === "lamp")!
      const mesh = buildProp(def, n.params, propLayout(def, n.params, n.seed, n.vary))
      const glowing = mesh.parts.filter((p) => p === 2 || p === 3).length
      expect(glowing, material).toBeGreaterThan(0)
      expect(emissive, material).toBe(glowing)
    }
  })
})

describe("the wisp and the tower", () => {
  it("a wisp validates, renders one blurred, faded path, and costs more with blur and height", () => {
    const w = PRIMITIVE_BY_TYPE.get("wisp")!
    expect(errorsOf(minimal([w.example]))).toBe("")
    const r = renderSpec(validateSpec(minimal([w.example])).spec!, dark, geo)
    expect(r.errors).toEqual([])
    expect(r.svg).toMatch(/<path d="M[^"]+Z" fill="url\(#l\d+\)" opacity="0.3" filter="url\(#b\d+\)"\/>/)
    const flat = renderSpec(validateSpec(minimal([{ ...w.example, blur: 0 }])).spec!, dark, geo)
    expect(flat.svg).not.toContain("feGaussianBlur")
    expect(w.raster({ ...w.example, blur: 0 })).toBeLessThan(w.raster(w.example))
    expect(w.raster({ ...w.example, height: 600 })).toBeGreaterThan(w.raster(w.example))
  })
  it("a wisp's raster and extent box holds every strand at its params' extremes", () => {
    const w = PRIMITIVE_BY_TYPE.get("wisp")!
    for (const sway of [0, 200])
      for (const width of [0.5, 30])
        for (const strands of [1, 4])
          for (const seed of [1, 2, 3, 99]) {
            const layer = {
              ...w.example,
              x: 0.5,
              y: 0.8,
              sway,
              width,
              strands,
              height: 600,
              blur: 0,
            }
            const r = renderSpec(validateSpec(minimal([layer], { seed })).spec!, dark, geo)
            const d = r.svg.match(/<path d="([^"]+)"/)![1]!
            const [bw, bh] = w.extent!(layer)
            const cx = 960
            const cy = 0.8 * r.comp.H
            for (const m of d.matchAll(/(-?[\d.]+),(-?[\d.]+)/g)) {
              const x = Number(m[1])
              const y = Number(m[2])
              expect(Math.abs(x - cx), `sway ${sway} width ${width} seed ${seed}`).toBeLessThanOrEqual(bw / 2 + 0.1)
              expect(cy - y).toBeLessThanOrEqual(bh + 0.1)
            }
            // The markup estimate bounds what it draws.
            expect(r.svg.length - 2000).toBeLessThanOrEqual(w.elements(layer) * w.chars!)
          }
  })
  it("a tower is seeded: the same seed draws the same block, another seed another", () => {
    expect(tower(100, 500, 1, "#000000", "#ffffff", 7)).toBe(tower(100, 500, 1, "#000000", "#ffffff", 7))
    expect(tower(100, 500, 1, "#000000", "#ffffff", 7)).not.toBe(tower(100, 500, 1, "#000000", "#ffffff", 8))
    expect(errorsOf(minimal([{ type: "building", kind: "tower", size: 4 }]))).toBe("")
    // A skyline's tower is background, not a focal subject; a cabin still is.
    const subjectsOf = (kind: string) => renderSpec(validateSpec(minimal([{ type: "building", kind }])).spec!, dark, geo).subjects.length
    expect(subjectsOf("tower")).toBe(0)
    expect(subjectsOf("cabin")).toBe(1)
  })
})

describe("a room with rain on its glass and a lamp on", () => {
  // Rain bound to the window's exported corners, the lamp the subject and the light.
  const scene = minimal([
    { type: "shader", program: "rain", left: "set:window.tl", top: "set:window.tl", right: "set:window.br", bottom: "set:window.br", resolution: 0.5 },
    { ...room, nodes: [{ ...lampNode, subject: true }], light: { lamp: { on: "lamp", cone: 60 } } },
  ])
  it("validates within the budget, uses its 2 GL layers and lands the lamp on the focus with its cone lit", () => {
    const v = validateSpec(scene)
    expect(v.errors).toEqual([])
    expect(v.raster).toBeLessThanOrEqual(8.5)
    const r = renderSpec(v.spec!, dark, geo)
    expect(r.errors).toEqual([])
    expect(r.gl.jobs.map((j) => j.kind)).toEqual(["shader", "scene3d"])
    const s = r.subjects.find((x) => x.type === "scene3d")!
    expect(s.x).toBeCloseTo(r.comp.focus.x, 6)
    const job = r.gl.jobs[1] as Scene3dJob
    expect(job.light.lamp!.cone).toBeGreaterThan(0)
  })
  // The glass's box in design px at each size, pinned: a change to how the
  // window's corners project moves the rain off the glass.
  const GLASS = [
    [1920, 1080, [1124, 60, 1842, 483]],
    [1920, 1200, [1078, 66, 1874, 537]],
    [1280, 800, [1078, 66, 1874, 537]],
    [2560, 1080, [1227, 45, 1771, 363]],
  ] as const
  for (const [w, h, glass] of GLASS)
    it(`keeps its rain on the window's glass at the default composition, ${w}x${h}`, () => {
      const spec = validateSpec(scene).spec!
      const i = spec.layers.findIndex((l) => l.type === "scene3d")
      const r = renderSpec(spec, dark, defaultGeometry(w, h))
      const a = PRIMITIVE_BY_TYPE.get("scene3d")!.anchors!(spec.layers[i]!, {
        comp: r.comp,
        seed: spec.seed + i * 7919,
        x: () => r.comp.focus.x,
      })
      const rain = r.gl.jobs[0] as ShaderJob
      // The rain's rectangle is the glass's box, and the box is where it was.
      const box = [...a["set:window.tl"]!, ...a["set:window.br"]!]
      expect([rain.left, rain.top, rain.right, rain.bottom]).toEqual(box)
      box.forEach((v, k) => expect(Math.abs(v - glass[k]!)).toBeLessThanOrEqual(2))
    })
})
