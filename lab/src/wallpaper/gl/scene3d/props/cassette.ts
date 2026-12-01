// Compact cassettes: one lying flat, a stack in closed cases, or one
// spilled out of its open case. The shell's top plate is built around a
// window, so the reels show through it: two hubs, each with a tape pack
// whose radius follows a seeded `played` fraction (one reel grows as the
// other shrinks). A label band carries a sleeve's procedural cover art
// (no text). Cases are drawn as their edges and a colored insert, never as
// see-through plastic.
//
// Real proportions: a 100.4 x 63.8 x 12 mm shell, hubs 42 mm apart, tape
// packs from 11 to 25 mm in radius; a 110 x 70 x 17 mm case. Origin at the
// base's center, the label's top edge toward -z.

import { roundedRect, SURF, type MeshBuilder, type Vec3 } from "../mesh.ts"
import { boxProxy, jitter, type Bounds, type PropDef } from "./types.ts"

const L = 0.1004
const D = 0.0638
const T = 0.012
/** The window: centered in x, its middle 6 mm toward the bottom edge (+z). */
const WIN = { w: 0.064, d: 0.02, z: 0.006 }
const HUB_X = 0.021
const PACK = { min: 0.0115, max: 0.025 }
const CASE = { l: 0.11, d: 0.07, t: 0.017 }
const DEG = Math.PI / 180
const MODES = ["single", "stack", "spill"] as const
const N = (v: unknown) => v as number

interface Tape {
  /** Placement on the desk (or a case's floor): center, yaw, height of its base. */
  at: Vec3
  yaw: number
  played: number
  seed: number
  family: number
}

interface Case {
  at: Vec3
  yaw: number
  /** Open (a tray and a lid laid flat behind it) or closed. */
  open: boolean
}

interface Layout {
  tapes: Tape[]
  cases: Case[]
}

/** A box centered at (x, y, z) in the current frame. */
function box(b: MeshBuilder, x: number, y: number, z: number, sx: number, sy: number, sz: number, faceSurf?: (face: number) => number) {
  b.push()
  b.translate(x, y, z)
  b.box(sx, sy, sz, faceSurf)
  b.pop()
}

/** One cassette, base at the frame's origin. */
function tape(b: MeshBuilder, t: Tape) {
  const lower = T * 0.62
  // The lower shell: a rounded slab whose top shows through the window as the deck the reels sit on.
  b.part = 0
  b.surf = SURF.plain * 8
  b.prism(roundedRect(L, D, 0.004, 3), 0, lower, 0.0006)
  // The top plate around the window: the label band, the strip below it and the two sides.
  const top = T - lower
  const y = lower + top / 2
  const wz0 = WIN.z - WIN.d / 2
  const wz1 = WIN.z + WIN.d / 2
  const back = -D / 2 + 0.002
  const front = D / 2 - 0.002
  b.part = 0
  box(b, 0, y, (back + wz0) / 2, L - 0.004, top, wz0 - back)
  box(b, 0, y, (wz1 + front) / 2, L - 0.004, top, front - wz1)
  const side = (L - 0.004 - WIN.w) / 2
  for (const sx of [-1, 1]) box(b, sx * (WIN.w / 2 + side / 2), y, WIN.z, side, top, WIN.d)
  // The raised trapezoid along the bottom edge.
  b.prism(
    [
      [0.03, D / 2 - 0.0015],
      [-0.03, D / 2 - 0.0015],
      [-0.024, D / 2 - 0.011],
      [0.024, D / 2 - 0.011],
    ],
    T,
    T + 0.0012,
  )
  // The label band over the top: a sleeve's art across it.
  b.part = 1
  b.seed = t.seed
  box(b, 0, T + 0.0002, (back + wz0) / 2 - 0.001, L * 0.86, 0.0004, (wz0 - back) * 0.82, (face) => (face === 2 ? SURF.sleeve * 8 + t.family : SURF.plain * 8))
  b.seed = 0
  // The reels: tape packs (one grows as the other shrinks) around white hubs.
  for (const [sx, frac] of [
    [-1, 1 - t.played],
    [1, t.played],
  ] as const) {
    b.push()
    b.translate(sx * HUB_X, lower, WIN.z)
    b.part = 2
    b.surf = SURF.gloss * 8
    const r = PACK.min + (PACK.max - PACK.min) * frac
    b.lathe(
      [
        [r, 0],
        [r, top * 0.55],
        [0.0118, top * 0.55],
      ],
      36,
    )
    b.part = 3
    b.surf = SURF.plain * 8
    b.lathe(
      [
        [0.0118, 0],
        [0.0118, top * 0.6],
        [0.0062, top * 0.6],
        [0.0062, top * 0.2],
        [0, top * 0.2],
      ],
      18,
    )
    b.pop()
  }
  b.surf = SURF.plain * 8
}

