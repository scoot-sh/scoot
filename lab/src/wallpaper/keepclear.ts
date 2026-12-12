// Keep-clear rules, checked when a spec validates (no rendering): a crisp
// layer must not cross the bar band, and a subject should not sit where
// scoot's one-window layout covers it. Both work from a geometric estimate
// of where each layer lands, made from its params and the composition at
// the default output (1920x1080 with the default bar), the size scoot's
// wallpapers bake at in 16:9.
//
// Which layers have an estimate (BOXED): the subjects (sun, crescent,
// emblem, peak, spires, building, skyline, bridge, and a shader with program
// grooves, which layerBox boxes by its disc outside this list) and the crisp marks placed by a point
// (birds, rings, tree). A building or tree standing on land has no height
// until the land layer under it is drawn (its line is seeded noise), so it
// is boxed only when it stands on a flat `y`; the window check still uses
// its x. Every other layer is unboxed: land (ridges, lowpoly, dunes,
// waves, water, forest, cypresses, terrain3d) has its top in seeded noise
// or a mesh, and fields (sky, fill, glow, blob, stars, aurora, columns,
// halftone, pattern, texture, shader, linework, shadowed, the filters) are soft,
// faint or full-canvas by design (the `stars` layer, and its trails, keep the bar band empty already;
// a clouds, mist, aurora, nebula or caustics shader has a rule of its own on its cover, softInBar,
// so neither a nebula's stars nor its glow sit under the bar; an aurora has one more
// on its hem, auroraHemInBar, and a nebula's moon, a crisp body, one on its
// disc and halo, nebulaMoonInBar), and
// `rooftop` scales its props so nothing it draws can reach the band.

import { isSubject, PRIMITIVE_BY_TYPE, type Params } from "./catalog.ts"
import { auroraHighestHem, nebulaMoonReach } from "./gl/programs.ts"
import { EMBLEM_BOX, type Emblem } from "./emblems.ts"
import { OBSERVATORY_SCALE } from "./places/observatory.ts"
import { skylineBox, skylineCeiling, skylineSubject } from "./places/skyline.ts"
import { DEFAULT_LAYOUT, resolvePos } from "./anchors.ts"
import { coverOf, defaultLayouts, subjectShown, type Cover, type DefaultLayout, type LayoutName } from "../scene/visibility.ts"
import type { Composition } from "./svg.ts"
import { bridgeBox, bridgeSubject } from "./places/bridge.ts"

/** Layer types the keep-clear rules can place without rendering. */
export const BOXED = ["sun", "crescent", "emblem", "peak", "spires", "building", "skyline", "bridge", "birds", "rings", "tree"] as const

/** `keepClear` params: their ranges and defaults. */
export const KEEP_CLEAR = {
  /** Refuse a crisp layer in the bar band. */
  bar: true,
  /** Extra band below the bar, a fraction of the canvas height. */
  margin: { min: 0, max: 0.1, default: 0.03 },
  /** A layer drawn fainter than this (its `opacity` param) may cross the band. */
  opacity: 0.5,
} as const

export interface KeepClear {
  bar: boolean
  margin: number
}

/** Where a layer lands, design px: its box and, for a subject, its body's center and half-width. */
export interface LayerBox {
  /** Null when its height is unknown before rendering (a building or tree on land). */
  y0: number | null
  y1: number | null
  x0: number
  x1: number
  cx: number
  cy: number
  half: number
}

const n = (v: unknown) => (typeof v === "number" && Number.isFinite(v) ? v : 0)

/**
 * Half the width of a subject's body, design px (halos and glows left out):
 * what the critique samples. `comp` places a subject whose body depends on
 * the composition (a bridge's towers are clamped under the bar), and `y`
 * resolves a y position there as the renderer does (a mirror, a named
 * anchor), so the half-width matches the body it draws.
 */
