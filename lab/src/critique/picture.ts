// Pictures for the critique loop, drawn in the page: the wallpaper as the
// stage shows it in native mode, at a small size, with the desktop a
// default layout gives drawn over it, and the frame the image metrics
// judge it against. One wallpaper canvas, one desktop canvas and one
// metrics canvas serve every call; each call's drawing and readback run
// in one synchronous stretch, so overlapping calls never share a canvas
// mid-draw. Nothing here throws.

import { OUTPUTS, state } from "../state"
import type { Theme } from "../scene/theme"
import type { StyleJob } from "../wallpaper/chain/types.ts"
import { geometryOf, isStandIn, renderComplete, wallPaletteOf } from "../scene/wallpaper"
import type { DesktopGeometry } from "../wallpaper/render"
import { coverOf, defaultLayouts, subjectShown, type DefaultLayout, type LayoutName } from "../scene/visibility"
import { defaultDesktop } from "../tokens/desktop"
import { focusSpan, svgDataUrl, type Rendered } from "../wallpaper/render"
import type { SceneSpec } from "../wallpaper/spec"
import { drawDesktop } from "./desktop"
import { barBand, CRITIQUE_W, measure, metricIssues, type Frame, type ImageMetrics } from "./score"

/** A preview's width range and default, px. */
export const PREVIEW = { min: 320, max: 640, width: 480 } as const
/**
 * The largest base64 PNG one preview image returns, characters: the
 * lab_wallpaper_file chunk size (about 730 KB of PNG). A 640 px wide
 * wallpaper of a shipped look is at most about 530 thousand.
 */
export const PREVIEW_MAX_CHARS = 1_000_000

export type Fail = { ok: false; error: string; errors?: string[] }
const fail = (error: string, errors?: string[]): Fail => (errors ? { ok: false, error, errors } : { ok: false, error })

/** Whether this runtime has a canvas to draw on. */
export const hasCanvas = () => typeof document !== "undefined" && typeof document.createElement === "function" && typeof Image !== "undefined"

/**
 * What the stage is at one moment: the output, whether the bar and the
 * windows show, and the scene geometry that follows. Taken once per preview
 * or sweep, so a later lab.setOutput or lab.toggleSurface cannot mix two
 * geometries in one result.
 */
export interface Stage {
  out: { w: number; h: number }
  bar: boolean
  windows: boolean
  geometry: DesktopGeometry
  /** The bar's exclusive zone the strip lays windows out under, or null without a bar. */
  bandBar: { edge: "top" | "bottom"; exclusive: number } | null
}

export function stageOf(t: Theme): Stage {
  const o = OUTPUTS[state.output]
  const bar = state.surfaces.bar
  return {
    out: { w: o.w, h: o.h },
    bar,
    windows: state.surfaces.windows,
    geometry: geometryOf(t),
    bandBar: bar ? { edge: t.bar.edge, exclusive: t.bar.height + (t.bar.edge === "top" ? t.bar.margin[0] : t.bar.margin[2]) } : null,
  }
}

/** The layouts scoot's default config gives a workspace under this stage's bar. */
export function layoutsOf(stage: Stage): DefaultLayout[] {
  return defaultLayouts(stage.out, stage.bandBar, defaultDesktop().layout)
}

/** What a picture is: a scene to render, an image, or a flat color. */
export type Source = { kind: "scene"; spec: SceneSpec } | { kind: "image"; url: string; mode: string; fill: string } | { kind: "color"; color: string }

/**
 * The picture the stage shows for a theme in native mode (useWallpaper's
 * order without the aspirational paints): the scene when the look's image
 * is its scene's own file, else the look's image, else its scene, else a
 * flat color.
 */
export function sourceOf(t: Theme): Source {
  const wp = t.r.wallpaper
  const scene = t.look.lab?.["wallpaper-scene"] ?? null
  if (isStandIn(t, scene)) return { kind: "scene", spec: scene }
  if (!wp.color && t.wallpaperUrl) return { kind: "image", url: t.wallpaperUrl, mode: wp.mode, fill: wp.fill }
  if (!wp.color && scene) return { kind: "scene", spec: scene }
  return { kind: "color", color: wp.color ?? t.comp.background }
}

/** The frame a wallpaper is judged against: the output, the bar band, the default layouts, the third, the subjects (output px), the look's palette roles (unpinned). */
export function frameOf(t: Theme, rendered: Rendered | null, spec: SceneSpec | null, stage: Stage = stageOf(t), layouts: readonly DefaultLayout[] = layoutsOf(stage)): Frame {
  const out = stage.out
  const k = rendered ? out.w / rendered.comp.W : 1
  // The look's own roles, without the spec's pins: a pinned role is a color
  // the look did not choose, so it counts as drift.
  const palette = wallPaletteOf(t)
  const composition = spec?.composition ?? "right"
  return {
    out: { w: out.w, h: out.h },
    barBottom: stage.geometry.barBottom,
    layouts,
    third: focusSpan(out.w, composition),
    composition,
    subjects: (rendered?.subjects ?? []).map((s) => ({ type: s.type, x: s.x * k, y: s.y * k, half: s.half * k })),
    // White and black are fixed roles, not the look's.
    roles: Object.entries(palette)
      .filter(([name]) => name !== "white" && name !== "black")
      .map(([name, hex]) => ({ name, hex })),
    grain: spec?.grain ?? 0,
    scene: !!spec,
  }
}

