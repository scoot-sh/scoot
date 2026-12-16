// `rooftop`: a foreground framing layer. The viewer stands on a roof: the
// bottom of the canvas is a near silhouette of parapets along a roofline,
// running in from one edge (auto: the edge beyond the focus) or both,
// leaving an opening under the focus,
// with props standing on it: a wooden water tower on a steel stand (barrel,
// conical cap, ladder), vent stacks, AC boxes and potted trees, and a string
// of small warm bulbs sagging between two poles (catenary.ts).
//
// Everything is planned first (rooftopPlan: pure geometry, tested for parts
// touching: every prop stands on the parapet segment under it, the tower's
// stand on the roof and its barrel on the stand, the bulb cable hangs from
// the pole tops) and then drawn in whole output px (bridge.ts's Pen), so a
// thin leg or ladder rung is a crisp line at any bake size.
//
// Nothing reaches the bar band: the roofline is kept in the canvas's lower
// part and the props are scaled down so the tallest (the water tower, or a
// pole plus the bulbs' glow) stays under the keep-clear rule's default margin
// below the bar (bridge.ts's BAR_CLEAR and KEEP_MARGIN). That is why the
// keep-clear rule does not box it (keepclear.ts): it cannot reach the band.

import type { Env, ParamDef, Params, Primitive } from "../catalog.ts"
import { COST, blurBox, box, crossings } from "../cost.ts"
import { f, rng, type Composition } from "../svg.ts"
import { catenary, catenaryAt, catenaryPath } from "./catenary.ts"
import { BAR_CLEAR, KEEP_MARGIN, Pen, outputGroup, outputMap } from "./bridge.ts"

const num = (min: number, max: number, d: number, help: string): ParamDef => ({ kind: "number", min, max, default: d, help })
const N = (v: unknown) => v as number

/** Design px the roofs run past the canvas's side edges. */
const MARGIN = 40
/** The water tower's height at full size, roof to finial, design px: the tallest prop, so it sets the scale. */
export const TOWER_H = 246
/** Pole height at full size, design px. */
const POLE_H = 128
/** The bulbs' halo: stroke width and blur std deviation, design px. */
const HALO_W = 8
const HALO_STD = 5
/** How far the halo reaches past the cable, design px. */
const HALO_REACH = HALO_W / 2 + 3 * HALO_STD
/** Spacing of the bulbs along the cable, design px. */
const BULB_STEP = 26
/** Design px of roof per prop at props = 1. */
const PROP_STEP = 150
/** Largest share of the canvas's height the roofline may rise to (from the top). */
const ROOF_MIN = 0.55
/** Least share of the width each roof keeps when `edge` is both. */
const SIDE_MIN = 0.08

export type Edge = "left" | "right" | "both"
/** One flat run of parapet: its top, from x0 to x1 (design px). */
export interface Segment {
  x0: number
  x1: number
  top: number
}
export interface Prop {
  kind: "vent" | "ac" | "tree"
  /** Footprint along the roof, design px. */
  x0: number
  x1: number
  /** Where it stands: the top of the segment under it. */
  base: number
  /** Its highest point. */
  top: number
  /** Seeded proportions, 0..1. */
  a: number
  b: number
}
export interface Tower {
  cx: number
  /** Barrel width. */
  bw: number
  /** The roof under the legs. */
  base: number
  /** The stand's top (the platform's underside). */
  stand: number
  /** The platform's top, the barrel's bottom. */
  platform: number
  /** The barrel's top, the cap's eave. */
  barrel: number
  /** The cap's apex. */
  apex: number
  /** The finial's top: the tower's highest point. */
  top: number
  /** Footprint along the roof (stand, platform and ladder). */
  x0: number
  x1: number
}
export interface Pole {
  x: number
  base: number
  top: number
}
export interface Plan {
  edge: Edge
  /** The roofline's nominal height, design px. */
  roof: number
  /** Prop scale (1 = full size), shrunk so the tallest prop clears the bar band. */
  u: number
  /** The highest any part may reach: the bar band plus its margin. */
  band: number
  segments: Segment[]
  props: Prop[]
  tower: Tower | null
  poles: [Pole, Pole] | null
}