export function subjectHalf(layer: Params, comp: Composition, y: (v: unknown) => number): number {
  if (layer.type === "bridge") return bridgeSubject(layer, comp, y).half
  // A shader is a subject only as the grooves disc (isSubject), whose r is its radius.
  if (layer.type === "sun" || layer.type === "crescent" || layer.type === "shader") return n(layer.r)
  if (layer.type === "peak") return n(layer.width) / 2
  if (layer.type === "spires") return n(layer.spread) / 2 + n(layer.width) / 2
  // A cabin, pagoda or house is 60 to 70 px wide at size 1; an observatory 1.4 times that.
  if (layer.type === "building") return (layer.kind === "observatory" ? 32 * OBSERVATORY_SCALE : 32) * n(layer.size)
  // A skyline's landmark (or its downtown, with no landmark).
  if (layer.type === "skyline") return skylineSubject(layer, 0).half
  // An emblem's body: its half-width (a planet's ring left out).
  if (layer.type === "emblem") return n(layer.size) * (layer.kind === "planet" ? 1 : (EMBLEM_BOX[layer.kind as Emblem]?.half ?? 1))
  return 0
}

/** Points the scene's scene3d layers export (prop:<id>, set:window), design px. */
export type NamedPoints = ReadonlyMap<string, [number, number]>

/**
 * A layer's box from its params (null for an unboxed type). `subject` is
 * the scene's subject point, for a mirrored position; `named` the scene's
 * exported anchors, for a position at one.
 */
export function layerBox(layer: Params, comp: Composition, subject: { x: number; y: number } | null = null, named?: NamedPoints): LayerBox | null {
  const x = (v: unknown) => resolvePos(v, "x", comp, subject, named)
  const y = (v: unknown) => resolvePos(v, "y", comp, subject, named)
  const box = (cx: number, cy: number, hw: number, up: number, down: number, half = subjectHalf(layer, comp, y)): LayerBox => ({ x0: cx - hw, x1: cx + hw, y0: cy - up, y1: cy + down, cx, cy, half })
  switch (layer.type) {
    case "sun":
    case "crescent": {
      const r = n(layer.r)
      return box(x(layer.x), y(layer.y), r, r, r)
    }
    case "emblem": {
      const s = n(layer.size)
      const b = EMBLEM_BOX[layer.kind as Emblem] ?? { half: 1, up: 1, down: 1 }
      return box(x(layer.x), y(layer.y), s * b.half, s * b.up, s * b.down)
    }
    case "peak": {
      const top = y(layer.top)
      const base = y(layer.base)
      return { ...box(x(layer.x), (top + base) / 2, n(layer.width) / 2, 0, 0), y0: Math.min(top, base), y1: Math.max(top, base) }
    }
    case "spires": {
      // A butte is up to 3.5 widths wide; the tallest stands at most `height`.
      const base = y(layer.base)
      const h = n(layer.height)
      return { ...box(x(layer.x), base - h / 2, n(layer.spread) / 2 + 1.75 * n(layer.width), 0, 0), y0: base - h, y1: base }
    }
    case "bridge": {
      // Its own position never mirrors (the validator refuses that for a subject).
      const b = bridgeBox(layer, comp, y)
      const s = bridgeSubject(layer, comp, y)
      return { ...b, cx: x(layer.x), cy: s.y, half: s.half }
    }
    case "building": {
      const cx = x(layer.x)
      const s = n(layer.size)
      // A pagoda is 190 px tall at size 1, a cabin, house or observatory
      // (76 px to its dome's top; its faint beam is soft, not crisp) less.
      if (layer.on === "y") return box(cx, y(layer.y) - 40 * s, 120 * s, 150 * s, 40 * s)
      // On land: no height until the land is drawn; the horizon stands in for the window check.
      return { x0: cx - 120 * s, x1: cx + 120 * s, y0: null, y1: null, cx, cy: comp.horizon, half: subjectHalf(layer, comp, y) }
    }
    case "skyline": {
      // The full width, from its tallest possible point down to its shore;
      // it clamps itself under the bar band (skyline.ts skylineCeiling).
      const base = y(layer.base)
      const sub = skylineSubject(layer, base)
      return { x0: -40, x1: comp.W + 40, ...skylineBox(layer, base, skylineCeiling(comp.barBottom, comp.H)), cx: x(layer.x), cy: sub.y, half: sub.half }
    }
    case "birds": {
      const s = n(layer.size)
      const spread = n(layer.spread)
      return box(x(layer.x), y(layer.y), spread / 2 + s, 0.2 * spread + s, 0.2 * spread + s)
    }
    case "rings": {
      const r = n(layer.r) + Math.max(0, n(layer.count) - 1) * n(layer.step) + n(layer.width) / 2
      return box(x(layer.x), y(layer.y), r, r, r)
    }
    case "shader": {
      // Only the grooves record is a body: its disc, r wide and r(1 - tilt) tall a side.
      if (layer.program !== "grooves") return null
      const r = n(layer.r)
      const ry = r * (1 - n(layer.tilt))
      return box(x(layer.x), y(layer.y), r, ry, ry)
    }
    case "tree": {
      const cx = x(layer.x)
      const h = n(layer.height)
      if (layer.on === "y") {
        const foot = y(layer.y)
        return { ...box(cx, foot - h / 2, 1.1 * h, 0, 0), y0: foot - h, y1: foot }
      }
      return { x0: cx - 1.1 * h, x1: cx + 1.1 * h, y0: null, y1: null, cx, cy: comp.horizon, half: 0 }
    }
  }
  return null
}

