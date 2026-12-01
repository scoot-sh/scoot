// A turntable: rounded plinth on four feet, platter, a 12-inch record with
// a raised lead-in edge and a label step, spindle, and a tonearm (pivot
// base, an S-curved or straight arm tube, counterweight, headshell and
// cartridge) either resting beside the platter or with its needle down at
// a radius on the record. The grooves, track gaps and the anisotropic sheen
// are the shader's (surface `vinyl`), drawn from the record's radius; the
// label's art is the shader's too (surface `label`).
//
// Real proportions: plinth 45 x 35 x 9 cm, platter 30 cm, record 30.48 cm,
// label 10 cm, arm about 23.5 cm pivot to needle. Origin at the plinth's
// base center, +z the front, +x the arm's side.

import { catmullRom, norm, roundedRect, SURF, type Vec3 } from "../mesh.ts"
import { boxProxy, jitter, type PropDef } from "./types.ts"

const W = 0.45
const D = 0.35
const FOOT = 0.012
const TOP = 0.09
/** The platter's center (x, z), toward the left of the plinth. */
const PX = -0.045
const PZ = 0
const PLATTER_TOP = TOP + 0.03
const RECORD_R = 0.1524
/** The record's playing surface height (the lead-in lip sits a little above it). */
const RECORD_TOP = PLATTER_TOP + 0.0018
const LABEL_TOP = PLATTER_TOP + 0.0021
const PIVOT: [number, number] = [0.165, -0.095]
const ARM_Y = RECORD_TOP + 0.018
const ARM_LEN = 0.235
/** Grooved band: the needle plays between these radii. */
export const GROOVES = { outer: 0.146, inner: 0.06 } as const
const SEGS = 96

const LABEL_ART = ["rings", "sun", "strip", "plain"] as const
const P_ = (v: unknown) => v as number

interface Layout {
  /** Seeds the record's track gaps and the label's print. */
  seed: number
  corner: number
  /** The needle's point on the record (x, z), or on the arm rest. */
  needle: [number, number]
  /** Lateral bend of an S arm, meters. */
  bend: number
  down: boolean
}

/** Where the needle lands at radius `r` from the spindle: on the circle of the arm's reach around the pivot, the solution toward the front. */
function needleAt(r: number): [number, number] {
  const dx = PX - PIVOT[0]
  const dz = PZ - PIVOT[1]
  const d = Math.hypot(dx, dz)
  // Circle-circle intersection: pivot (radius ARM_LEN) and spindle (radius r).
  const a = (ARM_LEN * ARM_LEN - r * r + d * d) / (2 * d)
  const h = Math.sqrt(Math.max(0, ARM_LEN * ARM_LEN - a * a))
  const mx = PIVOT[0] + (a * dx) / d
  const mz = PIVOT[1] + (a * dz) / d
  const s1: [number, number] = [mx + (h * dz) / d, mz - (h * dx) / d]
  const s2: [number, number] = [mx - (h * dz) / d, mz + (h * dx) / d]
  return s1[1] > s2[1] ? s1 : s2
}