/** A case: closed, a gloss slab with its insert's spine along the front; open, a tray and a lid side by side. */
function caseOf(b: MeshBuilder, c: Case) {
  b.surf = SURF.gloss * 8
  if (!c.open) {
    b.part = 4
    box(b, 0, CASE.t / 2, 0, CASE.l, CASE.t - 0.001, CASE.d - 0.002)
    b.part = 1
    box(b, 0, CASE.t / 2, CASE.d / 2 - 0.0005, CASE.l - 0.006, CASE.t - 0.004, 0.001)
    b.surf = SURF.plain * 8
    return
  }
  // The tray: a floor with its insert, and four low walls (the plastic, drawn by its edges).
  const wall = 0.0015
  const h = CASE.t * 0.55
  b.part = 4
  box(b, 0, wall / 2, 0, CASE.l, wall, CASE.d)
  box(b, 0, h / 2, -CASE.d / 2 + wall / 2, CASE.l, h, wall)
  box(b, 0, h / 2, CASE.d / 2 - wall / 2, CASE.l, h, wall)
  for (const sx of [-1, 1]) box(b, sx * (CASE.l / 2 - wall / 2), h / 2, 0, wall, h, CASE.d - 2 * wall)
  b.part = 1
  box(b, 0, wall + 0.0002, 0, CASE.l - 0.008, 0.0004, CASE.d - 0.008)
  // The lid, laid open behind the tray.
  b.part = 4
  const lz = -CASE.d - 0.002
  box(b, 0, wall / 2, lz, CASE.l, wall, CASE.d)
  box(b, 0, h * 0.6 / 2, lz - CASE.d / 2 + wall / 2, CASE.l, h * 0.6, wall)
  for (const sx of [-1, 1]) box(b, sx * (CASE.l / 2 - wall / 2), (h * 0.6) / 2, lz, wall, h * 0.6, CASE.d - 2 * wall)
  b.surf = SURF.plain * 8
}

/** Turn and place a local point (the transforms build() applies). */
const place = (at: Vec3, yaw: number, p: Vec3): Vec3 => {
  const c = Math.cos(yaw)
  const s = Math.sin(yaw)
  return [at[0] + c * p[0] + s * p[2], at[1] + p[1], at[2] - s * p[0] + c * p[2]]
}

