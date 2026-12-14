// The scene3d layer: the prop registry (exact triangle counts, bounds,
// pinned geometry hashes, seeding), the mesh builder's winding, the AO
// form factors against a Monte Carlo reference, validation (refusals with
// a path, never a throw; the caps; the bar band; anchors), the camera's
// anchor for every composition and both cameras, the projection the
// renderer shares, and a room with a sun in its window. Drawing needs a browser:
// scripts/gl-determinism.cjs and scripts/raster-fuzz.cjs cover it.
import { describe, expect, it } from "vitest"
import { PRIMITIVE_BY_TYPE } from "../src/wallpaper/catalog"
import { derivePalette } from "../src/wallpaper/palette"
import { composition, defaultGeometry, exportedAnchors, renderSpec } from "../src/wallpaper/render"
import { subjectPoint } from "../src/wallpaper/keepclear"
import { describeCatalog, LIMITS, rasterCost, sceneJsonSchema, validateSpec } from "../src/wallpaper/spec"
import { rng } from "../src/wallpaper/svg"
import { jobKey, type Scene3dJob } from "../src/wallpaper/gl/jobs"
import { bakeAo, boxFF, placeProxy, sphereFF, type WorldProxy } from "../src/wallpaper/gl/scene3d/ao"
import { buildScene, sceneCounts } from "../src/wallpaper/gl/scene3d/build"
import { sealCracks, viewDepthSpan } from "../src/wallpaper/gl/scene3d/draw"
import { SCENE3D_LIMITS } from "../src/wallpaper/gl/scene3d/layer"
import { bytesHash, catmullRom, MeshBuilder, roundedRect, type PropMesh, type Vec3 } from "../src/wallpaper/gl/scene3d/mesh"
import { buildProp, propCounts, propLayout, PROPS } from "../src/wallpaper/gl/scene3d/props/index"
import { clip, keyDirection, nodeCorners, sceneModel, shadowOutside, solveView, toScreen, windowSource } from "../src/wallpaper/gl/scene3d/view"

const dark = derivePalette({ background: "#14161c", foreground: "#e6e1d6", accent: "#e0a458", polarity: "dark" })
const minimal = (layers: unknown[], extra: object = {}) => ({ version: 1, seed: 3, ...extra, layers })
const example = () => structuredClone(PRIMITIVE_BY_TYPE.get("scene3d")!.example) as Record<string, unknown>
const defaults = (def: (typeof PROPS)[number]) => Object.fromEntries(Object.entries(def.params).map(([k, d]) => [k, d.default]))
const errorsOf = (spec: unknown) => validateSpec(spec).errors.join("\n")
/** A desk under a window, a turntable on it (the subject), framed so every prop stays on the canvas. */
const room = () => ({
  type: "scene3d",
  camera: { eye: [0.4, 1.4, 2.2], look: [-0.2, 0.9, -0.3] },
  set: { desk: { w: 2.4, d: 1.2, y: 0.75 }, wall: { z: -0.8 }, window: { x: -0.5, y: 1.25, w: 1.4, h: 0.8 } },
  nodes: [{ kind: "turntable", id: "turntable", subject: true }, { kind: "records", at: [-0.4, 0, 0.05] }],
})

/** Every triangle's winding against its first vertex's normal: how many agree. */
function winding(m: PropMesh) {
  let agree = 0
  let disagree = 0
  for (let t = 0; t < m.indices.length; t += 3) {
    const [a, b, c] = [m.indices[t]!, m.indices[t + 1]!, m.indices[t + 2]!]
    const P = (i: number): Vec3 => [m.positions[i * 3]!, m.positions[i * 3 + 1]!, m.positions[i * 3 + 2]!]
    const [pa, pb, pc] = [P(a), P(b), P(c)]
    const u = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]]
    const v = [pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]]
    const cr = [u[1]! * v[2]! - u[2]! * v[1]!, u[2]! * v[0]! - u[0]! * v[2]!, u[0]! * v[1]! - u[1]! * v[0]!]
    const d = cr[0]! * m.normals[a * 3]! + cr[1]! * m.normals[a * 3 + 1]! + cr[2]! * m.normals[a * 3 + 2]!
    if (d > 1e-12) agree++
    else if (d < -1e-12) disagree++
  }
  return { agree, disagree }
}

describe("the mesh builder", () => {
  it("winds every shape's triangles to face its normals", () => {
    const shapes: [string, (b: MeshBuilder) => void][] = [
      ["box", (b) => b.box(0.3, 0.2, 0.1)],
      [
        "lathe",
        (b) =>
          b.lathe(
            [
              [0.1, 0],
              [0.1, 0.05],
              [0.05, 0.06],
              [0, 0.06],
            ],
            24,
          ),
      ],
      ["prism", (b) => b.prism(roundedRect(0.45, 0.35, 0.02, 6), 0, 0.09, 0.004, true)],
      [
        "tube",
        (b) =>
          b.tube(
            catmullRom(
              [
                [0, 0, 0],
                [0.1, 0.02, 0.05],
                [0.2, 0, 0.2],
              ],
              8,
            ),
            0.01,
            10,
          ),
      ],
    ]
    for (const [name, make] of shapes) {
      const b = new MeshBuilder()
      b.push()
      b.translate(0.3, 0.1, -0.2)
      b.rotateY(0.7)
      b.rotateX(-0.3)
      make(b)
      b.pop()
      const w = winding(b.finish())
      expect(w.disagree, name).toBe(0)
      expect(w.agree, name).toBeGreaterThan(0)
    }
  })
  it("counts exactly what it builds", () => {
    const b = new MeshBuilder()
    const c = new MeshBuilder(true)
    for (const x of [b, c]) {
      x.box(1, 1, 1)
      x.prism(roundedRect(0.4, 0.3, 0.05, 4), 0, 0.1, 0.01)
      x.tube(
        [
          [0, 0, 0],
          [0, 1, 0],
        ],
        0.1,
        6,
      )
    }
    const m = b.finish()
    expect(c.verts).toBe(m.parts.length)
    expect(c.tris * 3).toBe(m.indices.length)
    expect(() => c.finish()).toThrow()
  })
})

