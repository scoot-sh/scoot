// `bridge`: a long bridge crossing the canvas, seen side-on. A focal subject.
//
// Three kinds share one deck that runs from edge to edge, so the bridge
// always reads as crossing a bay:
// - suspension: two towers `span` apart (the main one at `x`, the second
//   toward the wider side of the canvas), a main cable hanging between their
//   tops (catenary.ts) and side cables down to anchorages on the deck, a comb
//   of hangers, and a deck that rises gently over the main span (camber);
// - arch: one elliptical arch rib between springings `span` apart, its crown
//   `towerHeight` above the deck (0: a deck arch wholly under the road), with
//   hangers where the rib is above the deck and spandrel posts where it is
//   below;
// - viaduct: a flat deck on a wall of equal round arches `span` wide, one of
//   them centered on `x`.
// Approach spans stand on plain piers. Piers, tower feet and the viaduct wall
// run down to the canvas's bottom: a later `water` layer covers what is
// under its waterline and mirrors the rest, so towers, cables and the lamp
// line reflect.
//
// Deck lamps: one path of small dots along the deck's top (it follows the
// camber), plus beacons on the tower tops (the arch's crown), and at most one
// soft halo for the whole lamp line: one blurred stroke whose filter region
// is the deck band only, so it costs a strip, not the canvas.
//
// Every vertical mark (towers, piers, hangers, posts) is drawn in whole
// output px (the layer draws in output px inside one scale group): a fine
// hanger comb at a 4K bake is a row of crisp 2 px lines, not a gray shimmer.
// Nothing reaches the bar band: tower tops and arch crowns are clamped
// under it, by the keep-clear rule's default margin (keepclear.ts) or
// BAR_CLEAR, whichever is more, plus the beacons' reach; so a bridge never
// trips the rule at its defaults (bridgeBox gives the rule its box).

import type { Env, ParamDef, Params, Primitive, When } from "../catalog.ts"
import { COST, blurBox, box, crossings } from "../cost.ts"
import { f, rng, type Composition, type Ctx, type Pt } from "../svg.ts"
import { catenary, catenaryAt, catenaryPath } from "./catenary.ts"

const num = (min: number, max: number, d: number, help: string): ParamDef => ({ kind: "number", min, max, default: d, help })
const int = (min: number, max: number, d: number, help: string): ParamDef => ({ kind: "int", min, max, default: d, help })
const N = (v: unknown) => v as number

/** Least design px kept clear under the bar band: no tower top, crown or halo reaches higher. */
export const BAR_CLEAR = 24
/** keepclear.ts's default margin under the bar, a share of the height (KEEP_CLEAR.margin.default; a test keeps them equal). */
export const KEEP_MARGIN = 0.03
/** Design px a beacon dot reaches above its tower top or crown (2 px up, a radius of up to 2 output px at 1080p, rounding). */
export const BEACON_REACH = 5
/** Design px the deck and its lamps run past each side of the canvas. */
const MARGIN = 40
/** Lowest a suspension tower stands above the deck, design px. */
const MIN_TOWER = 24
/** Share of the deck's lamps left dark (seeded), so the line is not a ruler. */
const LAMPS_OUT = 0.06
/** The lamp halo: stroke width and blur std deviation, design px. */
const HALO_W = 9
const HALO_STD = 6
/** Most the deck rises over the main span, design px. */
const MAX_CAMBER = 16
/** A side span's length as a share of the main span (suspension). */
const SIDE = 0.45

/** Deck thickness for a span, design px. */
const deckThickness = (span: number) => Math.min(20, Math.max(8, 4 + span * 0.011))
/** Deck rise over the main span, design px (a viaduct's deck is flat). */
const camberOf = (kind: unknown, span: number) => (kind === "viaduct" ? 0 : Math.min(MAX_CAMBER, span * 0.015))
/** Lamps across the canvas and its margins, plus the beacons; 0 with no lamps. */
const lampCount = (p: Params) => (p.lamps === "none" ? 0 : Math.ceil((1920 + 2 * MARGIN) / N(p.lampStep)) + 3)
/** Hangers drawn at most (a suspension bridge's side spans keep the main span's spacing). */
const hangerCount = (p: Params) => (p.kind === "viaduct" ? 0 : p.kind === "suspension" ? Math.ceil(N(p.hangers) * (1 + 2 * SIDE)) + 2 : N(p.hangers))
/** Piers and viaduct arches across the canvas, at most. */
const pierCount = (p: Params) => Math.ceil((1920 + 4 * MARGIN) / Math.max(40, p.kind === "viaduct" ? N(p.span) : approachStep(N(p.span)))) + 4
/** Spacing of the approach spans' piers, design px. */
const approachStep = (span: number) => Math.min(260, Math.max(70, span * 0.22))
/** The halo's band: the deck's camber, the stroke and the blur's reach, design px. */
const haloBand = (span: number, kind: unknown) => camberOf(kind, span) + HALO_W + 6 * HALO_STD

