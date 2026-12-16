// The filter layers: duotone, pixelate and outline. Each one transforms
// everything drawn before it in z-order (the way water mirrors it), so any
// scene, its WebGL layers included, can be duotoned, pixelated or reduced
// to line art; layers after it paint over the result untouched.
//
// A filter layer's render returns `<g filter>` around every layer so far,
// and the renderer replaces them with it (Primitive.wraps): the content is
// drawn once, into the filter's offscreen input. Every filter is plain SVG
// (feColorMatrix, feComponentTransfer, feMorphology, feDisplacementMap,
// floods and a tiny BMP strip), in sRGB, over exactly the canvas: no new
// dependency, and the same bytes on every run in one Chromium build.
//
// Colors are palette roles. A ramp of roles (duotone, pixelate) is ordered
// by OKLab lightness under the look it renders with, so the picture keeps
// its tones when a look flips polarity (linen's ink is dark where
// afterglow's ink is light); `invert` turns the ramp over.

import type { Env, ParamDef, Params, Primitive } from "./catalog.ts"
import { COST } from "./cost.ts"
import { hexToOklab } from "../tokens/color.ts"

const num = (min: number, max: number, d: number, help: string): ParamDef => ({ kind: "number", min, max, default: d, help })
const N = (v: unknown) => v as number

/** Rec. 709 luma weights, on sRGB-encoded values (the filters run in sRGB). */
const LUMA = [0.2126, 0.7152, 0.0722] as const

/** The params that shape a ramp's input: which luma range spans the ramp, and its direction. */
const RANGE: Record<string, ParamDef> = {
  low: num(0, 0.95, 0, "luma (0 black .. 1 white) that maps to the ramp's first color; darker clamps. Raise low and lower high when a scene uses only part of the ramp"),
  high: num(0.05, 1, 1, "luma that maps to the ramp's last color; lighter clamps. The validator refuses a high less than 0.05 above low (the JSON Schema cannot say this)"),
  invert: { kind: "bool", default: false, help: "turn the ramp over: dark parts take the lightest color" },
}

/** A low/high pair that leaves no luma range is refused by the validator. */
const rangeCheck = (p: Params): string | null => (N(p.high) - N(p.low) >= 0.05 ? null : "high must be at least 0.05 above low")

/** Hex channel as 0..1, 4 decimals. */
const ch = (hex: string, i: number) => Number((parseInt(hex.slice(1 + 2 * i, 3 + 2 * i), 16) / 255).toFixed(4))

/** Resolve a ramp's roles to hex, ordered dark to light by OKLab lightness (ties keep their order), and turned over when inverted. */
export function rampOf(e: Env, colors: unknown, invert: boolean): string[] {
  const hex = (colors as unknown[]).map(e.color)
  const order = hex.map((h, i) => ({ h, i, L: hexToOklab(h).L })).sort((a, b) => a.L - b.L || a.i - b.i)
  const out = order.map((o) => o.h)
  return invert ? out.reverse() : out
}

/** feComponentTransfer functions mapping each channel of a gray input through the ramp (table: blended; discrete: bands). */
function rampFuncs(ramp: readonly string[], type: "table" | "discrete"): string {
  return ["R", "G", "B"].map((c, i) => `<feFunc${c} type="${type}" tableValues="${ramp.map((h) => ch(h, i)).join(" ")}"/>`).join("") + `<feFuncA type="linear" slope="0" intercept="1"/>`
}

/** A color matrix that writes the luma, stretched from [low, high] onto [0, 1] (and inverted), into R, G and B, with alpha 1. */
function lumaMatrix(p: Params): string {
  const a = 1 / Math.max(0.05, N(p.high) - N(p.low))
  const b = -N(p.low) * a
  // Inverting is done on the ramp's colors (rampOf), not here.
  const row = LUMA.map((w) => f4(w * a)).join(" ") + ` 0 ${f4(b)}`
  return `${row} ${row} ${row} 0 0 0 0 1`
}
const f4 = (n: number) => String(Number(n.toFixed(5)))

/** The filter element, over exactly the canvas (or `pad` px past its right and bottom edges), in sRGB. */
function filterDef(e: Env, body: string, pad = 0): string {
  const id = e.c.uid("fx")
  e.c.defs.push(`<filter id="${id}" filterUnits="userSpaceOnUse" primitiveUnits="userSpaceOnUse" x="0" y="0" width="${f4(e.c.W + pad)}" height="${f4(e.c.H + pad)}" color-interpolation-filters="sRGB">${body}</filter>`)
  return id
}

/** Wrap everything drawn so far in a filter. */
const wrap = (e: Env, id: string) => `<g filter="url(#${id})">${e.drawn}</g>`

// --- pixelate ------------------------------------------------------------------------

/** The 4x4 Bayer matrix, row by row. */
const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5] as const