describe("the prop registry", () => {
  it("lists every prop, each with parts, anchors and an example that validates", () => {
    expect(PROPS.map((p) => p.kind)).toEqual(["turntable", "records", "lamp", "cassette", "tapedeck", "headphones", "mug"])
    for (const def of PROPS) {
      expect(def.parts.length).toBeGreaterThan(0)
      // A camera back far enough for the tallest prop (a lamp stands 40 cm over the desk).
      const layer = { ...example(), camera: { eye: [0, 1.35, 2.4], look: [0, 0.9, 0] }, nodes: [{ ...(def.example as object), at: [0, 0, 0] }] }
      expect(errorsOf(minimal([layer])), def.kind).toBe("")
    }
  })
  // The geometry each prop builds at its defaults, seed 1, vary 0.5: a
  // change here is a change to every scene that uses it (re-bake and re-pin).
  const PINNED: Record<string, { verts: number; tris: number; hash: string }> = {
    turntable: { verts: 3857, tris: 4100, hash: "a637f3d3" },
    records: { verts: 120, tris: 60, hash: "3f7b8801" },
    lamp: { verts: 2029, tris: 2060, hash: "451baa24" },
    cassette: { verts: 820, tris: 728, hash: "e6cc53f5" },
    tapedeck: { verts: 892, tris: 672, hash: "7a2aa86e" },
    headphones: { verts: 2795, tris: 3692, hash: "44b9e0c4" },
    mug: { verts: 1441, tris: 1676, hash: "625fa8a0" },
  }
  for (const def of PROPS)
    it(`${def.kind}: pinned geometry, exact counts, inside its bounds, seeded`, () => {
      const p = defaults(def)
      const l = propLayout(def, p, 1, 0.5)
      const m = buildProp(def, p, l)
      expect({ ...propCounts(def, p, l), hash: bytesHash(m.positions, m.normals, m.indices) }).toEqual(PINNED[def.kind])
      // Every param's extremes and every option: counts exact, every vertex finite and inside the bounds.
      const variants: Record<string, unknown>[] = [p]
      for (const [k, d] of Object.entries(def.params)) {
        if (d.kind === "enum") for (const o of d.options) variants.push({ ...p, [k]: o })
        if (d.kind === "number" || d.kind === "int") variants.push({ ...p, [k]: d.min }, { ...p, [k]: d.max })
        if (d.kind === "bool") variants.push({ ...p, [k]: !d.default })
      }
      for (const v of variants)
        for (const [seed, vary] of [
          [1, 0],
          [7, 1],
          [123456, 0.5],
        ] as const) {
          const lay = propLayout(def, v, seed, vary)
          const mesh = buildProp(def, v, lay)
          const c = propCounts(def, v, lay)
          const what = `${JSON.stringify(v)} seed ${seed}`
          expect(c.verts, what).toBe(mesh.parts.length)
          expect(c.tris * 3, what).toBe(mesh.indices.length)
          // Topology is the params' alone: another seed, the same counts.
          expect(propCounts(def, v, propLayout(def, v, seed + 1, vary)), what).toEqual(c)
          const b = def.bounds(v, lay)
          // Checked in bulk (one expect per vertex array, not per float: thousands of vertices per variant).
          let outside = -1
          for (let i = 0; i < mesh.positions.length && outside < 0; i++) {
            const x = mesh.positions[i]!
            if (!Number.isFinite(x) || x < b.min[i % 3]! - 1e-6 || x > b.max[i % 3]! + 1e-6) outside = i
          }
          expect(outside, `${what}: vertex coordinate ${outside} outside its bounds`).toBe(-1)
          expect(Math.max(...mesh.indices), what).toBeLessThan(mesh.parts.length)
          expect(Math.max(...mesh.parts), what).toBeLessThan(def.parts.length)
        }
      // The same seed builds the same bytes; another seed draws other proportions.
      const again = buildProp(def, p, propLayout(def, p, 1, 0.5))
      expect(bytesHash(again.positions, again.normals, again.indices)).toBe(PINNED[def.kind]!.hash)
      const other = buildProp(def, p, propLayout(def, p, 2, 0.5))
      expect(bytesHash(other.positions, other.normals, other.indices)).not.toBe(PINNED[def.kind]!.hash)
    })
  it("never reads Math.random: building with it stubbed to throw still works", () => {
    const saved = Math.random
    Math.random = () => {
      throw new Error("Math.random")
    }
    try {
      for (const def of PROPS) buildProp(def, defaults(def), propLayout(def, defaults(def), 5, 1))
    } finally {
      Math.random = saved
    }
  })
})

