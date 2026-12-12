// Render a validated scene spec to SVG, for a palette and a composition.
// Pure: the lab calls it client-side (instant, re-themes live), the Node
// rasterizer calls it to write the WebP scoot loads.

import { timePalette } from "./variants.ts"
import { isSubject, landLine, PRIMITIVE_BY_TYPE, type Env, type Params } from "./catalog.ts"
import { openPoint, resolvePos } from "./anchors.ts"
import { subjectHalf, subjectPoint } from "./keepclear.ts"
import { resolveColor, type ColorRef, type WallPalette } from "./palette.ts"
import type { SceneComposition, SceneSpec } from "./spec.ts"
import { document, makeCtx, type Composition, type Pt } from "./svg.ts"
import type { GlJob, GlSource } from "./gl/jobs.ts"
import { chainReadsGbuffer, styleJob } from "./chain/job.ts"
import { renderIdMap } from "./chain/idmap.ts"
import { idKind } from "./chain/idrules.ts"
import type { GbufferJob, StyleJob } from "./chain/types.ts"
import { OBSERVATORY_SCALE } from "./places/observatory.ts"
import { skylineSubject } from "./places/skyline.ts"
import { bridgeSubject } from "./places/bridge.ts"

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
  const free = openPoint(g)
  return {
    W: DESIGN_W,
    H,
    barBottom,
    open: { x0, x1 },
    focus: { x: (x0 + x1) / 2, y: Math.max(barBottom + 120, hz - H * 0.2) },
    horizon: hz,
    free: { x: free.x * k, y: free.y * k },
  }
}

/**
 * The points a scene's scene3d layers export (prop:<id>, set:window), in
 * design px at `comp`: what the renderer resolves positions with and what
 * the validator's keep-clear rules box layers with (the same numbers).
 * `subject` resolves a mirrored scene3d anchor; a layer whose anchors fail
 * adds to `errors` (never throws).
 */
export function exportedAnchors(spec: { seed: number; layers: readonly Params[] }, comp: Composition, subject: { x: number; y: number } | null, errors?: string[]): Map<string, [number, number]> {
  const named = new Map<string, [number, number]>()
  spec.layers.forEach((layer, i) => {
    const prim = PRIMITIVE_BY_TYPE.get(layer.type as string)
    if (!prim?.anchors) return
    try {
      for (const [k, v] of Object.entries(prim.anchors(layer, { comp, seed: spec.seed + i * 7919, x: (v) => resolvePos(v, "x", comp, subject) }))) named.set(k, v)
    } catch (e) {
      errors?.push(`layers[${i}] (${layer.type}): its anchors: ${(e as Error)?.message ?? String(e)}`)
    }
  })
  return named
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
  /**
   * The body's top-level markup, one entry per layer as drawn (after a
   * filter layer's wrap and a shadow's swap): `svg` ends with
   * `parts.join("")` and `</svg>`. The bake splits the picture at its GL
   * layers' embeds with it (scripts/bake.cjs compositePlan).
   */
  parts: string[]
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
  // Pins first, then the time preset over the whole palette (a pinned sky darkens at night too).
  const palette: WallPalette = timePalette({ ...base, ...spec.pin }, spec.time)
  const comp = composition(geometry, spec.horizon, spec.composition)
  if (spec.outputs?.fit === "horizontal") comp.fit = "horizontal"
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
    // Where the scene's subject sits, for a mirrored (counterweight) position.
    // (first without the exported anchors, which a scene3d layer computes from its own params)
    const subject0 = subjectPoint(spec, comp)
    // The points scene3d layers export, first: any layer may name one, before or after the layer that exports it.
    const named = exportedAnchors(spec, comp, subject0, errors)
    // A subject at an exported anchor sits where the renderer puts it.
    const subject = named.size ? subjectPoint(spec, comp, named) : subject0
    // The `sun` anchor (only params marked `sun` take it): the scene's sun layer's own position.
    const lit = sunLayer(spec.layers)
    const sun = { x: resolvePos(lit.x, "x", comp, subject, named), y: resolvePos(lit.y, "y", comp, subject, named) }
    const pos = (v: unknown, axis: "x" | "y"): number => resolvePos(v, axis, comp, subject, named, sun)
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
        if (typeof r !== "string" && r.subject) subjects.push({ layer: i, type: layer.type, ...r.subject })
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
        if (isSubject(prim, layer)) subjects.push({ layer: i, type: layer.type, x: env.x(layer.x ?? "focus"), y: subjectY(layer, env, lines), half: subjectHalf(layer, comp, env.y) })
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
    return { svg: document(c, outputs.join(""), w, h), grain: spec.grain, subjects, errors, palette, comp, gl: { jobs, pending }, style, ids, parts: outputs }
  } catch (e) {
    // Out of memory joining, or anything else: an empty picture and the reason.
    errors.push(`render: ${(e as Error)?.message ?? String(e)}`)
    return { svg: document({ ...c, defs: [] }, "", w, h), grain: spec.grain, subjects: [], errors, palette, comp, gl: { jobs, pending }, style: null, ids: null, parts: [] }
  }
}

/**
 * Where the scene's sun is (the `sun` anchor): its first sun, crescent or
 * sun emblem layer's x and y (each defaulting as that layer does), so a
 * shader's light lines up with the disc drawn; with none, where a default
 * sun layer would stand. The positions it returns never name the `sun`
 * anchor (those layers do not take it).
 */
export function sunLayer(layers: readonly Record<string, unknown>[]): { x: unknown; y: unknown } {
  const l = layers.find((l) => l.type === "sun" || l.type === "crescent" || (l.type === "emblem" && l.kind === "sun"))
  const params = PRIMITIVE_BY_TYPE.get(typeof l?.type === "string" ? l.type : "sun")?.params
  return { x: l?.x ?? params?.x?.default ?? "focus", y: l?.y ?? params?.y?.default ?? "horizon" }
}

/** A subject's visual center height. */
function subjectY(layer: Record<string, unknown>, e: Env, lines: Pt[][]): number {
  if (layer.type === "peak") return (e.y(layer.top) + e.y(layer.base)) / 2
  if (layer.type === "spires") return e.y(layer.base) - (layer.height as number) / 2
  if (layer.type === "skyline") return skylineSubject(layer, e.y(layer.base)).y
  if (layer.type === "bridge") return bridgeSubject(layer, e.c, e.y).y
  if (layer.type === "building") {
    // The ridgeline it stands on (its `line`), as the building itself picks it.
    const line = landLine(layer, { lines })
    const x = e.x(layer.x)
    if (line) for (let i = 1; i < line.length; i++) if (line[i]![0] >= x) return line[i]![1] - (layer.kind === "observatory" ? 38 * OBSERVATORY_SCALE : 40) * (layer.size as number)
    return e.y(layer.y)
  }
  return e.y(layer.y)
}

/** An SVG string as a data URL (for <img> and CSS backgrounds). */
export function svgDataUrl(svg: string): string {
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`
}
