// What the wallpaper layer draws, shared by Wallpaper.vue and the window
// glass (gap:window-glass), which shows a blurred copy of the same picture
// under translucent windows.
//
// In order: a live scene spec (gap:procedural-wallpaper, re-themed by the
// palette as you edit), a gradient (same gap), the look's image, the scene
// standing in for its own WebP when the image is not available (an agent's
// new look before anyone rasterized it: the WebP is exactly this render), or
// a flat color.

import { computed, inject, provide, reactive, watchEffect, type ComputedRef, type InjectionKey } from "vue"
import { OUTPUTS, state } from "../state"
import type { Theme } from "./theme"
import { derivePalette, type WallPalette } from "../wallpaper/palette.ts"
import { renderSpec, svgDataUrl, type DesktopGeometry } from "../wallpaper/render.ts"
import { validateSpec, type SceneSpec } from "../wallpaper/spec.ts"
import { addGrainPixels, sceneFile, sceneHash } from "../wallpaper/grain.ts"

/** The palette roles for a theme's look. */
export function wallPaletteOf(t: Theme): WallPalette {
  const p = t.r.palette
  return derivePalette({ background: p.background, foreground: p.foreground, accent: p.accent, polarity: t.r.polarity, terminal: t.r.terminal ?? undefined })
}

/** The desktop geometry a scene composes against: the bar band from the theme, the default strip's open third. */
export function geometryOf(t: Theme): DesktopGeometry {
  const out = OUTPUTS[state.output]
  const b = t.bar
  const barBottom = state.surfaces.bar && b.edge === "top" ? b.height + b.margin[0] : 0
  return { w: out.w, h: out.h, barBottom, open: { x0: Math.round(out.w * 0.667), x1: out.w } }
}

/** Render a spec for a theme; null when the spec does not validate. */
export function renderFor(t: Theme, spec: unknown, size?: { w: number; h: number }) {
  const v = validateSpec(spec)
  if (!v.spec) return null
  return renderSpec(v.spec, wallPaletteOf(t), geometryOf(t), size)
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

/** Whether the look's image is its scene's own file. */
export function isStandIn(t: Theme, scene: SceneSpec | null): scene is SceneSpec {
  return !!scene && !t.r.wallpaper.color && t.r.wallpaper.image === sceneFile(scene)
}

function bakeKey(t: Theme, scene: SceneSpec): string {
  return sceneHash({ scene, palette: wallPaletteOf(t), geometry: geometryOf(t) })
}

async function bake(t: Theme, scene: SceneSpec, key: string): Promise<void> {
  const out = OUTPUTS[state.output]
  const r = renderFor(t, scene, { w: out.w, h: out.h })
  if (!r || r.errors.length) return
  const img = new Image()
  img.src = svgDataUrl(r.svg)
  await img.decode()
  const c = document.createElement("canvas")
  c.width = out.w
  c.height = out.h
  const ctx = c.getContext("2d")
  if (!ctx) return
  ctx.drawImage(img, 0, 0, out.w, out.h)
  if (r.grain > 0) {
    const im = ctx.getImageData(0, 0, out.w, out.h)
    addGrainPixels(im.data, r.grain)
    ctx.putImageData(im, 0, 0)
  }
  const blob = await new Promise<Blob | null>((res) => c.toBlob(res, "image/webp", 0.9))
  if (!blob) return
  while (baked.size >= BAKED_MAX) {
    const [old, url] = baked.entries().next().value as [string, string]
    URL.revokeObjectURL(url)
    baked.delete(old)
  }
  baked.set(key, URL.createObjectURL(blob))
}

/** Bake the WebP a stand-in look names, when the scene shows it and it is not baked yet (browser only). */
export function useStandInBaker(t: ComputedRef<Theme>) {
  if (typeof document === "undefined" || typeof Image === "undefined" || typeof URL.createObjectURL !== "function") return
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
  return computed(() => {
    const th = t.value
    const wp = th.r.wallpaper
    const lab = th.lab
    const scene = th.look.lab?.["wallpaper-scene"] ?? null
    const paintScene = (spec: SceneSpec): WallpaperPaint | null => {
      const r = renderFor(th, spec)
      if (!r) return null
      const k = OUTPUTS[state.output].w / r.comp.W
      return {
        style: { backgroundColor: th.comp.background, backgroundImage: `url("${svgDataUrl(r.svg)}")`, backgroundSize: "100% 100%", backgroundRepeat: "no-repeat" },
        grain: spec.grain,
        scene: spec,
        subjects: r.subjects.map((s) => ({ type: s.type, x: s.x * k, y: s.y * k })),
      }
    }
    const grain = th.fx("grain") && lab.grain ? lab.grain : 0
    if (showsLiveScene(th)) {
      const p = paintScene(lab["wallpaper-scene"]!)
      if (p) return p
    }
    // The scene's own file: what scoot loads, baked with its grain.
    if (isStandIn(th, scene)) {
      const p = paintScene(scene)
      const url = baked.get(bakeKey(th, scene))
      if (p && url) return { ...p, style: { backgroundColor: wp.fill, backgroundImage: `url("${url}")`, backgroundSize: "100% 100%", backgroundRepeat: "no-repeat" }, grain: 0 }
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
    return { style: { background: wp.color ?? th.comp.background }, grain, scene: null, subjects: [] }
  })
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
