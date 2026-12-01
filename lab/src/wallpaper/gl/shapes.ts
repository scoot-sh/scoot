// The terrain3d layer's land shapes: what `shape` names and the params each
// one owns. "mountains" (the default) is the original land and has no
// params of its own: a mountains layer carries no shape params, its job has
// no `shape` key, and terrain.ts builds it with the original code, so its
// mesh, spec hash and job key are what they were before shapes existed.
//
//   dunes: crests across the wind, a long windward rise and a steep slip
//     face, bent into crescents where they run low, with ripples on top.
//   mesas: the mountains' land cut flat above `cap` and stepped into
//     `terraces` with cliffs between them; the shader bands the cliffs
//     into `strata`.
//   snowfield: smooth, low-gain land stretched along the wind and flattened
//     into a plateau; the shader lays snow on every gentle slope and tints
//     the hollows toward `low`.
//
// Pure and DOM-free: the catalog, the validator, terrain.ts and Node import it.

export type Shape = "mountains" | "dunes" | "mesas" | "snowfield"
export const SHAPES: readonly Shape[] = ["mountains", "dunes", "mesas", "snowfield"]

/** Each shape param, the shapes it belongs to, and its value when a spec leaves it out. */
export const SHAPE_PARAMS = {
  wind: { shapes: ["dunes", "snowfield"], default: 20 },
  wavelength: { shapes: ["dunes"], default: 9 },
  crest: { shapes: ["dunes"], default: 0.7 },
  terraces: { shapes: ["mesas"], default: 5 },
  ledge: { shapes: ["mesas"], default: 0.3 },
  cap: { shapes: ["mesas"], default: 0.45 },
  strata: { shapes: ["mesas"], default: 9 },
} as const satisfies Record<string, { shapes: readonly Exclude<Shape, "mountains">[]; default: number }>

export type ShapeParam = keyof typeof SHAPE_PARAMS

/**
 * amp when a spec leaves it out, by shape: 9 for mountains and mesas (as
 * before shapes existed), lower for dunes (1.8: the default wavelength, 9,
 * is 5 times it, so the slip face keeps the angle of repose; see slipShare)
 * and a snowfield (3.5: calm drifts).
 */
export const SHAPE_AMP: Record<Shape, number> = { mountains: 9, dunes: 1.8, mesas: 9, snowfield: 3.5 }
export const SHAPE_KEYS = Object.keys(SHAPE_PARAMS) as ShapeParam[]

/** A shape param's help suffix: which shapes use it, and its value when left out. */
export const shapeNote = (k: ShapeParam) => `${SHAPE_PARAMS[k].shapes.join(" and ")} only; left out: ${SHAPE_PARAMS[k].default}`

const quoted = (xs: readonly string[]) => xs.map((s) => `"${s}"`).join(" or ")

/**
 * The refusal of shape params a layer's shape does not use (its catalog
 * `check`, on the normalized params). A shape param the spec left out is
 * never filled in, so one present here was named.
 */
export function checkShape(p: Record<string, unknown>): string | null {
  const shape = (p.shape ?? "mountains") as Shape
  const wrong = SHAPE_KEYS.filter((k) => Object.prototype.hasOwnProperty.call(p, k) && !(SHAPE_PARAMS[k].shapes as readonly Shape[]).includes(shape))
  if (!wrong.length) return null
  // Group by the shapes that would take them, so the fix is one sentence.
  const groups = new Map<string, ShapeParam[]>()
  for (const k of wrong) {
    const g = quoted(SHAPE_PARAMS[k].shapes)
    groups.set(g, [...(groups.get(g) ?? []), k])
  }
  const parts = [...groups].map(([g, ks]) => `${ks.join(", ")} ${ks.length > 1 ? "need" : "needs"} shape ${g}`)
  return `${parts.join("; ")} (this layer's shape is "${shape}")`
}

