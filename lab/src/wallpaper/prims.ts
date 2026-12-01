// Drawing primitives. Each takes the context and options and returns SVG
// markup (registering any gradients, patterns or filters it needs in
// `c.defs`). Scenes are compositions of these; nothing here knows a look.

import { mixOklab } from "../tokens/color.ts"
import { blurFilter, f, fbm1, linear, pts, radial, rng, type Ctx, type Pt } from "./svg.ts"

// --- fields -------------------------------------------------------------------

/** The whole canvas filled with a vertical gradient of `stops` ([offset, color]). */
export function sky(c: Ctx, stops: readonly (readonly [number, string])[]): string {
  return `<rect width="${c.W}" height="${f(c.H)}" fill="url(#${linear(c, stops)})"/>`
}

/** A soft radial light: no filter, so it costs nothing to render. */
export function glow(c: Ctx, x: number, y: number, rx: number, color: string, opacity: number, ry = rx): string {
  const id = radial(c, [
    [0, color, opacity],
    [0.35, color, opacity * 0.55],
    [0.7, color, opacity * 0.16],
    [1, color, 0],
  ])
  return `<ellipse cx="${f(x)}" cy="${f(y)}" rx="${f(rx)}" ry="${f(ry)}" fill="url(#${id})"/>`
}

/** A blurred ellipse: the building block of mesh-like color fields. */
export function blob(c: Ctx, x: number, y: number, rx: number, ry: number, color: string, opacity: number, blur = 160): string {
  return `<ellipse cx="${f(x)}" cy="${f(y)}" rx="${f(rx)}" ry="${f(ry)}" fill="${color}" opacity="${opacity}" filter="url(#${blurFilter(c, blur)})"/>`
}

/**
 * A thin wisp of steam or smoke rising from (x, y): `strands` tapered
 * ribbons, each swaying side to side as it climbs `height` px and drifting
 * a little, faded out toward its top (a gradient over its own box) and
 * softened by one shared blur.
 */
export function wisp(c: Ctx, o: { x: number; y: number; height: number; sway: number; width: number; strands: number; color: string; opacity: number; blur: number; seed: number }): string {
  const r = rng(o.seed)
  const grad = linear(c, [
    [0, o.color, 0],
    [0.45, o.color, 0.55],
    [0.85, o.color, 1],
    [1, o.color, 0.2],
  ])
  const steps = 24
  let d = ""
  for (let s = 0; s < o.strands; s++) {
    const phase = r() * Math.PI * 2
    const turns = 1.1 + r() * 0.8
    const drift = (r() * 2 - 1) * o.sway * 0.6
    const h = o.height * (0.7 + 0.3 * r())
    const x0 = o.x + (r() * 2 - 1) * o.width
    const w = o.width * (0.6 + 0.5 * r())
    const left: Pt[] = []
    const right: Pt[] = []
    for (let i = 0; i <= steps; i++) {
      const t = i / steps
      // The sway grows as it climbs; the ribbon swells, then thins to a thread.
      const cx = x0 + drift * t + o.sway * t * Math.sin(phase + t * turns * Math.PI * 2)
      const cy = o.y - h * t
      const half = (w / 2) * (0.35 + 0.9 * Math.sin(Math.PI * Math.min(1, t * 1.4))) * (1 - 0.6 * t) + 0.15
      left.push([cx - half, cy])
      right.push([cx + half, cy])
    }
    d += `M${pts(left).replace(/ /g, "L")}L${pts(right.reverse()).replace(/ /g, "L")}Z`
  }
  const blur = o.blur > 0 ? ` filter="url(#${blurFilter(c, o.blur)})"` : ""
  return `<path d="${d}" fill="url(#${grad})" opacity="${o.opacity}"${blur}/>`
}

// --- land ---------------------------------------------------------------------

export interface RidgeOpts {
  seed: number
  base: number
  amp: number
  /** Feature size in px: larger is smoother. */
  scale?: number
  step?: number
  octaves?: number
  /** Extra upward lift as a function of x (to raise a peak somewhere). */
  lift?: (x: number) => number
}

/** A ridgeline as points from just past the left edge to just past the right. */
export function ridgePoints(c: Ctx, o: RidgeOpts): Pt[] {
  const n = fbm1(o.seed, o.octaves ?? 5, 0.5)
  const scale = o.scale ?? 420
  const step = o.step ?? 8
  const out: Pt[] = []
  for (let x = -24; x <= c.W + 24; x += step) out.push([x, o.base - o.amp * n(x / scale) - (o.lift?.(x) ?? 0)])
  return out
}

/** Height of a ridgeline at `x` (linear between its points). */
export function ridgeAt(line: readonly Pt[], x: number): number {
  for (let i = 1; i < line.length; i++) {
    const [x1, y1] = line[i]!
    const [x0, y0] = line[i - 1]!
    if (x1 >= x) return y0 + ((y1 - y0) * (x - x0)) / Math.max(1e-6, x1 - x0)
  }
  return line[line.length - 1]![1]
}

/** A ridgeline closed down to the bottom edge. */
export function land(c: Ctx, line: readonly Pt[], fill: string, extra = ""): string {
  return `<polygon points="${pts(line)} ${c.W + 24},${f(c.H + 24)} -24,${f(c.H + 24)}" fill="${fill}"${extra}/>`
}

export interface LayersOpts {
  seed: number
  count: number
  /** Base height of the farthest and the nearest layer. */
  top: number
  bottom: number
  far: string
  near: string
  /** Color of the air: far layers are mixed toward it. */
  haze: string
  amp: number
  ampGrowth?: number
  scale?: number
  /** Mist band above each layer, 0..1 opacity. */
  mist?: number
  lift?: (x: number, i: number) => number
}

