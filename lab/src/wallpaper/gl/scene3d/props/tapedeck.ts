// A cassette deck: a chassis on four feet with a front panel holding the
// cassette door (a dark window), a row of piano-key transport buttons
// under it, two lit VU meters (emissive faces whose scale and needles the
// shader draws, each needle at a seeded level around `level`), a power
// light and two knobs.
//
// Real proportions: a compact component deck, 36 x 10 x 24 cm; meters
// 6.4 x 4 cm; keys 2 x 1.1 cm. Origin at the base's center, the panel
// facing +z.

import { SURF, VU_ASPECT, type MeshBuilder } from "../mesh.ts"
import { boxProxy, jitter, type PropDef } from "./types.ts"

const W = 0.36
const H = 0.1
const D = 0.24
const FOOT = 0.008
/** The panel's face (z) and the meters' size. */
const FZ = D / 2
const VU_H = 0.04
const VU_W = VU_H * VU_ASPECT
const KEYS = 6
const N = (v: unknown) => v as number

interface Layout {
  /** Each meter's seed (its needle's jitter) and level (0..6, the shader's variant). */
  meters: { seed: number; level: number }[]
  /** Which keys are pressed (sit lower), and each knob's turn. */
  pressed: boolean[]
  knobs: number[]
}

function box(b: MeshBuilder, x: number, y: number, z: number, sx: number, sy: number, sz: number, faceSurf?: (face: number) => number) {
  b.push()
  b.translate(x, y, z)
  b.box(sx, sy, sz, faceSurf)
  b.pop()
}

export const tapedeck: PropDef<Layout> = {
  kind: "tapedeck",
  help: "A cassette deck: a chassis on feet, a front panel with the cassette door, piano-key transport buttons, two lit VU meters (emissive, needles at seeded levels around `level`), a power light and two knobs. 36 x 10 x 24 cm. Anchors: vu (between the meters), door.",
  params: {
    level: { kind: "number", min: 0, max: 1, default: 0.55, help: "how loud: where the meters' needles sit, each seeded a little apart" },
    finish: { kind: "enum", options: ["metal", "matte"], default: "metal", help: "the panel: brushed metal or matte" },
  },
  parts: [
    { name: "chassis", role: "near", help: "the case and feet" },
    { name: "panel", role: { mix: ["near", "fg"], t: 0.3 }, help: "the front panel" },
    { name: "door", role: { mix: ["ink", "ground"], t: 0.5 }, help: "the cassette door's dark window" },
    { name: "keys", role: { mix: ["paper", "near"], t: 0.25 }, help: "the transport keys" },
    { name: "vu", role: "glow", help: "the meters' lit faces" },
    { name: "print", role: "ink", help: "the meters' scales and needles" },
    { name: "knob", role: "star", help: "the knobs (shaded as metal)" },
    { name: "led", role: "accent", help: "the power light" },
  ],
  second: { vu: "print" },
  emissive: ["vu", "led"],
  anchorNames: ["vu", "door"],
  layout(p, rand, vary) {
    const level = N(p.level)
    const meters = [0, 1].map(() => ({ seed: Math.floor(rand() * 65535), level: Math.round(Math.min(1, Math.max(0, jitter(rand, Math.max(vary, 0.3), level, 0.12))) * 6) }))
    const play = Math.floor(rand() * KEYS)
    return { meters, pressed: Array.from({ length: KEYS }, (_, i) => i === play), knobs: [rand(), rand()].map((t) => (t - 0.5) * 2.4) }
  },
  build(p, l, b) {
    // The case on its feet, a little shorter than the panel.
    b.part = 0
    b.surf = SURF.plain * 8
    box(b, 0, FOOT + (H - FOOT) / 2, -0.004, W - 0.004, H - FOOT, D - 0.008)
    for (const [x, z] of [
      [W / 2 - 0.03, D / 2 - 0.03],
      [-W / 2 + 0.03, D / 2 - 0.03],
      [-W / 2 + 0.03, -D / 2 + 0.03],
      [W / 2 - 0.03, -D / 2 + 0.03],
    ] as const) {
      b.push()
      b.translate(x, 0, z)
      b.lathe(
        [
          [0.012, 0],
          [0.012, FOOT],
          [0, FOOT],
        ],
        12,
      )
      b.pop()
    }
    // The panel.
    b.part = 1
    b.surf = (p.finish === "metal" ? SURF.metal : SURF.plain) * 8
    // A hair taller than the case, so their tops never share a plane.
    box(b, 0, FOOT + (H - FOOT) / 2 + 0.0005, FZ - 0.004, W, H - FOOT + 0.001, 0.008)
    const face = FZ
    // The door: a dark window, set a little proud, with the keys under it.
    b.part = 2
    b.surf = SURF.gloss * 8
    const doorX = -0.085
    box(b, doorX, 0.062, face + 0.001, 0.15, 0.052, 0.003)
    b.part = 3
    b.surf = SURF.plain * 8
    const kw = 0.02
    for (let i = 0; i < KEYS; i++) {
      const down = l.pressed[i] ? 0.003 : 0
      box(b, doorX - ((KEYS - 1) / 2) * (kw + 0.003) + i * (kw + 0.003), 0.024 - down / 2, face + 0.006, kw, 0.011, 0.012 - down)
    }
    // The meters: a bezel, then the lit face (its scale and needle drawn by the shader).
    l.meters.forEach((m, i) => {
      const x = 0.035 + i * (VU_W + 0.012)
      b.part = 0
      b.surf = SURF.plain * 8
      box(b, x, 0.066, face + 0.001, VU_W + 0.008, VU_H + 0.008, 0.003)
      b.part = 4
      b.seed = m.seed
      box(b, x, 0.066, face + 0.0028, VU_W, VU_H, 0.001, (f) => (f === 4 ? SURF.vu * 8 + m.level : SURF.plain * 8))
      b.seed = 0
    })
    // The power light and two knobs at the right.
    b.part = 7
    b.surf = SURF.plain * 8
    box(b, 0.035, 0.026, face + 0.0015, 0.004, 0.004, 0.003)
    b.part = 6
    b.surf = SURF.metal * 8
    l.knobs.forEach((turn, i) => {
      b.push()
      b.translate(0.1 + i * 0.032, 0.028, face)
      b.alignY([0, 0, 1])
      b.rotateY(turn)
      b.lathe(
        [
          [0.012, 0],
          [0.012, 0.012],
          [0.0105, 0.015],
          [0, 0.015],
        ],
        24,
      )
      // The knob's pointer, a ridge across its face.
      box(b, 0, 0.0155, 0.006, 0.002, 0.001, 0.008)
      b.pop()
    })
    b.surf = SURF.plain * 8
  },
  bounds: () => ({ min: [-W / 2 - 0.001, 0, -D / 2 - 0.001], max: [W / 2 + 0.001, H + 0.002, D / 2 + 0.017] }),
  proxies: () => [boxProxy([0, H / 2, -0.004], [W, H, D])],
  anchors: () => ({
    center: [0, H / 2, 0],
    vu: [0.035 + (VU_W + 0.012) / 2, 0.066, FZ + 0.003],
    door: [-0.085, 0.062, FZ + 0.0025],
  }),
  example: { kind: "tapedeck", at: [0.2, 0, -0.1], yaw: -10, params: { level: 0.6 } },
}