/**
 * A 24-bit BMP data URL of a strip `n` px long (1 px across), each pixel's
 * color from `px(i)`. BMP: no compression, no checksum, decoded by every
 * browser; DOM-free (btoa is global in browsers and Node).
 */
export function bmpStrip(n: number, horizontal: boolean, px: (i: number) => [number, number, number]): string {
  const w = horizontal ? n : 1
  const h = horizontal ? 1 : n
  const row = Math.ceil((w * 3) / 4) * 4
  const size = 54 + row * h
  const b = new Uint8Array(size)
  const u32 = (o: number, v: number) => {
    b[o] = v & 255
    b[o + 1] = (v >>> 8) & 255
    b[o + 2] = (v >>> 16) & 255
    b[o + 3] = (v >>> 24) & 255
  }
  b[0] = 0x42
  b[1] = 0x4d
  u32(2, size)
  u32(10, 54)
  u32(14, 40)
  u32(18, w)
  u32(22, -h >>> 0) // top-down rows
  b[26] = 1
  b[28] = 24
  u32(34, row * h)
  for (let i = 0; i < n; i++) {
    const [r, g, bl] = px(i)
    const o = 54 + (horizontal ? i * 3 : i * row)
    b[o] = bl
    b[o + 1] = g
    b[o + 2] = r
  }
  let s = ""
  for (let i = 0; i < b.length; i++) s += String.fromCharCode(b[i]!)
  return `data:image/bmp;base64,${btoa(s)}`
}

/** Largest output-px cell: bounds the strips' size (a cell of 96 design px at 8K is 384). */
export const MAX_DEVICE_CELL = 512

/**
 * A pixelate grid at the output's resolution: the cell in whole output
 * pixels (so cells, the dither tile and the sampling map line up exactly),
 * and that cell in design px.
 */
export function pixelGrid(cell: number, W: number, frameW: number): { dc: number; cu: number } {
  const k = frameW > 0 && Number.isFinite(frameW) ? frameW / W : 1
  const dc = Math.min(MAX_DEVICE_CELL, Math.max(2, Math.round(cell * k)))
  return { dc, cu: dc / k }
}

/**
 * The pixelate filter. Each cell takes the color at its center pixel
 * (feDisplacementMap over a tiled map whose red and green ramps point every
 * pixel of a cell at that one pixel), after an optional blur that averages
 * the cell first. In ramp mode the luma (plus an ordered 4x4 Bayer dither,
 * one value per cell) is quantized to the ramp's colors; in color mode the
 * cells keep their averaged color. The input is extended one cell past the
 * right and bottom edges, so a partial edge cell's center has content.
 */
function pixelateFilter(p: Params, e: Env): string {
  const { dc, cu } = pixelGrid(N(p.cell), e.c.W, e.frame.w)
  const ramp = p.mode === "ramp" ? rampOf(e, p.colors, p.invert === true) : []
  // Every pixel i of a cell samples its pixel m: displacement m - i, at scale 2 cells (the map stays inside 0.25..0.75).
  const m = Math.floor(dc / 2)
  const level = (i: number) => Math.round(255 * (0.5 + (m - i) / (2 * dc)))
  const rx = bmpStrip(dc, true, (i) => [level(i), 0, 0])
  const gy = bmpStrip(dc, false, (i) => [0, level(i), 0])
  const smooth = N(p.smooth) * cu * 0.5
  let body = smooth > 0 ? `<feGaussianBlur in="SourceGraphic" stdDeviation="${f4(smooth)}" edgeMode="duplicate" result="soft"/>` : ""
  let src = smooth > 0 ? "soft" : "SourceGraphic"
  if (p.mode === "ramp") {
    body += `<feColorMatrix in="${src}" type="matrix" values="${lumaMatrix(p)}" result="luma"/>`
    src = "luma"
    // One dither value per cell: 16 floods in a 4x4 tile of cells, tiled.
    const amp = N(p.dither) / Math.max(1, ramp.length)
    if (amp > 0) {
      let tile = ""
      for (let i = 0; i < 16; i++) {
        const v = Math.round((255 * (BAYER[i]! + 0.5)) / 16)
        tile += `<feFlood x="${f4((i % 4) * cu)}" y="${f4(Math.floor(i / 4) * cu)}" width="${f4(cu)}" height="${f4(cu)}" flood-color="rgb(${v},${v},${v})" result="d${i}"/>`
      }
      body += `${tile}<feMerge x="0" y="0" width="${f4(4 * cu)}" height="${f4(4 * cu)}" result="bt">${Array.from({ length: 16 }, (_, i) => `<feMergeNode in="d${i}"/>`).join("")}</feMerge><feTile in="bt" result="bayer"/>`
      body += `<feComposite in="luma" in2="bayer" operator="arithmetic" k1="0" k2="1" k3="${f4(amp)}" k4="${f4(-amp / 2)}" result="dith"/>`
      src = "dith"
    }
  }
  // Extend the input past the right and bottom edges, under the original.
  body += `<feOffset in="${src}" dx="${f4(cu)}" dy="0" result="px"/><feOffset in="${src}" dx="0" dy="${f4(cu)}" result="py"/><feOffset in="${src}" dx="${f4(cu)}" dy="${f4(cu)}" result="pxy"/>`
  body += `<feMerge result="padded"><feMergeNode in="pxy"/><feMergeNode in="px"/><feMergeNode in="py"/><feMergeNode in="${src}"/></feMerge>`
  // The sampling map: one cell of red (x) and green (y) ramps, tiled.
  body += `<feImage href="${rx}" x="0" y="0" width="${f4(cu)}" height="${f4(cu)}" preserveAspectRatio="none" result="mx"/>`
  body += `<feImage href="${gy}" x="0" y="0" width="${f4(cu)}" height="${f4(cu)}" preserveAspectRatio="none" result="my"/>`
  body += `<feComposite in="mx" in2="my" operator="arithmetic" k1="0" k2="1" k3="1" k4="0" x="0" y="0" width="${f4(cu)}" height="${f4(cu)}" result="m1"/><feTile in="m1" result="map"/>`
  body += `<feDisplacementMap in="padded" in2="map" scale="${f4(2 * cu)}" xChannelSelector="R" yChannelSelector="G" result="cells"/>`
  if (p.mode === "ramp") body += `<feComponentTransfer in="cells">${rampFuncs(ramp, "discrete")}</feComponentTransfer>`
  return filterDef(e, body, cu)
}