/** Whether a position (or any position in it) mirrors the subject. */
export const isMirror = (v: unknown): boolean => !!v && typeof v === "object" && (v as { mirror?: unknown }).mirror === "subject"

/** The index of the scene's subject: the first layer whose primitive is a subject, or -1. */
export function subjectIndex(layers: readonly Params[]): number {
  return layers.findIndex((l) => typeof l.type === "string" && isSubject(PRIMITIVE_BY_TYPE.get(l.type), l))
}

/**
 * Where the scene's subject sits (its body's center, from its params), the
 * point a mirrored position reflects; null with no subject. A subject's own
 * position never mirrors (the validator refuses it), so this never recurses.
 */
export function subjectPoint(spec: { layers: readonly Params[] }, comp: Composition, named?: NamedPoints): { x: number; y: number } | null {
  const i = subjectIndex(spec.layers)
  if (i < 0) return null
  const b = layerBox(spec.layers[i]!, comp, null, named)
  return b ? { x: b.cx, y: b.cy } : null
}

export interface KeepClearResult {
  errors: { at: string; message: string }[]
  warnings: { at: string; message: string }[]
}

const px = (v: number) => Math.round(v)

/** The one-window layout and its cover, for the last output asked (validation always asks the default one). */
let lastOne: { key: string; one: DefaultLayout | null; cover: Cover | null } | null = null
function oneWindow(comp: Composition): { one: DefaultLayout | null; cover: Cover | null } {
  const key = `${comp.W}x${comp.H}:${comp.barBottom}`
  if (lastOne?.key !== key) {
    const out = { w: comp.W, h: comp.H }
    const one = defaultLayouts(out, comp.barBottom > 0 ? { edge: "top", exclusive: comp.barBottom } : null, DEFAULT_LAYOUT).find((l) => l.name === "one-window") ?? null
    lastOne = { key, one, cover: one ? coverOf(out, comp.barBottom, one.windows) : null }
  }
  return lastOne
}

/** The shader programs whose cover is soft, so the bar band's rule is on their band (softInBar), not a box. */
export const SOFT_PROGRAMS = ["clouds", "mist", "aurora", "nebula", "caustics"] as const

/**
 * Why a clouds, mist, aurora, nebula or caustics shader would cloud the bar band, or null
 * when it leaves it clear. They are soft, so the rule is on their cover, not a box:
 * none above the bar's bottom (`top` at or below it), and fully faded in
 * (`top` plus `feather`) no higher than the band's bottom (the bar plus the
 * margin). A band that ends before it starts draws nothing (clouds end at
 * the horizon).
 */
export function softInBar(l: Params, comp: Composition, band: number, subject: { x: number; y: number } | null = null, named?: NamedPoints): string | null {
  if (l.type !== "shader" || !SOFT_PROGRAMS.includes(l.program as (typeof SOFT_PROGRAMS)[number])) return null
  const top = resolvePos(l.top, "y", comp, subject, named)
  const end = resolvePos(l.bottom, "y", comp, subject, named)
  const bottom = l.program === "clouds" ? Math.min(end, comp.horizon) : end
  if (bottom <= top) return null
  const full = top + n(l.feather)
  if (top >= comp.barBottom && full >= band) return null
  const fade = Math.ceil(band - comp.barBottom)
  const where = top < comp.barBottom ? `starts at y ${px(top)}, inside the bar band (the bar ends at y ${px(comp.barBottom)})` : `is not fully faded in until y ${px(full)}, inside the bar band (above y ${px(band)})`
  return `the ${l.program} layer ${where}: set top to "bar" with a feather of at least ${fade}, or a top below y ${Math.ceil(band)}${typeof l.opacity === "number" ? `, make it fainter (opacity under ${KEEP_CLEAR.opacity})` : ""}, or set keepClear.bar to false`
}