/** A shape's land, resolved: absent for mountains (the job has no `shape` key). */
export type TerrainShape =
  | { kind: "dunes"; wind: number; wavelength: number; crest: number }
  | { kind: "mesas"; terraces: number; ledge: number; cap: number; strata: number }
  | { kind: "snowfield"; wind: number }

/** A normalized layer's shape, or undefined for mountains. Params left out take their defaults. */
export function resolveShape(p: Record<string, unknown>): TerrainShape | undefined {
  const shape = (p.shape ?? "mountains") as Shape
  const v = (k: ShapeParam) => (typeof p[k] === "number" ? (p[k] as number) : SHAPE_PARAMS[k].default)
  switch (shape) {
    case "dunes":
      return { kind: "dunes", wind: v("wind"), wavelength: v("wavelength"), crest: v("crest") }
    case "mesas":
      return { kind: "mesas", terraces: v("terraces"), ledge: v("ledge"), cap: v("cap"), strata: v("strata") }
    case "snowfield":
      return { kind: "snowfield", wind: v("wind") }
    default:
      return undefined
  }
}

/** How the shapes work, for an agent (lab.describeCatalog().shapes). */
export const TERRAIN_SHAPE_HELP =
  'terrain3d "shape" picks the land. "mountains" (the default) is ridged noise; ridged shapes it. "dunes": crests across the wind (wind: the direction it blows from, degrees from straight ahead, like azimuth), wavelength world units apart, each a long windward rise and a steep slip face (crest: how sharp the brink is), bent into crescents where they run low, with ripples (octaves); amp is the tallest crest (left out: 1.8); keep wavelength above about 5 times amp or the slip face cannot keep the angle of repose and the dune turns symmetric. "mesas": the mountains\' land cut flat above cap (a share of its height: lower gives more and broader caps) and stepped into terraces with cliffs (ledge: the share of each step that is cliff), amp the height of the caps; the cliffs are banded into strata colors from low, high and line. "snowfield": smooth, low-gain land stretched along the wind and flattened into a plateau, snow (snow, or high when snow is none) on every gentle slope, the hollows tinted toward low (a blue role: pairs with hour "blue"), steep scarps toward high; amp (left out: 3.5) 2 to 5 keeps it calm. Each shape param is refused for a shape that does not use it. Every shape takes plains, valley, the hours, shadows and fog.'

// --- the height functions ------------------------------------------------------------

/**
 * Per-row context terrain.ts hands a shape's height: the row's distance
 * from the camera and the spacing between its vertices (the larger of row
 * to row and column to column), which band-limits detail the grid cannot
 * hold (ripples, far terraces) instead of letting it alias into noise.
 */
export interface Row {
  dist: number
  spacing: number
  /** The plains' flattening and the valley's carve at this vertex (terrain.ts). */
  rise: number
  carve: number
}

type Noise = (x: number, y: number) => number
/** A height at world (x, z) in this row. */
export type HeightFn = (x: number, z: number, row: Row) => number

const smooth = (a: number, b: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)))
  return t * t * (3 - 2 * t)
}

/**
 * A dune's profile over one wavelength, d in 0..1 from trough to trough
 * (downwind): a windward rise over 1 - slip of it, then the slip face over
 * `slip`. At crest 0 both sides are smoothsteps (a rounded crest); toward 1
 * the rise steepens into the brink (t^2) and the slip face drops from it
 * ((1-t)^2), a sharp crest over a soft toe. Continuous: 0 at both troughs,
 * 1 at the crest.
 */
export function duneProfile(d: number, crest: number, slip: number): number {
  const r = 1 - slip
  if (d < r) {
    const t = d / r
    const s = t * t * (3 - 2 * t)
    return s + (t * t - s) * crest
  }
  const t = (d - r) / slip
  const s = 1 - t * t * (3 - 2 * t)
  return s + ((1 - t) * (1 - t) - s) * crest
}

