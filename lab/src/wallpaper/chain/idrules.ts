// What every layer type writes into the G-buffer (the scene's structure
// map, idmap.ts): its own ID (a solid layer), nothing (atmosphere: light,
// air and marks that would claim whole regions at low opacity), or nothing
// while leaving the IDs below it as they are (a filter over what is drawn).
// Every catalog primitive is classified here; a test fails when one is not.
//
// Pure data, DOM-free.

import type { Params } from "../catalog.ts"

/** How a layer writes the G-buffer. */
export type IdKind = "solid" | "atmosphere" | "filter"

/**
 * How a solid layer's drawn shapes number their sub-index (B):
 * - one: every pixel 0;
 * - each: each shape it draws its own, in drawing order (a tree of a
 *   forest, a facet, a building's walls, roof and windows), wrapping past 255;
 * - bands: each its own and its own depth step, far to near (a ridge band,
 *   a wave band).
 */
export type IdSub = "one" | "each" | "bands"

export interface IdRule {
  /** Its kind, or a function of its params (a fill under half opacity is a tint, not matter). */
  kind: IdKind | ((p: Params) => IdKind)
  sub?: IdSub
  /**
   * Params set in ID mode to switch off its light (halos, mist, rims,
   * ripples); none of them may change its shapes (a test checks). Light whose
   * param also places shapes (a skyline's beacons keep room above the tips)
   * stays on here, and the primitive leaves it out under Env.id.
   */
  params?: Params
  /** The far plane: depth 0 wherever it sits in the stack (the sky). */
  far?: boolean
  /** One line: why it is this kind, for the catalog. */
  why: string
}

/** A layer under this opacity is a tint over what is below, not a surface. */
export const SOLID_OPACITY = 0.5

const byOpacity = (p: Params): IdKind => (typeof p.opacity === "number" && p.opacity < SOLID_OPACITY ? "atmosphere" : "solid")

const ATMOSPHERE = (why: string): IdRule => ({ kind: "atmosphere", why })
const FILTER: IdRule = { kind: "filter", why: "a filter over what is drawn: it moves no layer, so the IDs below stay" }

export const ID_RULES: Readonly<Record<string, IdRule>> = {
  sky: { kind: "solid", sub: "one", far: true, why: "the backdrop: its own ID at depth 0" },
  glow: ATMOSPHERE("light, a transparent gradient"),
  blob: ATMOSPHERE("a blurred color field"),
  sun: { kind: "solid", sub: "one", params: { halo: 0, halftone: "none" }, why: "the disc (its halo and print dots are light)" },
  crescent: { kind: "solid", sub: "one", params: { glow: "none" }, why: "the moon (its glow is light)" },
  stars: ATMOSPHERE("points of light"),
  ridges: { kind: "solid", sub: "bands", params: { mist: 0 }, why: "each band its own sub-index and depth step, far to near (the mist is air)" },
  lowpoly: { kind: "solid", sub: "each", params: { edge: "none" }, why: "the land and each facet (the crest line is light)" },
  peak: { kind: "solid", sub: "each", why: "each face, gully and snow patch" },
  spires: { kind: "solid", sub: "each", params: { rim: "none" }, why: "each spire (the rim is light)" },
  dunes: { kind: "solid", sub: "one", params: { ripple: "none" }, why: "the ground (the ripple lines are marks)" },
  forest: { kind: "solid", sub: "each", why: "each tree" },
  cypresses: { kind: "solid", sub: "each", why: "each tree" },
  tree: { kind: "solid", sub: "one", why: "one silhouette" },
  building: { kind: "solid", sub: "each", why: "walls, roof and each window (a cabin's window glow is light)" },
  skyline: { kind: "solid", sub: "each", params: { mist: 0, rim: "none" }, why: "each tower, roof shape and window path (the mist, the landmark's rim and the beacons are light)" },
  bridge: { kind: "solid", sub: "each", params: { lamps: "none" }, why: "towers, deck, cables, hangers and piers (the lamps, beacons and their halo are light)" },
  rooftop: { kind: "solid", sub: "each", params: { rim: "none", glow: 0 }, why: "parapets, props, the water tower, the poles and their cable (the bulbs, their halo and the parapet rim are light)" },
  birds: ATMOSPHERE("brush marks"),
  wisp: ATMOSPHERE("steam or smoke: translucent, blurred strands"),
  halftone: ATMOSPHERE("a print screen"),
  columns: ATMOSPHERE("light"),
  aurora: ATMOSPHERE("light"),
  water: { kind: byOpacity, sub: "one", why: "the water's surface below its line (the mirror is a reflection; under half opacity: a tint)" },
  waves: { kind: byOpacity, sub: "bands", why: "each band its own sub-index and depth step (under half opacity: a tint)" },
  rings: ATMOSPHERE("thin translucent lines"),
  pattern: ATMOSPHERE("a print texture"),
  texture: ATMOSPHERE("a noise texture"),
  shadowed: ATMOSPHERE("a shadow is light: the shadowed layer keeps its ID"),
  shader: ATMOSPHERE("a color field (it may cover the canvas)"),
  // No ID draw yet: its ID-mode render gets no bitmap (idmap.ts asks the GL source only for terrain3d), so it
  // writes nothing, and the pixels it covers keep the IDs of the layers under it.
  scene3d: ATMOSPHERE("no ID draw yet: the pixels it covers keep the IDs of the layers under it"),
  terrain3d: { kind: byOpacity, sub: "one", why: "its land, with its true view depth inside its depth step (under half opacity: a tint)" },
  fill: { kind: byOpacity, sub: "one", why: "a flat surface (under half opacity: a tint)" },
  emblem: { kind: "solid", sub: "each", why: "each flat part (body, detail, highlight, shadow)" },
  linework: ATMOSPHERE("strokes over the picture; the layers under it keep their IDs"),
  duotone: FILTER,
  pixelate: FILTER,
  outline: FILTER,
}

/** A type's rule, or undefined (own keys only: never a prototype's). */
export const idRule = (type: unknown): IdRule | undefined => (typeof type === "string" && Object.hasOwn(ID_RULES, type) ? ID_RULES[type] : undefined)

/** A layer's kind at its (normalized) params; an unknown type writes nothing. */
export function idKind(layer: Params): IdKind {
  const rule = idRule(layer.type)
  if (!rule) return "atmosphere"
  return typeof rule.kind === "function" ? rule.kind(layer) : rule.kind
}

/**
 * The layers the ID-mode render draws, as layers (for pricing it with the
 * raster cost model): the solid ones, their light switched off, a water
 * layer without its mirror. `max` is how many layers can hold an ID.
 */
export function idLayers(layers: readonly Params[], max: number): Params[] {
  const out: Params[] = []
  layers.forEach((l, i) => {
    if (i >= max || idKind(l) !== "solid") return
    out.push(l.type === "water" ? { ...l, mirror: 0 } : { ...l, ...idRule(l.type)?.params })
  })
  return out
}