/** The deck's top height, for where the bridge's subject sits and how high its towers may reach. */
interface Frame {
  /** Deck top at its lowest (the ends), design px. */
  deck: number
  /** Highest a tower top or crown may reach, design px. */
  top: number
}
function frameOf(p: Params, comp: Composition, y: (v: unknown) => number): Frame {
  const top = comp.barBottom + Math.max(BAR_CLEAR, KEEP_MARGIN * comp.H) + BEACON_REACH
  const raw = y(p.deck)
  // Below the bar band, at most a little past the canvas's bottom.
  const deck = Math.min(comp.H + 60, Math.max(top + 12, Number.isFinite(raw) ? raw : comp.horizon))
  return { deck, top }
}
/** The highest a bridge's tower or crown reaches for these params, design px. */
function crownY(p: Params, fr: Frame): number {
  const h = p.kind === "suspension" ? Math.max(MIN_TOWER, N(p.towerHeight)) : p.kind === "arch" ? N(p.towerHeight) : 0
  return Math.max(fr.top, fr.deck - h)
}
/** A tower's width for its height, design px. */
const towerWidth = (h: number) => Math.min(44, Math.max(6, h * 0.055))

/**
 * Where the bridge's subject sits (render.ts, keepclear.ts): the main
 * tower's (crown's) middle, and half its body's width. `y` resolves a y
 * position at `comp`.
 */
export function bridgeSubject(p: Params, comp: Composition, y: (v: unknown) => number): { y: number; half: number } {
  const fr = frameOf(p, comp, y)
  const crown = crownY(p, fr)
  // A viaduct's arches: their crowns, halfway down to the bottom at most.
  if (p.kind === "viaduct") return { y: fr.deck + Math.min(N(p.span) * 0.25, Math.max(0, comp.H - fr.deck) / 2), half: N(p.span) / 2 }
  if (p.kind === "arch") return { y: (crown + fr.deck) / 2, half: N(p.span) / 4 }
  return { y: (crown + fr.deck) / 2, half: towerWidth(fr.deck - crown) * 1.5 }
}

/**
 * The box keepclear.ts checks, design px: the deck runs edge to edge (and
 * its piers to the bottom); the top is the highest beacon. A tower that is
 * off the canvas still counts, which only makes the bar check stricter.
 */
export function bridgeBox(p: Params, comp: Composition, y: (v: unknown) => number): { x0: number; x1: number; y0: number; y1: number } {
  const fr = frameOf(p, comp, y)
  const crown = crownY(p, fr)
  return { x0: -MARGIN, x1: comp.W + MARGIN, y0: (p.kind === "viaduct" ? fr.deck : crown) - BEACON_REACH, y1: comp.H }
}

// --- output-px drawing ------------------------------------------------------------

/**
 * Design space to output px, as the SVG document maps them (viewBox with
 * preserveAspectRatio xMidYMid slice: one scale, centered, the overflow
 * cropped). The layer draws in output px inside one group that undoes this,
 * so a whole-px coordinate lands on a pixel edge at any bake size.
 */
export interface OutputMap {
  s: number
  ox: number
  oy: number
}
export function outputMap(c: Ctx, frame: { w: number; h: number }): OutputMap {
  const raw = Math.max(frame.w / c.W, frame.h / c.H)
  const s = Number.isFinite(raw) && raw > 0 ? raw : 1
  const ox = (frame.w - c.W * s) / 2
  const oy = (frame.h - c.H * s) / 2
  return { s, ox: Number.isFinite(ox) ? ox : 0, oy: Number.isFinite(oy) ? oy : 0 }
}
/** The group that draws output-px markup in design space: scale(1/s) after moving the crop offset back. */
export function outputGroup(m: OutputMap, body: string): string {
  const shift = m.ox || m.oy ? ` translate(${f6(-m.ox)} ${f6(-m.oy)})` : ""
  return body ? `<g transform="scale(${f6(1 / m.s)})${shift}">${body}</g>` : ""
}
/** Six decimals for the group's numbers (one decimal would misplace a mark at the far edge of a 4K bake by px). */
const f6 = (n: number) => Number(n.toFixed(6))

