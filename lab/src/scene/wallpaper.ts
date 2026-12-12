// What the wallpaper layer draws, shared by Wallpaper.vue and the window
// glass (gap:window-glass), which shows a blurred copy of the same picture
// under translucent windows.
//
// In order: a live scene spec (gap:procedural-wallpaper, re-themed by the
// palette as you edit), a gradient (same gap), the look's image, the scene
// standing in for its own WebP when the image is not available (an agent's
// new look before anyone rasterized it: the WebP is exactly this render), or
// a flat color.
//
// A scene is never painted as live SVG: the browser would re-rasterize its
// filters (each blur a full-canvas pass) on every repaint of every box that
// shows it, the wallpaper and each glass window, so a workspace switch cost a
// full render or more. It is drawn once to a bitmap at the output size, the
// way scoot shows a static WebP, and the paint shows that bitmap (or, while
// the first one renders, the previous one or the plain fill). Without a
// browser canvas (the tests) the SVG itself is the paint. Every bitmap is
// cached across reloads (raster.ts), so a reload draws nothing.

import { computed, inject, provide, reactive, ref, watchEffect, type ComputedRef, type InjectionKey } from "vue"
import { OUTPUTS, state } from "../state"
import type { Theme } from "./theme"
import { derivePalette, type WallPalette } from "../wallpaper/palette.ts"
import { renderSpec, svgDataUrl, type DesktopGeometry, type Rendered } from "../wallpaper/render.ts"
import type { StyleJob } from "../wallpaper/chain/types.ts"
import { hashForm, legacySpecFile, specFile, validateSpec, type SceneSpec } from "../wallpaper/spec.ts"
import { sceneHash } from "../wallpaper/grain.ts"
import { cachedBitmap, canRaster, rasterBoth, rasterScene } from "./raster"
import { bitmapError, bitmapFor, ensureBitmaps, glSupport, onBitmaps } from "../wallpaper/gl/bitmaps.ts"

// Bumped when a GL layer's bitmap lands, so every paint that waited on one renders again.
const glTick = ref(0)
onBitmaps(() => glTick.value++)

/** The palette roles for a theme's look. */
export function wallPaletteOf(t: Theme): WallPalette {
  const p = t.r.palette
  return derivePalette({ background: p.background, foreground: p.foreground, accent: p.accent, polarity: t.r.polarity, terminal: t.r.terminal ?? undefined })
}

/**
 * The desktop geometry a scene composes against: the output and the bar band
 * from the theme. Where the subject goes is the scene's own `composition`,
 * part of the spec, so the scene's hash already covers it.
 */
export function geometryOf(t: Theme): DesktopGeometry {
  const out = OUTPUTS[state.output]
  const b = t.bar
  const barBottom = state.surfaces.bar && b.edge === "top" ? b.height + b.margin[0] : 0
  return { w: out.w, h: out.h, barBottom }
}

/**
 * Render a spec for a theme, with the GL bitmaps the page has; null when the
 * spec does not validate. A GL layer without its bitmap yet is left out and
 * listed in `gl.pending` (see renderComplete). `geometry` defaults to the
 * stage's now; a caller that must not see the stage change mid-way (a
 * sweep) passes the one it took at its start.
 */
export function renderFor(t: Theme, spec: unknown, size?: { w: number; h: number }, geometry: DesktopGeometry = geometryOf(t), opts?: { idMap?: boolean }) {
  const v = validateSpec(spec)
  if (!v.spec) return null
  return renderSpec(v.spec, wallPaletteOf(t), geometry, size, undefined, bitmapFor, opts)
}

/**
 * Render a spec with every GL layer drawn: draws the bitmaps it lacks first
 * (timed: `glMs` is how long the GL draws blocked the page). `error` when a
 * bitmap cannot be drawn (no WebGL2, a lost context). Without a browser
 * there is nothing to draw, and the render keeps its pending layers.
 */