export const turntable: PropDef<Layout> = {
  kind: "turntable",
  help: "A record player: rounded plinth on feet, platter, a 12-inch record whose grooves, track gaps and anisotropic sheen are shaded from its radius, a printed label, and a tonearm resting or with the needle down. 45 x 35 cm. Anchors: spindle, needle, label.",
  params: {
    plinth: { kind: "enum", options: ["wood", "matte", "metal"], default: "wood", help: "the plinth's finish: wood grain, matte or brushed metal" },
    arm: { kind: "enum", options: ["s", "straight"], default: "s", help: "an S-curved or straight tonearm" },
    armOnRecord: { kind: "bool", default: true, help: "needle down on the record (false: the arm rests beside the platter)" },
    needle: { kind: "number", min: 0, max: 1, default: 0.33, help: "how far in the needle sits, 0 the grooves' outer edge, 1 the inner" },
    labelArt: { kind: "enum", options: LABEL_ART, default: "rings", help: "the label's print: rings, a banded sun, scoot's strip glyph (three columns, one lit) or plain" },
    gaps: { kind: "int", min: 2, max: 6, default: 4, help: "track gaps (smooth rings between tracks), at seeded radii" },
  },
  parts: [
    { name: "plinth", role: "near", help: "the plinth" },
    { name: "feet", role: "ink", help: "the feet and the knob" },
    { name: "platter", role: "fg", help: "the platter's rim" },
    { name: "record", role: "ground", help: "the vinyl and the cartridge" },
    { name: "label", role: "accent", help: "the label's ground" },
    { name: "print", role: "paper", help: "the label's print" },
    { name: "metal", role: "star", help: "the spindle, tonearm and pivot (shaded as metal)" },
  ],
  second: { label: "print" },
  anchorNames: ["spindle", "needle", "label"],
  layout(p, rand, vary) {
    const corner = jitter(rand, vary, 0.02, 0.008)
    const t = Math.min(1, Math.max(0, jitter(rand, vary, P_(p.needle), 0.06)))
    const bend = jitter(rand, vary, 0.016, 0.006)
    const down = p.armOnRecord === true
    const needle: [number, number] = down ? needleAt(GROOVES.outer - t * (GROOVES.outer - GROOVES.inner)) : [PIVOT[0], PIVOT[1] + ARM_LEN]
    return { seed: Math.floor(rand() * 65535), corner, needle, bend, down }
  },
  build(p, l, b) {
    const part = (name: string) => turntable.parts.findIndex((x) => x.name === name)
    // Plinth on its feet.
    b.part = part("plinth")
    b.surf = p.plinth === "wood" ? SURF.wood * 8 : p.plinth === "metal" ? SURF.metal * 8 : SURF.plain * 8
    b.prism(roundedRect(W, D, l.corner, 6), FOOT, TOP, 0.004, true)
    b.part = part("feet")
    b.surf = SURF.plain * 8
    for (const [x, z] of [
      [W / 2 - 0.04, D / 2 - 0.04],
      [-W / 2 + 0.04, D / 2 - 0.04],
      [-W / 2 + 0.04, -D / 2 + 0.04],
      [W / 2 - 0.04, -D / 2 + 0.04],
    ] as const) {
      b.push()
      b.translate(x, 0, z)
      b.lathe(
        [
          [0.02, 0],
          [0.02, FOOT],
          [0, FOOT],
        ],
        16,
      )
      b.pop()
    }
    // A speed knob at the front left.
    b.push()
    b.translate(-W / 2 + 0.045, TOP, D / 2 - 0.045)
    b.lathe(
      [
        [0.016, 0],
        [0.016, 0.012],
        [0.013, 0.015],
        [0, 0.015],
      ],
      24,
    )
    b.pop()
    // Platter.
    b.push()
    b.translate(PX, TOP, PZ)
    b.part = part("platter")
    b.surf = SURF.gloss * 8
    b.lathe(
      [
        [0.146, 0],
        [0.15, 0.004],
        [0.15, 0.026],
        [0.147, 0.03],
        [0.1, 0.03],
      ],
      SEGS,
    )
    // The record: its edge, the raised lead-in, the grooved face down to the label step.
    b.translate(0, 0.03, 0)
    b.part = part("record")
    b.surf = SURF.gloss * 8
    b.lathe(
      [
        [RECORD_R, 0],
        [RECORD_R, 0.0016],
        [0.15, 0.0021],
      ],
      SEGS,
    )
    b.seed = l.seed
    b.surf = SURF.vinyl * 8 + P_(p.gaps)
    b.lathe(
      [
        [0.15, 0.0021],
        [GROOVES.outer, 0.0018],
        [0.05, 0.0018],
      ],
      SEGS,
    )
    b.part = part("label")
    b.surf = SURF.label * 8 + LABEL_ART.indexOf(p.labelArt as (typeof LABEL_ART)[number])
    b.lathe(
      [
        [0.05, 0.0018],
        [0.05, 0.0021],
        [0.004, 0.0021],
      ],
      SEGS,
    )
    // Spindle.
    b.seed = 0
    b.part = part("metal")
    b.surf = SURF.metal * 8
    b.lathe(
      [
        [0.0036, 0.0021],
        [0.0036, 0.016],
        [0.0024, 0.019],
        [0, 0.019],
      ],
      16,
    )
    b.pop()
    // Tonearm: pivot base, post, arm tube, counterweight, headshell, cartridge.
    const pivot: Vec3 = [PIVOT[0], TOP, PIVOT[1]]
    b.push()
    b.translate(...pivot)
    b.lathe(
      [
        [0.03, 0],
        [0.03, 0.008],
        [0.022, 0.012],
        [0.011, 0.014],
        [0.011, ARM_Y - TOP - 0.006],
        [0.008, ARM_Y - TOP],
        [0, ARM_Y - TOP],
      ],
      32,
    )
    b.pop()
    // The arm rest post, front right.
    b.push()
    b.translate(PIVOT[0], TOP, PIVOT[1] + ARM_LEN - 0.07)
    b.lathe(
      [
        [0.005, 0],
        [0.005, ARM_Y - TOP - 0.012],
        [0, ARM_Y - TOP - 0.012],
      ],
      12,
    )
    b.pop()
    const top: Vec3 = [PIVOT[0], ARM_Y, PIVOT[1]]
    const tip: Vec3 = [l.needle[0], ARM_Y, l.needle[1]]
    const along = norm([tip[0] - top[0], 0, tip[2] - top[2]])
    const side: Vec3 = [-along[2], 0, along[0]]
    const head: Vec3 = [tip[0] - along[0] * 0.04, ARM_Y, tip[2] - along[2] * 0.04]
    const k = p.arm === "s" ? l.bend : 0
    const lerp = (t: number, off: number): Vec3 => [top[0] + (head[0] - top[0]) * t + side[0] * off, ARM_Y, top[2] + (head[2] - top[2]) * t + side[2] * off]
    const back: Vec3 = [top[0] - along[0] * 0.035, ARM_Y, top[2] - along[2] * 0.035]
    b.tube(catmullRom([back, top, lerp(0.3, k), lerp(0.75, -k), head], 10), 0.004, 10)
    // Counterweight behind the pivot.
    b.push()
    b.translate(top[0] - along[0] * 0.03, ARM_Y, top[2] - along[2] * 0.03)
    b.alignY([-along[0], 0, -along[2]])
    b.translate(0, -0.012, 0)
    b.lathe(
      [
        [0, 0],
        [0.015, 0],
        [0.016, 0.003],
        [0.016, 0.022],
        [0.012, 0.025],
        [0, 0.025],
      ],
      24,
    )
    b.pop()
    // Headshell and cartridge, along the arm's last direction, nose down at the needle.
    const lift = l.down ? 0 : 0.012
    b.push()
    b.translate(tip[0] - along[0] * 0.018, ARM_Y - 0.003 + lift, tip[2] - along[2] * 0.018)
    b.rotateY(Math.atan2(-along[2], along[0]))
    b.box(0.05, 0.005, 0.017)
    b.part = part("record")
    b.surf = SURF.gloss * 8
    b.translate(0.008, -(ARM_Y - 0.003 - RECORD_TOP) / 2 - 0.0015, 0)
    b.box(0.02, ARM_Y - 0.003 - RECORD_TOP - 0.004, 0.012)
    b.pop()
  },
  bounds: () => ({ min: [-W / 2 - 0.01, 0, -D / 2 - 0.01], max: [W / 2 + 0.01, ARM_Y + 0.03, D / 2 + 0.01] }),
  // One box: proxies of one prop must not overlap (overlapping form factors add up).
  proxies: () => [boxProxy([0, TOP / 2, 0], [W, TOP, D])],
  anchors: (_p, l) => ({
    center: [0, TOP, 0],
    spindle: [PX, PLATTER_TOP + 0.019, PZ],
    needle: [l.needle[0], l.down ? RECORD_TOP : ARM_Y, l.needle[1]],
    label: [PX, LABEL_TOP, PZ],
  }),
  example: { kind: "turntable", at: [0, 0, 0], yaw: -20, params: { labelArt: "strip", armOnRecord: true } },
}

/** The label art names, in the order of the label surface's variants (the shader reads the index). */
export const TURNTABLE_LABELS = LABEL_ART