/** The steepest a slip face stands (rise over run: sand's angle of repose, about 37 degrees). */
export const REPOSE = 0.75
/** The share of a wavelength a slip face spans, at least and at most (at most: a symmetric dune). */
const SLIP_MIN = 0.06
const SLIP_MAX = 0.5

/**
 * The share of a wavelength a dune `height` tall needs for its slip face to
 * stand no steeper than REPOSE: the profile's steepest slope is 1.5 (a
 * smoothstep) to 2 (crest 1) per unit of d. A dune too tall for its
 * wavelength stays steeper (SLIP_MAX), symmetric.
 */
export function slipShare(height: number, lambda: number, crest: number): number {
  return Math.min(SLIP_MAX, Math.max(SLIP_MIN, ((1.5 + 0.5 * crest) * height) / (REPOSE * lambda)))
}

/**
 * Terraces of a height h in 0..1: k flat steps (k levels up to 1), each
 * ending in a cliff over the last `ledge` of it. Continuous, and 1 at 1.
 */
export function terrace(h: number, k: number, ledge: number): number {
  const x = h * k
  const f = Math.floor(x)
  return (f + smooth(1 - ledge, 1, x - f)) / k
}

/** The dunes' tent filter's tap spacing, in grid steps. */
const DUNE_FILTER = 1

/** min(a, b), rounded where they are within k of each other (a polynomial smooth minimum); exactly min(a, b) at k 0. */
export function smoothMin(a: number, b: number, k: number): number {
  if (!(k > 0)) return Math.min(a, b)
  const h = Math.max(k - Math.abs(a - b), 0) / k
  return Math.min(a, b) - (h * h * k) / 4
}

/** x into 0..1. */
const wrap = (x: number) => x - Math.floor(x)

/** How much of a detail of size `size` the grid can hold at `spacing`: 1 under a third of it, 0 past 0.7. */
const held = (spacing: number, size: number) => 1 - smooth(0.33, 0.7, spacing / size)

/**
 * A shape's height function. `land` is the mountains' field (fbm mixed
 * with ridged noise, about 0..1), which mesas terrace; `gradient` makes a
 * seeded noise (terrain.ts's), from the layer's seed.
 */