export async function renderComplete(
  t: Theme,
  spec: unknown,
  size?: { w: number; h: number },
  geometry: DesktopGeometry = geometryOf(t),
  opts?: { idMap?: boolean },
): Promise<{ r: Rendered | null; glMs: number; error?: string }> {
  let r = renderFor(t, spec, size, geometry, opts)
  if (!r || !r.gl.pending.length || glSupport() === undefined) return { r, glMs: 0 }
  const e = await ensureBitmaps(r.gl.jobs)
  if (!e.ok) return { r, glMs: e.ms, error: e.error }
  r = renderFor(t, spec, size, geometry, opts)
  if (r?.gl.pending.length) return { r, glMs: e.ms, error: "a GL layer's bitmap was dropped before it was used; try again" }
  return { r, glMs: e.ms }
}

// --- the scene's own WebP, baked in the browser ---------------------------------
//
// A look whose image is its scene's file (wallpaper-<hash>.webp, from
// lab.composeWallpaper or generateLook) shows, wherever the real file would
// show (native mode, or without gap:procedural-wallpaper), exactly what scoot
// would load: the scene rasterized at the output size with its grain baked in,
// the way lab.wallpaperFile() and scripts/wallpapers.cjs write it. Until that
// bake lands (a few frames), the scene's SVG stands in with an overlay grain.

const baked = reactive(new Map<string, string>())
const baking = new Set<string>()
const BAKED_MAX = 8

/** Insert into a bounded map of blob URLs, revoking the oldest. */
function putUrl(m: Map<string, string>, key: string, url: string, max: number) {
  while (m.size >= max) {
    const [old, u] = m.entries().next().value as [string, string]
    URL.revokeObjectURL(u)
    m.delete(old)
  }
  m.set(key, url)
}


// --- the live scene's bitmap ----------------------------------------------------
//
// One render in flight at a time; a newer request replaces a queued one, so
// dragging a slider renders the first and the last state, not every step.

const live = reactive(new Map<string, string>())
const LIVE_MAX = 6
let liveRunning = false
let liveNext: { key: string; svg: string; w: number; h: number; style: StyleJob | null } | null = null

function requestLive(key: string, svg: string, w: number, h: number, style: StyleJob | null) {
  if (live.has(key)) return
  if (liveNext?.key === key) return
  liveNext = { key, svg, w, h, style }
  if (!liveRunning) void pumpLive()
}

async function pumpLive() {
  liveRunning = true
  try {
    while (liveNext) {
      const job = liveNext
      liveNext = null
      if (live.has(job.key)) continue
      const r = await rasterScene(`live:${job.key}`, job.svg, job.w, job.h, 0, "image/png", job.style).catch(() => null)
      if (r?.url) putUrl(live, job.key, r.url, LIVE_MAX)
    }
  } finally {
    liveRunning = false
  }
}

/** Whether the look's image is its scene's own file (by today's name, or the name a look saved before the hash ignored key order). */
export function isStandIn(t: Theme, scene: SceneSpec | null): scene is SceneSpec {
  if (!scene || t.r.wallpaper.color) return false
  const image = t.r.wallpaper.image
  // Most looks name a file of their own: no need to validate the scene to say no.
  if (typeof image !== "string" || !/^wallpaper-[0-9a-f]{8}\.webp$/.test(image)) return false
  return image === specFile(scene) || image === legacySpecFile(scene)
}

/** A scene's bitmap key: the normalized scene, the palette, the geometry (output size included) and the renderer. */
function bakeKey(t: Theme, scene: SceneSpec): string {
  return sceneHash({ scene: hashForm(validateSpec(scene).spec ?? scene), palette: wallPaletteOf(t), geometry: geometryOf(t), renderer: __RENDERER__ })
}

async function bake(t: Theme, scene: SceneSpec, key: string): Promise<void> {
  const out = OUTPUTS[state.output]
  const { r, error } = await renderComplete(t, scene, { w: out.w, h: out.h })
  if (!r || r.errors.length || error || r.gl.pending.length) return
  const b = await rasterScene(`baked:${key}`, r.svg, out.w, out.h, r.grain, "image/webp", r.style)
  if (b.url) putUrl(baked, key, b.url, BAKED_MAX)
}

/**
 * The scene's baked WebP at the output size, as scoot would load it: the
 * bitmap the page already has, else the cached one, else baked now (one
 * raster, like a paint). Null without a browser canvas or on failure.
 */
export async function bakedWebp(t: Theme, scene: SceneSpec): Promise<Blob | null> {
  if (!canRaster()) return null
  const key = bakeKey(t, scene)
  const fromUrl = async (u: string | undefined) => (u ? await fetch(u).then((r) => r.blob(), () => null) : null)
  const have = (await fromUrl(baked.get(key))) ?? (await cachedBitmap(`baked:${key}`))
  if (have) return have
  await bake(t, scene, key)
  return fromUrl(baked.get(key))
}

