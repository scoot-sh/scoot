// Procedural art for the app windows (album covers, an article's hero
// image), drawn by the wallpaper generator in the look's palette, so every
// look has something of its own to dress.

import { computed, type ComputedRef } from "vue"
import type { Theme } from "../theme"
import { wallPaletteOf } from "../wallpaper"
import { renderSpec, svgDataUrl } from "../../wallpaper/render.ts"
import { validateSpec } from "../../wallpaper/spec.ts"

type Art = "cover-a" | "cover-b" | "cover-c" | "hero"

const SPECS: Record<Art, unknown> = {
  // A poster sun over swells.
  "cover-a": {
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
    version: 1,
    seed: 2,
    grain: 0,
    layers: [
      { type: "sky", stops: [[0, "fg"], [1, { mix: ["fg", "accent"], t: 0.2 }]] },
      { type: "halftone", x: 0.3, y: 0.7, reach: 1900, step: 70, dot: 34, color: "accent", opacity: 1 },
      { type: "sun", x: 0.66, y: 0.32, r: 330, top: "bg", bottom: "bg", halo: 0 },
    ],
  },
  // An article's hero: a lit peak over a forest and a lake.
  hero: {
    version: 1,
    seed: 47,
    grain: 0,
    horizon: 0.7,
    layers: [
      { type: "sky", stops: [[0, "sky-mid"], [0.7, "horizon"], [1, "glow"]] },
      { type: "sun", x: 0.3, y: 0.5, r: 110, top: { mix: ["paper", "sun"], t: 0.3 }, bottom: "sun", halo: 3, haloColor: "glow", haloOpacity: 0.35 },
      { type: "peak", x: 0.62, top: 0.14, base: 0.72, width: 1500, lit: { mix: ["glow", "paper"], t: 0.55 }, shadow: { mix: ["far", "mid"], t: 0.5 }, snow: "paper", light: "left" },
      { type: "ridges", count: 2, top: 0.7, bottom: 0.78, far: "far", near: "near", haze: "haze", amp: 40, roughness: 0.3, mist: 0.2, peakAt: 0.5 },
      { type: "forest", from: -0.02, to: 1.02, on: "land", line: -1, min: 50, max: 120, color: "ground", density: 1.2 },
      { type: "water", y: 0.8, color: { mix: ["horizon", "ground"], t: 0.5 }, opacity: 0.9, mirror: 0.5, ripple: 10 },
    ],
  },
}

/** A data URL of the art, re-rendered when the look changes. */
export function useArt(t: ComputedRef<Theme>, art: Art, w: number, h: number): ComputedRef<string> {
  return computed(() => {
    const v = validateSpec(SPECS[art])
    if (!v.spec) return ""
    const r = renderSpec(v.spec, wallPaletteOf(t.value), { w, h, barBottom: 0 }, { w, h })
    return svgDataUrl(r.svg)
  })
}