/** Collects subpaths in output px: whole-px rects and polygons, and one-decimal curves. */
export class Pen {
  d = ""
  readonly m: OutputMap
  // A plain field, not a parameter property: the Node bake strips types and cannot run those.
  constructor(m: OutputMap) {
    this.m = m
  }
  /** Output px for a design x / y, unrounded. */
  x(v: number): number {
    return v * this.m.s + this.m.ox
  }
  y(v: number): number {
    return v * this.m.s + this.m.oy
  }
  /** A rect over design x0..x1, y0..y1 in whole output px, at least `min` px wide and 1 tall; clockwise. */
  rect(x0: number, y0: number, x1: number, y1: number, min = 1): void {
    let X0 = Math.round(this.x(x0))
    let X1 = Math.round(this.x(x1))
    if (X1 - X0 < min) {
      // Keep it centered on where it was meant to be.
      X0 = Math.round(this.x((x0 + x1) / 2) - min / 2)
      X1 = X0 + min
    }
    const Y0 = Math.round(this.y(y0))
    const Y1 = Math.max(Y0 + 1, Math.round(this.y(y1)))
    this.d += `M${X0} ${Y0}h${X1 - X0}v${Y1 - Y0}h${X0 - X1}z`
  }
  /** A closed polygon of design points, in whole output px. */
  poly(points: readonly Pt[]): void {
    let d = ""
    for (let i = 0; i < points.length; i++) d += `${i === 0 ? "M" : "L"}${Math.round(this.x(points[i]![0]))} ${Math.round(this.y(points[i]![1]))}`
    this.d += `${d}z`
  }
  /** Design points mapped to output px (for curves, written at one decimal). */
  map(points: readonly Pt[]): Pt[] {
    return points.map(([px, py]) => [this.x(px), this.y(py)] as Pt)
  }
}

// --- the primitive ----------------------------------------------------------------

/** The kinds with towers or a crown, and hangers: a viaduct has neither. */
const SPANNED: When = { param: "kind", is: ["suspension", "arch"] }