// --- outline ---------------------------------------------------------------------------

/**
 * The outline filter: a morphological gradient (dilate minus erode, per
 * channel, over a radius of half the line weight in design px, so the line
 * scales with the output), summed over red, green and blue so an edge
 * between two hues of one lightness still draws, thresholded with a short
 * soft ramp (anti-aliasing), then drawn in the line color over a flat
 * ground or over the picture itself. A margin of one radius at the canvas
 * edges draws no line (the canvas edge is not an edge of the picture).
 */
function outlineFilter(p: Params, e: Env): string {
  const r = N(p.weight) / 2
  const t = N(p.threshold)
  const slope = 1 / 0.06
  const k = r + 1
  let body = `<feMorphology in="SourceGraphic" operator="dilate" radius="${f4(r)}" result="dil"/><feMorphology in="SourceGraphic" operator="erode" radius="${f4(r)}" result="ero"/>`
  // dilate + (1 - erode) - 1 per channel: the gradient, with alpha left at 1 (premultiplied math keeps it).
  body += `<feColorMatrix in="ero" type="matrix" values="-1 0 0 0 1 0 -1 0 0 1 0 0 -1 0 1 0 0 0 0 1" result="inv"/>`
  body += `<feComposite in="dil" in2="inv" operator="arithmetic" k1="0" k2="1" k3="1" k4="-1" result="grad"/>`
  // Summed channels (a third each) into alpha, thresholded.
  body += `<feColorMatrix in="grad" type="matrix" values="0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0.3333 0.3333 0.3333 0 0" result="edge"/>`
  body += `<feComponentTransfer in="edge" result="m0"><feFuncA type="linear" slope="${f4(slope)}" intercept="${f4(-t * slope)}"/></feComponentTransfer>`
  body += `<feFlood x="${f4(k)}" y="${f4(k)}" width="${f4(Math.max(0, e.c.W - 2 * k))}" height="${f4(Math.max(0, e.c.H - 2 * k))}" flood-color="#000" result="inset"/>`
  body += `<feComposite in="m0" in2="inset" operator="in" result="mask"/>`
  body += `<feFlood flood-color="${e.color(p.line)}" flood-opacity="${f4(N(p.opacity))}"/><feComposite in2="mask" operator="in" result="ink"/>`
  const under = p.ground === "none" ? `<feMergeNode in="SourceGraphic"/>` : `<feMergeNode in="ground"/>`
  if (p.ground !== "none") body += `<feFlood flood-color="${e.color(p.ground)}" result="ground"/>`
  body += `<feMerge>${under}<feMergeNode in="ink"/></feMerge>`
  return filterDef(e, body)
}

// --- duotone ---------------------------------------------------------------------------

function duotoneFilter(p: Params, e: Env): string {
  const ramp = rampOf(e, p.colors, p.invert === true)
  let body = `<feColorMatrix in="SourceGraphic" type="matrix" values="${lumaMatrix(p)}" result="luma"/><feComponentTransfer in="luma" result="mapped">${rampFuncs(ramp, "table")}</feComponentTransfer>`
  const a = N(p.amount)
  if (a < 1) body += `<feComposite in="mapped" in2="SourceGraphic" operator="arithmetic" k1="0" k2="${f4(a)}" k3="${f4(1 - a)}" k4="0"/>`
  return filterDef(e, body)
}