/**
 * Rasterize a scene for a theme before it is applied, timed: both the live
 * bitmap and the baked WebP, from one draw, so applying it draws nothing
 * more. `ok: false` (with the ms it took) when the draw passed the ceiling:
 * the caller then applies nothing. A scene's GL layers draw first, and their
 * draws count toward the ceiling; `error` (with ok false) when they cannot
 * draw at all. Without a browser canvas it does nothing and passes.
 */
export async function prerasterize(t: Theme, scene: SceneSpec): Promise<{ ok: boolean; ms: number; error?: string }> {
  if (!canRaster()) return { ok: true, ms: 0 }
  const out = OUTPUTS[state.output]
  const { r, glMs, error } = await renderComplete(t, scene, { w: out.w, h: out.h })
  if (error) return { ok: false, ms: Math.round(glMs), error }
  if (!r || r.errors.length) return { ok: true, ms: 0 }
  const key = bakeKey(t, scene)
  const both = await rasterBoth({ live: `live:${key}`, baked: `baked:${key}` }, r.svg, out.w, out.h, r.grain, glMs, r.style)
  if (both.error) return { ok: false, ms: Math.round(both.ms + glMs), error: both.error }
  if (both.slow) return { ok: false, ms: Math.round(both.ms + glMs) }
  if (both.live) putUrl(live, key, both.live, LIVE_MAX)
  if (both.baked) putUrl(baked, key, both.baked, BAKED_MAX)
  return { ok: true, ms: Math.round(both.ms) }
}

/** Bake the WebP a stand-in look names, when the scene shows it and it is not baked yet (browser only). */
export function useStandInBaker(t: ComputedRef<Theme>) {
  if (!canRaster()) return
  watchEffect(() => {
    const th = t.value
    const scene = th.look.lab?.["wallpaper-scene"] ?? null
    if (!isStandIn(th, scene) || showsLiveScene(th)) return
    const key = bakeKey(th, scene)
    if (baked.has(key) || baking.has(key)) return
    baking.add(key)
    bake(th, scene, key)
      .catch(() => {})
      .finally(() => baking.delete(key))
  })
}

/** Whether gap:procedural-wallpaper draws the live scene (aspirational mode). */
function showsLiveScene(t: Theme): boolean {
  return t.fx("procedural-wallpaper") && !!t.lab["wallpaper-scene"]
}

// The markup of recent paints, so a bitmap landing (which re-runs every
// desktop's paint) does not rebuild the scene's markup.
const renders = new Map<string, Rendered>()
function remember(key: string, r: Rendered) {
  renders.delete(key)
  renders.set(key, r)
  while (renders.size > 4) renders.delete(renders.keys().next().value as string)
}

export interface WallpaperPaint {
  /** CSS background properties for a full-output box. */
  style: Record<string, string>
  /** Grain the picture carries (a scene's own, or lab.grain). */
  grain: number
  /** The scene in effect, if the picture is one. */
  scene: SceneSpec | null
  /** Where the scene's subjects landed, in output px. */
  subjects: { type: string; x: number; y: number }[]
}

