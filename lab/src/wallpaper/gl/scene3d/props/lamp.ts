// A desk lamp, the scene's second light: `desk` (an articulated arm: a
// weighted base, two arms with a spring along the lower one, a cone shade),
// `banker` (a brass stem and a half-cylinder shade over the desk) or `globe`
// (a frosted globe on a stem). The bulb and the shade's inside are emissive
// (drawn at their color's full strength); bind `light.lamp.on` to this node
// and the scene's point light sits at the bulb and points along the shade.
//
// Real proportions: a 15 cm base, 30 cm arms and a 17 cm shade (desk); a
// 32 cm stem under a 26 cm shade (banker); a 20 cm globe 30 cm up (globe).
// Origin at the base's center, the shade toward +z.

import { add, norm, scale, type MeshBuilder, type Vec3 } from "../mesh.ts"
import { boxProxy, jitter, type PropDef, type Proxy } from "./types.ts"

const DEG = Math.PI / 180
const KINDS = ["desk", "banker", "globe"] as const
type Kind = (typeof KINDS)[number]

interface Layout {
  kind: Kind
  /** desk: the arm's joints, base to head. */
  j0: Vec3
  j1: Vec3
  j2: Vec3
  /** Where the light points (unit): the shade's axis. */
  axis: Vec3
  /** The bulb's center, and the shade's mouth center. */
  bulb: Vec3
  mouth: Vec3
  /** desk: the shade's mouth radius and depth. */
  shadeR: number
  shadeLen: number
}

const BASE_R = 0.075
const SHADE_LEN = 0.13
const BANKER = { stem: 0.32, len: 0.26, r: 0.07, z: 0.06 }
const GLOBE = { stem: 0.3, r: 0.1 }

/** A lathe along `axis` from `at` (local +y along the axis). */
function along(b: MeshBuilder, at: Vec3, axis: Vec3, draw: () => void) {
  b.push()
  b.translate(...at)
  b.alignY(axis)
  draw()
  b.pop()
}

/**
 * A half cylinder about the frame's x axis, open at the bottom: the outer
 * shell facing out (part `outer`) and the inside facing in (part `inner`),
 * both ends closed with half discs. `segs` steps over the half turn.
 */
function halfCylinder(b: MeshBuilder, len: number, r: number, t: number, segs: number, outer: number, inner: number) {
  const ring = (rad: number, sign: number) => {
    const base = b.verts
    for (let s = 0; s <= segs; s++) {
      const a = Math.PI * (s / segs)
      const y = Math.sin(a)
      const z = Math.cos(a)
      for (const x of [-len / 2, len / 2]) b.vert(x, y * rad, z * rad, 0, y * sign, z * sign, x, s / segs)
    }
    for (let s = 0; s < segs; s++) {
      const a = base + s * 2
      if (sign > 0) b.quad(a, a + 2, a + 3, a + 1)
      else b.quad(a, a + 1, a + 3, a + 2)
    }
  }
  b.part = outer
  ring(r, 1)
  b.part = inner
  ring(r - t, -1)
  // The ends: a half annulus each side, closing the shell.
  b.part = outer
  for (const sx of [-1, 1]) {
    const base = b.verts
    for (let s = 0; s <= segs; s++) {
      const a = Math.PI * (s / segs)
      for (const rad of [r, r - t]) b.vert((sx * len) / 2, Math.sin(a) * rad, Math.cos(a) * rad, sx, 0, 0)
    }
    for (let s = 0; s < segs; s++) {
      const a = base + s * 2
      if (sx > 0) b.quad(a, a + 1, a + 3, a + 2)
      else b.quad(a, a + 2, a + 3, a + 1)
    }
  }
}

/** A ball of radius r about the frame's origin. */
function ball(b: MeshBuilder, r: number, segs: number, rings: number) {
  const pts: [number, number][] = []
  for (let i = 0; i <= rings; i++) {
    const a = (Math.PI * i) / rings
    pts.push([Math.sin(a) * r, -Math.cos(a) * r])
  }
  b.lathe(pts, segs)
}