// --- drawing ---------------------------------------------------------------------

const canvases: Record<"wall" | "desk" | "metrics", HTMLCanvasElement | null> = { wall: null, desk: null, metrics: null }

/** A pooled canvas at w x h, cleared; null without a 2D context. */
function canvas(which: keyof typeof canvases, w: number, h: number): { c: HTMLCanvasElement; ctx: CanvasRenderingContext2D } | null {
  let c = canvases[which]
  if (!c) c = canvases[which] = document.createElement("canvas")
  // Resizing clears it; the same size keeps its bitmap, so clear by hand.
  if (c.width !== w || c.height !== h) {
    c.width = w
    c.height = h
  }
  const ctx = c.getContext("2d", { willReadFrequently: which === "metrics" })
  if (!ctx) return null
  ctx.setTransform(1, 0, 0, 1, 0, 0)
  ctx.globalAlpha = 1
  ctx.globalCompositeOperation = "source-over"
  ctx.clearRect(0, 0, w, h)
  return { c, ctx }
}

async function decode(src: string): Promise<HTMLImageElement> {
  const img = new Image()
  img.src = src
  await img.decode()
  return img
}

/** Draw a picture over a w x h context: a scene's bitmap edge to edge, an image by its mode over its fill, or a flat color. */
function paint(ctx: CanvasRenderingContext2D, src: Source, img: HTMLImageElement | null, w: number, h: number) {
  if (src.kind === "color" || !img) {
    ctx.fillStyle = src.kind === "color" ? src.color : src.kind === "image" ? src.fill : "#000000"
    ctx.fillRect(0, 0, w, h)
    return
  }
  if (src.kind === "scene") {
    ctx.drawImage(img, 0, 0, w, h)
    return
  }
  ctx.fillStyle = src.fill
  ctx.fillRect(0, 0, w, h)
  const iw = img.naturalWidth || img.width
  const ih = img.naturalHeight || img.height
  if (!(iw > 0 && ih > 0)) return
  if (src.mode === "stretch") return ctx.drawImage(img, 0, 0, w, h)
  // fill (cover) and fit (contain); center and tile are drawn as fill.
  const s = src.mode === "fit" ? Math.min(w / iw, h / ih) : Math.max(w / iw, h / ih)
  ctx.drawImage(img, (w - iw * s) / 2, (h - ih * s) / 2, iw * s, ih * s)
}

export interface Shot {
  w: number
  h: number
  rendered: Rendered | null
  /** The picture at CRITIQUE_W, before grain, when asked for. */
  pixels: ImageData | null
  /** PNGs of the wallpaper and of the desktop over it, when asked for. */
  wallpaper: Promise<Blob | null> | null
  desktop: Promise<Blob | null> | null
}

const toBlob = (c: HTMLCanvasElement) => new Promise<Blob | null>((res) => c.toBlob(res, "image/png"))

/**
 * Draw a picture at w x h (a scene rendered at that size against the
 * stage's geometry, its GL layers drawn first) and, as asked, read it back
 * at the critique's size and encode it alone and with `windows` and the bar
 * over it. The picture has no grain: the scene's SVG is drawn at this size
 * and the bake's grain is never added (afterglow's 0.1 is triangular noise
 * of ±10 levels at full size, about 1 level of spread once averaged down to
 * 480 px).
 */