/**
 * Receding ridgelines with atmospheric perspective: each farther layer is
 * lighter toward the haze color, smoother and lower in contrast, with a
 * band of mist lying in front of it. Returns the markup and every line, far
 * to near, for placing things on them.
 */
export function ridgeLayers(c: Ctx, o: LayersOpts): { svg: string; lines: Pt[][] } {
  const lines: Pt[][] = []
  let svg = ""
  for (let i = 0; i < o.count; i++) {
    const t = o.count === 1 ? 1 : i / (o.count - 1)
    const base = o.top + (o.bottom - o.top) * t
    const amp = o.amp * (1 + (o.ampGrowth ?? 0.4) * t)
    const line = ridgePoints(c, { seed: o.seed + i * 101, base, amp, scale: (o.scale ?? 460) * (1.25 - 0.45 * t), lift: o.lift ? (x) => o.lift!(x, i) : undefined })
    lines.push(line)
    const color = mixOklab(o.far, o.near, t)
    svg += land(c, line, color)
    if (o.mist && i < o.count - 1) {
      // Mist lies on this layer: clear at its peaks, full at its base, and
      // the rect runs to the bottom so the next layer covers its lower part.
      const top = Math.min(...line.map((p) => p[1]))
      const k = Math.min(0.98, Math.max(0.02, (base - top) / Math.max(1, c.H - top)))
      const id = linear(c, [
        [0, o.haze, 0],
        [k, o.haze, o.mist * (1 - t * 0.6)],
        [1, o.haze, o.mist * (1 - t * 0.6)],
      ])
      svg += `<rect x="0" y="${f(top - 10)}" width="${c.W}" height="${f(c.H - top + 10)}" fill="url(#${id})"/>`
    }
  }
  return { svg, lines }
}

/**
 * A faceted peak lit from one side: a jagged outline split by a spine into
 * a lit face and a shadow face, plus snow streaks. `light` is "left" or
 * "right" (where the sun is).
 */
export function facetedPeak(
  c: Ctx,
  o: { x: number; peakY: number; baseY: number; halfW: number; seed: number; lit: string; shadow: string; snow?: string; light?: "left" | "right" },
): string {
  const r = rng(o.seed)
  const steps = 14
  // Outline: jagged near the summit, settling into long slopes below.
  const edge = (sign: number): Pt[] => {
    const out: Pt[] = []
    for (let i = 0; i <= steps; i++) {
      const t = i / steps
      const jag = (1 - t) ** 0.7 * 22
      const y = o.peakY + (o.baseY - o.peakY) * t ** 1.15
      out.push([o.x + sign * o.halfW * t ** 0.95 + (r() - 0.5) * jag, y + (r() - 0.5) * jag * 1.2])
    }
    return out
  }
  const left = edge(-1)
  const right = edge(1)
  left[0] = right[0] = [o.x, o.peakY]
  const dir = o.light === "right" ? -1 : 1
  const spineAt = (k: number, wobble: number): Pt[] => {
    const out: Pt[] = []
    for (let i = 0; i <= steps; i++) {
      const t = i / steps
      out.push([o.x + dir * o.halfW * k * t + (r() - 0.5) * wobble * t, o.peakY + (o.baseY - o.peakY) * t])
    }
    out[0] = [o.x, o.peakY]
    return out
  }
  const spine = spineAt(0.2, 40)
  // A secondary ridge on the lit face splits it into a bright and a softer plane.
  const ridge2 = spineAt(-0.45, 60)
  const litSide = o.light === "right" ? right : left
  const darkSide = o.light === "right" ? left : right
  const litTop = mixOklab(o.lit, "#ffffff", 0.18)
  const gLit = linear(c, [[0, litTop], [1, o.lit]])
  const gSoft = linear(c, [[0, mixOklab(o.lit, o.shadow, 0.1)], [1, mixOklab(o.lit, o.shadow, 0.28)]])
  const gDark = linear(c, [[0, mixOklab(o.shadow, o.lit, 0.08)], [1, mixOklab(o.shadow, "#000000", 0.12)]])
  let svg = `<polygon points="${pts([...litSide, ...[...ridge2].reverse()])}" fill="url(#${gSoft})"/>`
  svg += `<polygon points="${pts([...ridge2, ...[...spine].reverse()])}" fill="url(#${gLit})"/>`
  svg += `<polygon points="${pts([...spine, ...[...darkSide].reverse()])}" fill="url(#${gDark})"/>`
  // Gullies on the shadow face: thin darker wedges.
  for (let k = 0; k < 5; k++) {
    const a = spine[2 + Math.floor(r() * (steps - 5))]!
    const len = 60 + r() * 140
    svg += `<polygon points="${pts([[a[0], a[1]], [a[0] + dir * (30 + r() * 60), a[1] + len], [a[0] + dir * (14 + r() * 20), a[1] + len * 0.9]])}" fill="${mixOklab(o.shadow, "#000000", 0.25)}" opacity="0.45"/>`
  }
  if (o.snow) {
    // Snow: a cap on the upper third and streaks down the lit planes.
    // The cap's lower edge zigzags between the outline and the far spine.
    const cap = Math.round(steps * 0.32)
    const capTop = (side: Pt[]) => side.slice(0, cap + 1)
    const a = litSide[cap]!
    const b = spine[cap]!
    const d = darkSide[Math.round(cap * 0.7)]!
    const zig: Pt[] = []
    for (let k = 1; k < 8; k++) {
      const t = k / 8
      zig.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t + (k % 2 ? -1 : 1) * (10 + r() * 22)])
    }
    const zig2: Pt[] = []
    for (let k = 1; k < 5; k++) {
      const t = k / 5
      zig2.push([b[0] + (d[0] - b[0]) * t, b[1] + (d[1] - b[1]) * t + (k % 2 ? -1 : 1) * (8 + r() * 16)])
    }
    const capPts: Pt[] = [...capTop(litSide), ...zig, b, ...zig2, ...darkSide.slice(0, Math.round(cap * 0.7) + 1).reverse()]
    svg += `<polygon points="${pts(capPts)}" fill="${o.snow}" opacity="0.5"/>`
    for (let k = 0; k < 9; k++) {
      const src = r() < 0.5 ? spine : ridge2
      const a = src[2 + Math.floor(r() * (steps * 0.6))]!
      const len = 30 + r() * 90
      const w = 2 + r() * 5
      const sx = a[0] - dir * (6 + r() * 26)
      svg += `<polygon points="${pts([[a[0], a[1]], [sx - dir * w, a[1] + len], [sx + dir * w, a[1] + len * 0.85]])}" fill="${o.snow}" opacity="${f(0.3 + r() * 0.35)}"/>`
    }
  }
  return svg
}