/**
 * The side `auto` resolves to: the edge beyond the focus (both for a
 * centered focus), so the roof frames the subject the way a pine at the
 * edge does. Under the default right composition that is also the side
 * scoot's default layouts leave open.
 */
export function edgeOf(p: Params, comp: Composition): Edge {
  if (p.edge === "left" || p.edge === "right" || p.edge === "both") return p.edge
  const fx = comp.focus.x / comp.W
  return fx > 0.55 ? "right" : fx < 0.45 ? "left" : "both"
}

/** The roofs' x spans, design px, for an edge. */
function spans(edge: Edge, reach: number, comp: Composition): [number, number][] {
  const W = comp.W
  if (edge === "left") return [[-MARGIN, reach * W]]
  if (edge === "right") return [[W - reach * W, W + MARGIN]]
  // Both: an opening (1 - reach of the width) centered under the focus where it fits.
  const gap = (1 - reach) * W
  const g0 = Math.min(W * (1 - SIDE_MIN) - gap, Math.max(W * SIDE_MIN, comp.focus.x - gap / 2))
  return [
    [-MARGIN, g0],
    [g0 + gap, W + MARGIN],
  ]
}

/**
 * The whole rooftop as geometry, design px: where every parapet segment,
 * prop, the water tower and the bulb poles stand. `y` resolves a y position
 * at `comp`; `seed` is the scene's.
 */