export const lamp: PropDef<Layout> = {
  kind: "lamp",
  help: "A desk lamp, the scene's second light: desk (articulated arms and a cone shade), banker (a brass stem under a half-cylinder shade) or globe (a frosted globe on a stem). The bulb and the shade's inside glow (emissive); set light.lamp.on to its id and the point light sits at the bulb and points along the shade. Anchors: bulb, shade (the mouth's center).",
  params: {
    kind: { kind: "enum", options: KINDS, default: "desk", help: "desk, banker or globe" },
    tilt: { kind: "number", min: 0, max: 60, default: 25, help: "desk: how far the shade turns from straight down toward the front, degrees" },
    reach: { kind: "number", min: 0, max: 1, default: 0.5, help: "desk: how far forward the arm reaches (0: upright, 1: stretched out)" },
  },
  parts: [
    { name: "body", role: "near", help: "the base and arms" },
    { name: "shade", role: "accent", help: "the shade outside (globe: the stem's collar)" },
    { name: "inside", role: "glow", help: "the shade's lit inside (globe: the glass)" },
    { name: "bulb", role: "sun", help: "the bulb" },
    { name: "metal", role: "star", help: "the joints, stem and spring (shaded as metal)" },
  ],
  emissive: ["inside", "bulb"],
  anchorNames: ["bulb", "shade"],
  layout(p, rand, vary) {
    const kind = p.kind as Kind
    const tilt = Math.min(60, Math.max(0, jitter(rand, vary, p.tilt as number, 4))) * DEG
    const reach = Math.min(1, Math.max(0, jitter(rand, vary, p.reach as number, 0.08)))
    const j0: Vec3 = [0, 0.035, -0.02]
    // The lower arm leans back as the upper reaches out; the shade hangs from the head.
    const a1 = (8 + 12 * reach) * DEG
    const j1 = add(j0, scale([0, Math.cos(a1), -Math.sin(a1)], 0.3))
    const e2 = (24 - 30 * reach) * DEG
    const j2 = add(j1, scale([0, Math.sin(e2), Math.cos(e2)], 0.3))
    if (kind === "desk") {
      const axis = norm([0, -Math.cos(tilt), Math.sin(tilt)])
      const neck = add(j2, scale(axis, 0.03))
      return { kind, j0, j1, j2, axis, bulb: add(neck, scale(axis, 0.045)), mouth: add(neck, scale(axis, SHADE_LEN)), shadeR: jitter(rand, vary, 0.085, 0.008), shadeLen: SHADE_LEN }
    }
    if (kind === "banker") {
      const y = BANKER.stem + 0.01
      return { kind, j0, j1, j2, axis: norm([0, -1, 0.15]), bulb: [0, y - 0.01, BANKER.z], mouth: [0, y - BANKER.r * 0.2, BANKER.z], shadeR: BANKER.r, shadeLen: BANKER.len }
    }
    const c: Vec3 = [0, GLOBE.stem + GLOBE.r * 0.9, 0]
    return { kind, j0, j1, j2, axis: [0, -1, 0], bulb: c, mouth: c, shadeR: GLOBE.r, shadeLen: 0 }
  },
  build(_p, l, b) {
    // The base: a weighted disc with a bevel and a collar.
    b.part = 0
    b.lathe(
      [
        [BASE_R, 0],
        [BASE_R, 0.012],
        [BASE_R - 0.012, 0.024],
        [0.022, 0.026],
        [0, 0.026],
      ],
      40,
    )
    if (l.kind === "desk") {
      b.part = 4
      for (const j of [l.j0, l.j1, l.j2])
        along(b, j, [1, 0, 0], () => {
          b.translate(0, -0.012, 0)
          b.lathe(
            [
              [0.011, 0],
              [0.011, 0.024],
              [0, 0.024],
            ],
            16,
          )
        })
      b.part = 0
      b.tube([[0, 0.024, -0.02], l.j0], 0.009, 10)
      for (const side of [-1, 1]) {
        b.tube([add(l.j0, [side * 0.008, 0, 0]), add(l.j1, [side * 0.008, 0, 0])], 0.0045, 8)
        b.tube([add(l.j1, [side * 0.008, 0, 0]), add(l.j2, [side * 0.008, 0, 0])], 0.0045, 8)
      }
      // The spring, a coil along the lower arm (a zigzag tube).
      b.part = 4
      const coil: Vec3[] = []
      const d = add(l.j1, scale(l.j0, -1))
      for (let i = 0; i <= 24; i++) {
        const t = 0.15 + (0.6 * i) / 24
        const s = i % 2 === 0 ? 1 : -1
        coil.push(add(add(l.j0, scale(d, t)), [0, 0.004 * s, -0.018]))
      }
      b.tube(coil, 0.0015, 6)
      // The shade: its neck at the head, opening along the axis; outside, lip, lit inside and back, then the bulb.
      const neck = add(l.j2, scale(l.axis, 0.03))
      b.tube([l.j2, neck], 0.008, 10)
      const R = l.shadeR
      along(b, neck, l.axis, () => {
        b.part = 1
        b.lathe(
          [
            [0, -0.012],
            [0.018, -0.009],
            [0.026, 0],
            [R * 0.55, l.shadeLen * 0.55],
            [R, l.shadeLen],
            [R - 0.003, l.shadeLen + 0.001],
          ],
          40,
        )
        b.part = 2
        b.lathe(
          [
            [R - 0.003, l.shadeLen + 0.001],
            [R * 0.55 - 0.003, l.shadeLen * 0.55],
            [0.023, 0.004],
            [0, 0.004],
          ],
          40,
        )
        b.part = 3
        b.translate(0, 0.045, 0)
        ball(b, 0.026, 20, 10)
      })
      return
    }
    if (l.kind === "banker") {
      b.part = 4
      b.tube(
        [
          [0, 0.024, 0],
          [0, BANKER.stem - 0.03, 0],
          [0, BANKER.stem + 0.01, BANKER.z * 0.4],
          [0, BANKER.stem + 0.03, BANKER.z],
        ],
        0.007,
        10,
      )
      b.push()
      b.translate(0, BANKER.stem + 0.01, BANKER.z)
      // Tipped a little toward the front, as a banker's shade is.
      b.rotateX(-0.15)
      halfCylinder(b, BANKER.len, BANKER.r, 0.003, 24, 1, 2)
      b.part = 3
      for (const x of [-0.06, 0.06]) {
        b.push()
        b.translate(x, 0.018, 0)
        ball(b, 0.02, 16, 8)
        b.pop()
      }
      b.pop()
      return
    }
    // globe
    b.part = 4
    b.tube(
      [
        [0, 0.024, 0],
        [0, GLOBE.stem, 0],
      ],
      0.008,
      10,
    )
    b.part = 1
    b.push()
    b.translate(0, GLOBE.stem - 0.01, 0)
    b.lathe(
      [
        [0.03, 0],
        [0.034, 0.018],
        [0.028, 0.024],
        [0, 0.024],
      ],
      24,
    )
    b.pop()
    b.part = 2
    b.push()
    b.translate(...l.bulb)
    ball(b, GLOBE.r, 40, 20)
    b.pop()
  },
  bounds: (_p, l) => {
    if (l.kind === "banker") {
      const y = BANKER.stem + 0.01
      return { min: [-BANKER.len / 2 - 0.01, 0, -BASE_R - 0.01], max: [BANKER.len / 2 + 0.01, y + BANKER.r + 0.02, BANKER.z + BANKER.r + 0.02] }
    }
    if (l.kind === "globe") return { min: [-GLOBE.r - 0.01, 0, -GLOBE.r - 0.01], max: [GLOBE.r + 0.01, l.bulb[1] + GLOBE.r + 0.01, GLOBE.r + 0.01] }
    // desk: the arm's joints and the shade's whole cone, padded.
    const pts: Vec3[] = [l.j0, l.j1, l.j2, add(l.j2, scale(l.axis, 0.03)), l.mouth]
    const min: Vec3 = [-BASE_R - 0.005, 0, -BASE_R - 0.005]
    const max: Vec3 = [BASE_R + 0.005, 0.03, BASE_R + 0.005]
    const pad = l.shadeR + 0.03
    for (const q of pts)
      for (let k = 0; k < 3; k++) {
        min[k] = Math.min(min[k]!, q[k]! - pad)
        max[k] = Math.max(max[k]!, q[k]! + pad)
      }
    min[1] = 0
    return { min, max }
  },
  proxies: (_p, l): Proxy[] => {
    const base = boxProxy([0, 0.013, 0], [2 * BASE_R, 0.026, 2 * BASE_R])
    if (l.kind === "globe") return [base, { kind: "sphere", c: l.bulb, r: GLOBE.r }]
    if (l.kind === "banker") return [base, boxProxy([0, BANKER.stem + 0.03, BANKER.z], [BANKER.len, 0.07, 2 * BANKER.r])]
    // The shade as a sphere at the middle of its cone (it stands above the base: they never overlap).
    return [base, { kind: "sphere", c: add(l.j2, scale(l.axis, 0.03 + l.shadeLen * 0.55)), r: l.shadeR * 0.75 }]
  },
  anchors: (_p, l) => ({ center: [0, (l.bulb[1] + 0.03) / 2, 0], bulb: l.bulb, shade: l.mouth }),
  light: (_p, l) => ({ at: l.bulb, dir: l.axis }),
  example: { kind: "lamp", at: [-0.45, 0, -0.1], yaw: 20, params: { kind: "desk", tilt: 25 } },
}
