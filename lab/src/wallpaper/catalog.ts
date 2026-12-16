// The primitive catalog: every layer type a scene spec can use, with typed,
// bounded params, a one-line description, the CPU cost of rendering it at
// wallpaper-set time, an element estimate (so the validator can refuse a
// spec that would hang the page) and a good-default example. The JSON
// Schema, the validator, lab.describeCatalog() and the renderer all read
// this one table.

import type { CpuCost } from "../fidelity.ts"
import type { ColorRef } from "./palette.ts"
import {
  aurora,
  birds,
  blob,
  cabin,
  crescent,
  cypress,
  disc,
  dotPattern,
  dunes,
  facetedPeak,
  forest,
  glow,
  gnarledPine,
  halftone,
  hatchPattern,
  house,
  land,
  lightColumns,
  lowpolyRange,
  noiseTexture,
  pagoda,
  reflection,
  ridgeAt,
  ridgeLayers,
  sky,
  softShadow,
  spire,
  stars,
  tower,
  wisp,
} from "./prims.ts"
import { f, linear, pts, rng, type Composition, type Ctx, type Pt } from "./svg.ts"
import { observatory, OBSERVATORY_ELEMENTS } from "./places/observatory.ts"
import { MAX_SWEEP, starTrails, trailWidths } from "./places/trails.ts"
import { COST, below, blurBox, box, clamp01, crossings, span } from "./cost.ts"
import type { GlJob } from "./gl/jobs.ts"
import { GL_PRIMITIVES } from "./gl/prims.ts"
import { FILTER_PRIMITIVES } from "./filters.ts"
import { STYLE_PRIMITIVES } from "./styles.ts"
import type { NamedAnchor, Pos, SUN_ANCHOR } from "./anchors.ts"
import { SCENE3D_PRIMITIVE } from "./gl/scene3d/prim.ts"
import { SKYLINE } from "./places/skyline.ts"
import { BRIDGE } from "./places/bridge.ts"
import { ROOFTOP } from "./places/rooftop.ts"

// --- param kinds ------------------------------------------------------------------

/** A position: a fraction of the canvas, an anchor (anchors.ts, including a point a scene3d layer exports) plus an offset, or the subject's mirror. */
export type { NamedAnchor, Pos }

/**
 * A condition on another param of the same layer: it holds when that param
 * (given, or its default) is one of `is`. Plain data, so describeCatalog
 * hands it to an agent as it is.
 */
export interface When {
  param: string
  is: readonly string[]
}

/** Whether `when` holds for a layer's params (normalized, or as given with `defaults` behind them). */
export function holds(when: When, p: Params, defaults?: Record<string, ParamDef>): boolean {
  const v = Object.prototype.hasOwnProperty.call(p, when.param) ? p[when.param] : defaults?.[when.param]?.default
  return typeof v === "string" && when.is.includes(v)
}

export type ParamDef = (
  /** `steps`: the only values taken (min and max are the first and last). */
  | { kind: "number"; min: number; max: number; default: number; help: string; steps?: readonly number[] }
  | { kind: "int"; min: number; max: number; default: number; help: string }
  | { kind: "enum"; options: readonly string[]; default: string; help: string }
  | { kind: "bool"; default: boolean; help: string }
  | { kind: "color"; default: ColorRef | "none"; optional?: boolean; help: string }
  /** `sun`: the `sun` anchor (anchors.ts SUN_ANCHOR) is allowed too. */
  | { kind: "pos"; axis: "x" | "y"; default: Pos | typeof SUN_ANCHOR; help: string; sun?: boolean }
  /** A point: [x, y], each a position on its axis. */
  | { kind: "point"; default: [Pos, Pos]; help: string }
  | { kind: "stops"; min: number; max: number; default: [number, ColorRef][]; help: string }
  | { kind: "colors"; min: number; max: number; default: ColorRef[]; help: string }
  /**
   * A nested structure (a scene3d layer's camera, set, light, nodes): its
   * own checker normalizes it (defaults filled; errors as `.path: message`,
   * never a throw) and its schema comes from the same table.
   */
  | { kind: "object"; default: unknown; help: string; check: (v: unknown, err: (path: string, message: string) => void) => unknown; schema: () => object }
) & {
  /**
   * Set: the validator leaves the param out of the normalized spec when the
   * spec does not name it (so a spec that never named it keeps its hash and
   * its render), and this text says what decides its value then. `default`
   * is then only the value one common case gives (the schema omits it).
   */
  absent?: string
  /**
   * Set: the value filled in when the spec leaves the param out, from the
   * params the spec named (validated already), instead of `default`. The
   * filled value is written into the normalized spec like any default, so
   * validating it again keeps it. `default` is what most layers get.
   */
  defaultFrom?: (named: Params) => unknown
  /**
   * The param exists only when this holds (a shader program's own params):
   * given otherwise it is refused, and its default is filled only when it
   * holds, so a layer that never uses it normalizes (and hashes) as before.
   */
  only?: When
  /**
   * A param added after scenes shipped: left out of the scene's hash while
   * it holds its default (spec.ts hashForm), so a spec written before it
   * existed keeps its hash and its wallpaper-<hash>.webp name.
   *
   * A late param's default must never change. A spec that leaves it out, or
   * holds it at the default, hashes the same as one written before the param
   * existed; with a new default it would render differently under the same
   * hash, so the bitmap cache and the wallpaper-<hash>.webp name would hand
   * back the old picture. Add a new late param instead.
   *
   * Never combine it with `defaultFrom` or `absent`: hashForm drops a late
   * param only when it equals `default`, so a value filled by `defaultFrom`
   * would stay in the hash, and `default` under `absent` is only one common
   * case's value, not what a spec that leaves the param out gets.
   */
  late?: true
}

export type Params = Record<string, unknown>

/** What a layer's cross-param check and its exported anchors are resolved against. */
export interface LayerContext {
  comp: Composition
  /** The layer's seed (the spec's seed plus its place). */
  seed: number
  /** Resolve an x position (no exported anchors). */
  x: (v: unknown) => number
}

/** What a layer renderer gets besides its params. */
export interface Env {
  c: Ctx
  color: (v: unknown) => string
  x: (v: unknown) => number
  y: (v: unknown) => number
  /** Lines of the most recent ridges/lowpoly/dunes layer, far to near. */
  lines: Pt[][]
  /** Markup of every layer drawn so far (water mirrors it). */
  drawn: string
  /** Markup of the previous layer alone (shadowed replaces it). */
  previous: string
  seed: number
  /** The output size in px (a GL layer draws its bitmap at it). */
  frame: { w: number; h: number }
  /** A GL layer's bitmap for its job, or null while it has none (the layer then draws nothing and is reported pending). */
  gl: (job: GlJob) => string | null
  /**
   * Set while the scene's ID map draws the layer (chain/idmap.ts): it leaves
   * out light whose param also places its shapes, which an ID rule's params
   * cannot switch off without moving them (a skyline's beacons).
   */
  id?: boolean
}

