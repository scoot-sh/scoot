// What the wallpaper layer draws, shared by Wallpaper.vue and the window
// glass (gap:window-glass), which shows a blurred copy of the same picture
// under translucent windows.
//
// In order: a live scene spec (gap:procedural-wallpaper, re-themed by the
// palette as you edit), a gradient (same gap), the look's image, the scene
// standing in for its own WebP when the image is not available (an agent's
// new look before anyone rasterized it: the WebP is exactly this render), or
// a flat color.

import { computed, inject, provide, type ComputedRef, type InjectionKey } from "vue"
import { OUTPUTS, state } from "../state"
import type { Theme } from "./theme"
import { derivePalette, type WallPalette } from "../wallpaper/palette.ts"
import { renderSpec, svgDataUrl, type DesktopGeometry } from "../wallpaper/render.ts"
import { validateSpec, type SceneSpec } from "../wallpaper/spec.ts"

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
    if (th.fx("procedural-wallpaper") && lab["wallpaper-scene"]) {
      const p = paintScene(lab["wallpaper-scene"])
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
  provide(KEY, paint)
  return paint
}

export function injectWallpaper(): ComputedRef<WallpaperPaint> {
  const p = inject(KEY)
  if (!p) throw new Error("injectWallpaper outside a Desktop")
  return p
}
