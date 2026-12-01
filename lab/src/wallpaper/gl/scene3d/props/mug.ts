// A mug: a lathe with real wall thickness (up the outside, over a rounded
// rim, down the glazed inside to its floor), a D-shaped handle, and a drink
// at a seeded level. Its `steam` anchor sits just over the rim, where a
// scene puts a `wisp` layer.
//
// Real proportions: 8.2 cm across at the rim, 9.5 cm tall, a 4.5 mm wall
// and an 8 mm base; the handle stands 2.8 cm off the wall. Origin at the
// base's center, the handle toward +x.

import { catmullRom, type Vec3 } from "../mesh.ts"
import { boxProxy, jitter, type PropDef } from "./types.ts"

const H = 0.095
const WALL = 0.0045
const BASE = 0.008
const SEGS = 48
const N = (v: unknown) => v as number

interface Layout {
  /** Outer radius at the rim and at the foot. */
  top: number
  foot: number
  /** The drink's height above the inside floor, meters (0: empty). */
  drink: number
  /** How far the handle stands off the wall, and its sag. */
  reach: number
  sag: number
}

/** The outer radius at height y (a straight taper from the foot to the rim). */
const radiusAt = (l: Layout, y: number) => l.foot + (l.top - l.foot) * (y / H)

export const mug: PropDef<Layout> = {
  kind: "mug",
  help: "A mug: a lathe with real wall thickness, a rounded rim, a glazed inside, a D-shaped handle and a drink at a seeded level. 8.2 cm across, 9.5 cm tall. Anchors: steam (just over the rim's middle: aim a wisp layer at it), rim (the rim's front edge).",
  params: {
    shape: { kind: "enum", options: ["straight", "tapered"], default: "straight", help: "straight sides, or narrower at the foot" },
    fill: { kind: "number", min: 0, max: 1, default: 0.75, help: "how full (0: empty), a little seeded either way" },
  },
  parts: [
    { name: "body", role: "accent", help: "the glaze outside and the handle" },
    { name: "inside", role: "paper", help: "the glaze inside and over the rim" },
    { name: "drink", role: { mix: ["ground", "sun-low"], t: 0.3 }, help: "the drink" },
  ],
  anchorNames: ["steam", "rim"],
  layout(p, rand, vary) {
    const top = jitter(rand, vary, 0.041, 0.003)
    const foot = p.shape === "tapered" ? jitter(rand, vary, 0.034, 0.002) : top - 0.0005
    const inside = H - BASE - 0.006
    const fill = Math.min(1, Math.max(0, jitter(rand, vary, N(p.fill), 0.06)))
    return { top, foot, drink: fill * inside, reach: jitter(rand, vary, 0.028, 0.003), sag: jitter(rand, vary, 0.002, 0.002) }
  },
  build(_p, l, b) {
    const rt = l.top
    const rb = l.foot
    // Outside: a rounded foot, the wall, then over the rim (body to the rim's crown, the inside's glaze after).
    b.part = 0
    b.lathe(
      [
        [rb - 0.004, 0],
        [rb - 0.0008, 0.0012],
        [rb, 0.004],
        [rt, H - 0.002],
        [rt - 0.0008, H - 0.0002],
        [rt - WALL / 2, H],
      ],
      SEGS,
    )
    b.part = 1
    const ri = (y: number) => radiusAt(l, y) - WALL
    b.lathe(
      [
        [rt - WALL / 2, H],
        [rt - WALL + 0.0006, H - 0.0006],
        [ri(H - 0.002), H - 0.002],
        [ri(BASE + 0.004), BASE + 0.004],
        [ri(BASE) - 0.004, BASE],
        [0, BASE],
      ],
      SEGS,
    )
    // The drink: a disc at its level (none when empty).
    b.part = 2
    const y = BASE + Math.max(0.0005, l.drink)
    b.lathe(
      [
        [ri(y) + 0.0002, y],
        [0, y],
      ],
      SEGS,
    )
    // The handle: a D from just under the rim to low on the wall, its ends inside the wall.
    b.part = 0
    const hi = H - 0.018
    const lo = 0.022
    const at = (y: number, out: number): Vec3 => [radiusAt(l, y) + out, y, 0]
    b.tube(catmullRom([at(hi, -0.003), at(hi + 0.002, l.reach * 0.55), at(hi - 0.012, l.reach), at(lo + 0.014 - l.sag, l.reach * 0.95), at(lo - 0.001, l.reach * 0.45), at(lo, -0.003)], 6), 0.0055, 10)
  },
  bounds: (_p, l) => {
    const r = Math.max(l.top, l.foot)
    return { min: [-r - 0.001, 0, -r - 0.001], max: [r + l.reach + 0.014, H + 0.004, r + 0.001] }
  },
  proxies: (_p, l) => [boxProxy([0, H / 2, 0], [2 * l.top, H, 2 * l.top])],
  anchors: (_p, l) => ({
    center: [0, H / 2, 0],
    steam: [0, H + 0.008, 0],
    rim: [0, H, l.top],
  }),
  example: { kind: "mug", at: [0.35, 0, 0.15], yaw: -30, params: { fill: 0.7 } },
}
