// What a scene3d prop is: a pure module with typed, ranged params, named
// color slots (parts, each defaulting to a palette role), a seeded layout
// drawn once, and from that layout its geometry, an exact bound, AO
// occluder proxies and named anchor points. The registry (index.ts) feeds
// the validator, the JSON Schema, describeCatalog() and the renderer from
// these modules alone.

import type { ParamDef, Params } from "../../../catalog.ts"
import type { ColorRef } from "../../../palette.ts"
import type { MeshBuilder, Vec3 } from "../mesh.ts"

/** An axis-aligned box in a prop's own frame: min and max corners, meters. */
export interface Bounds {
  min: Vec3
  max: Vec3
}

/**
 * An AO occluder in a prop's own frame (ao.ts): a box (center, three unit
 * axes, half extents along them) or a sphere. Coarse on purpose: a few per
 * prop stand in for its mass.
 */
export type Proxy = { kind: "box"; c: Vec3; axes: [Vec3, Vec3, Vec3]; half: Vec3 } | { kind: "sphere"; c: Vec3; r: number }

export interface PropPart {
  name: string
  role: ColorRef
  help: string
}

export interface PropDef<L = unknown> {
  kind: string
  help: string
  /** Number, int, enum and bool params only (colors are parts). */
  params: Record<string, ParamDef>
  /** The prop's color slots, in the order its geometry's part indices name them. */
  parts: readonly PropPart[]
  /** Parts whose second color (a print over a ground: a label's art) is another part's: part name to part name. */
  second?: Readonly<Record<string, string>>
  /** Parts that give light (a bulb, a shade's lit inside, a meter's face): drawn at their color's full strength, unlit, whatever the node's material. */
  emissive?: readonly string[]
  /**
   * Where a light bound to this prop sits and points (light.lamp.on), in
   * the prop's frame: the bulb, and a unit direction along its shade.
   */
  light?(p: Params, l: L): { at: Vec3; dir: Vec3 }
  /** Named points (beside the prop's own center) a scene exports as prop:<id>.<name>. */
  anchorNames: readonly string[]
  /**
   * Draw every seeded choice once (proportions, curves, gaps), `vary` 0..1
   * scaling how far they stray from the defaults. Pure in (p, rng, vary);
   * the rng is the scene's mulberry32, never Math.random.
   */
  layout(p: Params, rand: () => number, vary: number): L
  /** Build the geometry into `b` (meters, y up, origin at the base's center). Topology depends on params only. */
  build(p: Params, l: L, b: MeshBuilder): void
  /** A box that holds every vertex build() makes. */
  bounds(p: Params, l: L): Bounds
  /** AO occluders standing in for the prop's mass. */
  proxies(p: Params, l: L): Proxy[]
  /** The named points (anchorNames), and `center`: where the camera's anchor aims. */
  anchors(p: Params, l: L): Record<string, Vec3> & { center: Vec3 }
  example: Params
}

/** A box proxy aligned with the prop's axes. */
export const boxProxy = (c: Vec3, size: Vec3): Proxy => ({
  kind: "box",
  c,
  axes: [
    [1, 0, 0],
    [0, 1, 0],
    [0, 0, 1],
  ],
  half: [size[0] / 2, size[1] / 2, size[2] / 2],
})

/** A seeded value around `d`: up to `spread` either way at vary 1. */
export const jitter = (rand: () => number, vary: number, d: number, spread: number) => d + (rand() * 2 - 1) * spread * vary