/**
 * A low-poly range: a coarse ridgeline triangulated down to a valley line,
 * facets alternating between two shades by their slope, optional crisp
 * edge highlight along the crest.
 */
export function lowpolyRange(
  c: Ctx,
  o: { seed: number; base: number; amp: number; step: number; light: string; dark: string; floor: string; edge?: string; edgeOpacity?: number; lift?: (x: number) => number },
): { svg: string; line: Pt[] } {
  const line = ridgePoints(c, { seed: o.seed, base: o.base, amp: o.amp, scale: 380, step: o.step, octaves: 3, lift: o.lift })
  const r = rng(o.seed + 7)
  let svg = land(c, line, o.floor)
  for (let i = 1; i < line.length; i++) {
    const [x0, y0] = line[i - 1]!
    const [x1, y1] = line[i]!
    const vy = Math.max(y0, y1) + 60 + r() * 90
    const vx = (x0 + x1) / 2 + (r() - 0.5) * o.step * 0.6
    const up = y1 < y0
    svg += `<polygon points="${pts([[x0, y0], [x1, y1], [vx, vy]])}" fill="${up ? o.light : o.dark}"/>`
    // A second facet below, to break the floor into planes.
    svg += `<polygon points="${pts([[x0, y0], [vx, vy], [x0 - o.step * 0.3, vy + 70]])}" fill="${up ? o.dark : o.light}" opacity="0.55"/>`
  }
  if (o.edge) svg += `<polyline points="${pts(line)}" fill="none" stroke="${o.edge}" stroke-width="1.5" stroke-linejoin="round" opacity="${o.edgeOpacity ?? 0.5}"/>`
  return { svg, line }
}

/** Dunes or rolling ground: smooth bands with ripple lines. */
export function dunes(c: Ctx, o: { seed: number; base: number; amp: number; fill: string; ripple?: string; ripples?: number }): { svg: string; line: Pt[] } {
  const line = ridgePoints(c, { seed: o.seed, base: o.base, amp: o.amp, scale: 700, step: 16, octaves: 2 })
  let svg = land(c, line, o.fill)
  if (o.ripple) {
    for (let k = 1; k <= (o.ripples ?? 4); k++) {
      const off = k * k * 9 + 6
      svg += `<polyline points="${pts(line.map(([x, y]) => [x, y + off + Math.sin(x / 90 + k) * 3]))}" fill="none" stroke="${o.ripple}" stroke-width="${f(1 + k * 0.4)}" opacity="${f(0.5 - k * 0.07)}"/>`
    }
  }
  return { svg, line }
}

// --- sky objects ----------------------------------------------------------------

export interface DiscOpts {
  x: number
  y: number
  r: number
  /** Top and bottom fill. */
  fill: [string, string]
  halo?: { r: number; color: string; opacity: number }
  /** Horizontal cuts across the lower half, growing thicker downward. */
  bands?: { count: number; from?: number; color?: string }
  /** Dots over the disc, like a print. */
  halftone?: { color: string; step: number; opacity: number }
}

/** A sun or moon: disc with a gradient, halo, optional bands and halftone. */
export function disc(c: Ctx, o: DiscOpts): string {
  let svg = ""
  if (o.halo) svg += glow(c, o.x, o.y, o.halo.r, o.halo.color, o.halo.opacity)
  const g = linear(c, [
    [0, o.fill[0]],
    [1, o.fill[1]],
  ])
  let mask = ""
  if (o.bands) {
    const id = c.uid("m")
    const from = o.bands.from ?? 0.15
    let cuts = ""
    for (let k = 0; k < o.bands.count; k++) {
      const t = from + ((1 - from) * k) / o.bands.count
      const h = 2 + k * (o.r * 0.028)
      cuts += `<rect x="${f(o.x - o.r - 2)}" y="${f(o.y + o.r * t * 2 - o.r)}" width="${f(o.r * 2 + 4)}" height="${f(h)}" fill="#000"/>`
    }
    c.defs.push(`<mask id="${id}" maskUnits="userSpaceOnUse" x="0" y="0" width="${c.W}" height="${f(c.H)}"><rect width="${c.W}" height="${f(c.H)}" fill="#fff"/>${cuts}</mask>`)
    mask = ` mask="url(#${id})"`
  }
  svg += `<circle cx="${f(o.x)}" cy="${f(o.y)}" r="${f(o.r)}" fill="url(#${g})"${mask}/>`
  if (o.halftone) {
    const clip = c.uid("cp")
    c.defs.push(`<clipPath id="${clip}"><circle cx="${f(o.x)}" cy="${f(o.y)}" r="${f(o.r)}"/></clipPath>`)
    svg += `<g clip-path="url(#${clip})">${halftone(c, { cx: o.x - o.r * 0.3, cy: o.y - o.r * 0.3, reach: o.r * 2.2, step: o.halftone.step, maxR: o.halftone.step * 0.42, color: o.halftone.color, invert: true, box: [o.x - o.r, o.y - o.r, o.x + o.r, o.y + o.r] })}</g>`.replace("<g ", `<g opacity="${o.halftone.opacity}" `)
  }
  return svg
}