describe("AO form factors", () => {
  /** Monte Carlo form factor: the share of cosine-weighted rays from p (normal n) that hit the proxy. */
  function monteCarlo(hit: (o: Vec3, d: Vec3) => boolean, p: Vec3, n: Vec3, samples = 40000) {
    const r = rng(42)
    // A basis around n.
    const t: Vec3 = Math.abs(n[1]) < 0.9 ? [0, 1, 0] : [1, 0, 0]
    const u = norm3([n[1] * t[2] - n[2] * t[1], n[2] * t[0] - n[0] * t[2], n[0] * t[1] - n[1] * t[0]])
    const v: Vec3 = [n[1] * u[2] - n[2] * u[1], n[2] * u[0] - n[0] * u[2], n[0] * u[1] - n[1] * u[0]]
    let hits = 0
    for (let i = 0; i < samples; i++) {
      const a = r() * Math.PI * 2
      const s = Math.sqrt(r())
      const x = s * Math.cos(a)
      const y = s * Math.sin(a)
      const z = Math.sqrt(Math.max(0, 1 - s * s))
      const d: Vec3 = [u[0] * x + v[0] * y + n[0] * z, u[1] * x + v[1] * y + n[1] * z, u[2] * x + v[2] * y + n[2] * z]
      if (hit(p, d)) hits++
    }
    return hits / samples
  }
  const norm3 = (a: Vec3): Vec3 => {
    const l = Math.hypot(...a)
    return [a[0] / l, a[1] / l, a[2] / l]
  }
  const box = (c: Vec3, half: Vec3, yaw = 0): WorldProxy => ({
    owner: 0,
    kind: "box",
    c,
    axes: [
      [Math.cos(yaw), 0, -Math.sin(yaw)],
      [0, 1, 0],
      [Math.sin(yaw), 0, Math.cos(yaw)],
    ],
    half,
    r: Math.hypot(...half),
  })
  /** Ray against an oriented box (slabs in its frame). */
  const hitsBox = (b: WorldProxy) => (o: Vec3, d: Vec3) => {
    let t0 = 0
    let t1 = Infinity
    for (let k = 0; k < 3; k++) {
      const a = b.axes[k]!
      const oo = (o[0] - b.c[0]) * a[0] + (o[1] - b.c[1]) * a[1] + (o[2] - b.c[2]) * a[2]
      const dd = d[0] * a[0] + d[1] * a[1] + d[2] * a[2]
      if (Math.abs(dd) < 1e-12) {
        if (Math.abs(oo) > b.half[k]!) return false
        continue
      }
      let ta = (-b.half[k]! - oo) / dd
      let tb = (b.half[k]! - oo) / dd
      if (ta > tb) [ta, tb] = [tb, ta]
      t0 = Math.max(t0, ta)
      t1 = Math.min(t1, tb)
      if (t0 > t1) return false
    }
    return true
  }
  it("a box matches Monte Carlo from above, beside it on the floor, at an angle and partly below the horizon", () => {
    const cases: [WorldProxy, Vec3, Vec3][] = [
      [box([0, 1, 0], [0.5, 0.2, 0.5]), [0, 0, 0], [0, 1, 0]],
      [box([0.6, 0.1, 0], [0.4, 0.1, 0.3]), [0, 0, 0], [0, 1, 0]],
      [box([0.3, 0.3, 0.2], [0.2, 0.3, 0.1], 0.6), [0, 0, 0], norm3([0.3, 1, 0.2])],
      [box([0, 0.05, 0.4], [0.3, 0.3, 0.2], 0.3), [0, 0.1, 0], [0, 0, 1]],
    ]
    for (const [b, p, n] of cases) {
      const ff = boxFF(b, ...p, ...n)
      expect(Math.abs(ff - monteCarlo(hitsBox(b), p, n)), JSON.stringify(b.c)).toBeLessThan(0.01)
    }
    // Inside a box: nothing (a node never shades itself through its own proxy).
    expect(boxFF(box([0, 0, 0], [1, 1, 1]), 0, 0, 0, 0, 1, 0)).toBe(0)
    // Far away: almost nothing.
    expect(boxFF(box([10, 0, 0], [0.1, 0.1, 0.1]), 0, 0, 0, 1, 0, 0)).toBeLessThan(1e-3)
  })
  it("a sphere is exact above the horizon and eases to zero below it", () => {
    const s: WorldProxy = { owner: 0, kind: "sphere", c: [0, 1, 0], axes: [[1, 0, 0], [0, 1, 0], [0, 0, 1]], half: [0.4, 0, 0], r: 0.4 }
    const hitsSphere = (o: Vec3, d: Vec3) => {
      const oc = [o[0] - s.c[0], o[1] - s.c[1], o[2] - s.c[2]]
      const b = oc[0]! * d[0] + oc[1]! * d[1] + oc[2]! * d[2]
      const c = oc[0]! ** 2 + oc[1]! ** 2 + oc[2]! ** 2 - 0.16
      return b * b - c >= 0 && -b > 0
    }
    expect(Math.abs(sphereFF(s, 0, 0, 0, 0, 1, 0) - monteCarlo(hitsSphere, [0, 0, 0], [0, 1, 0]))).toBeLessThan(0.01)
    expect(sphereFF(s, 0, 0, 0, 0, -1, 0)).toBe(0)
    const tilted = sphereFF(s, 0, 0, 0, 1, 0.05, 0)
    expect(tilted).toBeGreaterThan(0)
    expect(tilted).toBeLessThan(sphereFF(s, 0, 0, 0, 0, 1, 0))
  })
  it("bakes open where nothing is near, darker beside a proxy, never from a node's own proxy, with contact near the support", () => {
    const b = placeProxy({ kind: "box", c: [0, 0.05, 0], axes: [[1, 0, 0], [0, 1, 0], [0, 0, 1]], half: [0.2, 0.05, 0.2] }, 0, (v) => v, (v) => v, 1)
    const pos = new Float32Array([0.25, 0, 0, 3, 0, 0, 0.25, 0, 0, 0, 0.2, 0])
    const nor = new Float32Array([0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0])
    const out = new Float32Array(4)
    bakeAo(pos, nor, new Int16Array([-1, -1, 0, 1]), new Float32Array([NaN, NaN, NaN, 0]), [b], out)
    expect(out[0]).toBeLessThan(0.8)
    expect(out[1]).toBe(1)
    expect(out[2]).toBe(1)
    // A prop vertex 20 cm over its support: no contact term.
    expect(out[3]).toBeGreaterThan(0.99)
  })
})