export function rooftopPlan(p: Params, comp: Composition, y: (v: unknown) => number, x: (v: unknown) => number, seed: number): Plan {
  const H = comp.H
  const W = comp.W
  const band = comp.barBottom + Math.max(BAR_CLEAR, KEEP_MARGIN * H)
  const lo = Math.min(H - 8, Math.max(ROOF_MIN * H, band + 40))
  const raw = y(p.top)
  const roof = Math.min(H - 8, Math.max(lo, Number.isFinite(raw) ? raw : 0.8 * H))
  const edge = edgeOf(p, comp)
  const reach = Math.min(1, Math.max(0.15, N(p.reach)))
  const r = rng(seed + 2207)

  // Parapet segments: each roof in one to three runs, stepping a little up or down.
  const segments: Segment[] = []
  const roofs = spans(edge, reach, comp).filter(([a, b]) => b - a > 1)
  for (const [a, b] of roofs) {
    const n = 1 + Math.floor(r() * 3)
    let x0 = a
    for (let i = 0; i < n; i++) {
      const x1 = i === n - 1 ? b : a + ((b - a) * (i + 0.6 + 0.4 * r())) / n
      // The run at the canvas's own edge sits at the roofline; inner runs step by up to 14 px.
      const step = i === 0 ? 0 : Math.round((r() - 0.5) * 28)
      segments.push({ x0, x1, top: Math.min(H - 4, roof + step) })
      x0 = x1
    }
  }
  // The highest a segment top sits; every prop is scaled so it clears the band from there.
  const highest = segments.reduce((m, s) => Math.min(m, s.top), roof)
  const tallest = Math.max(TOWER_H, POLE_H + HALO_REACH + 4)
  const u = Math.max(0, Math.min(1, (highest - band - 2) / tallest))

  const taken: [number, number][] = []
  const free = (x0: number, x1: number, pad: number) => taken.every(([a, b]) => x1 + pad <= a || x0 - pad >= b)
  /** The segment holding [x0, x1] whole, inset by `inset`, or null. */
  const holding = (x0: number, x1: number, inset = 2) => segments.find((s) => x0 >= s.x0 + inset && x1 <= s.x1 - inset) ?? null
  const onCanvas = (x0: number, x1: number) => x0 >= 6 && x1 <= W - 6

  // The water tower: at towerX, or mirrored across the canvas when that is off the roof; then onto the segment nearest.
  let tower: Tower | null = null
  if (p.watertower !== false && u > 0.05 && segments.length) {
    const bw = 80 * u
    const left = 0.62 * bw
    const right = 0.74 * bw
    let cx = x(p.towerX)
    if (!Number.isFinite(cx)) cx = 0.95 * W
    const onRoof = (c: number) => roofs.some(([a, b]) => c >= a && c <= b)
    if (!onRoof(cx)) cx = W - cx
    // Onto the nearest segment wide enough, whole.
    let best: { s: Segment; c: number; d: number } | null = null
    for (const s of segments) {
      const a = Math.max(s.x0 + 2 + left, 6 + left)
      const b = Math.min(s.x1 - 2 - right, W - 6 - right)
      if (b < a) continue
      const c = Math.min(b, Math.max(a, cx))
      const d = Math.abs(c - cx)
      if (!best || d < best.d) best = { s, c, d }
    }
    if (best) {
      const base = best.s.top
      const stand = base - 74 * u
      const platform = stand - 5 * u
      const barrel = platform - 108 * u
      const apex = barrel - 50 * u
      tower = { cx: best.c, bw, base, stand, platform, barrel, apex, top: apex - 9 * u, x0: best.c - left, x1: best.c + right }
      taken.push([tower.x0, tower.x1])
    }
  }

  // The bulb poles: two on one roof, the cable not across the tower.
  let poles: [Pole, Pole] | null = null
  if (p.bulbs !== "none" && u > 0.05 && segments.length) {
    const L0 = (0.2 + 0.12 * r()) * W
    for (let L = L0; L >= 120 && !poles; L *= 0.8)
      for (let k = 0; k < 12 && !poles; k++) {
        const seg = segments[Math.floor(r() * segments.length)]!
        const roofSpan = roofs.find(([a, b]) => seg.x0 >= a && seg.x1 <= b)!
        const lo = Math.max(roofSpan[0], 10)
        const hi = Math.min(roofSpan[1], W - 10) - L
        if (hi < lo) continue
        const x1 = lo + r() * (hi - lo)
        const x2 = x1 + L
        const s1 = holding(x1 - 3, x1 + 3)
        const s2 = holding(x2 - 3, x2 + 3)
        if (!s1 || !s2 || !free(x1, x2, 8)) continue
        poles = [
          { x: x1, base: s1.top, top: s1.top - POLE_H * u },
          { x: x2, base: s2.top, top: s2.top - POLE_H * u },
        ]
        taken.push([x1 - 3, x1 + 3], [x2 - 3, x2 + 3])
      }
  }

  // The rest: vents, AC boxes and potted trees, by density, each whole on one segment.
  const props: Prop[] = []
  const length = segments.reduce((t, s) => t + Math.max(0, Math.min(W, s.x1) - Math.max(0, s.x0)), 0)
  const want = Math.round(Math.min(1, Math.max(0, N(p.props))) * (length / PROP_STEP))
  for (let tries = 0; props.length < want && tries < want * 8; tries++) {
    const t = r()
    const kind: Prop["kind"] = t < 0.4 ? "vent" : t < 0.75 ? "ac" : "tree"
    const a = r()
    const b = r()
    const w = (kind === "vent" ? 22 : kind === "ac" ? 50 + 36 * a : 64 + 24 * a) * u
    const h = (kind === "vent" ? 32 + 34 * a : kind === "ac" ? 28 + 16 * b : 96 + 30 * b) * u
    const x0 = -MARGIN + r() * (W + 2 * MARGIN - w)
    const s = holding(x0, x0 + w, 4)
    if (!s || !onCanvas(x0, x0 + w) || !free(x0, x0 + w, 14 * u)) continue
    // A tree's crown would tangle with the bulbs: none under the cable.
    if (kind === "tree" && poles && x0 + w > poles[0].x - 8 && x0 < poles[1].x + 8) continue
    props.push({ kind, x0, x1: x0 + w, base: s.top, top: s.top - h, a, b })
    taken.push([x0, x0 + w])
  }
  return { edge, roof, u, band, segments, props, tower, poles }
}

