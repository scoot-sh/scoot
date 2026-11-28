// Render a validated scene spec to SVG, for a palette and a composition.
// Pure: the lab calls it client-side (instant, re-themes live), the Node
// rasterizer calls it to write the WebP scoot loads.

import { PRIMITIVE_BY_TYPE, type Env, type Pos } from "./catalog.ts"
import { resolveColor, type ColorRef, type WallPalette } from "./palette.ts"
import type { SceneSpec } from "./spec.ts"
import { document, makeCtx, type Composition, type Pt } from "./svg.ts"

/** Design-space width; height follows the output's aspect. */
export const DESIGN_W = 1920

/** What the generator needs to know about the desktop, in output px. */
export interface DesktopGeometry {
  w: number
  h: number
  /** Bottom of the bar band (bar height plus its margin), 0 for none. */
  barBottom: number
  /** The span the default strip leaves showing wallpaper. */
  open: { x0: number; x1: number }
}

/**
 * The default desktop: a top bar about 52 px deep and the strip's first
 * two 1/3 columns, so the right third of the output shows the wallpaper.
 */
export function defaultGeometry(w = 1920, h = 1080): DesktopGeometry {
  return { w, h, barBottom: Math.round(52 * (h / 1080)), open: { x0: Math.round(w * 0.667), x1: w } }
}

/** Convert desktop geometry to the design-space composition a spec renders against. */
export function composition(g: DesktopGeometry, horizon = 0.72): Composition {
  const k = DESIGN_W / g.w
  const H = Math.round(g.h * k)
  const barBottom = g.barBottom * k
  const x0 = g.open.x0 * k
  const x1 = Math.max(x0 + 1, g.open.x1 * k)
  const hz = H * horizon
  return {
    W: DESIGN_W,
    H,
    barBottom,
    open: { x0, x1 },
    focus: { x: (x0 + x1) / 2, y: Math.max(barBottom + 120, hz - H * 0.2) },
    horizon: hz,
  }
}

export interface Rendered {
  svg: string
  grain: number
  /** Where each subject layer landed, in design space. */
  subjects: { layer: number; type: string; x: number; y: number }[]
  /** Layers that failed to render (never thrown). */
  errors: string[]
  palette: WallPalette
  comp: Composition
}

/** Render `spec` (already validated) over `palette`, at `size` output pixels. */
export function renderSpec(spec: SceneSpec, base: WallPalette, geometry: DesktopGeometry, size?: { w: number; h: number }): Rendered {
  const palette: WallPalette = { ...base, ...spec.pin }
  const comp = composition(geometry, spec.horizon)
  const c = makeCtx(comp, spec.seed)
  const color = (v: unknown) => resolveColor(palette, v as ColorRef)
  const pos = (v: unknown, axis: "x" | "y"): number => {
    const span = axis === "x" ? comp.W : comp.H
    const anchor = (a: string) => (a === "focus" ? (axis === "x" ? comp.focus.x : comp.focus.y) : a === "horizon" ? (axis === "x" ? comp.W / 2 : comp.horizon) : axis === "x" ? comp.W / 2 : comp.barBottom)
    const p = v as Pos
    if (typeof p === "number") return p * span
    if (typeof p === "string") return anchor(p)
    return anchor(p.at) + p.d * span
  }
  const outputs: string[] = []
  const subjects: Rendered["subjects"] = []
  const errors: string[] = []
  let lines: Pt[][] = []
  spec.layers.forEach((layer, i) => {
    const prim = PRIMITIVE_BY_TYPE.get(layer.type)
    if (!prim) return
    const env: Env = {
      c,
      color,
      x: (v) => pos(v, "x"),
      y: (v) => pos(v, "y"),
      lines,
      drawn: outputs.join(""),
      previous: outputs[outputs.length - 1] ?? "",
      seed: spec.seed + i * 7919,
    }
    try {
      const r = prim.render(layer, env)
      const svg = typeof r === "string" ? r : r.svg
      if (typeof r !== "string" && r.lines) lines = r.lines
      if (layer.type === "shadowed") outputs[outputs.length - 1] = svg
      else outputs.push(svg)
      if (prim.subject) subjects.push({ layer: i, type: layer.type, x: env.x(layer.x ?? "focus"), y: subjectY(layer, env, lines) })
    } catch (e) {
      errors.push(`layers[${i}] (${layer.type}): ${(e as Error).message}`)
    }
  })
  const w = size?.w ?? geometry.w
  const h = size?.h ?? geometry.h
  return { svg: document(c, outputs.join(""), w, h), grain: spec.grain, subjects, errors, palette, comp }
}

/** A subject's visual center height. */
function subjectY(layer: Record<string, unknown>, e: Env, lines: Pt[][]): number {
  if (layer.type === "peak") return (e.y(layer.top) + e.y(layer.base)) / 2
  if (layer.type === "spires") return e.y(layer.base) - (layer.height as number) / 2
  if (layer.type === "building") {
    const line = layer.on === "land" && lines.length ? lines[lines.length - 1] : undefined
    const x = e.x(layer.x)
    if (line) for (let i = 1; i < line.length; i++) if (line[i]![0] >= x) return line[i]![1] - 40 * (layer.size as number)
    return e.y(layer.y)
  }
  return e.y(layer.y)
}

/** An SVG string as a data URL (for <img> and CSS backgrounds). */
export function svgDataUrl(svg: string): string {
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`
}