describe("scene3d validation", () => {
  it("fills defaults: a bare layer is a desk and a wall with no props", () => {
    const v = validateSpec(minimal([{ type: "scene3d" }]))
    expect(v.errors).toEqual([])
    const l = v.spec!.layers[0]!
    expect((l.set as Record<string, unknown>).desk).toMatchObject({ w: 1.6, y: 0.75 })
    expect((l.set as Record<string, unknown>).window).toBeNull()
    expect(l.nodes).toEqual([])
    expect(l.camera).toMatchObject({ kind: "perspective", fov: 30 })
    // Defaults are copies: normalizing twice never shares an object.
    const w = validateSpec(minimal([{ type: "scene3d" }])).spec!.layers[0]!
    expect(w.set).not.toBe(l.set)
  })
  it("refuses bad input with a path and a reason, never throws", () => {
    const base = example()
    const bad: [unknown, string][] = [
      [{ ...base, nodes: [{ kind: "teapot" }] }, "layers[0].nodes[0].kind: must be one of turntable, records, lamp, cassette, tapedeck, headphones, mug"],
      [{ ...base, nodes: [{ kind: "turntable", params: { arm: "j" } }] }, "layers[0].nodes[0].params.arm: must be one of s, straight"],
      [{ ...base, nodes: [{ kind: "turntable", params: { gaps: 9 } }] }, "layers[0].nodes[0].params.gaps: must be 2 to 6"],
      [{ ...base, nodes: [{ kind: "turntable", roles: { lid: "accent" } }] }, "layers[0].nodes[0].roles.lid: not a part of turntable"],
      [{ ...base, nodes: [{ kind: "turntable", roles: { plinth: "#ff0000" } }] }, "layers[0].nodes[0].roles.plinth: must be a role"],
      [{ ...base, nodes: [{ kind: "turntable", scale: 2 }] }, "layers[0].nodes[0].scale: must be 0.7 to 1.3"],
      [{ ...base, nodes: [{ kind: "turntable", at: [0, 0] }] }, "layers[0].nodes[0].at: must be [x, y, z] numbers"],
      [{ ...base, nodes: [{ kind: "turntable", glsl: "x" }] }, "layers[0].nodes[0].glsl: unknown key for a node"],
      [{ ...base, nodes: [{ kind: "turntable", id: "a" }, { kind: "records", id: "a" }] }, 'layers[0].nodes[1].id: "a" names both nodes[0] (its id) and this node (its id)'],
      [{ ...base, nodes: [{ kind: "turntable", id: "Bad Id" }] }, "layers[0].nodes[0].id: must be a name"],
      [{ ...base, set: { window: {} } }, "layers[0].set.window: needs a wall to sit in"],
      [{ ...base, light: { bands: 2 } }, "layers[0].light.bands: must be 0 (smooth) or 3 to 6"],
      [{ ...base, camera: { kind: "fisheye" } }, "layers[0].camera.kind: must be perspective or ortho"],
      [{ ...base, camera: { eye: [0, 1, 1], look: [0, 1, 1] } }, "layers[0].camera.look: must be at least 1 cm from the eye"],
      [{ ...base, camera: { kind: "ortho", zoom: 50 } }, "layers[0].camera.zoom: must be 0.2 to 10"],
      [{ ...base, set: { desk: { w: 9 } } }, "layers[0].set.desk.w: must be 0.3 to 5"],
      [{ ...base, set: { desk: { __proto__x: 1 } } }, "layers[0].set.desk.__proto__x: unknown key"],
      [{ ...base, nodes: Array.from({ length: 25 }, () => ({ kind: "records" })) }, "layers[0].nodes: at most 24 nodes"],
      [{ ...base, nodes: "turntable" }, "layers[0].nodes: must be an array of nodes"],
      [{ ...base, anchor: "prop:turntable" }, "layers[0].anchor: must be a fraction, an anchor such as focus, or { at, d }"],
    ]
    for (const [layer, msg] of bad) {
      let r: ReturnType<typeof validateSpec> | undefined
      expect(() => (r = validateSpec(minimal([layer]))), msg).not.toThrow()
      expect(r!.spec, msg).toBeNull()
      expect(r!.errors.join("\n"), msg).toContain(msg)
    }
    // Refused prototype keys at any depth.
    const proto = JSON.parse('{"type":"scene3d","set":{"desk":{"__proto__":{"w":1}}}}')
    expect(errorsOf(minimal([proto]))).toContain("layers[0].set.desk.__proto__: refused key")
    // Junk of every shape: errors, never a throw.
    const junk = [null, 1, "x", [], {}, [1, 2, 3], { kind: "turntable", params: null }, { kind: "records", roles: [] }]
    for (const j of junk)
      for (const k of ["camera", "set", "light", "nodes"]) expect(() => validateSpec(minimal([{ type: "scene3d", [k]: j }]))).not.toThrow()
    for (const j of junk) expect(() => validateSpec(minimal([{ type: "scene3d", nodes: [j] }]))).not.toThrow()
  })
  it("keeps every prop out of the bar band and in front of the camera", () => {
    const base = example()
    // Looking down past the desk: the props land at the canvas's top.
    const high = errorsOf(minimal([{ ...base, camera: { eye: [0, 0.95, 1.2], look: [0, 0.4, 0] } }]))
    expect(high).toContain("reaches the bar band")
    const behind = errorsOf(minimal([{ ...base, camera: { eye: [0, 1, -0.2], look: [0, 1, -1] } }]))
    expect(behind).toContain("behind the camera")
    expect(errorsOf(minimal([base]))).toBe("")
  })
  // Lowered here: 24 of today's heaviest props stay under the triangle and
  // proxy caps, and the raster budget refuses an AO bake before its cap.
  it("enforces its caps on triangles, AO proxies and the AO bake", () => {
    const limits = SCENE3D_LIMITS as { -readonly [K in keyof typeof SCENE3D_LIMITS]: number }
    const saved = { ...limits }
    try {
      limits.tris = 1000
      limits.proxies = 1
      limits.aoPairs = 1000
      const e = errorsOf(minimal([example()]))
      expect(e).toContain("layers[0].nodes: too many triangles")
      expect(e).toContain("layers[0].nodes: too many AO proxies: 2, at most 1")
      expect(e).toContain("layers[0].nodes: the AO bake is too large")
    } finally {
      Object.assign(limits, saved)
    }
  })
  it("counts toward the scene's GL layers", () => {
    const s = { type: "scene3d" }
    expect(errorsOf(minimal([s, { type: "shader", program: "mesh", octaves: 1 }]))).toBe("")
    expect(errorsOf(minimal([s, s, s, s]))).toContain("at most 3 shader, terrain3d or scene3d layers")
  })
  it("is costed by its triangles and AO bake, within the budget at the registry's worst", () => {
    const one = rasterCost(validateSpec(minimal([example()])).spec!.layers)
    const many = rasterCost(validateSpec(minimal([{ ...example(), nodes: Array.from({ length: 6 }, (_, i) => ({ kind: "turntable", id: `t${i}`, at: [-0.6 + i * 0.25, 0, -0.1] })) }])).spec!.layers)
    expect(many).toBeGreaterThan(one)
    // A raw (unnormalized) layer prices at its defaults, never throws.
    expect(Number.isFinite(rasterCost([{ type: "scene3d" }]))).toBe(true)
    expect(rasterCost([{ type: "scene3d", nodes: "junk" }])).toBeGreaterThan(LIMITS.raster)
  })
})

