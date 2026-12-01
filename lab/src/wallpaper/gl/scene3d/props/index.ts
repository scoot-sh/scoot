// The scene3d prop registry: every prop kind a scene can place, each a pure
// module (types.ts). The validator, the JSON Schema, describeCatalog() and
// the renderer read this one list; a new prop is a new file here, with a
// test pinning its triangle count and geometry hash.

import type { Params } from "../../../catalog.ts"
import { rng } from "../../../svg.ts"
import { MeshBuilder, type PropMesh } from "../mesh.ts"
import { cassette } from "./cassette.ts"
import { headphones } from "./headphones.ts"
import { lamp } from "./lamp.ts"
import { mug } from "./mug.ts"
import { records } from "./records.ts"
import { tapedeck } from "./tapedeck.ts"
import { turntable } from "./turntable.ts"
import type { PropDef } from "./types.ts"

export const PROPS: readonly PropDef[] = [turntable, records, lamp, cassette, tapedeck, headphones, mug] as PropDef[]
export const PROP_BY_KIND: ReadonlyMap<string, PropDef> = new Map(PROPS.map((p) => [p.kind, p]))
export const PROP_KINDS = PROPS.map((p) => p.kind)

/** A prop's seeded layout: the one place its randomness is drawn. */
export const propLayout = (def: PropDef, p: Params, seed: number, vary: number) => def.layout(p, rng(seed), vary)

/** Exact vertex and triangle counts of a prop's geometry (its build, in count mode). */
export function propCounts(def: PropDef, p: Params, layout: unknown): { verts: number; tris: number } {
  const b = new MeshBuilder(true)
  def.build(p, layout, b)
  return { verts: b.verts, tris: b.tris }
}

/** A prop's geometry in its own frame. */
export function buildProp(def: PropDef, p: Params, layout: unknown): PropMesh {
  const b = new MeshBuilder()
  def.build(p, layout, b)
  return b.finish()
}

export type { PropDef } from "./types.ts"
