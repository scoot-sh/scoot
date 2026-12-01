// Over-ear headphones, lying flat (the band on the desk, the cups turned
// pads-down beside it) or hung on a stand (the band over its saddle, the
// cups hanging pads-in). The band is a tube along a half-ellipse with a
// cushion over its crown, the cups are lathes (a shell over a soft pad),
// short yokes join them, and a seeded cable runs from the left cup across
// the desk toward `cableAngle`, loops once (the far pass lifted over the
// near one where they cross) and ends in a plug.
//
// Real proportions: cups 9.5 cm across and 5.4 cm deep, 17 cm apart; a
// 2.2 cm band; a 2.5 mm cable. Origin at the middle between the cups on
// the desk (flat) or at the stand's base (hung).

import { add, catmullRom, norm, scale, type MeshBuilder, type Vec3 } from "../mesh.ts"
import { boxProxy, jitter, type PropDef, type Proxy } from "./types.ts"

const DEG = Math.PI / 180
const CUP_X = 0.085
const CUP_R = 0.048
const CUP_H = 0.054
const BAND_R = 0.011
const CABLE_R = 0.0025
const STAND = { base: 0.065, top: 0.27 }
const N = (v: unknown) => v as number

interface Layout {
  hung: boolean
  /** The band's path, and the stretch of it the cushion covers. */
  band: Vec3[]
  cushion: Vec3[]
  /** Each cup's pad center and the direction its shell faces (away from the pad). */
  cups: { at: Vec3; out: Vec3 }[]
  /** The yokes: band end to cup rim. */
  yokes: [Vec3, Vec3][]
  /** The cable's centerline and its plug's end (pointing along the last segment). */
  cable: Vec3[]
  plug: { at: Vec3; dir: Vec3 }
}

/**
 * The cable's centerline: from `start` down to the desk at `drop`, then
 * out along `dir` with a seeded wander, one loop (a trochoid: the cable
 * runs on, swings up and back over itself and on again) at `at` of the
 * way, and on to `reach`. Where the loop's second pass crosses its first,
 * it rises over it.
 */
function cablePath(start: Vec3, drop: Vec3, dir: Vec3, reach: number, loop: number, at: number, wander: number): Vec3[] {
  // A hair above the desk: a Catmull-Rom curve undershoots its points a little.
  const y = CABLE_R + 0.001
  const side: Vec3 = [-dir[2], 0, dir[0]]
  const on = (along: number, off: number, lift = 0): Vec3 => [drop[0] + dir[0] * along + side[0] * off, y + lift, drop[2] + dir[2] * along + side[2] * off]
  const pts: Vec3[] = [start, [drop[0], y + 0.01, drop[2]], on(0.04 * reach, 0)]
  const k = loop * 0.45
  // The loop takes 2 pi k of the run: it starts early enough to end before the plug.
  const a0 = Math.max(0.06 * reach, Math.min(at * reach, reach - 2 * Math.PI * k - 0.03))
  for (const t of [0.15, 0.28]) if (t * reach < a0 - 0.03) pts.push(on(t * reach, wander * Math.sin(t * 9)))
  // along = k th + R sin th, off = R (1 - cos th): it crosses itself where k th + R sin th = k pi.
  let tc = Math.PI / 2
  for (let i = 0; i < 30; i++) tc -= (k * tc + loop * Math.sin(tc) - k * Math.PI) / (k + loop * Math.cos(tc))
  const cross = 2 * Math.PI - tc
  const steps = 18
  for (let i = 0; i <= steps; i++) {
    const th = (2 * Math.PI * i) / steps
    const lift = 3.2 * CABLE_R * Math.max(0, 1 - Math.abs(th - cross) / 1.1)
    pts.push(on(a0 + k * th + loop * Math.sin(th), loop * (1 - Math.cos(th)), lift))
  }
  const after = a0 + 2 * Math.PI * k
  for (const t of [0.3, 0.65, 1]) pts.push(on(after + (reach - after) * t, wander * Math.sin(t * 7 + 1)))
  return pts
}

/** A cup: the pad (a soft ring) then the shell over it, local +y away from the pad. */
function cup(b: MeshBuilder, at: Vec3, out: Vec3) {
  b.push()
  b.translate(...at)
  b.alignY(out)
  b.part = 2
  b.lathe(
    [
      [0.026, 0],
      [0.04, 0],
      [CUP_R - 0.002, 0.004],
      [CUP_R, 0.012],
      [CUP_R - 0.003, 0.019],
    ],
    32,
  )
  b.part = 0
  b.lathe(
    [
      [CUP_R - 0.003, 0.019],
      [CUP_R - 0.001, 0.024],
      [CUP_R - 0.004, CUP_H - 0.01],
      [CUP_R * 0.72, CUP_H - 0.002],
      [0, CUP_H],
    ],
    32,
  )
  // The pad's hollow, facing out of the cup.
  b.part = 2
  b.lathe(
    [
      [0, 0.008],
      [0.026, 0.008],
      [0.026, 0],
    ],
    20,
  )
  b.pop()
}