/**
 * Why an aurora's hem would reach the bar band, or null when it stays
 * below it. The hem is the curtains' bright edge: its highest point
 * (auroraHighestHem: the farthest curtain's baseline less the fold's whole
 * swing, an exact bound) must lie below the band's bottom, whatever its
 * cover's fade. A band that ends before it starts draws nothing.
 */
export function auroraHemInBar(l: Params, comp: Composition, band: number, subject: { x: number; y: number } | null = null, named?: NamedPoints): string | null {
  if (l.type !== "shader" || l.program !== "aurora") return null
  if (resolvePos(l.bottom, "y", comp, subject, named) <= resolvePos(l.top, "y", comp, subject, named)) return null
  const hem = resolvePos(l.hem, "y", comp, subject, named)
  const high = auroraHighestHem(hem, n(l.curtains), n(l.fold), comp.H)
  if (high >= band) return null
  const lowest = Math.ceil(band + (hem - high))
  return `the aurora's hem reaches up to y ${px(high)}, into the bar band (above y ${px(band)}): set a hem below y ${lowest}, or less fold or fewer curtains${typeof l.opacity === "number" ? `, make it fainter (opacity under ${KEEP_CLEAR.opacity})` : ""}, or set keepClear.bar to false`
}

/**
 * Why a nebula's moon is in the bar band, or null: a moon (moon above 0)
 * whose light (nebulaMoonReach: moonY less twice its radius, its halo
 * included) reaches above the band's bottom, where any of it shows (inside
 * the layer's band and the canvas). The moon is a crisp body, as a
 * crescent is, and its halo is part of it.
 */
export function nebulaMoonInBar(l: Params, comp: Composition, band: number, subject: { x: number; y: number } | null = null, named?: NamedPoints): string | null {
  if (l.type !== "shader" || l.program !== "nebula" || !(n(l.moon) > 0)) return null
  const y = resolvePos(l.moonY, "y", comp, subject, named)
  const x = resolvePos(l.moonX, "x", comp, subject, named)
  // The halo reaches one radius past the limb: the light spans 2r around the center.
  const top = nebulaMoonReach(y, n(l.moon), comp.H)
  const lit = y - top
  if (top >= band) return null
  // Hidden: wholly outside the layer's band, or off the canvas.
  if (y + lit <= resolvePos(l.top, "y", comp, subject, named) || top >= resolvePos(l.bottom, "y", comp, subject, named)) return null
  if (y + lit <= 0 || x + lit <= 0 || x - lit >= comp.W) return null
  return `the nebula's moon and its halo reach up to y ${px(top)}, into the bar band (above y ${px(band)}): set moonY below y ${Math.ceil(band + lit)}, or a smaller moon${typeof l.opacity === "number" ? `, make it fainter (opacity under ${KEEP_CLEAR.opacity})` : ""}, or set keepClear.bar to false`
}

/**
 * The keep-clear rules for a normalized spec, at `comp` (the default
 * output, in design px, where 1 design px is 1 output px):
 * `named` holds the scene3d layers' exported anchors (positions at one land
 * where the renderer puts them).
 * - an error for each boxed layer drawn at `opacity` KEEP_CLEAR.opacity or
 *   more whose box reaches into the bar band (to barBottom plus `margin`
 *   of the height), and for each such clouds, mist, aurora, nebula or caustics shader whose cover
 *   does (softInBar), for each such aurora whose hem does (auroraHemInBar)
 *   and for each such nebula whose moon or its halo does (nebulaMoonInBar), unless `keepClear.bar` is false;
 * - a warning for each subject whose body the one-window layout mostly
 *   covers (the critique's own check: under half its width shows), except
 *   a counterweight (its x mirrors the subject).
 */
