// Golden hashes of the GL layers' JS geometry, exact, with no browser: the
// terrain mesh (positions, indices, its top, a lit hour's per-vertex
// shadow), the vertex normals three.js
// computes from it in the page (draw.ts), and the camera pitch, as raw
// little-endian Float32/Uint32/Float64 bytes, for a fixed set of jobs and for
// the terrain3d layers of a few small scenes (every shape, a lit hour) and the
// shipped looks; and every buffer a scene3d layer's job builds
// (scene3d/build.ts, AO included), for a room holding every prop.
//
// A mismatch means the geometry changed: a different picture for every scene
// with that layer. If that is the intent, re-baseline and commit the fixture
// (and re-bake any shipped wallpaper it moves):
//
//   SCOOT_LAB_REBASELINE=1 pnpm --dir lab vitest run tests/geometry-golden.test.ts
//
// If it is not, a seed path broke (an unseeded random, a changed noise or
// grid): find it before re-baselining.
import { createHash } from "node:crypto"
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs"
import { resolve } from "node:path"
import { BufferAttribute, BufferGeometry } from "three"
import { describe, expect, it } from "vitest"
import type { TerrainJob } from "../src/wallpaper/gl/jobs"
import { halfHfov, pitchFor, terrainMesh } from "../src/wallpaper/gl/terrain"
import { buildScene } from "../src/wallpaper/gl/scene3d/build"
import type { Scene3dJob } from "../src/wallpaper/gl/scene3d/job"
import { derivePalette } from "../src/wallpaper/palette"
import { defaultGeometry, renderSpec } from "../src/wallpaper/render"
import { validateSpec } from "../src/wallpaper/spec"

const FIXTURE = resolve(__dirname, "fixtures/geometry-golden.json")
const LOOKS = resolve(__dirname, "../../looks")
/** Small scenes whose GL layers' geometry is pinned: every terrain shape, a lit hour's shadow, a room with every prop. */
const SCENES: Record<string, unknown> = {
  "terrain mountains, golden hour": { version: 1, seed: 3, layers: [{ type: "terrain3d", hour: "golden", detail: 96 }] },
  "terrain dunes": { version: 1, seed: 5, layers: [{ type: "terrain3d", shape: "dunes", wind: 30, detail: 96 }] },
  "terrain mesas with strata, wireframe": { version: 1, seed: 7, layers: [{ type: "terrain3d", shape: "mesas", strata: 4, style: "wireframe", detail: 96 }] },
  "terrain snowfield, contour": { version: 1, seed: 9, layers: [{ type: "terrain3d", shape: "snowfield", style: "contour", detail: 96 }] },
  "room with every prop": {
    version: 1,
    seed: 11,
    layers: [
      {
        type: "scene3d",
        camera: { eye: [0, 1.4, 2.4], look: [0, 0.85, 0] },
        set: { desk: {}, wall: {}, window: { x: 0.1, y: 1.4, w: 1, h: 0.9 } },
        nodes: [
          { kind: "lamp", id: "lamp", at: [0.5, 0, -0.2] },
          { kind: "turntable" },
          { kind: "records", at: [-0.35, 0, 0] },
          { kind: "tapedeck", at: [-0.3, 0, -0.3] },
          { kind: "cassette", at: [0.3, 0, 0.15] },
          { kind: "headphones", at: [-0.6, 0, 0.05] },
          { kind: "mug", at: [0.6, 0, 0.1] },
        ],
        light: { lamp: { on: "lamp" } },
      },
    ],
  },
}
const REBASELINE = process.env.SCOOT_LAB_REBASELINE === "1"

const sha = (view: ArrayBufferView) => createHash("sha256").update(new Uint8Array(view.buffer, view.byteOffset, view.byteLength)).digest("hex")
const f64 = (x: number) => Buffer.from(new Float64Array([x]).buffer).toString("hex")

/** Every number the page's terrain draw takes from JS, hashed. */
function geometryOf(job: TerrainJob) {
  const m = terrainMesh(job)
  const g = new BufferGeometry()
  g.setAttribute("position", new BufferAttribute(m.positions, 3))
  g.setIndex(new BufferAttribute(m.indices, 1))
  g.computeVertexNormals()
  const normals = g.getAttribute("normal").array as Float32Array
  return {
    vertices: m.positions.length / 3,
    positions: sha(m.positions),
    indices: sha(m.indices),
    normals: sha(normals),
    top: f64(m.top),
    // A golden or blue hour's baked cast shadow, per vertex (null for day).
    shadow: m.shadow ? sha(m.shadow) : null,
    pitch: f64(pitchFor(job.horizon / job.H, job.fov)),
    halfHfov: f64(halfHfov(job.fov, job.w / job.h)),
  }
}