export const headphones: PropDef<Layout> = {
  kind: "headphones",
  help: "Over-ear headphones lying flat (the band on the desk, cups pads-down) or hung on a stand, with a seeded cable that runs off toward `cableAngle`, loops once and ends in a plug. Cups 9.5 cm, 17 cm apart. Anchors: band (its crown), plug (the cable's end).",
  params: {
    pose: { kind: "enum", options: ["flat", "hung"], default: "flat", help: "flat: lying on the desk; hung: on a stand" },
    cableAngle: { kind: "number", min: -180, max: 180, default: 0, help: "where the cable runs, degrees around the vertical (0: toward +x, the prop's right; 90: toward the back)" },
    cableReach: { kind: "number", min: 0.15, max: 0.6, default: 0.32, help: "how far the cable runs, meters" },
  },
  parts: [
    { name: "body", role: "ink", help: "the cups' shells and the band" },
    { name: "metal", role: "star", help: "the yokes and the stand (shaded as metal)" },
    { name: "pad", role: { mix: ["ink", "near"], t: 0.45 }, help: "the pads and the band's cushion" },
    { name: "cable", role: { mix: ["ink", "near"], t: 0.2 }, help: "the cable and its plug" },
  ],
  anchorNames: ["band", "plug"],
  layout(p, rand, vary) {
    const hung = p.pose === "hung"
    const a = (N(p.cableAngle) + jitter(rand, vary, 0, 8)) * DEG
    const dir: Vec3 = [Math.cos(a), 0, -Math.sin(a)]
    const reach = N(p.cableReach)
    const loop = Math.min(jitter(rand, vary, 0.045, 0.01), reach * 0.18)
    const at = jitter(rand, vary, 0.5, 0.1)
    const wander = jitter(rand, vary, 0.012, 0.008)
    if (!hung) {
      // The band lies on the desk in a half-ellipse behind the cups.
      const ex = CUP_X + CUP_R + 0.004
      const ez = jitter(rand, vary, 0.15, 0.015)
      const band: Vec3[] = []
      const cushion: Vec3[] = []
      for (let i = 0; i <= 24; i++) {
        const t = Math.PI * (i / 24)
        const q: Vec3 = [-Math.cos(t) * ex, BAND_R, -Math.sin(t) * ez - 0.01]
        band.push(q)
        if (i >= 7 && i <= 17) cushion.push([q[0], q[1] + 0.004, q[2]])
      }
      const cups = [-1, 1].map((s) => ({ at: [s * CUP_X, 0.0, 0] as Vec3, out: [0, 1, 0] as Vec3 }))
      const yokes = [-1, 1].map((s) => [[s * ex, BAND_R, -0.01], [s * (CUP_X + CUP_R - 0.004), 0.03, 0]] as [Vec3, Vec3])
      const start: Vec3 = [-CUP_X - CUP_R * 0.5, 0.012, CUP_R * 0.75]
      const cable = cablePath(start, [start[0] - 0.01, 0, start[2] + 0.02], dir, reach, loop, at, wander)
      return { hung, band, cushion, cups, yokes, cable, plug: plugOf(cable) }
    }
    // Hung: the band over the stand's saddle, the cups hanging pads-in.
    // The crown's cushion (under the band) rests on the saddle's tube.
    const top = STAND.top + 0.027
    const drop = jitter(rand, vary, 0.12, 0.01)
    const band: Vec3[] = []
    const cushion: Vec3[] = []
    for (let i = 0; i <= 24; i++) {
      const t = Math.PI * (i / 24)
      const q: Vec3 = [-Math.cos(t) * (CUP_X + 0.02), top - drop + Math.sin(t) * drop, 0]
      band.push(q)
      if (i >= 7 && i <= 17) cushion.push([q[0], q[1] - 0.004, q[2]])
    }
    const cy = top - drop - CUP_R - 0.01
    const cups = [-1, 1].map((s) => ({ at: [s * (CUP_X - 0.018), cy, 0] as Vec3, out: [s, 0, 0] as Vec3 }))
    const yokes = [-1, 1].map((s) => [[s * (CUP_X + 0.02), top - drop, 0], [s * (CUP_X - 0.018 + CUP_H * 0.5), cy + CUP_R - 0.004, 0]] as [Vec3, Vec3])
    const start: Vec3 = [-(CUP_X - 0.018 + CUP_H * 0.6), cy - CUP_R * 0.7, 0.01]
    const cable = cablePath(start, [start[0] - 0.02, 0, 0.06], dir, reach, loop, at, wander)
    return { hung, band, cushion, cups, yokes, cable, plug: plugOf(cable) }
  },
  build(_p, l, b) {
    if (l.hung) {
      // The stand: a weighted disc, a post and a saddle the band rests on.
      b.part = 1
      b.lathe(
        [
          [STAND.base, 0],
          [STAND.base, 0.012],
          [STAND.base - 0.01, 0.018],
          [0, 0.018],
        ],
        32,
      )
      b.tube(
        [
          [0, 0.018, 0],
          [0, STAND.top - 0.01, 0],
        ],
        0.008,
        12,
      )
      b.tube(
        [
          [-0.04, STAND.top - 0.006, 0],
          [-0.02, STAND.top, 0],
          [0.02, STAND.top, 0],
          [0.04, STAND.top - 0.006, 0],
        ],
        0.009,
        12,
      )
    }
    b.part = 0
    b.tube(l.band, BAND_R, 12)
    b.part = 2
    b.tube(l.cushion, BAND_R + 0.002, 12)
    b.part = 1
    for (const [a, c] of l.yokes) b.tube(catmullRom([a, add(scale(add(a, c), 0.5), [0, 0.006, 0]), c], 4), 0.004, 8)
    for (const c of l.cups) cup(b, c.at, c.out)
    b.part = 3
    b.tube(catmullRom(l.cable, 4), CABLE_R, 6)
    b.push()
    b.translate(...l.plug.at)
    b.alignY(l.plug.dir)
    b.lathe(
      [
        [0.0045, 0],
        [0.0045, 0.022],
        [0.0018, 0.024],
        [0.0018, 0.036],
        [0, 0.037],
      ],
      12,
    )
    b.pop()
  },
  bounds(_p, l) {
    const min: Vec3 = [Infinity, 0, Infinity]
    const max: Vec3 = [-Infinity, -Infinity, -Infinity]
    const grow = (q: Vec3, r: number) => {
      for (let k = 0; k < 3; k++) {
        min[k] = Math.min(min[k]!, q[k]! - r)
        max[k] = Math.max(max[k]!, q[k]! + r)
      }
    }
    for (const q of l.band) grow(q, BAND_R + 0.003)
    for (const c of l.cups) grow(c.at, CUP_R + CUP_H)
    for (const [a, c] of l.yokes) {
      grow(a, 0.012)
      grow(c, 0.012)
    }
    // A Catmull-Rom curve stays near its control points: pad them by the cable and a little overshoot.
    for (const q of l.cable) grow(q, CABLE_R + 0.012)
    grow(l.plug.at, 0.04)
    if (l.hung) {
      grow([0, 0, 0], STAND.base)
      grow([0, STAND.top, 0], 0.05)
    }
    min[1] = 0
    return { min, max }
  },
  proxies(_p, l): Proxy[] {
    if (l.hung) {
      const c = l.cups[0]!
      return [boxProxy([0, 0.009, 0], [2 * STAND.base, 0.018, 2 * STAND.base]), boxProxy([0, c.at[1] + 0.02, 0], [2 * (CUP_X + 0.02), 2 * CUP_R + 0.06, 2 * CUP_R])]
    }
    return l.cups.map((c) => boxProxy([c.at[0], CUP_H / 2, c.at[2]], [2 * CUP_R, CUP_H, 2 * CUP_R]))
  },
  anchors: (_p, l) => {
    const crown = l.band[12]!
    return { center: l.hung ? [0, l.cups[0]!.at[1], 0] : [0, CUP_H / 2, -0.03], band: crown, plug: l.plug.at }
  },
  example: { kind: "headphones", at: [0.3, 0, 0.1], yaw: 10, params: { pose: "flat", cableAngle: 20 } },
}

/** The plug at the cable's end, pointing along its last stretch. */
function plugOf(cable: Vec3[]): { at: Vec3; dir: Vec3 } {
  const e = cable[cable.length - 1]!
  const p = cable[cable.length - 2]!
  const d = norm([e[0] - p[0], 0, e[2] - p[2]])
  return { at: [e[0], CABLE_R + 0.002, e[2]], dir: d }
}
