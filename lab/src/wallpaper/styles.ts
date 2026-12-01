// Layer types for the flat and line-art styles: `fill` (a flat field of
// one role), `emblem` (one iconic subject in flat fills, placed at the
// composition's focus) and `linework` (the ridgelines of the land layer
// before it as strokes, with hatching, on an optional flat ground). The
// filters that transform what is already drawn (duotone, pixelate,
// outline) are in filters.ts.

import type { Env, ParamDef, Params, Primitive } from "./catalog.ts"
import { COST, box, span } from "./cost.ts"
import { EMBLEM_BOX, EMBLEM_HELP, EMBLEMS, emblem, type Emblem } from "./emblems.ts"
import { land } from "./prims.ts"
import { f, pts } from "./svg.ts"

const num = (min: number, max: number, d: number, help: string): ParamDef => ({ kind: "number", min, max, default: d, help })
const int = (min: number, max: number, d: number, help: string): ParamDef => ({ kind: "int", min, max, default: d, help })
const N = (v: unknown) => v as number
const opt = (e: Env, v: unknown) => (v === "none" ? null : e.color(v))

/** The most lines a land layer publishes (ridges: count up to 8). */
const MAX_LINES = 8

/** An emblem's box in px (its shadow offset included). */
function emblemBox(p: Params): [number, number] {
  const b = EMBLEM_BOX[p.kind as Emblem] ?? EMBLEM_BOX.planet
  const s = N(p.size)
  return [2 * b.half * s + Math.abs(N(p.dx)), (b.up + b.down) * s + Math.abs(N(p.dy))]
}

