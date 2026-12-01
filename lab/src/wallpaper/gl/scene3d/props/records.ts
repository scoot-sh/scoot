// Record sleeves: a stack lying flat, sleeves leaning back against
// whatever stands behind them, a fan spread on the desk, or a crate of
// sleeves standing upright. Each sleeve is a thin box (31.5 cm square, 4 mm
// with its record) at a seeded tilt and offset; its faces carry procedural
// art from one of five families (a banded sun, stripes, a halftone circle
// grid, a big geometric shape, a two-tone split) drawn by the shader from
// the scene's art palette: no text, no real covers. Origin at the base's
// center, +z the front.

import { SURF, type Vec3 } from "../mesh.ts"
import { boxProxy, jitter, type Bounds, type PropDef, type Proxy } from "./types.ts"

const SIDE = 0.315
const THICK = 0.004
const DEG = Math.PI / 180
const FAMILIES = ["sun", "stripes", "halftone", "shape", "split"] as const
const ART = ["mixed", ...FAMILIES] as const
// The crate: inner width, wall thickness, height, front lip height.
const CRATE = { inner: SIDE + 0.016, wall: 0.012, h: 0.25, lip: 0.15, pitch: 0.012 }
const N = (v: unknown) => v as number

interface Sleeve {
  at: Vec3
  yaw: number
  /** Turn about the sleeve's own x after the yaw (a lean back is negative). */
  tilt: number
  /** Standing (art faces +z and -z) or lying flat (art faces +y and -y). */
  standing: boolean
  family: number
  seed: number
}

interface Layout {
  sleeves: Sleeve[]
  /** The crate's depth (z), or 0 for none. */
  crate: number
}

/** A sleeve's eight corners in the prop's frame (the same transforms build() applies). */
function corners(s: Sleeve): Vec3[] {
  const [sx, sy, sz] = s.standing ? [SIDE, SIDE, THICK] : [SIDE, THICK, SIDE]
  const out: Vec3[] = []
  const cy = Math.cos(s.yaw)
  const sny = Math.sin(s.yaw)
  const ct = Math.cos(s.tilt)
  const st = Math.sin(s.tilt)
  for (const dx of [-0.5, 0.5])
    for (const dy of [-0.5, 0.5])
      for (const dz of [-0.5, 0.5]) {
        // Box local, then about x by tilt, then about y by yaw, then placed.
        const x = dx * sx
        const y0 = dy * sy + (s.standing ? SIDE / 2 : THICK / 2)
        const z0 = dz * sz
        const y = y0 * ct - z0 * st
        const z = y0 * st + z0 * ct
        out.push([s.at[0] + cy * x + sny * z, s.at[1] + y, s.at[2] - sny * x + cy * z])
      }
  return out
}