export const cassette: PropDef<Layout> = {
  kind: "cassette",
  help: "Compact cassettes: one lying flat, a stack in closed cases, or one spilled out of its open case. Reels show through the shell's window, their tape packs at a seeded `played` fraction; the label band carries sleeve-style cover art (no text). 10 x 6.4 cm. Anchors: label, window.",
  params: {
    mode: { kind: "enum", options: MODES, default: "single", help: "single: one lying flat; stack: closed cases stacked; spill: one out of its open case" },
    count: { kind: "int", min: 1, max: 6, default: 3, help: "stack: how many cases" },
    played: { kind: "number", min: 0, max: 1, default: 0.35, help: "how far through the tape (0: all on the left reel), a little seeded either way" },
  },
  parts: [
    { name: "shell", role: "ink", help: "the shell" },
    { name: "label", role: "paper", help: "the label band's ground and a case's insert (the art draws from the scene's art palette)" },
    { name: "tape", role: { mix: ["ground", "sun-low"], t: 0.25 }, help: "the tape packs" },
    { name: "hub", role: "paper", help: "the reels' hubs" },
    { name: "case", role: { mix: ["ink", "haze"], t: 0.35 }, help: "the case's plastic" },
  ],
  anchorNames: ["label", "window"],
  layout(p, rand, vary) {
    const played = () => Math.min(1, Math.max(0, jitter(rand, vary, N(p.played), 0.08)))
    const family = () => Math.floor(rand() * 5)
    const seed = () => Math.floor(rand() * 65535)
    if (p.mode === "stack") {
      const n = N(p.count)
      const cases: Case[] = []
      for (let i = 0; i < n; i++) cases.push({ at: [jitter(rand, 1, 0, 0.004), i * CASE.t, jitter(rand, 1, 0, 0.004)], yaw: jitter(rand, 1, 0, 5 * DEG * Math.max(vary, 0.2)), open: false })
      // A loose cassette on top of the stack.
      return { cases, tapes: [{ at: [jitter(rand, vary, 0, 0.006), n * CASE.t, 0], yaw: jitter(rand, 1, 0, 8 * DEG), played: played(), seed: seed(), family: family() }] }
    }
    if (p.mode === "spill") {
      // The open case to the left, the cassette slid out to its right, turned a little.
      const yaw = jitter(rand, 1, 18, 10 * Math.max(vary, 0.3)) * DEG
      return { cases: [{ at: [-0.06, 0, 0.03], yaw: jitter(rand, vary, 0, 6) * DEG, open: true }], tapes: [{ at: [0.075, 0, 0.02 + jitter(rand, vary, 0, 0.01)], yaw, played: played(), seed: seed(), family: family() }] }
    }
    return { cases: [], tapes: [{ at: [0, 0, 0], yaw: 0, played: played(), seed: seed(), family: family() }] }
  },
  build(_p, l, b) {
    for (const c of l.cases) {
      b.push()
      b.translate(...c.at)
      b.rotateY(c.yaw)
      caseOf(b, c)
      b.pop()
    }
    for (const t of l.tapes) {
      b.push()
      b.translate(...t.at)
      b.rotateY(t.yaw)
      tape(b, t)
      b.pop()
    }
  },
  bounds(_p, l) {
    const min: Vec3 = [Infinity, 0, Infinity]
    const max: Vec3 = [-Infinity, -Infinity, -Infinity]
    const grow = (q: Vec3) => {
      for (let k = 0; k < 3; k++) {
        min[k] = Math.min(min[k]!, q[k]!)
        max[k] = Math.max(max[k]!, q[k]!)
      }
    }
    const corners = (at: Vec3, yaw: number, x: number, y: number, z0: number, z1: number) => {
      for (const sx of [-x, x]) for (const sy of [0, y]) for (const sz of [z0, z1]) grow(place(at, yaw, [sx, sy, sz]))
    }
    for (const c of l.cases) corners(c.at, c.yaw, CASE.l / 2, CASE.t, c.open ? -1.5 * CASE.d - 0.002 : -CASE.d / 2, CASE.d / 2)
    for (const t of l.tapes) corners(t.at, t.yaw, L / 2, T + 0.0013, -D / 2, D / 2)
    const e = 0.001
    return { min: [min[0] - e, 0, min[2] - e], max: [max[0] + e, max[1] + e, max[2] + e] } as Bounds
  },
  proxies(_p, l) {
    // One box per piece on the desk (stacked pieces as one): proxies of a prop must not overlap.
    if (l.cases.length && !l.cases[0]!.open) {
      const h = l.cases.length * CASE.t + T
      return [boxProxy([0, h / 2, 0], [CASE.l, h, CASE.d])]
    }
    return [...l.cases.map((c) => boxProxy([c.at[0], CASE.t * 0.3, c.at[2] - CASE.d / 2], [CASE.l * 0.95, CASE.t * 0.6, CASE.d * 1.9])), ...l.tapes.map((t) => boxProxy([t.at[0] + 0.01, t.at[1] + T / 2, t.at[2]], [L * 0.8, T, D * 0.9]))]
  },
  anchors(_p, l) {
    const t = l.tapes[l.tapes.length - 1]!
    return {
      center: place(t.at, t.yaw, [0, T / 2, 0]),
      label: place(t.at, t.yaw, [0, T, (-D / 2 + WIN.z - WIN.d / 2) / 2]),
      window: place(t.at, t.yaw, [0, T, WIN.z]),
    }
  },
  example: { kind: "cassette", at: [0.3, 0, 0.12], yaw: -15, params: { mode: "spill", played: 0.35 } },
}