export interface Primitive {
  type: string
  help: string
  cost: CpuCost
  /** Whether the layer is a focal subject (critique checks where it lands); a function decides per layer (a skyline's tower is not one). */
  subject?: boolean | ((p: Params) => boolean)
  /**
   * The condition a function `subject` tests, as data for an agent
   * (describeCatalog's subjectWhen): a shader is a subject with program
   * grooves. The function decides; this only describes it.
   */
  subjectWhen?: When
  /**
   * Whether the layer reports its subject from its render (a scene3d
   * layer's subject prop): the critique checks where it lands, but it is
   * not the subject a counterweight mirrors or keep-clear boxes.
   */
  subjectComputed?: boolean
  /** Whether the layer is drawn with WebGL (shader, terrain3d): baked into the WebP, needs WebGL2 in the page. */
  gl?: boolean
  /**
   * Whether the layer is a filter over everything drawn before it (duotone,
   * pixelate, outline): its render wraps `Env.drawn`, and the renderer
   * replaces every layer so far with what it returns.
   */
  wraps?: boolean
  /** A rule across params (after each param passed its own): an error message, or null. */
  check?: (p: Params) => string | null
  params: Record<string, ParamDef>
  /** Rough element count, for the render budget. */
  elements: (p: Params) => number
  /**
   * Upper bound of the layer's raster cost, in full-canvas filter passes
   * (one Gaussian blur over the whole 1920x1080 canvas is 1): every fill,
   * gradient, pattern, mask, offscreen group and filter it paints, by the
   * share of the canvas each covers (cost.ts). Its elements are costed on top
   * by the validator, which also doubles the total at a mirror. `previous`
   * is the layer before it (normalized), for a layer that redraws it.
   */
  raster: (p: Params, previous?: Params) => number
  /** The px box (w, h) that bounds what the layer draws; omitted: the whole canvas. */
  extent?: (p: Params) => [number, number]
  /**
   * Markup characters per estimated element, an upper bound measured at the
   * params' extremes (lab/tests/wallpaper.test.ts checks it); omitted:
   * CHARS_PER_ELEMENT. The validator bounds the markup with it, so a spec it
   * accepts never passes the renderer's character limit.
   */
  chars?: number
  example: Params
  /**
   * Checks that need the scene's composition, once every layer is
   * normalized (a scene3d layer's caps and framing): `param: message`
   * errors, the layer's path prepended.
   */
  checkFramed?: (p: Params, ctx: LayerContext) => string[]
  /** Warnings that need the composition (a scene3d prop running off the canvas): `param: message`. */
  warnFramed?: (p: Params, ctx: LayerContext) => string[]
  /** Named points the layer exports to every layer of the scene, in design px. */
  anchors?: (p: Params, ctx: LayerContext) => Record<string, [number, number]>
  /** The names anchors() exports (the validator's reference check; no projection). */
  anchorNames?: (p: Params) => string[]
  /** `subject`: where a layer whose subject is computed (a scene3d prop) landed, design px. */
  render: (p: Params, e: Env) => string | { svg: string; lines?: Pt[][]; subject?: { x: number; y: number; half: number } }
}

const num = (min: number, max: number, d: number, help: string): ParamDef => ({ kind: "number", min, max, default: d, help })
const int = (min: number, max: number, d: number, help: string): ParamDef => ({ kind: "int", min, max, default: d, help })
const col = (d: ColorRef | "none", help: string, optional = false): ParamDef => ({ kind: "color", default: d, optional, help })
const px = (axis: "x" | "y", d: Pos, help: string): ParamDef => ({ kind: "pos", axis, default: d, help })
const N = (v: unknown) => v as number
const B = (v: unknown) => v as boolean

// Raster estimates (cost.ts) work on shares of the 1920x1080 reference
// canvas and are upper bounds: a box is never placed (anchors depend on the
// desktop), so it is costed as if it lay wholly on the canvas, capped at 1.
/** Land drawn from a base line `amp` px high down to the bottom edge. */
const landShare = (base: unknown, amp: number) => (typeof base === "number" ? clamp01(1 - base + amp / 1080) : 1)
/**
 * A halftone grid's dot cost beyond its element estimate (0.6 of the cells):
 * every cell can hold a dot (inverted, they all do), and each dot's edges
 * cost by its height at the largest radius.
 */
const dots = (cells: number, r: number) => COST.element * 0.4 * cells + COST.edge * crossings(cells, r)

/** The observatory's own params' defaults (building refuses anything else on another kind). */
const BUILDING_SLIT = { slit: 0.7, slitColor: "ground", rim: "horizon" } as const

/** A layer that places things on land: a flat height, or the nth line of the last land layer. */
const ON: Record<string, ParamDef> = {
  on: {
    kind: "enum",
    options: ["y", "land"],
    default: "land",
    help: "land: stand on a ridgeline of the nearest ridges, lowpoly or dunes layer listed BEFORE this one (pick it with `line`; with no such layer, falls back to `y`). y: stand on the flat height `y`.",
  },
  line: int(-8, 7, -1, "which ridgeline of that layer when on = land (0 = farthest, -1 = nearest; out of range clamps)"),
}
function groundAt(p: Params, e: Env, x: number): number {
  if (p.on === "land" && e.lines.length) {
    const i = N(p.line)
    const line = e.lines[i < 0 ? Math.max(0, e.lines.length + i) : Math.min(i, e.lines.length - 1)]!
    return ridgeAt(line, x)
  }
  return e.y(p.y)
}
/** The ridgeline a layer stands on (its `on` and `line`), or undefined on a flat `y` or with no land before it. */
export function landLine(p: Params, e: Pick<Env, "lines">): Pt[] | undefined {
  if (p.on !== "land" || !e.lines.length) return undefined
  const i = N(p.line)
  return e.lines[i < 0 ? Math.max(0, e.lines.length + i) : Math.min(i, e.lines.length - 1)]
}

/** A peak raised at x with a smooth bell, for ridges and lowpoly. */
function bell(at: number | null, height: number, width: number) {
  return at === null || height === 0 ? undefined : (x: number) => height * Math.exp(-(((x - at) / width) ** 2))
}

/**
 * The box every wisp strand stays in, px: a strand starts up to `width`
 * either side of x, drifts up to 0.6 sway, sways up to `sway`, and is at
 * most 0.69 width (1.1 width wide, swollen 1.25 times, halved) plus
 * 0.15 either side of its line; it climbs at most `height`.
 */
export const wispBox = (p: Params): [number, number] => [2 * (1.6 * N(p.sway) + 1.7 * N(p.width) + 0.15) + 2, N(p.height)]

/**
 * A trails layer's raster bound. Each star's arc is no longer than the sweep
 * times the farthest a canvas point can be from a pole (a pole can sit a
 * canvas beyond any edge: hypot(2W, 2H)), nor than the perimeter of the
 * band's box (a convex arc inside a convex box is shorter than its outline).
 * Trails are at most 1 px wide, drawn as antialiased hairlines: measured
 * (raster-fuzz.cjs, the trails cases), an arc costs a setup and a share per
 * px of its length, priced here in edge crossings (TRAIL_SETUP and
 * TRAIL_PX), plus the shared gradient over the strokes' coverage.
 */
const TRAIL_SETUP = 550
const TRAIL_PX = 0.45
function trailCost(p: Params): number {
  const bandH = span(p.top, p.bottom) * 1080
  const length = Math.min(N(p.trails) * MAX_SWEEP * Math.hypot(2 * 1920, 2 * 1080), 2 * (1920 + bandH))
  const width = trailWidths(N(p.size))[2]
  return COST.gradient * clamp01((N(p.count) * length * width) / (1920 * 1080)) + COST.edge * N(p.count) * (TRAIL_SETUP + TRAIL_PX * length)
}

/** Markup characters per element for a primitive that names none. */
export const CHARS_PER_ELEMENT = 130

