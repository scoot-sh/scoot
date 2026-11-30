// Render a validated scene spec to SVG, for a palette and a composition.
// Pure: the lab calls it client-side (instant, re-themes live), the Node
// rasterizer calls it to write the WebP scoot loads.

import { PRIMITIVE_BY_TYPE, type Env, type Pos } from "./catalog.ts"
import { resolveColor, type ColorRef, type WallPalette } from "./palette.ts"
import type { SceneSpec } from "./spec.ts"
import { document, makeCtx, type Composition, type Pt } from "./svg.ts"
import type { GlJob, GlSource } from "./gl/jobs.ts"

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

/**
 * The renderer's own guard, behind the validator's element estimate: a
 * render stops (with an error, never a throw) once its markup passes
 * `chars` or it has run `ms` milliseconds. A flagship scene is under 1 MB.
 */
export const RENDER_LIMITS = { chars: 8_000_000, ms: 2500 } as const

const now = () => (typeof performance !== "undefined" ? performance.now() : Date.now())

export interface Rendered {
  svg: string
  grain: number
  /** Where each subject layer landed, in design space. */
  subjects: { layer: number; type: string; x: number; y: number }[]
  /** Layers that failed to render, or the guard that stopped the render (never thrown). */
  errors: string[]
  palette: WallPalette
  comp: Composition
  /**
   * The WebGL layers' jobs (in layer order) and the layers among them still
   * waiting for a bitmap (drawn as nothing): render again once the bitmaps
   * exist. Never an error; a scene with pending layers is not final.
   */
  gl: { jobs: GlJob[]; pending: number[] }
}

/**
 * Render `spec` (already validated) over `palette`, at `size` output pixels.
 * Never throws: a layer that fails, or a render that passes RENDER_LIMITS,
 * is reported in `errors` and the layers after it are skipped. `gl` hands
 * the WebGL layers their bitmaps (gl/bitmaps.ts in the page); a bitmap's
 * data URL is not markup the renderer builds, so it is outside the
 * character limit (its size is bounded by the output's pixels).
 */
export function renderSpec(
  spec: SceneSpec,
  base: WallPalette,
  geometry: DesktopGeometry,
  size?: { w: number; h: number },
  limits: { chars: number; ms: number } = RENDER_LIMITS,
  gl?: GlSource,
): Rendered {
  const palette: WallPalette = { ...base, ...spec.pin }
  const comp = composition(geometry, spec.horizon)
  const c = makeCtx(comp, spec.seed)
  const w = size?.w ?? geometry.w
  const h = size?.h ?? geometry.h
  const outputs: string[] = []
  const subjects: Rendered["subjects"] = []
  const errors: string[] = []
  const jobs: GlJob[] = []
  const pending: number[] = []
  // Bitmap data URLs in the defs, left out of the character count.
  let bitmapChars = 0
  try {
    const color = (v: unknown) => resolveColor(palette, v as ColorRef)
    const pos = (v: unknown, axis: "x" | "y"): number => {
      const anchor = (a: string) => (a === "focus" ? (axis === "x" ? comp.focus.x : comp.focus.y) : a === "horizon" ? (axis === "x" ? comp.W / 2 : comp.horizon) : axis === "x" ? comp.W / 2 : comp.barBottom)
      const span = axis === "x" ? comp.W : comp.H
      const p = v as Pos
      if (typeof p === "number") return p * span
      if (typeof p === "string") return anchor(p)
      return anchor(p.at) + p.d * span
    }
    const started = now()
    // Markup so far (layers and defs), kept as a running count so the
    // guard never joins strings to measure them.
    let bodyChars = 0
    let defsChars = 0
    const size = () => bodyChars + defsChars - bitmapChars
    let lines: Pt[][] = []
    for (let i = 0; i < spec.layers.length; i++) {
      const layer = spec.layers[i]!
      const prim = PRIMITIVE_BY_TYPE.get(layer.type)
      if (!prim) continue
      // A mirror inlines everything drawn so far: refuse it before building it.
      if (layer.type === "water" && (layer.mirror as number) > 0 && size() + bodyChars > limits.chars) {
        errors.push(`layers[${i}] (water): the mirror would pass the ${limits.chars}-character render limit; render stopped`)
        break
      }
      const env: Env = {
        c,
        color,
        x: (v) => pos(v, "x"),
        y: (v) => pos(v, "y"),
        lines,
        // Joined only when a layer reads it (water).
        get drawn() {
          return outputs.join("")
        },
        previous: outputs[outputs.length - 1] ?? "",
        seed: spec.seed + i * 7919,
        frame: { w, h },
        gl: (job) => {
          jobs.push(job)
          let url: string | null = null
          try {
            url = gl?.(job) ?? null
          } catch {
            url = null
          }
          if (url === null) pending.push(i)
          else bitmapChars += url.length
          return url
        },
      }
      const defsBefore = c.defs.length
      const prev = outputs[outputs.length - 1]
      const outBefore = outputs.length
      const bodyBefore = bodyChars
      const subjectsBefore = subjects.length
      const jobsBefore = jobs.length
      const pendingBefore = pending.length
      const bitmapBefore = bitmapChars
      try {
        const r = prim.render(layer, env)
        const svg = typeof r === "string" ? r : r.svg
        if (typeof r !== "string" && r.lines) lines = r.lines
        if (layer.type === "shadowed" && outputs.length) {
          bodyChars += svg.length - outputs[outputs.length - 1]!.length
          outputs[outputs.length - 1] = svg
        } else {
          bodyChars += svg.length
          outputs.push(svg)
        }
        if (prim.subject) subjects.push({ layer: i, type: layer.type, x: env.x(layer.x ?? "focus"), y: subjectY(layer, env, lines) })
      } catch (e) {
        errors.push(`layers[${i}] (${layer.type}): ${(e as Error)?.message ?? String(e)}`)
      }
      for (let d = defsBefore; d < c.defs.length; d++) defsChars += c.defs[d]!.length
      if (size() > limits.chars) {
        errors.push(`layers[${i}] (${layer.type}): the scene passed the ${limits.chars}-character render limit; render stopped`)
        // Keep what fits: undo the layer that crossed the line.
        outputs.length = outBefore
        if (prev !== undefined && outBefore > 0) outputs[outBefore - 1] = prev
        c.defs.length = defsBefore
        bodyChars = bodyBefore
        subjects.length = subjectsBefore
        jobs.length = jobsBefore
        pending.length = pendingBefore
        bitmapChars = bitmapBefore
        break
      }
      if (now() - started > limits.ms) {
        errors.push(`layers[${i}] (${layer.type}): the scene took over ${limits.ms} ms to render; render stopped`)
        break
      }
    }
    return { svg: document(c, outputs.join(""), w, h), grain: spec.grain, subjects, errors, palette, comp, gl: { jobs, pending } }
  } catch (e) {
    // Out of memory joining, or anything else: an empty picture and the reason.
    errors.push(`render: ${(e as Error)?.message ?? String(e)}`)
    return { svg: document({ ...c, defs: [] }, "", w, h), grain: spec.grain, subjects: [], errors, palette, comp, gl: { jobs, pending } }
  }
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
