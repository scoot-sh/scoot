// The skyline's archetypes: five cities of scoot's own, none of them a real
// place. Each sets the defaults a skyline layer leaves unset (bands, tower
// count and height, its landmark's height, window light, mist, roof share)
// and the parts it is built from: its height distribution, setbacks, roof
// shapes, window grid and its own landmark recipe (landmark.ts). An explicit
// param on the layer always wins over the archetype's value.

import type { ColorRef } from "../palette.ts"
import type { Params } from "../catalog.ts"

export const ARCHETYPES = ["harbor", "rain", "desert", "riverside", "alpine"] as const
export type ArchetypeName = (typeof ARCHETYPES)[number]

/** Roof shapes on an ordinary tower's top tier. */
export type RoofKind = "water" | "mast" | "ac" | "stepped" | "dome" | "spire" | "gable"
/** A landmark's crown on top of its body tiers. */
export type CrownKind = "flat" | "stepped" | "wedge" | "dome" | "pyramid"

/** How a tower's height splits, as shares of its band's tallest: floor + pull x downtown bell + tall x r^2.5. */
export interface HeightModel {
  floor: number
  pull: number
  tall: number
}

/**
 * A landmark, from generic parts: `tiers` body tiers each `shrink` of the
 * one below (setbacks pushed toward one side by `offset`), a crown, maybe a
 * lantern, maybe a needle, maybe a wide pod on a thin shaft. The seed picks
 * within each range, so no two cities share a tower.
 */
export interface LandmarkRecipe {
  /** Widest body part as a share of the landmark's height (clamped to 16..220 px). */
  width: number
  tiers: readonly [number, number]
  shrink: readonly [number, number]
  /** 0 symmetric setbacks .. 1 every setback from one side. */
  offset: number
  crowns: readonly CrownKind[]
  /** A pyramid crown's height over its width. */
  steep: number
  /** Chance of a lantern (a narrow tier and a small cap) on the crown. */
  lantern: number
  /** The needle's share of the total height, [min, max]; [0, 0] for none. */
  needle: readonly [number, number]
  /** A pod three shafts wide around the upper body (an observation deck on a needle tower). */
  pod: boolean
}

export interface Archetype {
  help: string
  // The layer params it fills when they are unset.
  bands: number
  count: number
  height: number
  landmarkHeight: number
  windows: number
  clusters: number
  mist: number
  roof: number
  lights: ColorRef[]
  // How it is built.
  back: HeightModel
  front: HeightModel
  /** Chance a tall tower gets setbacks, and the most extra tiers. */
  setbacks: number
  maxTiers: number
  /** Roof shapes by weight. */
  roofs: Partial<Record<RoofKind, number>>
  /** A gable's or roof spire's height over its width. */
  steep: number
  /** The window grid against the base grid: height, width, row pitch and column gap multipliers. */
  win: { h: number; w: number; pitch: number; gap: number }
  landmark: LandmarkRecipe
}