export function shapeHeight(
  shape: TerrainShape,
  job: { seed: number; amp: number; scale: number; octaves: number },
  land: (sx: number, sz: number) => number,
  gradient: (seed: number) => Noise,
): HeightFn {
  const { amp, scale, octaves } = job
  switch (shape.kind) {
    case "dunes": {
      const field = gradient(job.seed + 7121)
      const wander = gradient(job.seed + 3307)
      const ripple = gradient(job.seed + 5519)
      const lambda = shape.wavelength
      const w = (shape.wind * Math.PI) / 180
      // Downwind: away from where the wind blows from (sin w, -cos w).
      const dx = -Math.sin(w)
      const dz = Math.cos(w)
      const crest = shape.crest
      // Ripples: a few wavelengths across each crest's back, a fixed share of its height.
      const rippleSize = lambda / 9
      return (x, z, row) => {
        const u = x * dx + z * dz
        const v = -x * dz + z * dx
        // How tall the dunes run here: low between crescents, full in a dune sea.
        const a = 0.15 + 0.85 * smooth(-0.45, 0.4, field(v / (lambda * 2.4), u / (lambda * 5.1)))
        // Low dunes travel faster, so their crests run ahead downwind into
        // the horns of a crescent; a slow wander bends the rest.
        const shift = 0.85 * (1 - a) + 0.45 * wander(v / (lambda * 3.7) + 7.3, u / (lambda * 6.3))
        const phase = u / lambda - shift
        const slip = slipShare(amp * a * row.rise * row.carve, lambda, crest)
        // The profile tent-filtered over two grid steps each side (five
        // taps): a brink sharper than the grid zigzags from column to column
        // wherever a crest crosses the grid at a slant.
        const d = phase - Math.floor(phase)
        const step = Math.min((DUNE_FILTER * row.spacing) / lambda, 0.2)
        const dune =
          (a / 9) *
          (duneProfile(wrap(d - 2 * step), crest, slip) +
            2 * duneProfile(wrap(d - step), crest, slip) +
            3 * duneProfile(d, crest, slip) +
            2 * duneProfile(wrap(d + step), crest, slip) +
            duneProfile(wrap(d + 2 * step), crest, slip))
        // Ripples across the wind, band-limited: each octave fades out where the grid cannot hold it.
        let rip = 0
        let size = rippleSize
        let ra = 1
        for (let i = 0; i < octaves; i++) {
          const k = held(row.spacing, size)
          if (k <= 0) break
          rip += ra * k * ripple(v / (size * 4) + i * 17.3, u / size)
          size *= 0.5
          ra *= 0.5
        }
        return amp * (dune + 0.025 * rip) * row.rise * row.carve
      }
    }
    case "mesas": {
      const { terraces: k, ledge, cap } = shape
      return (x, z, row) => {
        const m = land(x / scale, z / scale)
        // The land as mountains shapes it, cut flat at cap and scaled so the
        // caps stand at 1. The rim is rounded over about three grid steps
        // (the land climbs about 1 / (scale cap) a unit): a sharper one pleats.
        const h = smoothMin((Math.max(0, m) ** 1.6 * row.rise * row.carve) / cap, 1, Math.min(0.3, (3 * row.spacing) / (scale * cap)))
        // A cliff narrower than three grid steps pleats along its rim: widen
        // it there. Terraces fade into the plain land where a whole step is
        // too narrow for the grid (no stair noise far away). h climbs about
        // 1 / (scale cap) a unit, so a step (1 / k of it) spans scale cap / k.
        const tread = (scale * cap) / k
        const cliff = Math.min(1, Math.max(ledge, (3 * row.spacing) / tread))
        const t = held(row.spacing, tread)
        return amp * (h + (terrace(h, k, cliff) - h) * t)
      }
    }
    case "snowfield": {
      const noise = gradient(job.seed + 6653)
      const w = (shape.wind * Math.PI) / 180
      const dx = -Math.sin(w)
      const dz = Math.cos(w)
      // e^-3: the plateau's normalization (it reaches 1 at a field of 1).
      const flat = 1 / (1 - Math.exp(-3))
      return (x, z, row) => {
        // Stretched along the wind: drifts twice as long as they are wide.
        const u = (x * dx + z * dz) / (scale * 2)
        const v = (-x * dz + z * dx) / scale
        // Low gain (0.35): each octave adds a third of the last, so the land stays smooth.
        let s = 0
        let a = 1
        let norm = 0
        let pu = u
        let pv = v
        for (let i = 0; i < octaves; i++) {
          s += a * (noise(pu, pv) * 0.5 + 0.5)
          norm += a
          const nu = 1.6 * pu + 1.2 * pv + 13.1
          const nv = -1.2 * pu + 1.6 * pv + 7.7
          pu = nu
          pv = nv
          a *= 0.35
        }
        const m = s / norm
        // Flattened toward a plateau: the highs compress, the hollows stay soft.
        const plateau = (1 - Math.exp(-3 * m)) * flat
        return amp * plateau * row.rise * row.carve
      }
    }
  }
}

/** Noise evaluations a shape's vertex costs (the cost model's unit), given octaves and ridged. */
export function shapeNoiseEvals(shape: Shape, octaves: number, ridged: number): number {
  switch (shape) {
    // The amplitude field and the wander, then at most `octaves` ripple octaves.
    case "dunes":
      return 2 + octaves
    case "snowfield":
      return octaves
    // Mountains and mesas: the fbm, and the ridged fbm when it is mixed in.
    default:
      return octaves * (ridged > 0 ? 2 : 1)
  }
}