/** A crescent: a disc minus an offset disc. */
export function crescent(c: Ctx, x: number, y: number, r: number, color: string, phase = 0.32, glowColor?: string): string {
  const id = c.uid("m")
  c.defs.push(`<mask id="${id}"><rect x="${f(x - r * 2)}" y="${f(y - r * 2)}" width="${f(r * 4)}" height="${f(r * 4)}" fill="#fff"/><circle cx="${f(x + r * phase * 1.4)}" cy="${f(y - r * phase * 0.6)}" r="${f(r * 0.94)}" fill="#000"/></mask>`)
  return (glowColor ? glow(c, x, y, r * 4, glowColor, 0.22) : "") + `<circle cx="${f(x)}" cy="${f(y)}" r="${f(r)}" fill="${color}" mask="url(#${id})"/>`
}

/** Stars, denser and brighter toward the top of their region, never in `calm` (the bar band). */
export interface StarField {
  count: number
  y0: number
  y1: number
  maxR?: number
  seed: number
  calm?: number
  x0?: number
  x1?: number
}

/**
 * Visit the seeded star field: each star's position, depth in its band (`t`,
 * 0 at the top, denser there), whether it is one of the few big ones, and its
 * radius. Stars above `calm` are skipped. Dots (`stars`) and trails
 * (places/trails.ts) both walk this, so turning trails on keeps the field.
 */
export function eachStar(c: Ctx, o: StarField, visit: (x: number, y: number, t: number, big: boolean, rad: number) => void): void {
  const r = rng(o.seed)
  const x0 = o.x0 ?? 0
  const x1 = o.x1 ?? c.W
  for (let i = 0; i < o.count; i++) {
    const t = r() ** 1.6
    const y = o.y0 + (o.y1 - o.y0) * t
    if (o.calm !== undefined && y < o.calm) continue
    const x = x0 + (x1 - x0) * r()
    const big = r() > 0.94
    const rad = (big ? 1.6 : 0.6 + r() * 0.8) * ((o.maxR ?? 1.6) / 1.6)
    visit(x, y, t, big, rad)
  }
}

export function stars(c: Ctx, o: StarField & { color: string }): string {
  let svg = ""
  eachStar(c, o, (x, y, t, big, rad) => {
    svg += `<circle cx="${f(x)}" cy="${f(y)}" r="${f(rad)}" fill="${o.color}" opacity="${f((1 - t) * 0.6 + 0.2)}"/>`
    if (big) svg += `<path d="M${f(x - 6)} ${f(y)}H${f(x + 6)}M${f(x)} ${f(y - 6)}V${f(y + 6)}" stroke="${o.color}" stroke-width="0.6" opacity="0.5"/>`
  })
  return svg
}

/** Birds as two-stroke brush marks around a point. */
export function birds(_c: Ctx, o: { x: number; y: number; count: number; size: number; color: string; seed: number; spread?: number }): string {
  const r = rng(o.seed)
  let d = ""
  for (let i = 0; i < o.count; i++) {
    const x = o.x + (r() - 0.5) * (o.spread ?? 220)
    const y = o.y + (r() - 0.5) * (o.spread ?? 220) * 0.4
    const s = o.size * (0.6 + r() * 0.6)
    d += `M${f(x - s)} ${f(y - s * 0.2)}Q${f(x - s * 0.45)} ${f(y - s * 0.55)} ${f(x)} ${f(y)}Q${f(x + s * 0.45)} ${f(y - s * 0.6)} ${f(x + s)} ${f(y - s * 0.25)}`
  }
  return `<path d="${d}" fill="none" stroke="${o.color}" stroke-width="${f(o.size * 0.16)}" stroke-linecap="round"/>`
}

// --- texture --------------------------------------------------------------------

/**
 * Halftone dots on a grid inside `box`, sized by distance from (cx, cy):
 * largest at the center (or at the edge with `invert`).
 */
export function halftone(c: Ctx, o: { cx: number; cy: number; reach: number; step: number; maxR: number; color: string; invert?: boolean; box?: [number, number, number, number]; power?: number }): string {
  const [bx0, by0, bx1, by1] = o.box ?? [0, 0, c.W, c.H]
  let d = ""
  for (let y = by0 + o.step / 2; y < by1; y += o.step)
    for (let x = bx0 + o.step / 2; x < bx1; x += o.step) {
      const k = Math.min(1, Math.hypot(x - o.cx, y - o.cy) / o.reach)
      const rad = o.maxR * (o.invert ? k : 1 - k) ** (o.power ?? 1.4)
      if (rad > 0.5) d += `M${f(x - rad)} ${f(y)}a${f(rad)} ${f(rad)} 0 1 0 ${f(2 * rad)} 0a${f(rad)} ${f(rad)} 0 1 0 ${f(-2 * rad)} 0`
    }
  return `<path d="${d}" fill="${o.color}"/>`
}