/** Props at most, for the cost and markup bounds. */
const propCount = (p: Params) => Math.round(N(p.props) * ((1920 + 2 * MARGIN) / PROP_STEP)) + 1
/** Bulbs at most: the longest cable over the bulb step, plus its ends. */
const bulbCount = (p: Params) => (p.bulbs === "none" ? 0 : Math.ceil((0.32 * 1920 * 1.1) / BULB_STEP) + 2)
/** The silhouette's height at most: the roof band under the lowest roofline plus the tallest prop. */
const tallBand = (p: Params) => Math.min(1080, (1 - Math.max(ROOF_MIN, typeof p.top === "number" ? Math.min(1, p.top) : ROOF_MIN)) * 1080 + 40 + TOWER_H)

export const ROOFTOP: Primitive = {
  type: "rooftop",
  chars: 600,
  help: "A foreground of rooftops: the viewer stands on a roof. A near silhouette of parapets along the bottom of the canvas from one edge (or both), with a wooden water tower on a steel stand, vent stacks, AC boxes, potted trees and a string of warm bulbs sagging between two poles. Frames a scene; put it last (before any filter). The parapet runs in one to three seeded steps, and every prop stands whole on one run. No tree stands under the string of bulbs, and the tower is never between the poles. Props are scaled down when the roofline is high, so the water tower (the tallest) and the halo stay under the keep-clear rule's bar band at any top and bar height; the rule does not box it for that reason. Legs, braces, ladder rungs and poles are drawn in whole output pixels.",
  cost: "free",
  params: {
    edge: { kind: "enum", options: ["auto", "left", "right", "both"], default: "auto", help: "which side the roof runs in from: auto = the edge beyond the focus (both for a centered composition); with the default right composition that is the side scoot's default window layouts leave open; both leaves an opening under the focus" },
    top: { kind: "pos", axis: "y", default: 0.8, help: "the roofline's height; kept in the lower 45% of the canvas, so the default 0.8 leaves the bottom fifth to the roof" },
    reach: num(0.15, 1, 0.5, "how much of the width the roof covers (both: the two roofs together; 1 runs edge to edge)"),
    props: num(0, 1, 0.5, "how many vents, AC boxes and potted trees stand on the roof (0 = a bare parapet)"),
    watertower: { kind: "bool", default: true, help: "a wooden water tower on a steel stand, with a conical cap and a ladder" },
    towerX: { kind: "pos", axis: "x", default: 0.95, help: "where the water tower stands; off the roof, it is mirrored across the canvas (so the default 0.95 stands it near the outer edge of a roof from either side), then moved whole onto the nearest roof" },
    color: { kind: "color", default: "ground", help: "the silhouette: parapets, props, the tower, the poles and the bulbs' cable" },
    rim: { kind: "color", default: "none", optional: true, help: "a thin lit edge along the parapet tops, or none" },
    bulbs: { kind: "color", default: "glow", optional: true, help: "the string of small bulbs hanging as a catenary between the tops of two poles on the roof, or none (no poles either)" },
    glow: num(0, 1, 0.5, "opacity of the one soft halo along the string of bulbs (0 = none), its filter region the string's box"),
  },
  // A handful of paths; marks counted at a tenth of an element each, as the bridge does.
  elements: (p) => 12 + 0.1 * (6 * propCount(p) + bulbCount(p) + 60),
  raster: (p) => {
    const tall = tallBand(p)
    // The silhouette over its band, the thin marks (tower legs, braces, ladder, poles), the bulbs, and the halo's blur over the cable's box.
    const fill = COST.fill * (box(1920 + 2 * MARGIN, tall) + 0.2)
    const edges = COST.edge * (40 * TOWER_H + 4 * POLE_H + 8 * propCount(p) * 60 + crossings(bulbCount(p), 4))
    const halo = p.bulbs !== "none" && N(p.glow) > 0 ? COST.blur * blurBox(0.32 * 1920, 0.12 * 0.32 * 1920 + HALO_W, HALO_STD) + COST.fill * box(0.32 * 1920, HALO_W) : 0
    return fill + edges + halo
  },
  extent: (p) => [1920 + 2 * MARGIN, tallBand(p)],
  example: { type: "rooftop", edge: "auto", top: 0.8, reach: 0.5, props: 0.5, watertower: true, towerX: 0.95, color: "ground", rim: "none", bulbs: "glow", glow: 0.5 },
  render: (p, e) => renderRooftop(p, e),
}