describe("the camera", () => {
  const geo = defaultGeometry(1920, 1080)
  for (const side of ["left", "center", "right"] as const)
    for (const kind of ["perspective", "ortho"] as const)
      it(`lands the subject's center on the focus: ${side}, ${kind}`, () => {
        const camera = kind === "ortho" ? { kind, azimuth: -20, elevation: 25, zoom: 1.2, look: [0, 0.85, 0] } : { kind, fov: 32, eye: [0.4, 1.15, 1.6], look: [0, 0.85, 0] }
        const spec = validateSpec(minimal([{ ...example(), camera }], { composition: side })).spec
        expect(spec, side).not.toBeNull()
        const r = renderSpec(spec!, dark, geo)
        expect(r.errors).toEqual([])
        const s = r.subjects.find((x) => x.type === "scene3d")!
        expect(s.x).toBeCloseTo(composition(geo, spec!.horizon, side).focus.x, 6)
        expect(s.half).toBeGreaterThan(20)
      })
  it("looks straight down for a flat lay (ortho, elevation 90)", () => {
    const spec = validateSpec(minimal([{ ...example(), camera: { kind: "ortho", azimuth: 0, elevation: 90, zoom: 1, look: [0, 0.75, 0] }, set: { desk: {} } }]))
    expect(spec.errors).toEqual([])
    const r = renderSpec(spec.spec!, dark, geo)
    expect(r.errors).toEqual([])
  })
  it("projects with the matrices the renderer draws with", () => {
    const l = validateSpec(minimal([example()])).spec!.layers[0]!
    const m = sceneModel(l, 1)
    const v = solveView(m, 16 / 9, 0.4)
    for (const c of nodeCorners(m.nodes[0]!)) {
      const [x, y, , w] = clip(v, c)
      const s = toScreen(v, c, 1920, 1080)!
      expect(s[0]).toBeCloseTo(((x / w + 1) / 2) * 1920, 6)
      expect(s[1]).toBeCloseTo(((1 - y / w) / 2) * 1080, 6)
    }
  })
  it("aims window light through a pane, never along a mullion", () => {
    const l = validateSpec(minimal([{ ...example(), set: { desk: {}, wall: {}, window: { x: 0, y: 1.4, w: 1, h: 0.9, mullions: [1, 1] } } }])).spec!.layers[0]!
    const m = sceneModel(l, 1)
    const s = windowSource(m)!
    // Two panes a side: the pane centers sit a quarter in from each edge, off both bars.
    expect(Math.abs(s[0])).toBeCloseTo(0.25, 9)
    expect(Math.abs(s[1] - 1.4)).toBeCloseTo(0.225, 9)
    const k = keyDirection(m)
    expect(Math.hypot(...k)).toBeCloseTo(1, 9)
    expect(k[1]).toBeGreaterThan(0)
  })
})

describe("anchors", () => {
  const geo = defaultGeometry(1920, 1080)
  it("export each prop's points to every layer, before or after the scene3d layer", () => {
    const spec = validateSpec(
      minimal([
        { type: "sky" },
        { type: "sun", x: "set:window", y: { at: "set:window", d: 0.02 } },
        example(),
        { type: "glow", x: "prop:turntable.spindle", y: "prop:turntable" },
        { type: "glow", x: "prop:records.top", y: { at: "prop:records", d: -0.01 } },
      ], { keepClear: { bar: false } }),
    )
    // (the example's window is high: its default-size sun reaches the bar band, which keep-clear now sees)
    expect(spec.errors).toEqual([])
    const r = renderSpec(spec.spec!, dark, geo)
    expect(r.errors).toEqual([])
    const sun = r.subjects.find((s) => s.type === "sun")!
    // The sun sits on the window's projected center.
    const l = spec.spec!.layers[2]!
    const m = sceneModel(l, spec.spec!.seed + 2 * 7919)
    const v = solveView(m, r.comp.W / r.comp.H, (r.comp.focus.x / r.comp.W) * 2 - 1)
    const w = toScreen(v, [m.set.window!.x, m.set.window!.y, m.set.wall!.z], r.comp.W, r.comp.H)!
    expect(sun.x).toBeCloseTo(w[0], 6)
  })
  it("refuse a name no layer exports, with the names that are", () => {
    const e = errorsOf(minimal([example(), { type: "glow", x: "prop:lamp" }]))
    expect(e).toContain('layers[1].x: "prop:lamp" is not an anchor any scene3d layer exports (exported: prop:turntable, prop:turntable.spindle')
    expect(errorsOf(minimal([{ type: "glow", x: "set:window" }]))).toContain('"set:window" is not an anchor any scene3d layer exports')
    expect(errorsOf(minimal([{ type: "glow", x: "prop:Bad" }]))).toContain("layers[0].x: must be a number, one of")
  })
  it("refuse a name no layer exports in either half of a point (stars.pole), and accept an exported one", () => {
    const stars = (pole: unknown[]) => ({ type: "stars", trails: 0.3, pole })
    expect(errorsOf(minimal([{ type: "sky" }, stars(["prop:lamp", 0.2])]))).toBe('layers[1].pole: "prop:lamp" is not an anchor any scene3d layer exports')
    expect(errorsOf(minimal([{ type: "sky" }, stars([0.5, { at: "prop:lamp", d: 0.1 }])]))).toBe('layers[1].pole: "prop:lamp" is not an anchor any scene3d layer exports')
    // The same name in both halves is reported once; two names, each.
    expect(validateSpec(minimal([stars(["prop:lamp", "prop:lamp"])])).errors).toHaveLength(1)
    expect(validateSpec(minimal([stars(["prop:lamp", "set:window"])])).errors).toHaveLength(2)
    const e = errorsOf(minimal([example(), stars(["prop:lamp", 0.2])]))
    expect(e).toContain('layers[1].pole: "prop:lamp" is not an anchor any scene3d layer exports (exported: prop:turntable, prop:turntable.spindle')
    expect(errorsOf(minimal([example(), stars(["prop:turntable", { at: "prop:records", d: -0.1 }])]))).toBe("")
  })
  it("name a second node of a kind kind-2, or by its id", () => {
    const layer = { ...example(), nodes: [{ kind: "records", at: [0.3, 0, 0] }, { kind: "records", at: [-0.3, 0, 0] }, { kind: "turntable", id: "deck", at: [0, 0, -0.1] }] }
    expect(errorsOf(minimal([layer, { type: "glow", x: "prop:records-2.top", y: "prop:deck.needle" }]))).toBe("")
  })
})