/** A dot pattern; returns its id for `fill="url(#id)"`. */
export function dotPattern(c: Ctx, step: number, r: number, color: string, opacity = 1): string {
  const id = c.uid("p")
  c.defs.push(`<pattern id="${id}" width="${step}" height="${step}" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><circle cx="${step / 2}" cy="${step / 2}" r="${r}" fill="${color}" opacity="${opacity}"/></pattern>`)
  return id
}

/** A hatch pattern (parallel lines at `angle`); returns its id. */
export function hatchPattern(c: Ctx, spacing: number, angle: number, color: string, width = 1, opacity = 1): string {
  const id = c.uid("p")
  c.defs.push(`<pattern id="${id}" width="${spacing}" height="${spacing}" patternUnits="userSpaceOnUse" patternTransform="rotate(${angle})"><rect width="${width}" height="${spacing}" fill="${color}" opacity="${opacity}"/></pattern>`)
  return id
}

/**
 * A noise texture (feTurbulence) tinted `color` at `opacity`, clipped to
 * `clip` markup if given: paper fiber, rock grain, ink bleed.
 */
export function noiseTexture(c: Ctx, o: { freq: number; color: string; opacity: number; octaves?: number; seed: number; clip?: string; stretch?: [number, number] }): string {
  const id = c.uid("n")
  const { r, g, b } = hexRgb(o.color)
  c.defs.push(
    `<filter id="${id}" x="0" y="0" width="100%" height="100%" filterUnits="userSpaceOnUse"><feTurbulence type="fractalNoise" baseFrequency="${o.stretch ? `${o.freq * o.stretch[0]} ${o.freq * o.stretch[1]}` : o.freq}" numOctaves="${o.octaves ?? 3}" seed="${o.seed}" stitchTiles="stitch"/><feColorMatrix values="0 0 0 0 ${f3(r)}  0 0 0 0 ${f3(g)}  0 0 0 0 ${f3(b)}  0 0 0 1.6 -0.55"/></filter>`,
  )
  let clipAttr = ""
  if (o.clip) {
    const cid = c.uid("cp")
    c.defs.push(`<clipPath id="${cid}">${o.clip}</clipPath>`)
    clipAttr = ` clip-path="url(#${cid})"`
  }
  return `<g${clipAttr}><rect width="${c.W}" height="${f(c.H)}" filter="url(#${id})" opacity="${o.opacity}"/></g>`
}

const f3 = (n: number) => Number(n.toFixed(3))
function hexRgb(hex: string) {
  const n = parseInt(hex.slice(1), 16)
  return { r: ((n >> 16) & 255) / 255, g: ((n >> 8) & 255) / 255, b: (n & 255) / 255 }
}

/**
 * scoot's signature: columns of light rising at the strip's own
 * proportions (1/3, 1/2, 2/3 of a column unit), soft-edged.
 */
export function lightColumns(
  c: Ctx,
  o: { x0: number; x1: number; top: number; bottom: number; color: string; opacity: number; seed: number; count?: number; blur?: number; fadeUp?: boolean; anchor?: "top" | "bottom" },
): string {
  const r = rng(o.seed)
  const n = o.count ?? 6
  const unit = (o.x1 - o.x0) / n
  // anchor top: rays hang from `top` and fade toward a ragged lower end.
  const hang = o.anchor === "top"
  const grad = linear(c, hang || o.fadeUp === false ? [[0, o.color], [0.45, o.color, 0.85], [1, o.color, 0]] : [[0, o.color, 0], [0.55, o.color, 0.85], [1, o.color]])
  const blur = blurFilter(c, o.blur ?? 14)
  let svg = ""
  for (let i = 0; i < n; i++) {
    const w = unit * [0.33, 0.5, 0.66][Math.floor(r() * 3)]!
    const x = o.x0 + i * unit + (unit - w) * r()
    const reach = (o.bottom - o.top) * 0.5 * r()
    const top = hang ? o.top : o.top + reach
    const bottom = hang ? o.bottom - reach : o.bottom
    svg += `<rect x="${f(x)}" y="${f(top)}" width="${f(w)}" height="${f(Math.max(0, bottom - top))}" rx="${f(w / 2)}" fill="url(#${grad})" opacity="${f(o.opacity * (0.5 + r() * 0.5))}"/>`
  }
  return `<g filter="url(#${blur})">${svg}</g>`
}

/**
 * Aurora curtains: many thin vertical rays along a wavy band, each fading
 * up from a bright foot, blurred into a curtain. Columns of light again.
 */
export function aurora(c: Ctx, o: { x0: number; x1: number; y: number; amp: number; height: number; colors: [string, string]; opacity: number; seed: number; rays?: number; fade?: "up" | "down" }): string {
  const n = fbm1(o.seed, 3)
  const r = rng(o.seed + 3)
  const rays = o.rays ?? 140
  // up: a bright foot fading up into the crown color; down: bright at the crown, fading down.
  const gA =
    o.fade === "down"
      ? linear(c, [[0, o.colors[1], 0], [0.12, o.colors[1], 0.9], [0.4, o.colors[0], 0.5], [1, o.colors[0], 0]])
      : linear(c, [[0, o.colors[1], 0], [0.6, o.colors[1], 0.5], [0.88, o.colors[0], 0.9], [1, o.colors[0], 0]])
  const blur = blurFilter(c, 4)
  let svg = ""
  for (let i = 0; i < rays; i++) {
    const t = i / rays
    const x = o.x0 + (o.x1 - o.x0) * t
    const foot = o.y + n(t * 3.2) * o.amp
    const h = o.height * (0.55 + 0.45 * (0.5 + 0.5 * n(t * 7 + 4))) * (0.7 + r() * 0.3)
    const w = 6 + r() * 16
    const env = Math.sin(Math.PI * t) ** 0.6
    svg += `<rect x="${f(x)}" y="${f(foot - h)}" width="${f(w)}" height="${f(h)}" fill="url(#${gA})" opacity="${f(o.opacity * env * (0.4 + r() * 0.6))}"/>`
  }
  return `<g filter="url(#${blur})">${svg}</g>`
}