function renderRooftop(p: Params, e: Env): string {
  const c = e.c
  const H = c.H
  const m = outputMap(c, e.frame)
  const s = m.s
  const plan = rooftopPlan(p, c, e.y, e.x, e.seed)
  const { u } = plan
  const color = e.color(p.color)
  const bottom = H + 4
  const body = new Pen(m) // parapets, props, the tower's barrel, cap and platform
  const thin = new Pen(m) // legs, braces, ladder, poles
  const line = Math.max(1, Math.round(1.2 * s)) // a thin mark's width, output px

  // Parapets: one rect per run, down past the bottom, and a coping lip at each roof's inner end.
  for (const g of plan.segments) body.rect(g.x0, g.top, g.x1, bottom)
  const lip = Math.max(2, 5 * Math.max(u, 0.5))
  for (const g of plan.segments) {
    // A run's end that no other run continues is a roof's open end: the coping overhangs it.
    if (g.x1 < c.W + MARGIN - 1 && !plan.segments.some((o) => o !== g && Math.abs(o.x0 - g.x1) < 0.5)) body.rect(g.x1 - 6, g.top, g.x1 + 4, g.top + lip)
    if (g.x0 > -MARGIN + 1 && !plan.segments.some((o) => o !== g && Math.abs(o.x1 - g.x0) < 0.5)) body.rect(g.x0 - 4, g.top, g.x0 + 6, g.top + lip)
  }

  // Props.
  for (const q of plan.props) {
    const w = q.x1 - q.x0
    const h = q.base - q.top
    const mid = (q.x0 + q.x1) / 2
    if (q.kind === "vent") {
      // A stack and its wider cap.
      body.rect(mid - w * 0.28, q.top + h * 0.12, mid + w * 0.28, q.base, 2)
      body.rect(q.x0, q.top, q.x1, q.top + Math.max(h * 0.14, 3 * u), 2)
    } else if (q.kind === "ac") {
      // A box on two short feet and a fan housing on top.
      const feet = Math.max(3 * u, 1 / s)
      body.rect(q.x0, q.top + h * 0.18, q.x1, q.base - feet)
      body.rect(q.x0 + w * 0.08, q.base - feet, q.x0 + w * 0.18, q.base, 2)
      body.rect(q.x1 - w * 0.18, q.base - feet, q.x1 - w * 0.08, q.base, 2)
      body.rect(q.x0 + w * (0.2 + 0.2 * q.a), q.top, q.x0 + w * (0.55 + 0.2 * q.a), q.top + h * 0.18 + 1)
    } else {
      // A tapered pot, a short trunk, and a crown of three overlapping round clumps.
      const pot = h * 0.24
      const pw = w * 0.42
      body.poly([
        [mid - pw / 2, q.base - pot],
        [mid + pw / 2, q.base - pot],
        [mid + pw * 0.36, q.base],
        [mid - pw * 0.36, q.base],
      ])
      const crownR = w * 0.3
      const crownY = q.top + crownR
      body.rect(mid - w * 0.04, crownY, mid + w * 0.04, q.base - pot + 1, 2)
      const X = (v: number) => f(body.x(v))
      const Y = (v: number) => f(body.y(v))
      const R = (v: number) => f(v * s)
      const clump = (cx: number, cy: number, rr: number) => {
        body.d += `M${X(cx - rr)} ${Y(cy)}a${R(rr)} ${R(rr)} 0 1 0 ${R(2 * rr)} 0a${R(rr)} ${R(rr)} 0 1 0 ${R(-2 * rr)} 0z`
      }
      clump(mid, crownY, crownR)
      clump(mid - w * 0.24, crownY + crownR * (0.5 + 0.3 * q.b), crownR * 0.8)
      clump(mid + w * 0.24, crownY + crownR * (0.6 + 0.3 * q.a), crownR * 0.78)
    }
  }

  // The water tower.
  const t = plan.tower
  if (t) {
    const { cx, bw } = t
    const leg = Math.max(4 * u, 2 / s)
    const sh = t.base - t.stand
    // Two splayed outer legs and two inner ones, from the roof up to the platform.
    for (const sgn of [-1, 1]) {
      const xo = cx + sgn * bw * 0.44
      const xi = cx + sgn * bw * 0.36
      body.poly(
        sgn < 0
          ? [
              [xi, t.stand],
              [xi + leg, t.stand],
              [xo + leg, t.base],
              [xo, t.base],
            ]
          : [
              [xi - leg, t.stand],
              [xi, t.stand],
              [xo, t.base],
              [xo - leg, t.base],
            ],
      )
      thin.rect(cx + sgn * bw * 0.14, t.stand, cx + sgn * bw * 0.14, t.base, Math.max(2, line))
    }
    // Two ties and one X brace between the outer legs.
    for (const k of [0.3, 0.68]) {
      const yy = t.stand + sh * k
      const half = bw * (0.36 + 0.08 * k)
      thin.rect(cx - half, yy, cx + half, yy + Math.max(2.5 * u, 1 / s))
    }
    const y0 = t.stand + sh * 0.3
    const y1 = t.stand + sh * 0.68
    const h0 = bw * (0.36 + 0.08 * 0.3)
    const h1 = bw * (0.36 + 0.08 * 0.68)
    const bt = Math.max(1.6 * u, 1 / s)
    thin.poly([
      [cx - h0, y0],
      [cx - h0 + bt, y0],
      [cx + h1, y1],
      [cx + h1 - bt, y1],
    ])
    thin.poly([
      [cx + h0 - bt, y0],
      [cx + h0, y0],
      [cx - h1 + bt, y1],
      [cx - h1, y1],
    ])
    // The platform, the barrel (a slight taper), the cap with its eave and a finial.
    body.rect(cx - bw * 0.62, t.platform, cx + bw * 0.62, t.stand)
    body.poly([
      [cx - bw * 0.47, t.barrel],
      [cx + bw * 0.47, t.barrel],
      [cx + bw * 0.5, t.platform],
      [cx - bw * 0.5, t.platform],
    ])
    body.poly([
      [cx, t.apex],
      [cx + bw * 0.56, t.barrel + 2 * u],
      [cx + bw * 0.56, t.barrel + 0.5],
      [cx - bw * 0.56, t.barrel + 0.5],
      [cx - bw * 0.56, t.barrel + 2 * u],
    ])
    body.rect(cx - 1.5 * u, t.top, cx + 1.5 * u, t.apex + 1, 2)
    // The ladder up the right side, roof to eave: two rails and rungs where they are 4 output px apart or more.
    const r0 = cx + bw * 0.56
    const r1 = cx + bw * 0.74
    thin.rect(r0, t.barrel, r0, t.base, line)
    thin.rect(r1, t.barrel, r1, t.base, line)
    const rung = 9 * u
    if (rung * s >= 4) for (let yy = t.base - rung; yy > t.barrel + rung / 2; yy -= rung) thin.rect(r0, yy, r1, yy + 1 / s)
  }

  // The bulb poles, their cable, the bulbs and their halo.
  let lights = ""
  const pl = plan.poles
  if (pl && p.bulbs !== "none") {
    for (const q of pl) thin.rect(q.x, q.top, q.x, q.base, Math.max(2, Math.round(3 * u * s)))
    const L = pl[1].x - pl[0].x
    const cable = catenary([pl[0].x, pl[0].top], [pl[1].x, pl[1].top], L * 0.12, Math.min(96, Math.max(8, Math.ceil(L / 12))))
    const mapped = body.map(cable)
    lights += `<path d="${catenaryPath(mapped)}" fill="none" stroke="${color}" stroke-width="${f(Math.max(1, 1.3 * s))}"/>`
    const bulb = e.color(p.bulbs)
    const glow = N(p.glow)
    if (glow > 0) {
      let minY = Infinity
      let maxY = -Infinity
      for (const [, cy] of cable) {
        minY = Math.min(minY, cy)
        maxY = Math.max(maxY, cy)
      }
      // The filter region is the cable's box plus the blur's reach, never above the band.
      const y0 = Math.max(plan.band, minY - HALO_REACH)
      const y1 = maxY + HALO_REACH
      const id = c.uid("rh")
      c.defs.push(
        `<filter id="${id}" filterUnits="userSpaceOnUse" x="${f(body.x(pl[0].x - HALO_REACH))}" y="${f(body.y(y0))}" width="${f((L + 2 * HALO_REACH) * s)}" height="${f((y1 - y0) * s)}"><feGaussianBlur stdDeviation="${f(HALO_STD * s)}"/></filter>`,
      )
      lights += `<path d="${catenaryPath(mapped)}" fill="none" stroke="${bulb}" stroke-width="${f(HALO_W * s)}" stroke-linecap="round" opacity="${glow}" filter="url(#${id})"/>`
    }
    // Bulbs just under the cable, every BULB_STEP, phased to sit symmetric between the poles.
    const n = Math.max(1, Math.round(L / BULB_STEP))
    const R = Math.max(1, Math.round(2.8 * Math.max(u, 0.5) * s))
    let dots = ""
    for (let i = 1; i < n; i++) {
      const bx = pl[0].x + (L * i) / n
      const cx = Math.round(body.x(bx))
      const cy = Math.round(body.y(catenaryAt(cable, bx)) + R)
      dots += `M${cx - R} ${cy}a${R} ${R} 0 1 0 ${2 * R} 0a${R} ${R} 0 1 0 ${-2 * R} 0`
    }
    // The ID map draws no bulbs (they are light), but keeps the poles and the cable they hang from: `bulbs: "none"` would drop those too.
    if (dots && !e.id) lights += `<path d="${dots}" fill="${bulb}"/>`
  }

  let out = `<path d="${body.d}" fill="${color}"/>`
  if (thin.d) out += `<path d="${thin.d}" fill="${color}"/>`
  if (p.rim !== "none" && p.rim !== undefined) {
    const rim = new Pen(m)
    for (const g of plan.segments) rim.rect(g.x0, g.top, g.x1, g.top + Math.max(1, Math.round(1.5 * s)) / s)
    out += `<path d="${rim.d}" fill="${e.color(p.rim)}" opacity="0.85"/>`
  }
  out += lights
  return outputGroup(m, out)
}

/** The highest point the plan draws, design px: what the bar band check compares (the halo's region included). */
export function rooftopTop(plan: Plan): number {
  let top = plan.segments.reduce((m, s) => Math.min(m, s.top), Infinity)
  if (plan.tower) top = Math.min(top, plan.tower.top)
  if (plan.poles) top = Math.min(top, Math.max(plan.band, Math.min(plan.poles[0].top, plan.poles[1].top) - HALO_REACH))
  for (const q of plan.props) top = Math.min(top, q.top)
  return top
}