export const CATALOG: Primitive[] = [
  {
    type: "sky",
    help: "Fill the canvas with a vertical gradient. Usually the first layer.",
    cost: "free",
    params: { stops: { kind: "stops", min: 2, max: 6, default: [[0, "sky-top"], [0.55, "sky-mid"], [1, "horizon"]], help: "[offset 0..1, color] top to bottom" } },
    elements: () => 1,
    raster: () => COST.gradient,
    example: { type: "sky", stops: [[0, "sky-top"], [0.5, "sky-mid"], [0.78, "horizon"]] },
    render: (p, e) => sky(e.c, (p.stops as [number, unknown][]).map(([o, v]) => [o, e.color(v)] as const)),
  },
  {
    type: "glow",
    help: "A soft radial light pool (no blur filter: a gradient fill over its box).",
    cost: "free",
    params: { x: px("x", "focus", "center"), y: px("y", "horizon", "center"), rx: num(20, 2400, 600, "horizontal radius, px"), ry: num(20, 2400, 420, "vertical radius, px"), color: col("glow", "light color"), opacity: num(0, 1, 0.45, "peak opacity") },
    elements: () => 1,
    raster: (p) => COST.gradient * box(2 * N(p.rx), 2 * N(p.ry)),
    extent: (p) => [2 * N(p.rx), 2 * N(p.ry)],
    example: { type: "glow", x: "focus", y: "horizon", rx: 700, ry: 420, color: "glow", opacity: 0.5 },
    render: (p, e) => glow(e.c, e.x(p.x), e.y(p.y), N(p.rx), e.color(p.color), N(p.opacity), N(p.ry)),
  },
  {
    type: "blob",
    help: "A heavily blurred ellipse, for mesh-gradient color fields.",
    cost: "cheap",
    params: { x: px("x", 0.5, "center"), y: px("y", 0.5, "center"), rx: num(20, 2400, 700, "radius x"), ry: num(20, 2400, 300, "radius y"), color: col("accent", "color"), opacity: num(0, 1, 0.4, "opacity"), blur: num(10, 300, 160, "blur std deviation, px") },
    elements: () => 1,
    raster: (p) => COST.blur * blurBox(2 * N(p.rx), 2 * N(p.ry), N(p.blur)) + COST.fill * box(2 * N(p.rx), 2 * N(p.ry)),
    extent: (p) => [2 * N(p.rx) + 6 * N(p.blur), 2 * N(p.ry) + 6 * N(p.blur)],
    example: { type: "blob", x: 0.2, y: 0.9, rx: 800, ry: 300, color: "accent-2", opacity: 0.35, blur: 200 },
    render: (p, e) => blob(e.c, e.x(p.x), e.y(p.y), N(p.rx), N(p.ry), e.color(p.color), N(p.opacity), N(p.blur)),
  },
  {
    type: "wisp",
    // Each strand is two 25-point edges of a path: about 3.3k characters at 4 strands, sway 200, height 600 (measured), so 800 per element with headroom.
    chars: 800,
    help: "A thin wisp of steam or smoke rising from a point (a mug's steam: aim it at a scene3d prop's anchor, prop:mug.steam): a few tapered, swaying strands fading upward, softly blurred. It costs a gradient over its box plus a blur over that box.",
    cost: "cheap",
    params: {
      x: px("x", "focus", "where it rises from"),
      y: px("y", "horizon", "where it rises from (its foot)"),
      height: num(10, 600, 90, "how high it climbs, px"),
      sway: num(0, 200, 14, "how far it sways side to side, px"),
      width: num(0.5, 30, 4, "each strand's width at its widest, px"),
      strands: int(1, 4, 2, "how many strands"),
      color: col("paper", "color"),
      opacity: num(0, 1, 0.3, "peak opacity"),
      blur: num(0, 20, 2, "blur std deviation, px (0: crisp)"),
    },
    elements: (p) => 1 + N(p.strands),
    // A gradient fill over its box, and a blur over that box grown by 3 std a side (wispBox: every strand's reach).
    raster: (p) => {
      const [w, h] = wispBox(p)
      return COST.gradient * box(w, h) + (N(p.blur) > 0 ? COST.blur * blurBox(w, h, N(p.blur)) : 0)
    },
    extent: (p) => {
      const [w, h] = wispBox(p)
      return [w + 6 * N(p.blur), h + 6 * N(p.blur)]
    },
    example: { type: "wisp", x: "focus", y: "horizon", height: 90, sway: 14, width: 4, strands: 2, color: "paper", opacity: 0.3, blur: 2 },
    render: (p, e) => wisp(e.c, { x: e.x(p.x), y: e.y(p.y), height: N(p.height), sway: N(p.sway), width: N(p.width), strands: N(p.strands), color: e.color(p.color), opacity: N(p.opacity), blur: N(p.blur), seed: e.seed + 409 }),
  },
  {
    type: "sun",
    help: "A sun or full moon: gradient disc, halo, optional retro bands and print halftone. A focal subject.",
    cost: "free",
    subject: true,
    params: {
      x: px("x", "focus", "center"),
      y: px("y", { at: "horizon", d: -0.12 }, "center"),
      r: num(8, 600, 180, "radius, px"),
      top: col("sun", "upper color"),
      bottom: col("sun-low", "lower color"),
      halo: num(0, 6, 2.6, "halo radius as a multiple of r (0 = none)"),
      haloColor: col("glow", "halo color"),
      haloOpacity: num(0, 1, 0.45, "halo opacity"),
      bands: int(0, 14, 0, "horizontal cuts across the lower part"),
      halftone: col("none", "print dots over the disc in this color", true),
    },
    elements: (p) => 3 + N(p.bands) + (p.halftone !== "none" ? 400 : 0),
    // Halo and disc gradients; bands cut the disc with a mask whose region
    // is the whole canvas; halftone dots sit in a clipped, faded group.
    raster: (p) => {
      const r = N(p.r)
      const disc = box(2 * r, 2 * r)
      const step = Math.max(5, r / 14)
      return (
        (N(p.halo) > 0 ? COST.gradient * box(2 * r * N(p.halo), 2 * r * N(p.halo)) : 0) +
        COST.gradient * disc +
        (N(p.bands) > 0 ? COST.mask + COST.fill * disc : 0) +
        (p.halftone !== "none" ? 2 * COST.layer * disc + COST.fill * disc + dots(((2 * r) / step) ** 2, step * 0.42) : 0)
      )
    },
    extent: (p) => {
      const d = 2 * N(p.r) * Math.max(1, N(p.halo))
      return [d, d]
    },
    example: { type: "sun", x: "focus", y: { at: "horizon", d: -0.1 }, r: 190, top: "sun", bottom: "sun-low", halo: 2.8, bands: 6 },
    render: (p, e) =>
      disc(e.c, {
        x: e.x(p.x),
        y: e.y(p.y),
        r: N(p.r),
        fill: [e.color(p.top), e.color(p.bottom)],
        halo: N(p.halo) > 0 ? { r: N(p.r) * N(p.halo), color: e.color(p.haloColor), opacity: N(p.haloOpacity) } : undefined,
        bands: N(p.bands) > 0 ? { count: N(p.bands), from: 0.45 } : undefined,
        halftone: p.halftone !== "none" ? { color: e.color(p.halftone), step: Math.max(5, N(p.r) / 14), opacity: 0.35 } : undefined,
      }),
  },
  {
    type: "crescent",
    help: "A crescent moon with an optional glow. A focal subject.",
    cost: "free",
    subject: true,
    params: { x: px("x", "focus", "center"), y: px("y", 0.3, "center"), r: num(6, 300, 46, "radius"), color: col("paper", "moon color"), phase: num(0.1, 0.9, 0.32, "how much is cut away"), glow: col("glow", "glow color, or none", true) },
    elements: () => 2,
    // The mask covers the disc's box grown by 10% a side; the glow is 4r.
    raster: (p) => COST.mask * box(2.4 * N(p.r), 2.4 * N(p.r)) + COST.fill * box(2 * N(p.r), 2 * N(p.r)) + (p.glow !== "none" ? COST.gradient * box(8 * N(p.r), 8 * N(p.r)) : 0),
    extent: (p) => [(p.glow !== "none" ? 8 : 2.4) * N(p.r), (p.glow !== "none" ? 8 : 2.4) * N(p.r)],
    example: { type: "crescent", x: { at: "focus", d: 0.05 }, y: 0.3, r: 44, color: "paper", phase: 0.3, glow: "star" },
    render: (p, e) => crescent(e.c, e.x(p.x), e.y(p.y), N(p.r), e.color(p.color), N(p.phase), p.glow === "none" ? undefined : e.color(p.glow)),
  },
  {
    type: "stars",
    help: "Stars, denser toward the top of their band, never inside the bar band. With trails, a long exposure: every star an arc around the pole, all through the same angle.",
    cost: "cheap",
    params: {
      count: int(0, 600, 160, "how many"),
      top: px("y", "bar", "top of the band"),
      bottom: px("y", 0.6, "bottom of the band"),
      color: col("star", "color"),
      size: num(0.4, 4, 1.6, "largest radius, px (with trails: sets the trails' stroke widths, all under 1 px)"),
      calm: { kind: "bool", default: true, help: "keep the bar band empty" },
      trails: { ...num(0, 1, 0, "star trails: the arc each star sweeps around the pole, 0..1 of a quarter turn (0 = dots). Every star sweeps the same angle, so trails are short near the pole and long far from it. They stay inside the band (below the bar when calm), fade out toward the bar and toward the band's bottom, and come in three tiers: many faint, some brighter, a bright few tinted from `tints`, each tier a little wider than the last. The arcs are cut exactly at the band's edges, then fade in over the band's first fifth and out again toward its bottom, so the top of the screen stays calm and the horizon clear. Each tier and tint is one path, so 600 trails are at most six elements. Use fewer stars than for dots (120 to 240)"), late: true },
      pole: { kind: "point", default: [{ at: "focus", d: 0 }, { at: "bar", d: 0.2 }], help: "[x, y]: the point the sky turns around, used only when trails > 0 (ignored at 0). The default is on the canvas in the open third, a fifth of the height under the bar, so whole rings circle a center above the subject; a pole off the canvas gives long, nearly straight arcs", late: true },
      tints: { kind: "colors", min: 1, max: 4, default: ["star", "glow", "accent"], help: "the bright trails' colors, each bright trail one of them (seeded); used only when trails > 0", late: true },
    },
    // With trails it is a handful of paths (one per tier and tint), but
    // their markup grows by star: the estimate stays one element per star so
    // the markup bound holds.
    elements: (p) => N(p.count) * 1.1,
    raster: (p) => (N(p.trails) > 0 ? trailCost(p) : COST.edge * crossings(N(p.count), 6)),
    example: { type: "stars", count: 180, top: "bar", bottom: 0.55, color: "star", size: 1.6 },
    render: (p, e) => {
      const field = { count: N(p.count), y0: e.y(p.top), y1: e.y(p.bottom), color: e.color(p.color), maxR: N(p.size), seed: e.seed + 11, calm: B(p.calm) ? e.c.barBottom + 6 : undefined }
      if (!(N(p.trails) > 0)) return stars(e.c, field)
      const [px, py] = p.pole as [unknown, unknown]
      return starTrails(e.c, { ...field, trails: N(p.trails), pole: [e.x(px), e.y(py)], tints: (p.tints as unknown[]).map(e.color) })
    },
  },
  {
    type: "ridges",
    chars: 1900,
    help: "Receding ridgelines with atmospheric perspective: far layers fade toward the haze, mist lies between. Later layers can stand on these lines.",
    cost: "cheap",
    params: {
      count: int(1, 8, 4, "layers"),
      top: px("y", { at: "horizon", d: -0.08 }, "base of the farthest layer"),
      bottom: px("y", 0.95, "base of the nearest layer"),
      far: col("far", "farthest color"),
      near: col("near", "nearest color"),
      haze: col("haze", "mist color"),
      amp: num(0, 500, 120, "height of the hills, px"),
      roughness: num(0, 1, 0.5, "0 smooth rolling hills .. 1 jagged mountains"),
      mist: num(0, 1, 0.35, "mist between layers"),
      peakAt: { kind: "pos", axis: "x", default: "focus", help: "raise a peak here" },
      peakHeight: num(0, 600, 0, "how much to raise it, px (0 = no peak)"),
    },
    elements: (p) => N(p.count) * 2,
    // Each ridge is land down to the bottom edge; each but the nearest has a
    // mist gradient from its peaks down.
    raster: (p) => {
      const n = N(p.count)
      const a = landShare(p.top, N(p.amp) * 1.4 + N(p.peakHeight) + 24)
      return n * COST.fill * a + (N(p.mist) > 0 ? (n - 1) * COST.gradient * a : 0)
    },
    example: { type: "ridges", count: 4, top: { at: "horizon", d: -0.06 }, bottom: 0.96, amp: 110, roughness: 0.4, mist: 0.4 },
    render: (p, e) => {
      const r = N(p.roughness)
      const lift = bell(N(p.peakHeight) > 0 ? e.x(p.peakAt) : null, N(p.peakHeight), 260)
      const { svg, lines } = ridgeLayers(e.c, {
        seed: e.seed + 101,
        count: N(p.count),
        top: e.y(p.top),
        bottom: e.y(p.bottom),
        far: e.color(p.far),
        near: e.color(p.near),
        haze: e.color(p.haze),
        amp: N(p.amp),
        scale: 700 - 480 * r,
        mist: N(p.mist),
        lift: lift ? (x, i) => (i === 0 ? lift(x) : lift(x) * 0.35) : undefined,
      })
      return { svg, lines }
    },
  },
  {
    type: "lowpoly",
    help: "A crisp faceted mountain range: triangles in two shades with an optional bright crest line.",
    cost: "cheap",
    params: {
      base: px("y", "horizon", "base line"),
      amp: num(0, 500, 160, "height, px"),
      step: num(40, 260, 110, "facet width, px"),
      light: col("far", "sunlit facets"),
      dark: col("mid", "shadowed facets"),
      floor: col("mid", "fill below the facets"),
      edge: col("accent-2", "crest line color, or none", true),
      edgeOpacity: num(0, 1, 0.5, "crest line opacity"),
      peakAt: { kind: "pos", axis: "x", default: "focus", help: "raise a peak here" },
      peakHeight: num(0, 600, 0, "how much, px"),
    },
    elements: (p) => (1920 / N(p.step)) * 2 + 2,
    // The land, then facets: two triangles a step reaching up to amp + 220 px below the crest.
    raster: (p) => COST.fill * (landShare(p.base, N(p.amp) + N(p.peakHeight)) + 2 * box(1920, N(p.amp) + N(p.peakHeight) + 220)) + COST.edge * 2 * 1080,
    example: { type: "lowpoly", base: "horizon", amp: 180, step: 120, light: "far", dark: "mid", floor: "mid", edge: "accent-2", peakAt: "focus", peakHeight: 220 },
    render: (p, e) => {
      const { svg, line } = lowpolyRange(e.c, {
        seed: e.seed + 211,
        base: e.y(p.base),
        amp: N(p.amp),
        step: N(p.step),
        light: e.color(p.light),
        dark: e.color(p.dark),
        floor: e.color(p.floor),
        edge: p.edge === "none" ? undefined : e.color(p.edge),
        edgeOpacity: N(p.edgeOpacity),
        lift: bell(N(p.peakHeight) > 0 ? e.x(p.peakAt) : null, N(p.peakHeight), 300),
      })
      return { svg, lines: [line] }
    },
  },
  {
    type: "peak",
    chars: 340,
    help: "One big faceted mountain lit from one side, with snow streaks. A focal subject.",
    cost: "free",
    subject: true,
    params: {
      x: px("x", "focus", "summit x"),
      top: px("y", 0.32, "summit height"),
      base: px("y", "horizon", "foot"),
      width: num(100, 2400, 900, "width at the foot, px"),
      lit: col({ mix: ["glow", "paper"], t: 0.5 }, "sunlit face"),
      shadow: col({ mix: ["far", "mid"], t: 0.5 }, "shadow face"),
      snow: col("paper", "snow streaks, or none", true),
      light: { kind: "enum", options: ["left", "right"], default: "left", help: "side the light comes from" },
    },
    elements: () => 10,
    // Three gradient faces over the peak's box, gullies and snow inside it.
    raster: (p) => COST.gradient * box(N(p.width), 1080) + 2 * COST.fill * box(N(p.width), 1080),
    extent: (p) => [N(p.width) + 60, 1080],
    example: { type: "peak", x: "focus", top: 0.3, base: "horizon", width: 900, light: "left" },
    render: (p, e) => facetedPeak(e.c, { x: e.x(p.x), peakY: e.y(p.top), baseY: e.y(p.base), halfW: N(p.width) / 2, seed: e.seed + 307, lit: e.color(p.lit), shadow: e.color(p.shadow), snow: p.snow === "none" ? undefined : e.color(p.snow), light: p.light as "left" | "right" }),
  },
  {
    type: "spires",
    chars: 400,
    help: "Rock spires and buttes in silhouette, with a rim of light on the edge facing the sun. A focal subject.",
    cost: "free",
    subject: true,
    params: {
      x: px("x", "focus", "center of the group"),
      count: int(1, 7, 4, "how many"),
      spread: num(0, 1200, 520, "width of the group, px"),
      base: px("y", "horizon", "where they stand"),
      height: num(40, 900, 380, "tallest, px"),
      width: num(16, 400, 90, "typical width, px"),
      color: col("near", "silhouette"),
      rim: col("glow", "rim light, or none", true),
      flat: num(0, 1, 0.5, "0 slender spires .. 1 wide flat-topped buttes"),
    },
    elements: (p) => N(p.count) * 2,
    // A butte is up to 3.5 widths wide plus its talus skirt.
    raster: (p) => N(p.count) * COST.fill * box(5 * N(p.width), N(p.height) + 8) + COST.edge * N(p.count) * 4 * N(p.height),
    extent: (p) => [N(p.spread) + 5 * N(p.width), N(p.height) + 40],
    example: { type: "spires", x: "focus", count: 4, spread: 560, base: "horizon", height: 400, width: 80, color: "near", rim: "glow", flat: 0.4 },
    render: (p, e) => {
      const r = rng(e.seed + 401)
      const n = N(p.count)
      const cx = e.x(p.x)
      const base = e.y(p.base)
      const spread = N(p.spread)
      // Uneven spacing: random slots, then the tallest near the middle.
      const xs = Array.from({ length: n }, (_, i) => (n === 1 ? 0.5 : (i + 0.15 + r() * 0.7) / n)).sort((a, b) => a - b)
      const items = xs.map((t, i) => {
        const central = 1 - Math.min(1, Math.abs(t - 0.45) * 1.8)
        const butte = r() < N(p.flat)
        return {
          x: cx + (t - 0.5) * spread,
          h: N(p.height) * (0.38 + 0.62 * central) * (0.75 + r() * 0.25) * (butte ? 0.62 : 1),
          w: N(p.width) * (butte ? 1.9 + r() * 1.6 : 0.65 + r() * 0.6),
          butte,
          i,
        }
      })
      // Draw short ones first so tall spires overlap them.
      items.sort((a, b) => a.h - b.h)
      let svg = ""
      for (const it of items) {
        const poly = spire({ x: it.x, base: base + 4, top: base - it.h, w: it.w, seed: e.seed + it.i * 13, taper: it.butte ? 0.08 : 0.3, skirt: it.butte ? 0.5 : 0.7 })
        svg += `<polygon points="${pts(poly)}" fill="${e.color(p.color)}"/>`
        if (p.rim !== "none") {
          const sunLeft = it.x > e.c.focus.x
          const half = Math.floor(poly.length / 2)
          const edge = sunLeft ? poly.slice(Math.floor(half * 0.25), half) : poly.slice(half, poly.length - Math.floor(half * 0.25))
          svg += `<polyline points="${pts(edge)}" fill="none" stroke="${e.color(p.rim)}" stroke-width="1.6" opacity="0.6" stroke-linejoin="round"/>`
        }
      }
      return svg
    },
  },
  {
    type: "dunes",
    chars: 1900,
    help: "Smooth rolling ground or dunes with ripple lines. Later layers can stand on it.",
    cost: "free",
    params: { base: px("y", 0.86, "base line"), amp: num(0, 300, 40, "height, px"), fill: col("ground", "fill"), ripple: col({ mix: ["ground", "far"], t: 0.35 }, "ripple lines, or none", true), ripples: int(0, 8, 4, "ripple lines") },
    elements: (p) => 1 + N(p.ripples),
    raster: (p) => COST.fill * (landShare(p.base, N(p.amp) + 24) + N(p.ripples) * box(1920, 40)),
    example: { type: "dunes", base: 0.88, amp: 36, fill: "ground", ripples: 4 },
    render: (p, e) => {
      const { svg, line } = dunes(e.c, { seed: e.seed + 503 + Math.round(e.y(p.base)), base: e.y(p.base), amp: N(p.amp), fill: e.color(p.fill), ripple: p.ripple === "none" ? undefined : e.color(p.ripple), ripples: N(p.ripples) })
      return { svg, lines: [line] }
    },
  },
  {
    type: "forest",
    chars: 340,
    help: "A row of conifers. on: land stands them on a ridgeline of the nearest earlier ridges, lowpoly or dunes layer; on: y on the flat height y.",
    cost: "cheap",
    params: { from: px("x", -0.02, "left end"), to: px("x", 1.02, "right end"), ...ON, y: px("y", 0.85, "height when on = y"), min: num(6, 400, 40, "smallest tree, px"), max: num(6, 600, 110, "tallest tree, px"), color: col("near", "color"), density: num(0.2, 3, 1, "trees per unit") },
    elements: (p) => {
      const span = typeof p.from === "number" && typeof p.to === "number" ? Math.min(2, Math.abs(p.to - p.from)) : 1
      return ((1920 * span) / (((N(p.min) + N(p.max)) / 2) * 0.26)) * N(p.density) * 1.4
    },
    // Each tree fills less than its box (0.4 of its height wide); elements are counted apart.
    raster: (p) => {
      const span = typeof p.from === "number" && typeof p.to === "number" ? Math.min(2, Math.abs(p.to - p.from)) : 1
      const trees = ((1920 * span) / (((N(p.min) + N(p.max)) / 2) * 0.26)) * N(p.density) * 2
      return trees * (COST.fill * box(0.4 * N(p.max), N(p.max)) + COST.edge * 2 * N(p.max))
    },
    // On land the trees follow a ridgeline: any height.
    extent: (p) => [span(p.from, p.to) * 1920 + N(p.max), 1080],
    example: { type: "forest", from: 0, to: 1, on: "land", line: -1, min: 40, max: 120, color: "near", density: 1 },
    render: (p, e) => forest(e.c, { seed: e.seed + 601 + Math.round(e.x(p.from)), x0: e.x(p.from), x1: e.x(p.to), on: landLine(p, e), y: e.y(p.y), hMin: N(p.min), hMax: Math.max(N(p.min), N(p.max)), color: e.color(p.color), density: N(p.density) }),
  },
  {
    type: "cypresses",
    help: "A cluster of tall flame-shaped trees, Mediterranean.",
    cost: "free",
    params: { x: px("x", "focus", "cluster center"), count: int(1, 9, 3, "trees"), spread: num(0, 600, 120, "cluster width, px"), ...ON, y: px("y", 0.7, "height when on = y"), height: num(10, 500, 110, "tallest, px"), color: col("ground", "color") },
    elements: (p) => N(p.count),
    raster: (p) => N(p.count) * (COST.fill * box(0.34 * N(p.height), N(p.height)) + COST.edge * 2 * N(p.height)),
    extent: (p) => [N(p.spread) + 0.34 * N(p.height), 1080],
    example: { type: "cypresses", x: { at: "focus", d: -0.06 }, count: 3, spread: 90, on: "land", line: 2, height: 120, color: "ground" },
    render: (p, e) => {
      const r = rng(e.seed + 701)
      let svg = ""
      for (let i = 0; i < N(p.count); i++) {
        const x = e.x(p.x) + (r() - 0.5) * N(p.spread)
        svg += cypress(x, groundAt(p, e, x) + 4, N(p.height) * (0.6 + r() * 0.4), e.color(p.color))
      }
      return svg
    },
  },
  {
    type: "tree",
    help: "A gnarled pine, bonsai-like: a leaning trunk with flat cloud-shaped foliage pads. Frames a scene from an edge.",
    cost: "free",
    params: { x: px("x", 0.95, "trunk foot"), ...ON, y: px("y", 1.02, "foot height when on = y"), height: num(40, 1200, 520, "height, px"), lean: num(-1, 1, -0.6, "lean: negative leans left"), pads: int(1, 9, 5, "foliage pads"), color: col("ground", "silhouette") },
    elements: (p) => 2 + N(p.pads) * 9,
    // Pads reach out up to 0.6 of the height either side of the leaning trunk.
    raster: (p) => COST.fill * 2 * box(2.2 * N(p.height), 1.2 * N(p.height)) + COST.edge * (2 + N(p.pads) * 9) * 2 * 0.4 * N(p.height),
    extent: (p) => [2.2 * N(p.height), 1080],
    example: { type: "tree", x: 0.97, on: "y", y: 1.02, height: 560, lean: -0.7, pads: 5, color: "ground" },
    render: (p, e) => {
      const x = e.x(p.x)
      return gnarledPine({ x, y: groundAt(p, e, x) + 6, h: N(p.height), lean: N(p.lean), pads: N(p.pads), color: e.color(p.color), seed: e.seed + 751 })
    },
  },
  {
    type: "building",
    help: "A small piece of architecture: a pagoda, a cabin with lit windows, a white house, a city tower (a flat-roofed block, a seeded few of its windows lit; a row of them makes a skyline), or an observatory (a shaded white dome with its slit open, a warm light inside rising as a faint beam, the sky's light on its rim, and a door lamp pooling light on the ground; put it on the highest ridge under star trails, with a glow at the horizon before the ridges it stands on for depth). An observatory is 1.4 times the cabin's scale at the same size, stands on on/line like the cabin, and its drum reaches down to the ground on a slope. A tower costs two solid fills over its box. A focal subject, except a tower (a skyline is background).",
    cost: "free",
    subject: (p) => p.kind !== "tower",
    params: {
      kind: { kind: "enum", options: ["pagoda", "cabin", "house", "tower", "observatory"], default: "cabin", help: "what to build" },
      x: px("x", "focus", "where"),
      ...ON,
      y: px("y", 0.8, "height when on = y"),
      size: num(0.3, 4, 1, "scale"),
      body: col("near", "walls (house: white walls; observatory: the drum)"),
      detail: col("accent", "lit windows (cabin, tower), roof (house), the warm light: slit, beam, door lamp and its pool (observatory)"),
      trim: col("paper", "roof snow (cabin), windows and door (house), the dome's lit side (observatory; its shadow side mixes toward body; none: the body color)", true),
      // Observatory only: refused on another kind, where they would silently do nothing.
      slit: { ...num(0, 1, BUILDING_SLIT.slit, "how far the dome's slit is open onto slitColor, 0 closed (a seam) to 1 (a fifth of the dome wide), the warm detail light glowing low inside and rising as a faint beam above the dome. slit, slitColor and rim shape only the observatory: on any other kind they are refused with the reason, even at their defaults"), only: { param: "kind", is: ["observatory"] }, late: true },
      slitColor: { ...col(BUILDING_SLIT.slitColor, "the slit's dark interior and the door"), only: { param: "kind", is: ["observatory"] }, late: true },
      rim: { ...col(BUILDING_SLIT.rim, "the sky's light along the dome's upper edge, or none", true), only: { param: "kind", is: ["observatory"] }, late: true },
    },
    // A tower's windows share one path.
    elements: (p) => (p.kind === "observatory" ? OBSERVATORY_ELEMENTS : 6),
    // The cabin's window glow is 240 x 120 px at size 1. The observatory's
    // gradients (beam, dome, slit, lamp, pool) add up to under 140 x 140 px
    // and its fills to under 100 x 90 px, inside the same bounds.
    // A tower is two solid fills (its block, up to 56 x 264 px at size 1 with its mast, and its windows) and no glow.
    raster: (p) => (p.kind === "tower" ? 2 * COST.fill * box(56 * N(p.size), 264 * N(p.size)) : COST.gradient * box(240 * N(p.size), 120 * N(p.size)) + 2 * COST.fill * box(200 * N(p.size), 190 * N(p.size))),
    extent: (p) => [240 * N(p.size), 1080],
    example: { type: "building", kind: "cabin", x: "focus", on: "land", line: -1, size: 1.2, body: "near", detail: "accent", trim: "paper" },
    render: (p, e) => {
      const x = e.x(p.x)
      const y = groundAt(p, e, x) + 2
      const s = N(p.size)
      if (p.kind === "pagoda") return pagoda(x, y, 190 * s, e.color(p.body))
      if (p.kind === "house") return house(x, y, s, e.color(p.body), e.color(p.detail), p.trim === "none" ? e.color(p.detail) : e.color(p.trim))
      if (p.kind === "tower") return tower(x, y, s, e.color(p.body), e.color(p.detail), e.seed + 613)
      if (p.kind === "observatory") return observatory(e.c, x, y, s, N(p.slit), { body: e.color(p.body), dome: e.color(p.trim === "none" ? p.body : p.trim), slit: e.color(p.slitColor), light: e.color(p.detail), rim: p.rim === "none" ? undefined : e.color(p.rim) }, (gx) => groundAt(p, e, gx) + 2)
      return cabin(e.c, x, y, s, e.color(p.body), e.color(p.detail), p.trim === "none" ? undefined : e.color(p.trim))
    },
  },
  {
    type: "birds",
    chars: 450,
    help: "A few birds as brush marks.",
    cost: "free",
    params: { x: px("x", "focus", "flock center"), y: px("y", 0.35, "flock center"), count: int(1, 24, 5, "birds"), size: num(3, 60, 12, "wingspan, px"), spread: num(20, 900, 220, "flock width, px"), color: col("ink", "color") },
    elements: (p) => 1 + N(p.count) * 0.1,
    raster: (p) => COST.fill * box(N(p.spread) + 2 * N(p.size), 0.4 * N(p.spread) + N(p.size)) + COST.edge * crossings(N(p.count) * 2, N(p.size)),
    extent: (p) => [N(p.spread) + 2 * N(p.size), 0.4 * N(p.spread) + 2 * N(p.size)],
    example: { type: "birds", x: { at: "focus", d: -0.08 }, y: 0.36, count: 5, size: 12, color: "ink" },
    render: (p, e) => birds(e.c, { x: e.x(p.x), y: e.y(p.y), count: N(p.count), size: N(p.size), color: e.color(p.color), seed: e.seed + 801, spread: N(p.spread) }),
  },
  {
    type: "halftone",
    help: "A print-style dot field: dots shrink with distance from a center (or grow, inverted).",
    cost: "moderate",
    params: { x: px("x", "focus", "center"), y: px("y", 0.7, "center"), reach: num(40, 2600, 1300, "distance at which dots vanish, px"), step: num(6, 80, 22, "grid step, px"), dot: num(0.5, 40, 9, "largest dot radius, px"), color: col("accent", "dot color"), opacity: num(0, 1, 0.5, "opacity"), invert: { kind: "bool", default: false, help: "dots grow away from the center" }, below: px("y", 0, "only below this height"), above: px("y", 1, "only above this height") },
    elements: (p) => ((1920 * 1080) / (N(p.step) * N(p.step))) * 0.6,
    // A faded group over the band; every grid cell may hold a dot of up to
    // half a step, and each dot's edges cost by its height.
    raster: (p) => {
      const band = typeof p.below === "number" && typeof p.above === "number" ? clamp01(Math.max(p.below, p.above) - Math.max(0, p.below)) : 1
      const cells = ((1920 * 1080 * band) / (N(p.step) * N(p.step)))
      return COST.layer * band + COST.fill * band + dots(cells, Math.min(N(p.dot), N(p.step) * 0.5))
    },
    extent: (p) => [1920, (typeof p.below === "number" && typeof p.above === "number" ? clamp01(Math.max(p.below, p.above) - Math.max(0, p.below)) : 1) * 1080],
    example: { type: "halftone", x: "focus", y: 0.75, reach: 1400, step: 22, dot: 9, color: "accent", opacity: 0.45 },
    render: (p, e) => `<g opacity="${N(p.opacity)}">${halftone(e.c, { cx: e.x(p.x), cy: e.y(p.y), reach: N(p.reach), step: N(p.step), maxR: Math.min(N(p.dot), N(p.step) * 0.5), color: e.color(p.color), invert: B(p.invert), box: [0, Math.max(0, e.y(p.below)), e.c.W, Math.min(e.c.H, Math.max(e.y(p.below), e.y(p.above)))] })}</g>`,
  },
  {
    type: "columns",
    help: "scoot's signature: columns of light at the strip's proportions (1/3, 1/2, 2/3 of a unit), rising from `bottom` or, with anchor top, hanging from `top` like rays.",
    cost: "cheap",
    params: {
      from: px("x", 0.5, "left end"),
      to: px("x", 0.98, "right end"),
      top: px("y", 0.2, "highest top (anchor bottom) or where rays hang from (anchor top)"),
      bottom: px("y", 1, "foot (anchor bottom) or the lowest reach (anchor top)"),
      anchor: { kind: "enum", options: ["bottom", "top"], default: "bottom", help: "bottom: columns rise from `bottom` with ragged tops; top: rays hang from `top` with ragged ends" },
      count: int(1, 16, 5, "columns"),
      color: col("glow", "light color"),
      opacity: num(0, 1, 0.35, "opacity"),
      blur: num(0, 60, 14, "edge softness, px"),
    },
    elements: (p) => N(p.count),
    raster: (p) => COST.blur * blurBox(span(p.from, p.to) * 1920, span(p.top, p.bottom) * 1080, N(p.blur)) + COST.gradient * box(span(p.from, p.to) * 1920, span(p.top, p.bottom) * 1080),
    extent: (p) => [span(p.from, p.to) * 1920 + 6 * N(p.blur), span(p.top, p.bottom) * 1080 + 6 * N(p.blur)],
    example: { type: "columns", from: 0.52, to: 0.98, top: 0.18, bottom: 1, count: 5, color: "glow", opacity: 0.35 },
    render: (p, e) => lightColumns(e.c, { x0: e.x(p.from), x1: e.x(p.to), top: e.y(p.top), bottom: e.y(p.bottom), color: e.color(p.color), opacity: N(p.opacity), seed: e.seed + 901, count: N(p.count), blur: N(p.blur), anchor: p.anchor === "top" ? "top" : "bottom" }),
  },
  {
    type: "aurora",
    help: "Aurora curtains: thin vertical rays along a wavy band, blurred into light. Columns of light again.",
    cost: "cheap",
    params: { from: px("x", 0.25, "left end"), to: px("x", 1.05, "right end"), y: px("y", 0.5, "foot of the curtain"), wave: num(0, 300, 90, "wave height, px"), height: num(20, 900, 380, "ray height, px"), foot: col("accent-2", "bright foot color"), crown: col("accent", "crown color"), opacity: num(0, 1, 0.55, "opacity"), rays: int(10, 260, 150, "rays"), fade: { kind: "enum", options: ["up", "down"], default: "up", help: "up: bright at the foot, fading up into the crown color; down: bright at the crown, fading down to the foot" } },
    elements: (p) => N(p.rays),
    // Rays up to 22 px wide hang `height` above a foot that waves by `wave`; blur 4.
    // The blur over the curtain's box; the rays overlap, so their gradients
    // cost by their own area (up to 22 px wide and `height` tall each).
    raster: (p) => COST.blur * blurBox(span(p.from, p.to) * 1920 + 22, N(p.height) + 2 * N(p.wave), 4) + COST.gradient * N(p.rays) * box(22, N(p.height)),
    extent: (p) => [span(p.from, p.to) * 1920 + 46, N(p.height) + 2 * N(p.wave) + 24],
    example: { type: "aurora", from: 0.3, to: 1.05, y: 0.48, wave: 90, height: 360, foot: "accent-2", crown: "accent", opacity: 0.55, rays: 150 },
    render: (p, e) => aurora(e.c, { x0: e.x(p.from), x1: e.x(p.to), y: e.y(p.y), amp: N(p.wave), height: N(p.height), colors: [e.color(p.foot), e.color(p.crown)], opacity: N(p.opacity), seed: e.seed + 1001, rays: N(p.rays), fade: p.fade === "down" ? "down" : "up" }),
  },
  {
    type: "water",
    help: "Water from height y down: a fill, plus a rippled mirror of every layer drawn so far (so it doubles the element and raster totals before it: put it before blurred layers where you can; at most 2 water layers).",
    cost: "moderate",
    params: { y: px("y", "horizon", "waterline"), color: col({ mix: ["horizon", "ground"], t: 0.55 }, "water color"), opacity: num(0, 1, 0.92, "water fill opacity"), mirror: num(0, 1, 0.45, "reflection opacity"), ripple: num(2, 40, 9, "ripple spacing, px") },
    // The ripple mask: one rect per 0.7 to 1.3 ripples over at most the
    // tallest design canvas (1200 at 16:10), so bound it at the 0.7 step.
    // The mirror itself is counted by the validator (it doubles the total).
    elements: (p) => 4 + (N(p.mirror) > 0 ? Math.ceil(1200 / (0.7 * N(p.ripple))) : 0),
    // The gradient fill below the waterline; a mirror adds its ripple mask
    // over the same region and the faded group it draws the copy in. The
    // copy itself is the validator's: it doubles the total before it.
    raster: (p) => COST.gradient * below(p.y) + (N(p.mirror) > 0 ? (COST.mask + COST.fill) * below(p.y) + COST.layer : 0),
    example: { type: "water", y: "horizon", mirror: 0.45, ripple: 9 },
    render: (p, e) => {
      const y = e.y(p.y)
      const id = linear(e.c, [[0, e.color(p.color), N(p.opacity) * 0.85], [1, e.color(p.color), N(p.opacity)]])
      return `<rect x="0" y="${f(y)}" width="${e.c.W}" height="${f(e.c.H - y)}" fill="url(#${id})"/>` + (N(p.mirror) > 0 ? reflection(e.c, { y, content: e.drawn, opacity: N(p.mirror), ripple: N(p.ripple), seed: e.seed + 1101 }) : "")
    },
  },
  {
    type: "waves",
    chars: 2200,
    help: "Graphic sine bands stacked toward the bottom, poster style.",
    cost: "free",
    params: { top: px("y", 0.68, "crest of the first band"), bottom: px("y", 0.95, "crest of the last band"), count: int(1, 10, 4, "bands"), amp: num(0, 200, 34, "wave height, px"), length: num(100, 2400, 760, "wavelength, px"), from: col({ mix: ["haze", "accent-2"], t: 0.4 }, "first band"), to: col("ground", "last band"), opacity: num(0, 1, 0.9, "opacity") },
    elements: (p) => N(p.count),
    raster: (p) => N(p.count) * COST.fill * landShare(p.top, 1.3 * N(p.amp) + 24),
    example: { type: "waves", top: 0.7, bottom: 0.95, count: 4, amp: 30, length: 800, from: "far", to: "ground" },
    render: (p, e) => {
      const n = N(p.count)
      const r = rng(e.seed + 1201)
      let svg = ""
      for (let i = 0; i < n; i++) {
        const t = n === 1 ? 1 : i / (n - 1)
        const base = e.y(p.top) + (e.y(p.bottom) - e.y(p.top)) * t
        const ph = r() * 6.28
        const L = N(p.length) * (0.8 + r() * 0.4)
        const line: Pt[] = []
        const ph2 = r() * 6.28
        const a = N(p.amp) * (0.7 + r() * 0.6)
        for (let x = -24; x <= e.c.W + 24; x += 12) line.push([x, base - a * (0.75 * Math.sin((x / L) * 6.283 + ph) + 0.25 * Math.sin((x / L) * 15.7 + ph2))])
        svg += land(e.c, line, resolveMix(e, p.from, p.to, t), ` opacity="${N(p.opacity)}"`)
      }
      return svg
    },
  },
  {
    type: "rings",
    help: "Concentric thin rings: ripples, orbits, signal.",
    cost: "free",
    params: { x: px("x", "focus", "center"), y: px("y", 0.5, "center"), r: num(4, 1600, 260, "first radius, px"), step: num(2, 400, 40, "radius step, px"), count: int(1, 40, 6, "rings"), width: num(0.5, 20, 1.5, "stroke, px"), color: col("paper", "color"), opacity: num(0, 1, 0.25, "opacity of the first ring (they fade out)") },
    elements: (p) => N(p.count),
    // A stroke covers its circumference times its width; its edges cross up to 4 per row.
    raster: (p) => {
      let cost = 0
      for (let i = 0; i < N(p.count); i++) {
        const r = N(p.r) + i * N(p.step)
        cost += COST.fill * clamp01((2 * Math.PI * r * N(p.width)) / (1920 * 1080)) + COST.edge * crossings(1, r)
      }
      return cost
    },
    extent: (p) => {
      const d = 2 * (N(p.r) + N(p.count) * N(p.step)) + N(p.width)
      return [d, d]
    },
    example: { type: "rings", x: "focus", y: 0.5, r: 300, step: 44, count: 7, color: "paper", opacity: 0.3 },
    render: (p, e) => {
      let svg = ""
      for (let i = 0; i < N(p.count); i++)
        svg += `<circle cx="${f(e.x(p.x))}" cy="${f(e.y(p.y))}" r="${f(N(p.r) + i * N(p.step))}" fill="none" stroke="${e.color(p.color)}" stroke-width="${N(p.width)}" opacity="${f(N(p.opacity) * (1 - i / (N(p.count) + 1)) * 100) / 100}"/>`
      return svg
    },
  },
  {
    type: "pattern",
    help: "Dots or hatching over the whole canvas or below a height, fading toward one edge: print texture.",
    cost: "cheap",
    params: { kind: { kind: "enum", options: ["dots", "hatch"], default: "dots", help: "dot grid or parallel lines" }, step: num(4, 120, 28, "spacing, px"), size: num(0.3, 30, 1.2, "dot radius or line width, px"), angle: num(0, 180, 45, "hatch angle, degrees"), color: col("ink", "color"), opacity: num(0, 1, 0.12, "opacity"), below: px("y", 0, "only below this height"), fade: { kind: "enum", options: ["none", "up", "down", "center"], default: "none", help: "fade the pattern out" } },
    elements: () => 2,
    // A fade is a mask over the whole canvas holding a gradient.
    raster: (p) => COST.pattern * below(p.below) + (p.fade !== "none" ? COST.mask + COST.gradient : 0),
    example: { type: "pattern", kind: "dots", step: 28, size: 1.4, color: "ink", opacity: 0.1, fade: "center" },
    render: (p, e) => {
      const c = e.c
      const id = p.kind === "hatch" ? hatchPattern(c, N(p.step), N(p.angle), e.color(p.color), N(p.size)) : dotPattern(c, N(p.step), N(p.size), e.color(p.color))
      const y0 = e.y(p.below)
      let mask = ""
      if (p.fade !== "none") {
        const m = c.uid("m")
        const g =
          p.fade === "center"
            ? `<radialGradient id="${m}g" cx="0.5" cy="0.4" r="0.7"><stop offset="0" stop-color="#fff"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient>`
            : `<linearGradient id="${m}g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity="${p.fade === "up" ? 0 : 1}"/><stop offset="1" stop-color="#fff" stop-opacity="${p.fade === "up" ? 1 : 0}"/></linearGradient>`
        c.defs.push(`${g}<mask id="${m}"><rect width="${c.W}" height="${f(c.H)}" fill="url(#${m}g)"/></mask>`)
        mask = ` mask="url(#${m})"`
      }
      return `<rect x="0" y="${f(y0)}" width="${c.W}" height="${f(c.H - y0)}" fill="url(#${id})" opacity="${N(p.opacity)}"${mask}/>`
    },
  },
  {
    type: "texture",
    help: "A noise texture (paper fiber, rock grain, ink bleed) over the canvas or below a height.",
    cost: "moderate",
    params: { scale: num(0.002, 0.9, 0.6, "noise frequency: small = big blotches"), stretch: num(0.1, 10, 1, "horizontal / vertical stretch (> 1 streaks horizontally)"), color: col("ink", "tint"), opacity: num(0, 1, 0.08, "opacity"), below: px("y", 0, "only below this height") },
    elements: () => 2,
    // The noise is computed over the whole canvas even when clipped below a height.
    raster: (p) => COST.noise + (typeof p.below === "number" && p.below > 0 ? COST.layer * below(p.below) : 0),
    example: { type: "texture", scale: 0.02, stretch: 4, color: "haze", opacity: 0.12, below: 0.55 },
    render: (p, e) => {
      const y0 = e.y(p.below)
      return noiseTexture(e.c, { freq: N(p.scale), color: e.color(p.color), opacity: N(p.opacity), seed: (e.seed % 997) + 1, clip: y0 > 0 ? `<rect x="0" y="${f(y0)}" width="${e.c.W}" height="${f(e.c.H - y0)}"/>` : undefined, stretch: N(p.stretch) === 1 ? undefined : [1 / Math.sqrt(N(p.stretch)), Math.sqrt(N(p.stretch))] })
    },
  },
  {
    type: "shadowed",
    help: "Give the previous layer a soft drop shadow (lifts a silhouette off what is behind it).",
    cost: "moderate",
    params: { blur: num(0, 60, 18, "softness, px"), dy: num(-40, 80, 10, "offset down, px"), color: col("black", "shadow color"), opacity: num(0, 1, 0.4, "opacity") },
    elements: () => 1,
    // The shadow filters the previous layer's box, grown by the blur (3 std
    // a side) and the offset; a previous layer with no extent (land, fields,
    // another shadow) is the whole canvas.
    raster: (p, previous) => {
      const prim = previous && typeof previous.type === "string" ? PRIMITIVE_BY_TYPE.get(previous.type) : undefined
      const e = prim?.extent?.(previous!)
      if (!e || !e.every(Number.isFinite)) return COST.shadow
      return COST.shadow * blurBox(e[0], e[1] + Math.abs(N(p.dy)), N(p.blur))
    },
    example: { type: "shadowed", blur: 16, dy: 8, opacity: 0.35 },
    render: (p, e) => `<g filter="url(#${softShadow(e.c, N(p.blur), N(p.dy), e.color(p.color), N(p.opacity))})">${e.previous}</g>`,
  },
  SKYLINE,
  BRIDGE,
  ROOFTOP,
  ...GL_PRIMITIVES,
  ...STYLE_PRIMITIVES,
  ...FILTER_PRIMITIVES,
  SCENE3D_PRIMITIVE,
]