describe("review fixes", () => {
  it("refuses an id that collides with another node's default name, either way round", () => {
    const base = example()
    const one = errorsOf(minimal([{ ...base, nodes: [{ kind: "records", id: "records-2" }, { kind: "records" }, { kind: "records" }] }]))
    expect(one).toContain('layers[0].nodes[2].id: "records-2" names both nodes[0] (its id) and this node (by default')
    const two = errorsOf(minimal([{ ...base, nodes: [{ kind: "records" }, { kind: "records", id: "records" }] }]))
    expect(two).toContain('layers[0].nodes[1].id: "records" names both nodes[0] (by default')
    // Distinct names validate, and each anchor resolves to its own node.
    expect(errorsOf(minimal([{ ...base, nodes: [{ kind: "records", id: "stack" }, { kind: "records" }, { kind: "records" }] }]))).toBe("")
  })
  it("lights the props with the default key when the set has no window", () => {
    const l = validateSpec(minimal([{ type: "scene3d", nodes: [{ kind: "turntable" }], camera: { eye: [0.3, 1.2, 1.4], look: [0, 0.85, 0] } }])).spec!.layers[0]!
    const m = sceneModel(l, 1)
    expect(m.set.wall).not.toBeNull()
    expect(m.set.window).toBeNull()
    const L = keyDirection(m)
    // From the room's side of the wall, above the desk: the wall casts no shade on the subject.
    expect(L[2]).toBeGreaterThan(0)
    expect(L[1]).toBeGreaterThan(0)
    expect(shadowOutside(m, L)).toBe(1)
    // The subject's top faces it: the key adds light (n . L > 0 for an upward face).
    expect(L[1]).toBeGreaterThan(0.3)
  })
  it("refuses null params and a null camera kind, as the schema does", () => {
    expect(errorsOf(minimal([{ ...example(), nodes: [{ kind: "turntable", params: null }] }]))).toContain("layers[0].nodes[0].params: must be an object")
    expect(errorsOf(minimal([{ ...example(), camera: { kind: null } }]))).toContain("layers[0].camera.kind: must be perspective or ortho")
  })
  it("warns, never refuses, when a prop runs off the canvas's side", () => {
    const v = validateSpec(minimal([{ ...example(), nodes: [{ kind: "turntable" }, { kind: "records", id: "far", at: [3, 0, 0] }] }]))
    expect(v.errors).toEqual([])
    expect(v.warnings.join("\n")).toContain("layers[0].nodes[1] (far): runs off the right edge")
    // A room framed to keep its props on the canvas: no warning.
    expect(validateSpec(minimal([room()])).warnings).toEqual([])
  })
})

describe("keep-clear at exported anchors", () => {
  // A sun seen through the room's window, as its second layer.
  const side = () => minimal([{ type: "sky" }, { type: "sun", x: "set:window", y: { at: "set:window", d: 0.04 }, r: 120, halo: 0 }, room()]) as { layers: Record<string, unknown>[] }
  it("boxes a layer at set:window where it renders: a window's sun pushed into the bar band is refused", () => {
    const s = side()
    s.layers[1] = { ...s.layers[1], y: { at: "set:window", d: -0.22 } }
    const v = validateSpec(s)
    expect(v.spec).toBeNull()
    expect(v.errors.join("\n")).toContain("layers[1]: the sun layer reaches up to y")
    // Where it would have rendered: its top above the bar band.
    expect(errorsOf(side())).toBe("")
  })
  it("mirrors a counterweight around a subject placed at a prop anchor", () => {
    const layers = [{ type: "sky" }, { type: "sun", x: "prop:records", y: 0.3, r: 60 }, { type: "crescent", x: { mirror: "subject" }, y: 0.3, r: 40 }, example()]
    const v = validateSpec(minimal(layers))
    expect(v.errors).toEqual([])
    const r = renderSpec(v.spec!, dark, defaultGeometry(1920, 1080))
    expect(r.errors).toEqual([])
    const comp = r.comp
    const named = exportedAnchors(v.spec!, comp, null)
    const sun = r.subjects.find((x) => x.type === "sun")!
    expect(sun.x).toBeCloseTo(named.get("prop:records")![0], 6)
    // The validator's subject point is the rendered one, not the canvas center.
    const sp = subjectPoint(v.spec!, comp, named)!
    expect(sp.x).toBeCloseTo(sun.x, 6)
    expect(Math.abs(sp.x - comp.W / 2)).toBeGreaterThan(50)
  })
})