export const ARCHETYPE: Record<ArchetypeName, Archetype> = {
  harbor: {
    help: "a dense core on a bay: set-back towers, water towers and masts on the roofs; its landmark a tower with setbacks from one side and a slanted or flat top",
    bands: 3,
    count: 34,
    height: 340,
    landmarkHeight: 500,
    windows: 0.5,
    clusters: 0.55,
    mist: 0.35,
    roof: 0.45,
    lights: ["glow", "sun", "paper"],
    back: { floor: 0.12, pull: 0.62, tall: 0.32 },
    front: { floor: 0.16, pull: 0.3, tall: 0.5 },
    setbacks: 0.7,
    maxTiers: 3,
    roofs: { water: 3, mast: 2.5, ac: 2.5, stepped: 2 },
    steep: 0.6,
    win: { h: 1, w: 1, pitch: 1, gap: 1 },
    // Setbacks all from one side and a slanted or flat top: a modern tower, never a wedding cake.
    landmark: { width: 0.22, tiers: [2, 3], shrink: [0.62, 0.8], offset: 1, crowns: ["wedge", "wedge", "flat"], steep: 0.7, lantern: 0.25, needle: [0, 0.08], pod: false },
  },
  rain: {
    help: "a rain megacity: tall slabs in 4 bands, heavy mist between them, masts everywhere, cyan and magenta light; its landmark a tall slab, a slanted top or a lantern, a needle",
    bands: 4,
    count: 46,
    height: 560,
    landmarkHeight: 760,
    windows: 0.6,
    clusters: 0.35,
    mist: 0.75,
    roof: 0.6,
    lights: ["cyan", "magenta", "paper"],
    back: { floor: 0.32, pull: 0.45, tall: 0.4 },
    front: { floor: 0.28, pull: 0.3, tall: 0.5 },
    setbacks: 0.35,
    maxTiers: 2,
    roofs: { mast: 5, ac: 2, stepped: 1 },
    steep: 0.6,
    win: { h: 0.85, w: 0.9, pitch: 0.85, gap: 0.8 },
    landmark: { width: 0.15, tiers: [2, 3], shrink: [0.72, 0.9], offset: 0.8, crowns: ["wedge", "flat"], steep: 0.7, lantern: 0.5, needle: [0.06, 0.14], pod: false },
  },
  desert: {
    help: "a low, warm city on the sand in 2 bands: flat roofs and small domes; its landmark a needle tower with a wide lit deck",
    bands: 2,
    count: 24,
    height: 150,
    landmarkHeight: 560,
    windows: 0.35,
    clusters: 0.6,
    mist: 0.45,
    roof: 0.35,
    lights: ["glow", "sun", "yellow"],
    back: { floor: 0.2, pull: 0.3, tall: 0.3 },
    front: { floor: 0.28, pull: 0.12, tall: 0.25 },
    setbacks: 0.4,
    maxTiers: 1,
    roofs: { ac: 2, dome: 3, stepped: 2 },
    steep: 0.6,
    win: { h: 1, w: 1.1, pitch: 1.2, gap: 1.6 },
    landmark: { width: 0.05, tiers: [1, 1], shrink: [1, 1], offset: 0, crowns: ["flat"], steep: 0.7, lantern: 0, needle: [0.26, 0.34], pod: true },
  },
  riverside: {
    help: "an old riverside: low stone rows, gables, domes and spires; its landmark a domed hall on a drum, with a lantern",
    bands: 3,
    count: 40,
    height: 190,
    landmarkHeight: 330,
    windows: 0.4,
    clusters: 0.45,
    mist: 0.4,
    roof: 0.7,
    lights: ["glow", "sun", "yellow"],
    back: { floor: 0.34, pull: 0.25, tall: 0.25 },
    front: { floor: 0.4, pull: 0.1, tall: 0.25 },
    setbacks: 0.3,
    maxTiers: 1,
    roofs: { gable: 4, dome: 2, spire: 2, stepped: 1 },
    steep: 0.55,
    win: { h: 1.1, w: 1, pitch: 1.3, gap: 1.8 },
    landmark: { width: 0.34, tiers: [2, 3], shrink: [0.55, 0.75], offset: 0, crowns: ["dome"], steep: 0.8, lantern: 0.9, needle: [0.04, 0.1], pod: false },
  },
  alpine: {
    help: "a small alpine town: steep gables, for a scene with mountains behind; its landmark a slender tower with a steep pyramid roof",
    bands: 2,
    count: 22,
    height: 120,
    landmarkHeight: 230,
    windows: 0.45,
    clusters: 0.3,
    mist: 0.3,
    roof: 0.9,
    lights: ["glow", "sun", "paper"],
    back: { floor: 0.4, pull: 0.2, tall: 0.3 },
    front: { floor: 0.45, pull: 0.1, tall: 0.3 },
    setbacks: 0.15,
    maxTiers: 1,
    roofs: { gable: 8, spire: 1 },
    steep: 1.1,
    win: { h: 1.15, w: 1.1, pitch: 1.45, gap: 2 },
    landmark: { width: 0.2, tiers: [1, 2], shrink: [0.8, 0.9], offset: 0, crowns: ["pyramid"], steep: 1.7, lantern: 0.5, needle: [0, 0.05], pod: false },
  },
}

/** The params an archetype fills when the layer leaves them unset. */
export const ARCHETYPE_KEYS = ["bands", "count", "height", "landmarkHeight", "windows", "clusters", "mist", "roof", "lights"] as const

export function archetypeOf(p: Params): Archetype {
  return ARCHETYPE[(ARCHETYPES as readonly string[]).includes(p.archetype as string) ? (p.archetype as ArchetypeName) : "harbor"]
}

/** The layer's params with every unset one taken from its archetype (explicit values win). */
export function withArchetype(p: Params): Params {
  const a = archetypeOf(p)
  const out: Params = { ...p }
  for (const k of ARCHETYPE_KEYS) if (out[k] === undefined) out[k] = a[k]
  return out
}