// --- the catalog entries ------------------------------------------------------------------

const RAMP_HELP = "the ramp of roles; ordered dark to light by the look's own lightness at render time (so a scene keeps its tones when a look flips polarity). To make the scene look the same under every look, draw its picture in grays ({ mix: [black, white], t }) and let only this ramp name look roles: over a scene drawn in look roles its tones move with the look (under a light look they can all land in the light half of the ramp)"

export const FILTER_PRIMITIVES: Primitive[] = [
  {
    type: "duotone",
    help: "Recolor everything drawn before this layer by its luma through a ramp of 2 to 4 roles (2: a duotone, 3 or 4: a tritone or more), dark to light. A filter: it applies to every layer below it (WebGL layers included); layers after it draw on top unchanged.",
    cost: "cheap",
    wraps: true,
    params: {
      colors: { kind: "colors", min: 2, max: 4, default: ["ground", "sun"], help: RAMP_HELP },
      ...RANGE,
      amount: num(0, 1, 1, "how much of the duotone (1) against the picture below (0)"),
    },
    check: rangeCheck,
    elements: () => 2,
    // An offscreen group over the canvas, and the per-pixel filter.
    raster: () => COST.layer + COST.duotone,
    chars: 400,
    example: { type: "duotone", colors: ["ground", "accent", "sun"], low: 0.05, high: 0.85 },
    render: (p, e) => wrap(e, duotoneFilter(p, e)),
  },
  {
    type: "pixelate",
    help: "Pixel art from everything drawn before this layer: square cells (whole output pixels, about `cell` design px), each one color. mode ramp quantizes each cell's luma to a ramp of 2 to 8 roles with an optional ordered (Bayer) dither; mode color keeps each cell's own color. A filter: it applies to every layer below it (WebGL layers included); layers after it draw on top, crisp.",
    cost: "moderate",
    wraps: true,
    params: {
      cell: num(4, 96, 12, "cell size, design px (rounded to whole output pixels: 12 is 16 px on a 2560-wide output)"),
      mode: { kind: "enum", options: ["ramp", "color"], default: "ramp", help: "ramp: quantize to the colors; color: keep each cell's color" },
      colors: { kind: "colors", min: 2, max: 8, default: ["ground", "near", "mid", "far", "horizon", "glow", "sun"], help: `ramp mode: ${RAMP_HELP}` },
      ...RANGE,
      dither: num(0, 1, 0.5, "ramp mode: ordered 4x4 Bayer dither strength (0 none, 1 one full band)"),
      smooth: num(0, 1, 0.4, "average each cell before sampling it (0: its center pixel, crisper; 1: a blur of a cell)"),
    },
    check: rangeCheck,
    elements: () => 30,
    // The offscreen input, the filter chain (dither tile, padding,
    // sampling, quantizing, each over the canvas) priced at its costliest
    // (ramp mode with a dither), and the smoothing blur.
    raster: (p) => COST.layer + COST.pixelate + (N(p.smooth) > 0 ? COST.pixelateSmooth : 0),
    // Two BMP strips of up to MAX_DEVICE_CELL px (in base64) and the chain.
    chars: 300,
    example: { type: "pixelate", cell: 12, colors: ["ground", "near", "far", "horizon", "glow", "sun"], dither: 0.5 },
    render: (p, e) => wrap(e, pixelateFilter(p, e)),
  },
  {
    type: "outline",
    help: "Line art from everything drawn before this layer: the edges between its shapes (lightness and hue) as lines `weight` design px wide in one role, over a flat ground role (or over the picture, ground none). Soft gradients below `threshold` draw no line. A filter: it applies to every layer below it (WebGL layers included); layers after it draw on top unchanged.",
    cost: "moderate",
    wraps: true,
    params: {
      line: { kind: "color", default: "ink", help: "line color" },
      ground: { kind: "color", default: "bg", optional: true, help: "the flat ground under the lines, or none to draw them over the picture" },
      weight: num(2, 12, 3, "line weight, design px (scales with the output)"),
      threshold: num(0.01, 0.6, 0.05, "how strong an edge must be to draw (a share of the full black-to-white step)"),
      opacity: num(0, 1, 1, "line opacity"),
    },
    elements: () => 2,
    // The offscreen input, two morphology passes over the canvas (each by
    // its radius) and the per-pixel chain.
    raster: (p) => COST.layer + COST.outline + COST.outlineWeight * N(p.weight),
    chars: 1200,
    example: { type: "outline", line: "ink", ground: "bg", weight: 3, threshold: 0.05 },
    render: (p, e) => wrap(e, outlineFilter(p, e)),
  },
]