/** Mix between two color refs at t. */
function resolveMix(e: Env, a: unknown, b: unknown, t: number): string {
  const ca = e.color(a)
  const cb = e.color(b)
  return t === 0 ? ca : t === 1 ? cb : mixHex(ca, cb, t)
}
// Small local sRGB mix for bands (OKLab via palette would need roles).
function mixHex(a: string, b: string, t: number): string {
  const pa = parseInt(a.slice(1), 16)
  const pb = parseInt(b.slice(1), 16)
  const ch = (s: number) => Math.round(((pa >> s) & 255) * (1 - t) + ((pb >> s) & 255) * t)
  return `#${((1 << 24) | (ch(16) << 16) | (ch(8) << 8) | ch(0)).toString(16).slice(1)}`
}

export const PRIMITIVE_BY_TYPE: ReadonlyMap<string, Primitive> = new Map(CATALOG.map((p) => [p.type, p]))

/**
 * The focal-subject primitives, as messages name them: "sun, crescent, ...,
 * bridge". The shader is one only with program grooves, so each message
 * names it after the list.
 */
export const SUBJECT_TYPES = CATALOG.filter((p) => p.subject && p.type !== "shader").map((p) => p.type).join(", ")

/** Whether a layer is a focal subject: its primitive's flag, or its rule for that layer (a tower is not). */
export function isSubject(prim: Primitive | undefined, layer: Params): boolean {
  if (!prim) return false
  return typeof prim.subject === "function" ? prim.subject(layer) : prim.subject === true
}