export async function shoot(t: Theme, src: Source, w: number, h: number, stage: Stage, opts: { pixels: boolean; images: boolean; windows: readonly { x: number; y: number; w: number; h: number }[] }): Promise<Shot | Fail> {
  if (!hasCanvas()) return fail("needs a browser")
  let img: HTMLImageElement | null = null
  let rendered: Rendered | null = null
  let styler: ((c: HTMLCanvasElement, job: StyleJob) => unknown) | null = null
  try {
    if (src.kind === "scene") {
      const { r, error } = await renderComplete(t, src.spec, { w, h }, stage.geometry)
      if (error) return fail(error)
      if (!r) return fail("the scene spec was refused")
      if (r.errors.length) return fail("the scene failed to render", r.errors)
      if (r.gl.pending.length) return fail("a GL layer has no bitmap; try again")
      rendered = r
      img = await decode(svgDataUrl(r.svg))
      // The style chain runs over the drawn picture, as the bake does (raster.ts).
      if (r.style) styler = (await import("../wallpaper/chain/run.ts")).styleCanvas
    } else if (src.kind === "image") img = await decode(src.url)
  } catch (e) {
    return fail(`the picture failed to load: ${String((e as Error)?.message ?? e).slice(0, 120)}`)
  }
  // From here to the end, no await: the pooled canvases are this call's alone.
  const wall = canvas("wall", w, h)
  if (!wall) return fail("no 2d context")
  paint(wall.ctx, src, img, w, h)
  const style = rendered?.style ?? null
  if (style && styler)
    try {
      styler(wall.c, style)
    } catch (e) {
      return fail(`the style chain failed: ${String((e as Error)?.message ?? e).slice(0, 160)}`)
    }
  let pixels: ImageData | null = null
  if (opts.pixels) {
    const mh = Math.max(1, Math.round((CRITIQUE_W * stage.out.h) / stage.out.w))
    if (w === CRITIQUE_W && h === mh) pixels = wall.ctx.getImageData(0, 0, w, h)
    else {
      // Another size: the same picture again at the critique's, so the metrics compare.
      const m = canvas("metrics", CRITIQUE_W, mh)
      if (!m) return fail("no 2d context")
      // A styled picture is scaled from the drawn one: its chain ran at w x h.
      if (style) m.ctx.drawImage(wall.c, 0, 0, CRITIQUE_W, mh)
      else paint(m.ctx, src, img, CRITIQUE_W, mh)
      pixels = m.ctx.getImageData(0, 0, CRITIQUE_W, mh)
    }
  }
  let wallpaper: Promise<Blob | null> | null = null
  let desktop: Promise<Blob | null> | null = null
  if (opts.images) {
    wallpaper = toBlob(wall.c)
    const desk = canvas("desk", w, h)
    if (!desk) return fail("no 2d context")
    desk.ctx.drawImage(wall.c, 0, 0)
    drawDesktop(desk.ctx, t, opts.windows, defaultDesktop().layout.gap, stage.out, w / stage.out.w, stage.bar)
    desktop = toBlob(desk.c)
  }
  return { w, h, rendered, pixels, wallpaper, desktop }
}

/** A blob's bytes as base64, capped at PREVIEW_MAX_CHARS. */
export async function base64Of(blob: Blob | null, what: string): Promise<{ ok: true; base64: string; bytes: number } | Fail> {
  if (!blob) return fail(`could not encode the ${what}`)
  const url = await new Promise<string | null>((res) => {
    const fr = new FileReader()
    fr.onload = () => res(typeof fr.result === "string" ? fr.result : null)
    fr.onerror = () => res(null)
    fr.readAsDataURL(blob)
  })
  if (!url) return fail(`could not read the ${what}`)
  const base64 = url.slice(url.indexOf(",") + 1)
  if (base64.length > PREVIEW_MAX_CHARS) return fail(`the ${what} PNG is ${Math.round(blob.size / 1024)} KB, over the ${Math.round((PREVIEW_MAX_CHARS * 3) / 4 / 1024)} KB cap; ask for a smaller width`)
  return { ok: true, base64, bytes: blob.size }
}

// --- scoring ---------------------------------------------------------------------

export interface Scored {
  metrics: ImageMetrics | null
  bar: { stdev: number; calm: boolean; mean: string } | null
  /** Each subject and the default layouts that hide it (output px). */
  subjects: { type: string; x: number; y: number; hidden_in: LayoutName[] }[]
  issues: string[]
}

/**
 * Score a picture read back at the critique's size against its frame: the
 * image metrics and their issues, the bar band's calm, and which default
 * layouts hide each subject (a layout whose columns fill the width is not
 * counted, as the critique does not).
 */
export function score(px: ImageData, frame: Frame, fills: ReadonlySet<LayoutName> = new Set()): Scored {
  const k = px.width / frame.out.w
  const pixels = { data: px.data, w: px.width, h: px.height }
  const metrics = measure(pixels, frame)
  const bar = frame.barBottom > 0 ? barBand(pixels, frame.barBottom * k) : null
  const issues: string[] = []
  if (bar && !bar.calm) issues.push(`wallpaper: busy under the bar (luminance stdev ${bar.stdev}); keep the top ${frame.barBottom}px plain (sky, no stars or detail)`)
  const subjects = frame.subjects.map((s) => {
    const hidden_in = frame.layouts.filter((l) => !subjectShown(s, coverOf(frame.out, frame.barBottom, l.windows)).visible).map((l) => l.name)
    return { type: s.type, x: Math.round(s.x), y: Math.round(s.y), hidden_in }
  })
  for (const s of subjects) {
    const open = s.hidden_in.filter((n) => !fills.has(n))
    if (open.length) issues.push(`wallpaper: the ${s.type} at (${s.x}, ${s.y}) is hidden on ${open.map((n) => frame.layouts.find((l) => l.name === n)?.label ?? n).join(" and ")} under scoot's default layout (composition "${frame.composition}")`)
  }
  if (metrics) issues.push(...metricIssues(metrics, frame))
  return { metrics, bar, subjects, issues }
}