// --- silhouettes ------------------------------------------------------------------

/** A conifer: stacked jagged tiers and a trunk. `r` is the scene's seeded generator (svg.ts `rng`): required, so a pine can never draw from Math.random. */
export function pine(x: number, y: number, h: number, color: string, r: () => number): string {
  const tiers = 5 + Math.floor(r() * 3)
  const w = h * (0.32 + r() * 0.08)
  let d = `M${f(x - h * 0.02)} ${f(y)}h${f(h * 0.04)}v${f(-h * 0.12)}h${f(-h * 0.04)}z`
  for (let i = 0; i < tiers; i++) {
    const t = i / tiers
    const top = y - h + h * t * 0.86
    const bot = top + h * 0.3
    const half = (w / 2) * (0.25 + 0.75 * ((i + 1) / tiers))
    d += `M${f(x)} ${f(top)}L${f(x + half)} ${f(bot)}L${f(x + half * 0.35)} ${f(bot - h * 0.03)}L${f(x - half * 0.35)} ${f(bot - h * 0.03)}L${f(x - half)} ${f(bot)}Z`
  }
  return `<path d="${d}" fill="${color}"/>`
}

/** A row of pines standing on a ridgeline (or a flat line at `y`). */
export function forest(c: Ctx, o: { seed: number; x0: number; x1: number; on?: readonly Pt[]; y?: number; hMin: number; hMax: number; color: string; density?: number; sink?: number }): string {
  const r = rng(o.seed)
  let svg = ""
  const spacing = ((o.hMin + o.hMax) / 2) * 0.26 / (o.density ?? 1)
  for (let x = o.x0; x < o.x1; x += spacing * (0.5 + r())) {
    const base = (o.on ? ridgeAt(o.on, x) : (o.y ?? c.H)) + (o.sink ?? 4)
    svg += pine(x, base, o.hMin + (o.hMax - o.hMin) * r() ** 1.5, o.color, r)
  }
  return svg
}

/** A soft drop shadow filter for silhouettes; returns its id. */
export function softShadow(c: Ctx, blur: number, dy: number, color: string, opacity: number): string {
  const id = c.uid("s")
  c.defs.push(`<filter id="${id}" filterUnits="userSpaceOnUse" x="${-c.W}" y="${-c.H}" width="${3 * c.W}" height="${3 * c.H}"><feDropShadow dx="0" dy="${dy}" stdDeviation="${blur}" flood-color="${color}" flood-opacity="${opacity}"/></filter>`)
  return id
}

/** A tiered pagoda with upturned eaves, standing at (x, y). */
export function pagoda(x: number, y: number, h: number, color: string): string {
  const tiers = 5
  const tierH = (h * 0.78) / tiers
  let d = ""
  let base = y
  for (let i = 0; i < tiers; i++) {
    const w = h * (0.34 - i * 0.045)
    const body = w * 0.62
    // body
    d += `M${f(x - body / 2)} ${f(base)}V${f(base - tierH * 0.55)}H${f(x + body / 2)}V${f(base)}Z`
    // roof: a wide eave curling up at the tips
    const ry = base - tierH * 0.55
    d += `M${f(x - w / 2 - 8)} ${f(ry - 7)}Q${f(x - w / 2)} ${f(ry + 2)} ${f(x - w * 0.3)} ${f(ry)}L${f(x - body * 0.35)} ${f(ry - tierH * 0.42)}H${f(x + body * 0.35)}L${f(x + w * 0.3)} ${f(ry)}Q${f(x + w / 2)} ${f(ry + 2)} ${f(x + w / 2 + 8)} ${f(ry - 7)}Q${f(x + w / 2 - 6)} ${f(ry - 3)} ${f(x + w * 0.3)} ${f(ry - 4)}H${f(x - w * 0.3)}Q${f(x - w / 2 + 6)} ${f(ry - 3)} ${f(x - w / 2 - 8)} ${f(ry - 7)}Z`
    base = ry - tierH * 0.42
  }
  d += `M${f(x - 2)} ${f(base)}V${f(y - h)}h4V${f(base)}Z`
  for (let k = 0; k < 4; k++) d += `M${f(x - 7 + k * 0.5)} ${f(base - 10 - k * 9)}h${f(14 - k)}v3h${f(-14 + k)}Z`
  return `<path d="${d}" fill="${color}"/>`
}

/** A cabin with lit windows and a chimney; `lit` glows. */
export function cabin(c: Ctx, x: number, y: number, s: number, body: string, lit: string, roof?: string): string {
  const w = 70 * s
  const h = 40 * s
  let svg = glow(c, x, y - h * 0.4, 120 * s, lit, 0.35, 60 * s)
  svg += `<path d="M${f(x - w / 2)} ${f(y)}V${f(y - h)}L${f(x)} ${f(y - h - 30 * s)}L${f(x + w / 2)} ${f(y - h)}V${f(y)}Z M${f(x + w * 0.22)} ${f(y - h - 12 * s)}v${f(-22 * s)}h${f(9 * s)}v${f(28 * s)}z" fill="${body}"/>`
  if (roof) svg += `<path d="M${f(x - w / 2 - 6 * s)} ${f(y - h + 2 * s)}L${f(x)} ${f(y - h - 32 * s)}L${f(x + w / 2 + 6 * s)} ${f(y - h + 2 * s)}" fill="none" stroke="${roof}" stroke-width="${f(4 * s)}" stroke-linecap="round" stroke-linejoin="round"/>`
  svg += `<rect x="${f(x - w * 0.32)}" y="${f(y - h * 0.68)}" width="${f(w * 0.2)}" height="${f(h * 0.36)}" fill="${lit}"/><rect x="${f(x + w * 0.1)}" y="${f(y - h * 0.68)}" width="${f(w * 0.2)}" height="${f(h * 0.36)}" fill="${lit}"/>`
  return svg
}