export const BRIDGE: Primitive = {
  type: "bridge",
  chars: 600,
  help: "A long bridge crossing the canvas side-on: a suspension bridge (two towers, cables hanging as catenaries, a comb of hangers), an arch, or a viaduct of round arches; its deck runs edge to edge with a dotted line of deck lamps and one soft halo. Piers, tower feet and the viaduct's wall run to the bottom, so put water after the bridge: it covers what is under its waterline and mirrors the towers, cables and lamps. A focal subject: its main tower (or crown, or the arch at x for a viaduct) is what the one-window warning checks and a { mirror: subject } counterweight reflects. Towers, crowns, beacons and the halo stay out of the keep-clear rule's bar band (the bar plus the default 0.03 margin, at least 24 px) whatever towerHeight says, and a deck inside it is lowered out of it, so a bridge passes the bar rule at its defaults; the rule boxes it as its whole width from the highest beacon down, so a larger keepClear.margin refuses a bridge that reaches into it. Hangers, posts, towers and piers are drawn in whole output pixels (1 px wide up to 1440p, 2 px at 4K), so a comb of hangers stays crisp lines at 4K.",
  cost: "cheap",
  subject: true,
  params: {
    kind: { kind: "enum", options: ["suspension", "arch", "viaduct"], default: "suspension", help: "suspension: towers and hanging cables; arch: one elliptical arch with hangers above the deck and spandrel posts below; viaduct: a flat deck on a wall of round arches" },
    x: { kind: "pos", axis: "x", default: "focus", help: "suspension: the main tower (the second stands `span` away, toward the wider side of the canvas); arch: the crown; viaduct: the middle of one arch" },
    deck: { kind: "pos", axis: "y", default: { at: "horizon", d: -0.035 }, help: "the road deck's height (its ends; the deck rises a little over a suspension or arch span). The default stands it just above the horizon, on a water line there; never inside the bar band" },
    span: num(40, 4000, 760, "suspension: between the two towers; arch: between its springings; viaduct: each arch's width, px. Wider than the canvas runs the far tower off it"),
    // Refused on a kind that does not draw them, where they would silently do nothing.
    towerHeight: { ...num(0, 900, 300, "suspension: the towers above the deck (at least 24); arch: the crown above the deck (0 = a deck arch under the road). Clamped so no tower top or crown rises above the bar band's bottom plus max(24, 0.03 of the height) plus 5 px"), only: SPANNED },
    sag: { ...num(0, 1, 0.85, "how far the main cable dips toward the deck at mid-span: 0 straight between the tower tops, 1 down to the deck"), only: { param: "kind", is: ["suspension"] } },
    hangers: { ...int(0, 200, 48, "vertical hangers over a suspension bridge's main span (its side spans keep the same spacing), or over the arch: hangers above the deck, spandrel posts below"), only: SPANNED },
    color: { kind: "color", default: "near", help: "silhouette: towers, deck, piers, cables and hangers" },
    lamps: { kind: "color", default: "glow", optional: true, help: "a dotted lamp line along the deck (lampStep px apart, a seeded few dark) and beacons on the tower tops, or none" },
    lampStep: num(6, 200, 26, "spacing of the deck lamps, px"),
    glow: num(0, 1, 0.45, "opacity of the one soft halo over the lamp line (0 = none): a single blurred stroke whose filter region is the deck's band, so it costs a strip, not the canvas"),
  },
  // A handful of paths; their marks counted at a tenth of an element each
  // (chars per element is measured for that) so the markup bound holds.
  elements: (p) => 24 + 0.1 * (hangerCount(p) + lampCount(p) + pierCount(p)),
  raster: (p) => {
    const span = N(p.span)
    // A viaduct has no towerHeight (only: SPANNED): its wall reaches the bottom.
    const tall = p.kind === "viaduct" ? 1080 : Math.min(1080, N(p.towerHeight) + MAX_CAMBER + 40)
    // The silhouette (deck band, towers, piers and the viaduct's wall down
    // to the bottom: costed as the whole width over the full height), the
    // hangers and the cables, the lamps, and the halo's blur over its band.
    const fill = COST.fill * (1 + box(1920, tall) + 2 * box(1920, 40))
    const edges = COST.edge * (2 * hangerCount(p) * tall + 2 * pierCount(p) * 1080 + crossings(lampCount(p), 3))
    const halo = p.lamps !== "none" && N(p.glow) > 0 ? COST.blur * blurBox(1920 + 2 * MARGIN, haloBand(span, p.kind), 0) + COST.fill * box(1920, HALO_W) : 0
    return fill + edges + halo
  },
  extent: () => [1920 + 2 * MARGIN, 1080],
  example: { type: "bridge", kind: "suspension", x: "focus", deck: { at: "horizon", d: -0.035 }, span: 760, towerHeight: 300, sag: 0.85, hangers: 48, color: "near", lamps: "glow", lampStep: 26, glow: 0.45 },
  render: (p, e) => renderBridge(p, e),
}

/** A suspension or arch deck rise over [a, b]: 0 at the ends, `camber` mid-span, with a flat tangent at both ends. */
function deckTopFn(deck: number, camber: number, a: number, b: number): (x: number) => number {
  if (!(camber > 0) || !(b > a)) return () => deck
  return (x) => {
    if (x <= a || x >= b) return deck
    const s = Math.sin((Math.PI * (x - a)) / (b - a))
    return deck - camber * s * s
  }
}