export function useWallpaper(t: ComputedRef<Theme>): ComputedRef<WallpaperPaint> {
  // The bitmap this desktop showed last, kept while the next one renders.
  let shown: string | null = null
  return computed(() => {
    const th = t.value
    const wp = th.r.wallpaper
    const lab = th.lab
    const scene = th.look.lab?.["wallpaper-scene"] ?? null
    const bg = (url: string | null, fill: string): Record<string, string> =>
      url ? { backgroundColor: fill, backgroundImage: `url("${url}")`, backgroundSize: "100% 100%", backgroundRepeat: "no-repeat" } : { backgroundColor: fill }
    const paintScene = (spec: SceneSpec, standIn = false): WallpaperPaint | null => {
      const key = bakeKey(th, spec)
      // A render missing GL bitmaps is never remembered: it renders again when they land.
      void glTick.value
      const r = renders.get(key) ?? renderFor(th, spec)
      if (!r) return null
      // A chain that could not resolve here (a region empty under this
      // geometry): never paint or cache the picture without it.
      if (spec.style?.length && !r.style) return null
      if (!r.gl.pending.length) remember(key, r)
      const out = OUTPUTS[state.output]
      const k = out.w / r.comp.W
      const subjects = r.subjects.map((s) => ({ type: s.type, x: s.x * k, y: s.y * k }))
      if (!canRaster()) return { style: bg(svgDataUrl(r.svg), th.comp.background), grain: spec.grain, scene: spec, subjects }
      // No WebGL2 for its style chain: not this scene, as for a GL layer.
      if (r.style && glSupport() === false) return null
      const url = live.get(key)
      if (!url && r.gl.pending.length) {
        // No WebGL2, or a layer that cannot draw: not this scene (the look's
        // image or color shows instead, never a broken picture).
        if (glSupport() === false || r.gl.jobs.some((j) => bitmapError(j))) return null
        if (!standIn) void ensureBitmaps(r.gl.jobs)
        const fallback = shown ? (live.get(shown) ?? null) : null
        return { style: bg(fallback, th.comp.background), grain: spec.grain, scene: spec, subjects }
      }
      // A stand-in waits for its own WebP (the baker renders it); it shows a
      // live bitmap already made in the other mode, but never renders one.
      if (!url && !standIn) requestLive(key, r.svg, out.w, out.h, r.style)
      if (url) shown = key
      const fallback = shown ? (live.get(shown) ?? null) : null
      return { style: bg(url ?? fallback, th.comp.background), grain: spec.grain, scene: spec, subjects }
    }
    const grain = th.fx("grain") && lab.grain ? lab.grain : 0
    if (showsLiveScene(th)) {
      const p = paintScene(lab["wallpaper-scene"]!)
      if (p) return p
    }
    // The scene's own file: what scoot loads, baked with its grain.
    if (isStandIn(th, scene)) {
      const url = canRaster() ? baked.get(bakeKey(th, scene)) : undefined
      const p = paintScene(scene, true)
      if (p && url) return { ...p, style: bg(url, wp.fill), grain: 0 }
      if (p) return p
    }
    if (th.fx("procedural-wallpaper") && lab["wallpaper-gradient"]?.length)
      return { style: { background: `linear-gradient(${lab["wallpaper-gradient-angle"] ?? 160}deg, ${lab["wallpaper-gradient"].join(", ")})` }, grain, scene: null, subjects: [] }
    if (!wp.color && th.wallpaperUrl) {
      const base = { backgroundColor: wp.fill, backgroundImage: `url("${th.wallpaperUrl}")`, backgroundRepeat: "no-repeat", backgroundPosition: "center" }
      const size = wp.mode === "fit" ? "contain" : wp.mode === "stretch" ? "100% 100%" : wp.mode === "center" || wp.mode === "tile" ? "auto" : "cover"
      const style: Record<string, string> = { ...base, backgroundSize: size }
      if (wp.mode === "tile") Object.assign(style, { backgroundRepeat: "repeat", backgroundPosition: "0 0" })
      return { style, grain, scene: null, subjects: [] }
    }
    if (!wp.color && scene) {
      const p = paintScene(scene)
      if (p) return p
    }
    return { style: { background: flatOf(th) }, grain, scene: null, subjects: [] }
  })
}

/**
 * The flat color a theme's wallpaper falls back to: the look's color, else,
 * when it names an image the lab does not carry (an add-on look's photo in
 * a public build), the image's fill, as scootbg draws around a picture;
 * else the compositor background.
 */
export function flatOf(t: Theme): string {
  const wp = t.r.wallpaper
  return wp.color ?? (wp.image ? wp.fill : undefined) ?? t.comp.background
}

const KEY: InjectionKey<ComputedRef<WallpaperPaint>> = Symbol("wallpaper")

/** Paint once per desktop and share it (the scene renders once, not per window). */
export function provideWallpaper(t: ComputedRef<Theme>): ComputedRef<WallpaperPaint> {
  const paint = useWallpaper(t)
  useStandInBaker(t)
  provide(KEY, paint)
  return paint
}

export function injectWallpaper(): ComputedRef<WallpaperPaint> {
  const p = inject(KEY)
  if (!p) throw new Error("injectWallpaper outside a Desktop")
  return p
}