export const records: PropDef<Layout> = {
  kind: "records",
  help: "Record sleeves with procedural cover art (banded sun, stripes, halftone circles, a big shape, a two-tone split; no text): a flat stack, sleeves leaning back against what stands behind them, a fan on the desk, or a crate. 31.5 cm square. Anchor: top.",
  params: {
    mode: { kind: "enum", options: ["stack", "lean", "fan", "crate"], default: "stack", help: "stack: lying flat; lean: standing, leaning back by `lean` degrees; fan: spread flat; crate: upright in a wooden crate" },
    count: { kind: "int", min: 1, max: 24, default: 5, help: "how many sleeves" },
    art: { kind: "enum", options: ART, default: "mixed", help: "the cover art family, or mixed (seeded per sleeve)" },
    lean: { kind: "number", min: 4, max: 30, default: 14, help: "lean: degrees back from upright" },
    spread: { kind: "number", min: 0, max: 1, default: 0.4, help: "how loose the sleeves sit: a stack's skew, a fan's angle" },
  },
  parts: [
    { name: "spine", role: "paper", help: "the sleeves' edges" },
    { name: "crate", role: "near", help: "the crate" },
  ],
  anchorNames: ["top"],
  layout(p, rand, vary) {
    const count = N(p.count)
    const spread = N(p.spread)
    const family = () => (p.art === "mixed" ? Math.floor(rand() * FAMILIES.length) : FAMILIES.indexOf(p.art as (typeof FAMILIES)[number]))
    const sleeves: Sleeve[] = []
    let crate = 0
    for (let i = 0; i < count; i++) {
      const f = family()
      const seed = Math.floor(rand() * 65535)
      if (p.mode === "stack") {
        const skew = (1.5 + 6 * spread) * DEG
        sleeves.push({ at: [jitter(rand, 1, 0, 0.01 * spread), i * (THICK + 0.0002), jitter(rand, 1, 0, 0.01 * spread)], yaw: jitter(rand, 1, 0, skew), tilt: 0, standing: false, family: f, seed })
      } else if (p.mode === "lean") {
        const tilt = -(N(p.lean) + jitter(rand, vary, 0, 1.5)) * DEG
        // Each sleeve stands a sleeve's thickness in front of the one behind it.
        sleeves.push({ at: [jitter(rand, vary, 0, 0.006), 0.0005, (i - (count - 1)) * (THICK / Math.cos(tilt) + 0.001)], yaw: jitter(rand, vary, 0, 1.5 * DEG), tilt, standing: true, family: f, seed })
      } else if (p.mode === "fan") {
        const step = (4 + 12 * spread) * DEG
        const a = (i - (count - 1) / 2) * step
        // Turned about a pivot near the front edge, each a little above the last.
        const r = SIDE * 0.42
        sleeves.push({ at: [Math.sin(a) * r, i * (THICK + 0.0002), r - Math.cos(a) * r], yaw: -a, tilt: 0, standing: false, family: f, seed })
      } else {
        const depth = count * CRATE.pitch + 0.03
        crate = depth + 2 * CRATE.wall
        sleeves.push({ at: [0, CRATE.wall + 0.0005, depth / 2 - 0.02 - i * CRATE.pitch], yaw: jitter(rand, vary, 0, 1 * DEG), tilt: jitter(rand, vary, 0, 4 * DEG), standing: true, family: f, seed })
      }
    }
    return { sleeves, crate }
  },
  build(p, l, b) {
    const spine = 0
    for (const s of l.sleeves) {
      b.push()
      b.translate(...s.at)
      b.rotateY(s.yaw)
      b.rotateX(s.tilt)
      b.part = spine
      b.seed = s.seed
      const art = SURF.sleeve * 8 + s.family
      if (s.standing) {
        b.translate(0, SIDE / 2, 0)
        b.box(SIDE, SIDE, THICK, (face) => (face >= 4 ? art : SURF.plain * 8))
      } else {
        b.translate(0, THICK / 2, 0)
        b.box(SIDE, THICK, SIDE, (face) => (face === 2 || face === 3 ? art : SURF.plain * 8))
      }
      b.pop()
    }
    b.seed = 0
    if (p.mode === "crate") {
      b.part = 1
      b.surf = SURF.wood * 8
      const w = CRATE.inner + 2 * CRATE.wall
      const d = l.crate
      const wall = (x: number, y: number, z: number, sx: number, sy: number, sz: number) => {
        b.push()
        b.translate(x, y, z)
        b.box(sx, sy, sz)
        b.pop()
      }
      wall(0, CRATE.wall / 2, 0, w, CRATE.wall, d)
      wall(-w / 2 + CRATE.wall / 2, CRATE.h / 2, 0, CRATE.wall, CRATE.h, d)
      wall(w / 2 - CRATE.wall / 2, CRATE.h / 2, 0, CRATE.wall, CRATE.h, d)
      wall(0, CRATE.h / 2, -d / 2 + CRATE.wall / 2, w - 2 * CRATE.wall, CRATE.h, CRATE.wall)
      wall(0, CRATE.lip / 2, d / 2 - CRATE.wall / 2, w - 2 * CRATE.wall, CRATE.lip, CRATE.wall)
    }
  },
  bounds(p, l) {
    const min: Vec3 = [Infinity, Infinity, Infinity]
    const max: Vec3 = [-Infinity, -Infinity, -Infinity]
    const grow = (c: Vec3) => {
      for (let k = 0; k < 3; k++) {
        min[k] = Math.min(min[k]!, c[k]!)
        max[k] = Math.max(max[k]!, c[k]!)
      }
    }
    for (const s of l.sleeves) for (const c of corners(s)) grow(c)
    if (p.mode === "crate") {
      const w = CRATE.inner + 2 * CRATE.wall
      grow([-w / 2, 0, -l.crate / 2])
      grow([w / 2, CRATE.h, l.crate / 2])
    }
    return pad({ min, max }, 0.002)
  },
  proxies(p, l) {
    const bb = records.bounds(p, l)
    if (p.mode === "fan") {
      // Flat sleeves: one thin box each would add nothing but proxies; the fan's footprint stands in.
      return [boxProxy(mid(bb), size(bb))]
    }
    if (p.mode === "lean") {
      // The leaning slab: a box along the sleeves' mean tilt.
      const t = l.sleeves.reduce((a, s) => a + s.tilt, 0) / l.sleeves.length
      const depth = l.sleeves.length * (THICK + 0.001)
      const c = Math.cos(t)
      const s = Math.sin(t)
      const z0 = (l.sleeves[0]!.at[2] + l.sleeves[l.sleeves.length - 1]!.at[2]) / 2
      const proxy: Proxy = {
        kind: "box",
        c: [0, (SIDE / 2) * c, z0 + (SIDE / 2) * s],
        axes: [
          [1, 0, 0],
          [0, c, s],
          [0, -s, c],
        ],
        half: [SIDE / 2, SIDE / 2, depth / 2],
      }
      return [proxy]
    }
    return [boxProxy(mid(bb), size(bb))]
  },
  anchors(p, l) {
    const bb = records.bounds(p, l)
    const c = mid(bb)
    return { center: c, top: [c[0], bb.max[1], c[2]] }
  },
  example: { kind: "records", at: [0.4, 0, 0.1], yaw: 10, params: { mode: "stack", count: 4 } },
}

const mid = (b: Bounds): Vec3 => [(b.min[0] + b.max[0]) / 2, (b.min[1] + b.max[1]) / 2, (b.min[2] + b.max[2]) / 2]
const size = (b: Bounds): Vec3 => [b.max[0] - b.min[0], b.max[1] - b.min[1], b.max[2] - b.min[2]]
const pad = (b: Bounds, e: number): Bounds => ({ min: [b.min[0] - e, b.min[1] - e, b.min[2] - e], max: [b.max[0] + e, b.max[1] + e, b.max[2] + e] })

/** The cover art families, in the order of the sleeve surface's variants (the shader reads the index). */
export const SLEEVE_FAMILIES = FAMILIES