function renderBridge(p: Params, e: Env): string {
  const c = e.c
  const W = c.W
  const H = c.H
  const m = outputMap(c, e.frame)
  const s = m.s
  const fr = frameOf(p, c, e.y)
  const deck = fr.deck
  const crown = crownY(p, fr)
  const x = e.x(p.x)
  const span = N(p.span)
  const t = deckThickness(span)
  const bottom = H + 4
  const color = e.color(p.color)
  const kind = p.kind === "arch" || p.kind === "viaduct" ? p.kind : "suspension"

  const body = new Pen(m) // nonzero: towers, deck, piers, ribs (all clockwise)
  const comb = new Pen(m) // hangers and posts
  let wall = "" // the viaduct's wall, evenodd
  let cables = ""
  const beacons: Pt[] = []

  // The main structure's extent along the deck, for the camber and the approach piers.
  let main: [number, number]
  let top: (x: number) => number
  // Approach piers stay clear of these spans.
  const clear: [number, number][] = []

  if (kind === "suspension") {
    // The second tower stands toward the wider side of the canvas.
    const dir = x > W / 2 ? -1 : 1
    const t1 = x
    const t2 = x + dir * span
    const a = Math.min(t1, t2)
    const b = Math.max(t1, t2)
    main = [a, b]
    const camber = Math.min(camberOf(kind, span), Math.max(0, deck - crown - 2 * t))
    top = deckTopFn(deck, camber, a, b)
    const h = deck - crown
    const tw = towerWidth(h)
    const side = span * SIDE
    const anchors: [number, number] = [a - side, b + side]
    clear.push([anchors[0] - 20, anchors[1] + 20])
    // Towers: two legs joined by a cap and struts (drawn as if seen from a
    // little off the bridge's axis, so the portals read), and a wider foot
    // down to the bottom.
    for (const tx of [a, b]) {
      if (tx < -tw * 2 || tx > W + tw * 2) continue
      const leg = Math.max(2 / s, tw * 0.34)
      body.poly([
        [tx - tw / 2, crown],
        [tx - tw / 2 + leg * 0.9, crown],
        [tx - tw / 2 + leg, deck],
        [tx - tw / 2 - tw * 0.04, deck],
      ])
      body.poly([
        [tx + tw / 2 - leg * 0.9, crown],
        [tx + tw / 2, crown],
        [tx + tw / 2 + tw * 0.04, deck],
        [tx + tw / 2 - leg, deck],
      ])
      // Cap and struts: the cap at the top, then struts spaced down to the deck.
      body.rect(tx - tw / 2, crown, tx + tw / 2, crown + Math.max(2 / s, tw * 0.3))
      const struts = Math.max(1, Math.min(4, Math.floor(h / 70)))
      for (let i = 1; i <= struts; i++) {
        const y = crown + (h * i) / (struts + 1)
        body.rect(tx - tw / 2, y, tx + tw / 2, y + Math.max(2 / s, tw * 0.18))
      }
      // The foot: a caisson under the deck, down to the bottom.
      body.rect(tx - tw * 0.62, deck, tx + tw * 0.62, bottom, 2)
      beacons.push([tx, crown - 2])
    }
    // Cables: the main span sags `sag` of the way to the deck; side spans
    // keep the same horizontal tension, so their sag scales with the square
    // of their length.
    const tops: Pt = [a, crown]
    const tops2: Pt = [b, crown]
    const mid = top((a + b) / 2)
    const sag = Math.max(0, N(p.sag)) * Math.max(0, mid - crown - 3)
    const seg = (len: number) => Math.min(160, Math.max(8, Math.ceil(len / 20)))
    const mainCable = catenary(tops, tops2, sag, seg(span))
    const sideSag = sag * SIDE * SIDE
    const left = catenary([anchors[0], top(anchors[0]) - 2], tops, sideSag, seg(side))
    const right = catenary(tops2, [anchors[1], top(anchors[1]) - 2], sideSag, seg(side))
    cables = catenaryPath(body.map(left)) + catenaryPath(body.map(mainCable)) + catenaryPath(body.map(right))
    // Anchorages: low blocks where the side cables meet the deck.
    for (const ax of anchors) if (ax > -60 && ax < W + 60) body.rect(ax - 14, top(ax) - 10, ax + 14, top(ax) + t)
    // Hangers: evenly spaced over the main span, the same spacing on the sides.
    const n = N(p.hangers)
    if (n > 0) {
      const step = span / (n + 1)
      const w = Math.max(1, Math.round(1.1 * s))
      const hang = (cable: Pt[], from: number, to: number) => {
        for (let hx = from; hx < to - step * 0.5; hx += step) {
          if (hx < -4 || hx > W + 4) continue
          const y0 = catenaryAt(cable, hx)
          const y1 = top(hx)
          if (y1 - y0 > 1 / s) comb.rect(hx, y0, hx, y1, w)
        }
      }
      hang(mainCable, a + step, b)
      // Outward from each tower, so the spacing continues across it.
      for (let hx = a - step, k = 0; hx > anchors[0] + step * 0.5 && k < n; hx -= step, k++) {
        if (hx < -4 || hx > W + 4) continue
        const y0 = catenaryAt(left, hx)
        const y1 = top(hx)
        if (y1 - y0 > 1 / s) comb.rect(hx, y0, hx, y1, w)
      }
      for (let hx = b + step, k = 0; hx < anchors[1] - step * 0.5 && k < n; hx += step, k++) {
        if (hx < -4 || hx > W + 4) continue
        const y0 = catenaryAt(right, hx)
        const y1 = top(hx)
        if (y1 - y0 > 1 / s) comb.rect(hx, y0, hx, y1, w)
      }
    }
  } else if (kind === "arch") {
    const a = x - span / 2
    const b = x + span / 2
    main = [a, b]
    const springDepth = Math.min(360, Math.max(24, span * 0.16))
    const spring = deck + springDepth
    const rise = spring - crown
    const rx = span / 2
    const rib = Math.min(24, Math.max(4, span * 0.014), rise * 0.5, rx * 0.5)
    // A deck arch (crown at the road) keeps a flat deck.
    const camber = deck - crown > 2 * t ? camberOf(kind, span) : 0
    top = deckTopFn(deck, camber, a, b)
    clear.push([a - rib * 2, b + rib * 2])
    // The rib: the outer half-ellipse over the top, back along the inner one (clockwise).
    const X = (v: number) => f(body.x(v))
    const Y = (v: number) => f(body.y(v))
    const L = (v: number) => f(v * s)
    const ix = rx - rib
    const iy = rise - rib
    body.d += `M${X(a)} ${Y(spring)}A${L(rx)} ${L(rise)} 0 0 1 ${X(b)} ${Y(spring)}L${X(b - rib)} ${Y(spring)}A${L(ix)} ${L(iy)} 0 0 0 ${X(a + rib)} ${Y(spring)}z`
    // Abutments at the springings, down to the bottom.
    body.rect(a - rib * 1.5, spring - rib, a + rib * 1.2, bottom, 2)
    body.rect(b - rib * 1.2, spring - rib, b + rib * 1.5, bottom, 2)
    beacons.push([x, crown - 2])
    // Hangers above the deck, spandrel posts below it.
    const n = N(p.hangers)
    if (n > 0) {
      const step = span / (n + 1)
      const hw = Math.max(1, Math.round(1.1 * s))
      const pw = Math.max(2, Math.round(Math.max(2, rib * 0.45) * s))
      for (let i = 1; i <= n; i++) {
        const hx = a + i * step
        if (hx < -4 || hx > W + 4) continue
        const dx = hx - x
        const yTop = top(hx)
        if (Math.abs(dx) < ix) {
          const intrados = spring - iy * Math.sqrt(1 - (dx / ix) ** 2)
          if (intrados < yTop - 1 / s) {
            comb.rect(hx, intrados, hx, yTop, hw)
            continue
          }
        }
        const extrados = spring - rise * Math.sqrt(Math.max(0, 1 - (dx / rx) ** 2))
        if (extrados > yTop + t + 1 / s) comb.rect(hx, yTop + t, hx, extrados, pw)
      }
    }
  } else {
    // Viaduct: arches `span` wide, one centered on x, across the canvas.
    main = [x, x]
    top = () => deck
    const pier = Math.min(60, Math.max(6, span * 0.16))
    const r = (span - pier) / 2
    const crownGap = Math.min(30, Math.max(4, span * 0.08))
    const yc = deck + t + crownGap + r // the openings' springline
    const X = (v: number) => f(body.x(v))
    const Y = (v: number) => f(body.y(v))
    const L = (v: number) => f(v * s)
    const x0 = -MARGIN * 2
    const x1 = W + MARGIN * 2
    let openings = ""
    const k0 = Math.floor((x0 - x) / span)
    const k1 = Math.ceil((x1 - x) / span)
    // The wall reaches past the outermost openings, so evenodd only ever cuts holes.
    const wl = Math.min(x0, x + k0 * span - span / 2)
    const wr = Math.max(x1, x + k1 * span + span / 2)
    for (let k = k0; k <= k1; k++) {
      const cx = x + k * span
      // A semicircle over a rect down to the bottom (counter-clockwise inside the clockwise wall; evenodd cuts it either way).
      openings += `M${X(cx - r)} ${Y(bottom)}V${Y(yc)}A${L(r)} ${L(r)} 0 0 1 ${X(cx + r)} ${Y(yc)}V${Y(bottom)}z`
    }
    wall = `M${X(wl)} ${Y(deck)}H${X(wr)}V${Y(bottom)}H${X(wl)}z${openings}`
  }

  // The deck: its top following the camber, `t` thick, edge to edge.
  const deckPts: Pt[] = []
  const lo = -MARGIN
  const hi = W + MARGIN
  const steps = Math.max(8, Math.ceil((hi - lo) / 16))
  for (let i = 0; i <= steps; i++) {
    const dx = lo + ((hi - lo) * i) / steps
    deckPts.push([dx, top(dx)])
  }
  for (let i = steps; i >= 0; i--) deckPts.push([deckPts[i]![0], deckPts[i]![1] + t])
  body.poly(deckPts)

  // Approach piers, outside the main structure, spaced from x so they never
  // land under a tower.
  if (kind !== "viaduct") {
    const step = approachStep(span)
    const pw = Math.max(t * 0.7, 2 / s)
    const k0 = Math.floor((lo - main[0]) / step)
    const k1 = Math.ceil((hi - main[0]) / step)
    for (let k = k0; k <= k1; k++) {
      const px = main[0] + k * step
      if (px < lo || px > hi) continue
      if (clear.some(([ca, cb]) => px > ca && px < cb)) continue
      body.rect(px - pw / 2, top(px) + t, px + pw / 2, bottom, 2)
    }
  }

  let out = `<path d="${body.d}" fill="${color}"/>`
  if (wall) out += `<path d="${wall}" fill="${color}" fill-rule="evenodd"/>`
  if (comb.d) out += `<path d="${comb.d}" fill="${color}" opacity="0.8"/>`
  if (cables) out += `<path d="${cables}" fill="none" stroke="${color}" stroke-width="${f(Math.max(1, 2.6 * s))}" stroke-linejoin="round"/>`

  // Lamps on the deck's top, every lampStep, a seeded few dark; beacons on top.
  if (p.lamps !== "none") {
    const lamp = e.color(p.lamps)
    const step = N(p.lampStep)
    const r = rng(e.seed + 1301)
    const R = Math.max(1, Math.round(1.6 * s))
    let dots = ""
    const dot = (lx: number, ly: number) => {
      // Centered on a pixel corner: a whole-px radius puts the dot's edges on pixel edges.
      const cx = Math.round(body.x(lx))
      const cy = Math.round(body.y(ly))
      dots += `M${cx - R} ${cy}a${R} ${R} 0 1 0 ${2 * R} 0a${R} ${R} 0 1 0 ${-2 * R} 0`
    }
    // Phase the lamps from x, so they sit symmetric about the main tower or crown.
    const first = x - Math.floor((x - lo) / step) * step
    const line: Pt[] = []
    for (let lx = first; lx <= hi; lx += step) {
      const ly = top(lx) - 3
      if (r() >= LAMPS_OUT) dot(lx, ly)
    }
    for (const [bx, by] of beacons) dot(bx, by)
    // The halo: one stroke along the lamp line, blurred inside the deck band.
    const glow = N(p.glow)
    if (glow > 0) {
      const hs = Math.max(8, Math.ceil((hi - lo) / 24))
      let minY = Infinity
      let maxY = -Infinity
      for (let i = 0; i <= hs; i++) {
        const hx = lo + ((hi - lo) * i) / hs
        const hy = top(hx) - 3
        line.push([body.x(hx), body.y(hy)])
        minY = Math.min(minY, hy)
        maxY = Math.max(maxY, hy)
      }
      const reach = HALO_W / 2 + 3 * HALO_STD
      // Never above the bar band's clearance.
      const y0 = Math.max(fr.top, minY - reach)
      const y1 = Math.max(y0 + 1, maxY + reach)
      const id = c.uid("bh")
      c.defs.push(
        `<filter id="${id}" filterUnits="userSpaceOnUse" x="${f(body.x(lo))}" y="${f(body.y(y0))}" width="${f((hi - lo) * s)}" height="${f((y1 - y0) * s)}"><feGaussianBlur stdDeviation="${f(HALO_STD * s)}"/></filter>`,
      )
      out += `<path d="${catenaryPath(line)}" fill="none" stroke="${lamp}" stroke-width="${f(HALO_W * s)}" stroke-linecap="round" opacity="${glow}" filter="url(#${id})"/>`
    }
    if (dots) out += `<path d="${dots}" fill="${lamp}"/>`
  }
  return outputGroup(m, out)
}