export function keepClearRules(layers: readonly Params[], comp: Composition, opts: KeepClear, named?: NamedPoints): KeepClearResult {
  const errors: KeepClearResult["errors"] = []
  const warnings: KeepClearResult["warnings"] = []
  const subject = subjectPoint({ layers }, comp, named)
  const band = comp.barBottom + opts.margin * comp.H
  const { one, cover } = oneWindow(comp)
  layers.forEach((l, i) => {
    const faint = typeof l.opacity === "number" && l.opacity < KEEP_CLEAR.opacity
    if (opts.bar && !faint) {
      for (const msg of [softInBar(l, comp, band, subject, named), auroraHemInBar(l, comp, band, subject, named), nebulaMoonInBar(l, comp, band, subject, named)]) if (msg) errors.push({ at: `layers[${i}]`, message: msg })
    }
    const b = layerBox(l, comp, subject, named)
    if (!b) return
    if (opts.bar && !faint && b.y0 !== null && b.y1 !== null && b.y0 < band && b.y1 > 0 && b.x1 > 0 && b.x0 < comp.W)
      errors.push({
        at: `layers[${i}]`,
        message: `the ${l.type} layer reaches up to y ${px(b.y0)}, into the bar band (above y ${px(band)}${opts.margin > 0 ? `, the bar plus a ${opts.margin} margin` : ""}): move it down, make it smaller${typeof l.opacity === "number" ? ` or fainter (opacity under ${KEEP_CLEAR.opacity})` : ""}, or set keepClear.bar to false`,
      })
    // A counterweight (x mirrors the subject) sits opposite the subject by design: no warning.
    if (cover && isSubject(PRIMITIVE_BY_TYPE.get(l.type as string), l) && !isMirror(l.x)) {
      const s = subjectShown({ x: b.cx, y: b.cy, half: b.half }, cover)
      if (!s.visible && s.covered_by === "window") {
        // Suggest only spots the window leaves open: focus is one only when the composition's third is.
        const atFocus = subjectShown({ x: comp.focus.x, y: b.cy, half: b.half }, cover).visible
        const fix = atFocus ? 'put it at x: "focus" or x: "open"' : 'put it at x: "open", or set composition to "right" and keep x: "focus"'
        warnings.push({
          at: `layers[${i}]`,
          message: `the ${l.type} layer at x ${px(b.cx)} is ${Math.round((1 - s.shown) * 100)}% covered by ${one!.label}, so it shows only on an empty workspace: ${fix}, or keep it if that is the intent`,
        })
      }
    }
  })
  return { errors, warnings }
}

/** Each subject's place at `comp`, and the default layouts that hide it. */
export interface LayoutVisibility {
  layouts: { name: LayoutName; label: string; coversAll: boolean }[]
  subjects: { layer: number; type: string; x: number; y: number; hidden_in: LayoutName[] }[]
}

/**
 * Where each boxed subject lands at `comp` (design px, as the validator
 * boxes it), and which of the layouts scoot's default config gives a
 * workspace hide it (under half its body shows), under the default bar.
 * A counterweight (its x mirrors the subject) is left out, as the
 * one-window rule leaves it out. Pure.
 */
export function layoutVisibility(layers: readonly Params[], comp: Composition, named?: NamedPoints): LayoutVisibility {
  const out = { w: comp.W, h: comp.H }
  const defaults = defaultLayouts(out, comp.barBottom > 0 ? { edge: "top", exclusive: comp.barBottom } : null, DEFAULT_LAYOUT)
  const covers = defaults.map((l) => coverOf(out, comp.barBottom, l.windows))
  const subject = subjectPoint({ layers }, comp, named)
  const subjects: LayoutVisibility["subjects"] = []
  layers.forEach((l, i) => {
    if (!isSubject(PRIMITIVE_BY_TYPE.get(l.type as string), l) || isMirror(l.x)) return
    const b = layerBox(l, comp, subject, named)
    if (!b) return
    const hidden_in = defaults.filter((_, k) => !subjectShown({ x: b.cx, y: b.cy, half: b.half }, covers[k]!).visible).map((d) => d.name)
    subjects.push({ layer: i, type: l.type as string, x: px(b.cx), y: px(b.cy), hidden_in })
  })
  return { layouts: defaults.map((d) => ({ name: d.name, label: d.label, coversAll: d.fills })), subjects }
}