describe("the scene3d layer's own anchor", () => {
  it("refuses a mirror of the subject (circular: the subject can sit at this layer's prop)", () => {
    const layers = [{ type: "sky" }, { type: "sun", x: "prop:records", y: 0.3, r: 60 }, { ...example(), anchor: { mirror: "subject" } }]
    const e = errorsOf(minimal(layers))
    expect(e).toContain("layers[2].anchor: must be a fraction, an anchor such as focus, or { at, d } (a scene3d layer cannot aim at an exported anchor or mirror the subject)")
    // Not circular: a plain anchor or an offset from one still validates.
    expect(errorsOf(minimal([{ type: "sky" }, { type: "sun", x: "prop:records", y: 0.3, r: 60 }, { ...example(), anchor: { at: "focus", d: -0.02 } }]))).toBe("")
    expect(errorsOf(minimal([{ ...example(), anchor: { at: "set:window", d: 0 } }]))).toContain("layers[0].anchor: must be a fraction")
  })
})

describe("the room", () => {
  it("cuts the window's hole into the wall wherever the window stands, even far from the props", () => {
    const layer = { ...example(), set: { desk: {}, wall: {}, window: { x: -5, y: 1.4, w: 1, h: 0.8 } }, nodes: [{ kind: "turntable", at: [4.5, 0, 0] }], camera: { eye: [4.6, 1.2, 1.8], look: [4.5, 0.9, 0] } }
    const spec = validateSpec(minimal([layer]))
    expect(spec.errors).toEqual([])
    const job = renderSpec(spec.spec!, dark, defaultGeometry(1920, 1080)).gl.jobs[0] as Scene3dJob
    const b = buildScene(job)
    // No wall triangle covers the opening's center.
    const [cx, cy, z] = [-5, 1.4, job.model.set.wall!.z]
    let covered = false
    for (let t = 0; t < b.index.length && !covered; t += 3) {
      const p = [0, 1, 2].map((k) => b.index[t + k]!)
      const zs = p.map((i) => b.position[i * 3 + 2]!)
      if (zs.some((q) => Math.abs(q - z) > 1e-6)) continue
      const xs = p.map((i) => b.position[i * 3]!)
      const ys = p.map((i) => b.position[i * 3 + 1]!)
      const s = (ax: number, ay: number, bx: number, by: number) => (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
      const d = [s(xs[0]!, ys[0]!, xs[1]!, ys[1]!), s(xs[1]!, ys[1]!, xs[2]!, ys[2]!), s(xs[2]!, ys[2]!, xs[0]!, ys[0]!)]
      covered = d.every((v) => v > 0) || d.every((v) => v < 0)
    }
    expect(covered).toBe(false)
    // And the wall still reaches past the window on both sides.
    let minX = Infinity
    for (let i = 0; i < b.position.length; i += 3) if (Math.abs(b.position[i + 2]! - z) < 1e-6) minX = Math.min(minX, b.position[i]!)
    expect(minX).toBeLessThan(-5.5)
  })
})

describe("the job and its geometry", () => {
  const geo = defaultGeometry(1920, 1080)
  it("is plain JSON with every color resolved, and builds the same bytes twice", () => {
    const r = renderSpec(validateSpec(minimal([example()])).spec!, dark, geo, { w: 2560, h: 1440 })
    expect(r.gl.pending).toEqual([0])
    const job = r.gl.jobs[0] as Scene3dJob
    expect(job.kind).toBe("scene3d")
    expect(JSON.parse(JSON.stringify(job))).toEqual(job)
    for (const c of [...job.colors.set, ...job.colors.nodes.flat(), ...job.colors.art, job.light.key, job.light.sky, job.light.shade, job.light.tint, ...job.light.env]) expect(c).toMatch(/^#[0-9a-f]{6}$/)
    const a = buildScene(job)
    const b = buildScene(JSON.parse(JSON.stringify(job)))
    expect(bytesHash(a.position, a.normal, a.uv, a.color, a.info, a.ao, a.index)).toBe(bytesHash(b.position, b.normal, b.uv, b.color, b.info, b.ao, b.index))
    const c = sceneCounts(job.model)
    expect(a.position.length / 3).toBe(c.verts)
    expect(a.index.length / 3).toBe(c.tris)
    for (const x of a.ao) {
      expect(x).toBeGreaterThanOrEqual(0)
      expect(x).toBeLessThanOrEqual(1)
    }
    // Another palette is another bitmap; the same scene, the same key.
    expect(jobKey(renderSpec(validateSpec(minimal([example()])).spec!, dark, geo, { w: 2560, h: 1440 }).gl.jobs[0]!)).toBe(jobKey(job))
  })
})

describe("a room with a sun in its window", () => {
  it("validates within the budget and lands its turntable, the subject, on the focus", () => {
    const spec = minimal([{ type: "sky" }, { type: "sun", x: "set:window", y: { at: "set:window", d: 0.04 }, r: 120, halo: 0 }, room()])
    const v = validateSpec(spec)
    expect(v.errors).toEqual([])
    expect(v.raster).toBeLessThan(8.5)
    const r = renderSpec(v.spec!, dark, defaultGeometry(1920, 1080))
    expect(r.errors).toEqual([])
    const s = r.subjects.find((x) => x.type === "scene3d")!
    expect(s.x).toBeCloseTo(r.comp.focus.x, 6)
  })
})

describe("agents can discover the registry", () => {
  it("describeCatalog lists every prop with its params, parts, anchors and triangles; the schema has a branch per prop", () => {
    const c = describeCatalog()
    expect(c.props.map((p) => p.kind)).toEqual(PROPS.map((p) => p.kind))
    const tt = c.props.find((p) => p.kind === "turntable")!
    expect(tt.anchors).toEqual(["(center)", "spindle", "needle", "label"])
    expect(tt.tris).toBe(4100)
    expect(Object.keys(tt.params)).toContain("labelArt")
    expect(tt.parts.map((p) => p.name)).toContain("plinth")
    expect(c.scene3d).toContain("prop:<id>")
    const s3 = c.primitives.find((p) => p.type === "scene3d")!
    expect(s3.params.nodes).toMatchObject({ kind: "object" })
    const schema = sceneJsonSchema() as { properties: { layers: { items: { oneOf: { properties: { type: { const: string }; nodes?: { items: { oneOf: { properties: { kind: { const: string } } }[] } } } }[] } } } }
    const branch = schema.properties.layers.items.oneOf.find((b) => b.properties.type.const === "scene3d")!
    expect(branch.properties.nodes!.items.oneOf.map((b) => b.properties.kind.const)).toEqual(PROPS.map((p) => p.kind))
  })
})

describe("the G-buffer's ID draw", () => {
  it("builds the same geometry without the AO bake", () => {
    const job = renderSpec(validateSpec(minimal([example()])).spec!, dark, defaultGeometry(1920, 1080)).gl.jobs[0] as Scene3dJob
    const a = buildScene(job)
    const b = buildScene(job, false)
    expect(bytesHash(b.position, b.index)).toBe(bytesHash(a.position, a.index))
    expect(a.ao.some((v) => v !== 0)).toBe(true)
    expect(b.ao.every((v) => v === 0)).toBe(true)
  })
  it("maps view depth over the nearest to the farthest vertex, never under 0, and an empty or one-depth scene to a span of 1", () => {
    // The identity view: the camera at the origin looking down -z.
    const view = new Float64Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1])
    expect(viewDepthSpan(new Float32Array([0, 0, -2, 1, 1, -5, -1, 0, -3]), view)).toEqual([2, 5])
    // A vertex behind the camera: the near end stays at 0.
    expect(viewDepthSpan(new Float32Array([0, 0, 1, 0, 0, -4]), view)).toEqual([0, 4])
    expect(viewDepthSpan(new Float32Array([]), view)).toEqual([0, 1])
    // One depth (a flat wall facing the camera): a span that cannot divide by zero, the wall at its near end.
    expect(viewDepthSpan(new Float32Array([0, 0, -3, 1, 0, -3]), view)).toEqual([3, 4])
    // Everything behind the camera: nothing draws, and the span stays valid.
    expect(viewDepthSpan(new Float32Array([0, 0, 2, 0, 0, 1]), view)).toEqual([0, 1])
  })
  it("keys an ID job apart from its color job", () => {
    const job = renderSpec(validateSpec(minimal([example()])).spec!, dark, defaultGeometry(1920, 1080)).gl.jobs[0] as Scene3dJob
    expect(jobKey({ ...job, id: { r: 2, g0: 1, g1: 255 } })).not.toBe(jobKey(job))
  })
})