/**
 * A city block seen from afar: a flat-roofed tower (its height seeded
 * around 170 px at size 1, with a rooftop box or mast) and a grid of
 * windows of which a seeded few are lit; the rest stay part of the
 * silhouette.
 */
export function tower(x: number, y: number, s: number, body: string, lit: string, seed: number, share = 0.14): string {
  const r = rng(seed)
  const w = 46 * s * (0.8 + 0.4 * r())
  const h = 170 * s * (0.65 + 0.7 * r())
  let d = `M${f(x - w / 2)} ${f(y)}V${f(y - h)}H${f(x + w / 2)}V${f(y)}Z`
  // A rooftop box or a thin mast.
  if (r() < 0.5) d += `M${f(x - w * 0.18)} ${f(y - h)}v${f(-9 * s)}h${f(w * 0.3)}v${f(9 * s)}Z`
  else d += `M${f(x + w * 0.2)} ${f(y - h)}v${f(-26 * s)}h${f(1.6 * s)}v${f(26 * s)}Z`
  let win = ""
  const cols = Math.max(1, Math.floor(w / (9 * s)))
  const rows = Math.max(1, Math.floor((h - 10 * s) / (13 * s)))
  const cw = w / cols
  for (let j = 0; j < rows; j++)
    for (let i = 0; i < cols; i++) {
      if (r() >= share) continue
      win += `M${f(x - w / 2 + i * cw + cw * 0.3)} ${f(y - h + 8 * s + j * 13 * s)}h${f(cw * 0.4)}v${f(6 * s)}h${f(-cw * 0.4)}Z`
    }
  return `<path d="${d}" fill="${body}"/>${win ? `<path d="${win}" fill="${lit}"/>` : ""}`
}

/** A white house with a gabled roof and a door: architecture for light scenes. */
export function house(x: number, y: number, s: number, wall: string, roof: string, ink: string): string {
  const w = 54 * s
  const h = 30 * s
  return (
    `<path d="M${f(x - w / 2)} ${f(y)}V${f(y - h)}H${f(x + w / 2)}V${f(y)}Z" fill="${wall}"/>` +
    `<path d="M${f(x - w / 2 - 5 * s)} ${f(y - h)}L${f(x - w * 0.12)} ${f(y - h - 20 * s)}H${f(x + w * 0.28)}L${f(x + w / 2 + 5 * s)} ${f(y - h)}Z" fill="${roof}"/>` +
    `<rect x="${f(x - w * 0.3)}" y="${f(y - h * 0.62)}" width="${f(7 * s)}" height="${f(8 * s)}" fill="${ink}"/><rect x="${f(x + w * 0.05)}" y="${f(y - h * 0.62)}" width="${f(7 * s)}" height="${f(8 * s)}" fill="${ink}"/><rect x="${f(x + w * 0.24)}" y="${f(y - h * 0.5)}" width="${f(8 * s)}" height="${f(h * 0.5)}" fill="${ink}"/>`
  )
}

/** A cypress: a tall flame-shaped tree. */
export function cypress(x: number, y: number, h: number, color: string): string {
  const w = h * 0.17
  return `<path d="M${f(x)} ${f(y - h)}C${f(x + w * 0.9)} ${f(y - h * 0.62)} ${f(x + w * 0.7)} ${f(y - h * 0.12)} ${f(x + w * 0.12)} ${f(y)}H${f(x - w * 0.12)}C${f(x - w * 0.7)} ${f(y - h * 0.12)} ${f(x - w * 0.9)} ${f(y - h * 0.62)} ${f(x)} ${f(y - h)}Z" fill="${color}"/>`
}

/**
 * A reflection: `content` mirrored about `y`, faded with depth and broken
 * into horizontal ripples, clipped to the water below `y`.
 */
export function reflection(c: Ctx, o: { y: number; content: string; opacity: number; ripple: number; seed: number }): string {
  const r = rng(o.seed)
  const mask = c.uid("m")
  const fade = linear(c, [[0, "#fff", 1], [1, "#fff", 0.15]])
  let lines = ""
  // Ripples above the canvas are never seen: start at its top at the highest.
  for (let y = Math.max(0, o.y); y < c.H; y += o.ripple * (0.7 + r() * 0.6)) lines += `<rect x="0" y="${f(y)}" width="${c.W}" height="${f(o.ripple * (0.35 + r() * 0.35))}" fill="#000"/>`
  c.defs.push(`<mask id="${mask}" maskUnits="userSpaceOnUse" x="0" y="${f(o.y)}" width="${c.W}" height="${f(c.H - o.y)}"><rect x="0" y="${f(o.y)}" width="${c.W}" height="${f(c.H - o.y)}" fill="url(#${fade})"/>${lines}</mask>`)
  return `<g mask="url(#${mask})" opacity="${o.opacity}"><g transform="translate(0 ${f(2 * o.y)}) scale(1 -1)">${o.content}</g></g>`
}

/**
 * A rock spire or butte: tapered sides with ledges and erosion notches, a
 * talus skirt at the foot, and a cap rock on top (flat for a butte,
 * narrowing for a spire).
 */