export const STYLE_PRIMITIVES: Primitive[] = [
  {
    type: "fill",
    help: "A flat field of one role over the canvas or a band of it (top to bottom): the bold, saturated ground of a flat scene. Two fills make a ground plane.",
    cost: "free",
    params: {
      color: { kind: "color", default: "accent", help: "the field's color (accent, accent-2 and the terminal hues are the saturated roles)" },
      top: { kind: "pos", axis: "y", default: 0, help: "top of the band" },
      bottom: { kind: "pos", axis: "y", default: 1, help: "bottom of the band" },
      opacity: num(0, 1, 1, "opacity"),
    },
    elements: () => 1,
    raster: (p) => COST.fill * span(p.top, p.bottom),
    extent: (p) => [1920, span(p.top, p.bottom) * 1080],
    example: { type: "fill", color: "accent" },
    render: (p, e) => {
      const y0 = Math.max(0, Math.min(e.y(p.top), e.y(p.bottom)))
      const y1 = Math.min(e.c.H, Math.max(e.y(p.top), e.y(p.bottom)))
      if (y1 <= y0) return ""
      return `<rect x="0" y="${f(y0)}" width="${e.c.W}" height="${f(y1 - y0)}" fill="${e.color(p.color)}"${N(p.opacity) < 1 ? ` opacity="${N(p.opacity)}"` : ""}/>`
    },
  },
  {
    type: "emblem",
    help: `One iconic subject in flat fills, at the focus by default (so it lands in the third the scene's composition names): ${EMBLEMS.map((k) => `${k}: ${EMBLEM_HELP[k]}`).join("; ")}. A flat highlight and a hard offset shadow (no blur), each optional. A focal subject.`,
    cost: "free",
    subject: true,
    params: {
      kind: { kind: "enum", options: EMBLEMS, default: "planet", help: "which subject" },
      x: { kind: "pos", axis: "x", default: "focus", help: "center" },
      y: { kind: "pos", axis: "y", default: "focus", help: "center" },
      size: num(20, 600, 200, "half its height, design px"),
      body: { kind: "color", default: "sun", help: "the main fill" },
      detail: { kind: "color", default: "ground", optional: true, help: "the second fill: ring, snowcap, trunk, stem, swell, middle band; or none" },
      highlight: { kind: "color", default: "paper", optional: true, help: "the flat highlight; or none" },
      shadow: { kind: "color", default: "none", optional: true, help: "a hard shadow: the subject in this color, offset by dx, dy; or none" },
      dx: num(-120, 120, 16, "shadow offset right, design px"),
      dy: num(-120, 120, 16, "shadow offset down, design px"),
    },
    elements: (p) => (p.shadow !== "none" ? 16 : 8),
    // Its fills over its box (the shadow's copy too; a highlight is a
    // clipped pair of discs, an analytic clip, not an offscreen group).
    raster: (p) => {
      const [w, h] = emblemBox(p)
      return (p.shadow !== "none" ? 2 : 1) * (p.highlight !== "none" ? 5 : 3) * COST.fill * box(w, h) + COST.edge * 8 * h
    },
    extent: (p) => emblemBox(p),
    chars: 160,
    example: { type: "emblem", kind: "planet", x: "focus", y: "focus", size: 190, body: "sun", detail: "ground", highlight: "paper", shadow: { mix: ["accent", "black"], t: 0.35 }, dx: 18, dy: 18 },
    render: (p, e) => {
      const kind = p.kind as Emblem
      const x = e.x(p.x)
      const y = e.y(p.y)
      const s = N(p.size)
      const sh = opt(e, p.shadow)
      const shadow = sh ? `<g transform="translate(${f(N(p.dx))} ${f(N(p.dy))})">${emblem(e.c, kind, x, y, s, { body: sh, detail: p.detail === "none" ? null : sh, highlight: null })}</g>` : ""
      return shadow + emblem(e.c, kind, x, y, s, { body: e.color(p.body), detail: opt(e, p.detail), highlight: opt(e, p.highlight) })
    },
  },
  {
    type: "linework",
    chars: 3600,
    help: "Line art from the ridgelines of the nearest ridges, lowpoly or dunes layer listed before it: each line as a stroke, with `hatch` parallel lines below it, fading. With a ground, everything below is covered by that flat role first and each nearer line hides the hatching behind it (an engraving); with ground none the strokes draw over the picture. Nothing draws without a land layer before it.",
    cost: "cheap",
    params: {
      color: { kind: "color", default: "ink", help: "line color" },
      ground: { kind: "color", default: "none", optional: true, help: "the flat ground the lines are drawn on, or none" },
      width: num(0.5, 8, 1.6, "line width, design px (scales with the output)"),
      hatch: int(0, 12, 3, "hatching lines below each line"),
      spacing: num(3, 60, 9, "hatching spacing, design px"),
      opacity: num(0, 1, 0.9, "opacity of the lines (the hatching fades from it)"),
    },
    // Up to MAX_LINES lines, each a polyline (in the defs), its hatching uses and, with a ground, its occluder.
    elements: (p) => 1 + MAX_LINES * (2 + N(p.hatch)),
    // With a ground: a fill over the canvas and one occluder per line.
    // Each line and hatch is one stroke across the canvas, priced by its width.
    raster: (p) => (p.ground !== "none" ? COST.fill * (1 + MAX_LINES) : 0) + COST.stroke * MAX_LINES * (1 + N(p.hatch)) * Math.max(1, N(p.width)) + COST.edge * MAX_LINES * (1 + N(p.hatch)) * 2 * 1080,
    example: { type: "linework", color: "ink", ground: "bg", width: 1.6, hatch: 4, spacing: 8 },
    render: (p, e) => {
      const lines = e.lines.slice(-MAX_LINES)
      const ground = opt(e, p.ground)
      let svg = ground ? `<rect x="0" y="0" width="${e.c.W}" height="${f(e.c.H)}" fill="${ground}"/>` : ""
      const color = e.color(p.color)
      const n = N(p.hatch)
      const op = N(p.opacity)
      for (const line of lines) {
        if (ground) svg += land(e.c, line, ground)
        const id = e.c.uid("lw")
        e.c.defs.push(`<polyline id="${id}" points="${pts(line)}" fill="none" stroke-linejoin="round" stroke-linecap="round"/>`)
        const stroke = `stroke="${color}" stroke-width="${N(p.width)}"`
        svg += `<use href="#${id}" ${stroke} stroke-opacity="${op}"/>`
        for (let j = 1; j <= n; j++) svg += `<use href="#${id}" y="${f(j * N(p.spacing))}" ${stroke} stroke-opacity="${f(op * (1 - j / (n + 1)) * 100) / 100}"/>`
      }
      return svg
    },
  },
]