describe("sealing the ID raster's cracks", () => {
  /** A w x h raster from rows of "." (uncovered) and digits (covered, that G; R 3). */
  const raster = (rows: string[]) => {
    const w = rows[0]!.length
    const px = new Uint8Array(w * rows.length * 4)
    rows.forEach((row, y) => [...row].forEach((c, x) => c !== "." && px.set([3, Number(c), 0, 255], (y * w + x) * 4)))
    return { px, w, h: rows.length }
  }
  const covered = (px: Uint8Array) => Array.from({ length: px.length / 4 }, (_, i) => (px[i * 4 + 3] ? String(px[i * 4 + 1]) : ".")).join("")
  it("fills a crack one pixel thin, however long, with the nearer of its two sides", () => {
    const { px, w, h } = raster(["555", "4.6", "555"])
    expect(sealCracks(px, w, h)).toBe(1)
    expect(covered(px)).toBe("555466555")
    // Two pixels long, up and down (a crack once measured in a window frame): each takes its left or right.
    const long = raster(["535", "3.5", "3.5", "535"])
    expect(sealCracks(long.px, long.w, long.h)).toBe(2)
    expect(covered(long.px)).toBe("535355355535")
    // Along a row: each takes the one above or below.
    const row = raster(["5555", "5..5", "4774"])
    expect(sealCracks(row.px, row.w, row.h)).toBe(2)
    expect(covered(row.px)).toBe("555557754774")
  })
  it("keeps a hole two pixels wide both ways (a window's glass), a pixel at the canvas's edge open on one side, and a corner", () => {
    for (const rows of [["5555", "5..5", "5..5", "5555"], [".55", "555", "555"], ["55.", "55.", "555"], ["55", "5."]]) {
      const { px, w, h } = raster(rows)
      const before = covered(px)
      expect(sealCracks(px, w, h), rows.join("/")).toBe(0)
      expect(covered(px)).toBe(before)
    }
  })
  it("keeps a sliver two pixels wide that runs diagonally, and a 2 x 2 hole", () => {
    for (const rows of [["555555", "5..555", "55..55", "555..5", "555555"], ["5915", "5..2", "51.5", "5555"], ["5555", "5..5", "5..5", "5555"]]) {
      const { px, w, h } = raster(rows)
      const before = covered(px)
      expect(sealCracks(px, w, h), rows.join("/")).toBe(0)
      expect(covered(px)).toBe(before)
    }
  })
  it("gives the same raster whatever the scan order (the input turned 180 degrees and the result turned back)", () => {
    const turn = (px: Uint8Array) => {
      const out = new Uint8Array(px.length)
      const n = px.length / 4
      for (let q = 0; q < n; q++) out.set(px.subarray(q * 4, q * 4 + 4), (n - 1 - q) * 4)
      return out
    }
    for (const rows of [["5915", "5..2", "51.5", "5555"], ["535", "3.5", "3.5", "535"], ["5555", "5..5", "4774"], ["555555", "5..555", "55..55", "555..5", "555555"], ["5457", "4.6.", "5.65", "6.75", "5545"]]) {
      const a = raster(rows)
      const b = raster(rows)
      const turned = turn(b.px)
      sealCracks(a.px, a.w, a.h)
      sealCracks(turned, b.w, b.h)
      expect(Array.from(turn(turned)), rows.join("/")).toEqual(Array.from(a.px))
    }
  })
  it("handles a raster too small to hold a crack", () => {
    for (const [w, h] of [[0, 0], [1, 1], [2, 5]] as const) expect(sealCracks(new Uint8Array(w * h * 4), w, h)).toBe(0)
  })
})
