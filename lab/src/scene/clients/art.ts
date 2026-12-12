// Procedural art for the app windows (the music player's album covers),
// drawn by the wallpaper generator in the look's palette, so every look has
// something of its own to dress. Covers are not wallpapers: they keep no bar
// band clear. The browser draws no art here, so its page never repeats the
// wallpaper's motif (Browser.vue).

import { computed, type ComputedRef } from "vue"
import type { Theme } from "../theme"
import { wallPaletteOf } from "../wallpaper"
import type { WallPalette } from "../../wallpaper/palette.ts"
import { renderSpec, svgDataUrl } from "../../wallpaper/render.ts"
import { validateSpec } from "../../wallpaper/spec.ts"

export const ART_NAMES = ["cover-a", "cover-b", "cover-c"] as const
export type Art = (typeof ART_NAMES)[number]

// A cover is not a wallpaper: there is no bar over it to keep clear.
const COVER = { keepClear: { bar: false } }

const SPECS: Record<Art, unknown> = {
  // A poster sun over swells.
  "cover-a": {
    ...COVER,
    version: 1,
    seed: 4,
    grain: 0,
    horizon: 0.66,
    layers: [
      { type: "sky", stops: [[0, "sky-mid"], [0.55, "horizon"], [1, "glow"]] },
      { type: "rings", x: 0.62, y: 0.42, r: 470, step: 80, count: 5, width: 6, color: "paper", opacity: 0.35 },
      { type: "sun", x: 0.62, y: 0.42, r: 400, top: { mix: ["paper", "sun"], t: 0.35 }, bottom: "sun", halo: 0, bands: 6 },
      { type: "waves", top: 0.66, bottom: 0.94, count: 4, amp: 60, length: 1400, from: "far", to: "ground" },
    ],
  },
  // Night peaks with a moon.
  "cover-b": {
    ...COVER,
    version: 1,
    seed: 12,
    grain: 0,
    horizon: 0.7,
    layers: [
      { type: "sky", stops: [[0, "sky-top"], [1, "horizon"]] },
      { type: "stars", count: 120, top: 0, bottom: 0.6, color: "star", size: 4, calm: false },
      { type: "crescent", x: 0.7, y: 0.25, r: 140, color: "paper", phase: 0.35, glow: "glow" },
      { type: "lowpoly", base: 0.72, amp: 380, step: 260, light: "far", dark: "mid", floor: "near", edge: "accent", edgeOpacity: 0.6, peakAt: 0.5 },
    ],
  },
  // A halftone sun in two inks.
  "cover-c": {
    ...COVER,
    version: 1,
    seed: 2,
    grain: 0,
    layers: [
      { type: "sky", stops: [[0, "fg"], [1, { mix: ["fg", "accent"], t: 0.2 }]] },
      { type: "halftone", x: 0.3, y: 0.7, reach: 1900, step: 70, dot: 34, color: "accent", opacity: 1 },
      { type: "sun", x: 0.66, y: 0.32, r: 330, top: "bg", bottom: "bg", halo: 0 },
    ],
  },
}

/** A spec as a data URL in `palette`; throws, naming `name` and the reasons, when it does not build. */
export function buildArtSpec(name: string, spec: unknown, palette: WallPalette, w: number, h: number): string {
  const v = validateSpec(spec)
  if (!v.spec) throw new Error(`window art ${name}: ${v.errors.join("; ") || "refused"}`)
  const r = renderSpec(v.spec, palette, { w, h, barBottom: 0 }, { w, h })
  return svgDataUrl(r.svg)
}

/** One window's art as a data URL in `palette`; throws when it does not build. */
export function buildArt(art: Art, palette: WallPalette, w: number, h: number): string {
  return buildArtSpec(art, SPECS[art], palette, w, h)
}

/**
 * Run a build and never hide a failure: in dev it throws (Vue reports it
 * loudly), in a production build it logs the error and draws nothing.
 */
export function artOrReport(build: () => string, dev: boolean): string {
  try {
    return build()
  } catch (e) {
    if (dev) throw e
    console.error(String(e instanceof Error ? e.message : e))
    return ""
  }
}

/** A data URL of the art, re-rendered when the look changes. */
export function useArt(t: ComputedRef<Theme>, art: Art, w: number, h: number): ComputedRef<string> {
  return computed(() => artOrReport(() => buildArt(art, wallPaletteOf(t.value), w, h), import.meta.env.DEV))
}
