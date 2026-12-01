// Render a validated scene spec to SVG, for a palette and a composition.
// Pure: the lab calls it client-side (instant, re-themes live), the Node
// rasterizer calls it to write the WebP scoot loads.

import { PRIMITIVE_BY_TYPE, type Env, type Pos } from "./catalog.ts"
import { resolveColor, type ColorRef, type WallPalette } from "./palette.ts"
import type { SceneComposition, SceneSpec } from "./spec.ts"
import { document, makeCtx, type Composition, type Pt } from "./svg.ts"
import type { GlJob, GlSource } from "./gl/jobs.ts"
import { EMBLEM_BOX, type Emblem } from "./emblems.ts"
import { chainReadsGbuffer, styleJob } from "./chain/job.ts"
import { renderIdMap } from "./chain/idmap.ts"
import { idKind } from "./chain/idrules.ts"
import type { GbufferJob, StyleJob } from "./chain/types.ts"

/** Design-space width; height follows the output's aspect. */
export const DESIGN_W = 1920

/** What the generator needs to know about the desktop, in output px. */
export interface DesktopGeometry {
  w: number
  h: number
  /** Bottom of the bar band (bar height plus its margin), 0 for none. */
  barBottom: number
}

/** The default desktop: a top bar about 52 px deep. */
export function defaultGeometry(w = 1920, h = 1080): DesktopGeometry {
  return { w, h, barBottom: Math.round(52 * (h / 1080)) }
}

/**
 * The third of an output of width `w` (output px) a scene's composition puts
 * its subject in: the right third by default, the left or the middle third
 * otherwise. The right third keeps the exact bounds it had before scenes
 * chose a side, so a spec without `composition` renders the same bytes.
 */
export function focusSpan(w: number, side: SceneComposition = "right"): { x0: number; x1: number } {
  if (side === "left") return { x0: 0, x1: Math.round(w * 0.333) }
  if (side === "center") return { x0: Math.round(w * 0.333), x1: Math.round(w * 0.667) }
  return { x0: Math.round(w * 0.667), x1: w }
}