// Fixed jobs, written out in full so a catalog default change does not move them.
const BASE: TerrainJob = {
  kind: "terrain3d", W: 1920, H: 1080, w: 1920, h: 1080, seed: 7, style: "solid",
  horizon: 778, valleyAt: 1600, fov: 55, height: 1.6, depth: 70, amp: 9, scale: 14, octaves: 5, ridged: 0.6,
  plains: 0.6, valley: 0.6, detail: 96, facets: false, low: "#202020", high: "#808080", snow: null, line: "#ffffff",
  lit: "#ffffff", fogColor: "#000000", fog: 0.55, azimuth: -40, elevation: 22, grid: 1.4, lineWidth: 1.2, opacity: 1,
}
const FIXED: Record<string, Partial<TerrainJob>> = {
  base: {},
  "rolling (ridged 0)": { ridged: 0 },
  "sharp (ridged 1, valley 1)": { ridged: 1, valley: 1 },
  "no plains, no valley": { plains: 0, valley: 0 },
  "steep (amp 40, scale 2)": { amp: 40, scale: 2 },
  "flat (amp 0)": { amp: 0 },
  "coarse (detail 32, octaves 1)": { detail: 32, octaves: 1 },
  "fine (detail 400, octaves 8)": { detail: 400, octaves: 8 },
  "wide and deep (21:9, fov 100, depth 200)": { w: 2520, h: 1080, W: 1920, H: 823, horizon: 600, fov: 100, depth: 200 },
  "narrow (fov 20, depth 10, valley at the left edge)": { fov: 20, depth: 10, valleyAt: 0 },
  "largest seed": { seed: 2147483647 },
}

/** Every buffer a scene3d job hands the page (built in JS, baked AO included), hashed. */
function sceneGeometryOf(job: Scene3dJob) {
  const b = buildScene(job)
  return {
    vertices: b.position.length / 3,
    position: sha(b.position),
    normal: sha(b.normal),
    uv: sha(b.uv),
    color: sha(b.color),
    color2: sha(b.color2),
    info: sha(b.info),
    ao: sha(b.ao),
    index: sha(b.index),
  }
}

/**
 * Every terrain3d and scene3d job those scenes or a look's scene draw, at the bake sizes,
 * under one fixed dark palette (the one the fixture was recorded under,
 * afterglow's before it wore a photo). A scene3d still's vertex colors do
 * read the palette, so a look's retune must not move the fixture.
 */
function sceneJobs(): Map<string, TerrainJob | Scene3dJob> {
  const palette = derivePalette({ background: "#141615", foreground: "#f1efea", accent: "#fd8c60", polarity: "dark" })
  const scenes: [string, unknown][] = [
    ...Object.entries(SCENES).map(([name, raw]): [string, unknown] => [`scene ${name}`, raw]),
    ...readdirSync(LOOKS)
      .map((l) => [`look ${l}`, resolve(LOOKS, l, "wallpaper.scene.json")] as const)
      .filter(([, f]) => existsSync(f))
      .map(([name, f]): [string, unknown] => [name, readFileSync(f, "utf8")]),
  ]
  const out = new Map<string, TerrainJob | Scene3dJob>()
  for (const [name, raw] of scenes) {
    const v = validateSpec(raw)
    if (!v.spec) throw new Error(`${name}: ${v.errors.join("; ")}`)
    for (const [w, h] of [[1920, 1080], [2560, 1440]] as const) {
      const r = renderSpec(v.spec, palette, defaultGeometry(1920, 1080), { w, h })
      r.gl.jobs.forEach((j, i) => {
        if (j.kind === "terrain3d" || j.kind === "scene3d") out.set(`${name} layer-job ${i} ${w}x${h}`, j as TerrainJob | Scene3dJob)
      })
    }
  }
  return out
}

describe("GL geometry golden hashes", () => {
  let memo: Record<string, ReturnType<typeof geometryOf> | ReturnType<typeof sceneGeometryOf>> | null = null
  const hashes = () => {
    if (memo) return memo
    const jobs = new Map<string, TerrainJob | Scene3dJob>(Object.entries(FIXED).map(([k, o]) => [`fixed ${k}`, { ...BASE, ...o }]))
    for (const [k, j] of sceneJobs()) jobs.set(k, j)
    memo = {}
    for (const [k, j] of jobs) memo[k] = j.kind === "scene3d" ? sceneGeometryOf(j) : geometryOf(j)
    return memo
  }

  it("cover every terrain shape and a scene3d room", () => {
    const keys = Object.keys(hashes())
    for (const name of Object.keys(SCENES)) expect(keys.some((k) => k.startsWith(`scene ${name} layer-job`)), name).toBe(true)
  })

  it("match the committed fixture byte for byte", () => {
    const got = hashes()
    if (REBASELINE) {
      writeFileSync(FIXTURE, JSON.stringify(got, null, 2) + "\n")
      return
    }
    const want = existsSync(FIXTURE) ? (JSON.parse(readFileSync(FIXTURE, "utf8")) as Record<string, unknown>) : {}
    const added = Object.keys(got).filter((k) => !Object.hasOwn(want, k))
    const removed = Object.keys(want).filter((k) => !Object.hasOwn(got, k))
    const changed = Object.keys(got).filter((k) => Object.hasOwn(want, k) && JSON.stringify(want[k]) !== JSON.stringify(got[k]))
    const rebaseline = "`SCOOT_LAB_REBASELINE=1 pnpm --dir lab vitest run tests/geometry-golden.test.ts` and commit tests/fixtures/geometry-golden.json"
    const problems: string[] = []
    if (changed.length)
      problems.push(
        `geometry changed for ${changed.join(", ")}: the GL layers' geometry moved (src/wallpaper/gl/terrain.ts, its noise or its seeds, or that scene's terrain3d layer). ` +
          `If that is intended, re-baseline with ${rebaseline}; if not, a seed path broke`,
      )
    if (added.length) problems.push(`new terrain job(s) ${added.join(", ")} (a new scene or layer, no geometry changed): re-baseline with ${rebaseline}`)
    if (removed.length) problems.push(`terrain job(s) gone: ${removed.join(", ")} (a scene or layer removed): re-baseline with ${rebaseline}`)
    expect(problems).toEqual([])
  })
})