export function spire(o: { x: number; base: number; top: number; w: number; seed: number; taper?: number; skirt?: number }): Pt[] {
  const r = rng(o.seed)
  const taper = o.taper ?? 0.18
  const skirt = o.skirt ?? 0.6
  const h = o.base - o.top
  const tw = o.w * (1 - taper)
  const steps = 12
  const side = (sign: number): Pt[] => {
    const out: Pt[] = []
    let ledge = 0
    for (let k = 0; k <= steps; k++) {
      const t = k / steps
      // skirt below 18%: a concave talus slope out to the foot
      const sk = t < 0.18 ? o.w * skirt * (1 - t / 0.18) ** 1.8 : 0
      if (r() < 0.14 && t > 0.25 && t < 0.9) ledge += o.w * (0.02 + r() * 0.07)
      const half = (o.w / 2) * (1 - t) + (tw / 2) * t - ledge
      const notch = r() < 0.08 ? o.w * 0.04 : 0
      const y = o.base - h * t
      out.push([o.x + sign * (half + sk - notch + (r() - 0.5) * o.w * 0.04), y])
      if (notch) out.push([o.x + sign * (half + sk), y - h * 0.02])
    }
    return out
  }
  const left = side(-1)
  const right = side(1)
  const capL = left[left.length - 1]!
  const capR = right[right.length - 1]!
  const cap: Pt[] = [
    [capL[0] - o.w * 0.015, capL[1] - h * 0.006],
    [capL[0] + o.w * 0.04, o.top - h * 0.012],
    [(capL[0] + capR[0]) / 2 + (r() - 0.5) * o.w * 0.2, o.top - h * 0.016 - r() * h * 0.01],
    [capR[0] - o.w * 0.05, o.top - h * 0.01],
    [capR[0] + o.w * 0.015, capR[1] - h * 0.005],
  ]
  return [...left, ...cap, ...right.reverse()]
}

/**
 * A gnarled pine, bonsai-like: a tapering curved trunk leaning one way,
 * branches off it, and flat cloud-shaped foliage pads. One silhouette color.
 */
export function gnarledPine(o: { x: number; y: number; h: number; lean: number; pads: number; color: string; seed: number }): string {
  const r = rng(o.seed)
  const top: Pt = [o.x + o.lean * o.h * 0.55, o.y - o.h]
  const c1: Pt = [o.x - o.lean * o.h * 0.25, o.y - o.h * 0.35]
  const at = (t: number): Pt => {
    const u = 1 - t
    return [u * u * o.x + 2 * u * t * c1[0] + t * t * top[0], u * u * o.y + 2 * u * t * c1[1] + t * t * top[1]]
  }
  // Trunk: a tapering band along the curve.
  const base = o.h * 0.07
  const left: Pt[] = []
  const right: Pt[] = []
  for (let i = 0; i <= 16; i++) {
    const t = i / 16
    const [px, py] = at(t)
    const [qx, qy] = at(Math.min(1, t + 0.01))
    const len = Math.hypot(qx - px, qy - py) || 1
    const nx = -(qy - py) / len
    const ny = (qx - px) / len
    const w = base * (1 - t * 0.8) * (1 + (r() - 0.5) * 0.25) + (t === 0 ? base * 0.8 : 0)
    left.push([px + nx * w, py + ny * w])
    right.push([px - nx * w, py - ny * w])
  }
  // Each part is its own path, so overlaps never cancel out under the fill rule.
  const parts: string[] = [`M${pts(left).replace(/ /g, "L")}L${pts([...right].reverse()).replace(/ /g, "L")}Z`]
  // Branches and pads.
  const pad = (cx: number, cy: number, w: number) => {
    const n = 6 + Math.floor(r() * 3)
    for (let k = 0; k < n; k++) {
      const ex = cx + (k / (n - 1) - 0.5) * w * 0.9 + (r() - 0.5) * w * 0.1
      const ey = cy - Math.sin((k / (n - 1)) * Math.PI) * w * 0.12 + (r() - 0.5) * w * 0.05
      const rx = w * (0.16 + r() * 0.08)
      const ry = rx * (0.55 + r() * 0.2)
      parts.push(`M${f(ex - rx)} ${f(ey)}a${f(rx)} ${f(ry)} 0 1 0 ${f(2 * rx)} 0a${f(rx)} ${f(ry)} 0 1 0 ${f(-2 * rx)} 0`)
    }
    parts.push(`M${f(cx - w * 0.45)} ${f(cy)}h${f(w * 0.9)}v${f(w * 0.06)}h${f(-w * 0.9)}z`)
  }
  for (let i = 0; i < o.pads; i++) {
    const t = 0.35 + (0.65 * (i + 1)) / o.pads
    const [bx, by] = at(Math.min(1, t))
    const side = i % 2 === 0 ? 1 : -1
    const reach = o.h * (0.18 + 0.22 * (1 - t)) * (0.8 + r() * 0.4)
    const ex = bx + side * reach
    const ey = by - o.h * 0.04 - r() * o.h * 0.05
    const bw = o.h * 0.018 * (1.3 - t)
    parts.push(`M${f(bx)} ${f(by - bw)}Q${f((bx + ex) / 2)} ${f(by - o.h * 0.06)} ${f(ex)} ${f(ey)}L${f(ex)} ${f(ey + bw * 1.6)}Q${f((bx + ex) / 2)} ${f(by - o.h * 0.03)} ${f(bx)} ${f(by + bw)}Z`)
    pad(ex, ey, o.h * (0.28 + 0.12 * (1 - t)))
  }
  pad(top[0], top[1], o.h * 0.3)
  return `<g fill="${o.color}">${parts.map((d) => `<path d="${d}"/>`).join("")}</g>`
}