/** Convert desktop geometry and a scene's side to the design-space composition a spec renders against. */
export function composition(g: DesktopGeometry, horizon = 0.72, side: SceneComposition = "right"): Composition {
  const k = DESIGN_W / g.w
  const H = Math.round(g.h * k)
  const barBottom = g.barBottom * k
  const span = focusSpan(g.w, side)
  const x0 = span.x0 * k
  const x1 = Math.max(x0 + 1, span.x1 * k)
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
  /**
   * Where each subject layer landed, in design space: its center and the
   * half-width of its body (a sun's disc without its halo, a peak's foot, a
   * group of spires), which the critique samples to tell a subject a window
   * edge cuts in half from one that shows.
   */
  subjects: { layer: number; type: string; x: number; y: number; half: number }[]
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
  /**
   * The style chain to run over the raster before the grain (chain/run.ts),
   * or null for none. The SVG never includes it.
   */
  style: StyleJob | null
  /**
   * The scene in ID mode (its G-buffer's SVG and ID table,
   * chain/idmap.ts): when the style chain reads it, or when asked
   * (`opts.idMap`, the ID-map debug view); else null.
   */
  ids: GbufferJob | null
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
  opts: { idMap?: boolean } = {},
): Rendered {
  const palette: WallPalette = { ...base, ...spec.pin }
  const comp = composition(geometry, spec.horizon, spec.composition)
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
    // A GL layer's bitmap for its job (its color one, or its ID one), counting the job and whether it is pending.
    const glFor = (job: GlJob, i: number): string | null => {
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
        gl: (job) => glFor(job, i),
      }
      const defsBefore = c.defs.length
      const prev = outputs[outputs.length - 1]
      // A filter layer replaces every layer so far: keep them to undo it.
      const wrapped = prim.wraps ? outputs.slice() : null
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
        if (wrapped) {
          outputs.length = 0
          outputs.push(svg)
          bodyChars = svg.length
        } else if (layer.type === "shadowed" && outputs.length) {
          bodyChars += svg.length - outputs[outputs.length - 1]!.length
          outputs[outputs.length - 1] = svg
        } else {
          bodyChars += svg.length
          outputs.push(svg)
        }
        if (prim.subject) subjects.push({ layer: i, type: layer.type, x: env.x(layer.x ?? "focus"), y: subjectY(layer, env, lines), half: subjectHalf(layer) })
      } catch (e) {
        errors.push(`layers[${i}] (${layer.type}): ${(e as Error)?.message ?? String(e)}`)
      }
      for (let d = defsBefore; d < c.defs.length; d++) defsChars += c.defs[d]!.length
      if (size() > limits.chars) {
        errors.push(`layers[${i}] (${layer.type}): the scene passed the ${limits.chars}-character render limit; render stopped`)
        // Keep what fits: undo the layer that crossed the line.
        if (wrapped) outputs.splice(0, outputs.length, ...wrapped)
        else {
          outputs.length = outBefore
          if (prev !== undefined && outBefore > 0) outputs[outBefore - 1] = prev
        }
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
    const x = (v: unknown) => pos(v, "x")
    const y = (v: unknown) => pos(v, "y")
    // The scene again in ID mode, for a chain that reads its structure (or the ID-map view).
    let ids: GbufferJob | null = null
    if (opts.idMap || (spec.style && chainReadsGbuffer(spec.style)))
      try {
        const made = renderIdMap(spec.layers, spec.seed, { comp, x, y, w, h, gl: glFor, chars: limits.chars })
        for (const e of made.errors) errors.push(`ID map: ${e}`)
        ids = made.gbuffer
      } catch (e) {
        errors.push(`ID map: ${(e as Error)?.message ?? String(e)}`)
      }
    let style: StyleJob | null = null
    if (spec.style?.length)
      try {
        const layers = spec.layers.map((l) => ({ type: l.type, solid: idKind(l) === "solid" }))
        style = styleJob(spec.style, { color, x, y, W: comp.W, H: comp.H, bar: comp.barBottom, w, h, seed: spec.seed, layers, gbuffer: ids })
      } catch (e) {
        errors.push(`style: ${(e as Error)?.message ?? String(e)}`)
      }
    return { svg: document(c, outputs.join(""), w, h), grain: spec.grain, subjects, errors, palette, comp, gl: { jobs, pending }, style, ids }
  } catch (e) {
    // Out of memory joining, or anything else: an empty picture and the reason.
    errors.push(`render: ${(e as Error)?.message ?? String(e)}`)
    return { svg: document({ ...c, defs: [] }, "", w, h), grain: spec.grain, subjects: [], errors, palette, comp, gl: { jobs, pending }, style: null, ids: null }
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

/** Half the width of a subject's body, design px (halos and glows left out). */
function subjectHalf(layer: Record<string, unknown>): number {
  const n = (v: unknown) => (typeof v === "number" && Number.isFinite(v) ? v : 0)
  if (layer.type === "sun" || layer.type === "crescent") return n(layer.r)
  if (layer.type === "peak") return n(layer.width) / 2
  if (layer.type === "spires") return n(layer.spread) / 2 + n(layer.width) / 2
  // A cabin, pagoda or house is 60 to 70 px wide at size 1.
  if (layer.type === "building") return 32 * n(layer.size)
  // An emblem's body: its half-width (a planet's ring left out).
  if (layer.type === "emblem") return n(layer.size) * (layer.kind === "planet" ? 1 : (EMBLEM_BOX[layer.kind as Emblem]?.half ?? 1))
  return 0
}

/** An SVG string as a data URL (for <img> and CSS backgrounds). */
export function svgDataUrl(svg: string): string {
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`
}
