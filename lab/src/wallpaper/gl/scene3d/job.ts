// A scene3d layer's job: its model (geometry, camera, nodes: view.ts), the
// subject's anchor in design px, and every color resolved to hex. Plain
// JSON like every GL job, so the same job draws the same pixels wherever
// it runs, and its hash keys the bitmap.

import type { GlFrame } from "../jobs.ts"
import type { Vec3 } from "./mesh.ts"
import type { SceneModel } from "./view.ts"

export interface Scene3dJob extends GlFrame {
  kind: "scene3d"
  model: SceneModel
  /** Design px: the x the subject's center lands on (null: the camera is not trucked). */
  anchorX: number | null
  colors: {
    /** The set's parts, in SET_PARTS order. */
    set: string[]
    /** Per node, its parts in its prop's order. */
    nodes: string[][]
    /** The cover-art palette, five hex colors. */
    art: string[]
  }
  light: {
    key: string
    strength: number
    softness: number
    shadow: number
    fill: number
    sky: string
    ground: string
    ambient: number
    /** A point light; `dir` is where it points and `cone` the cosine of its half-angle (-1: every way). */
    lamp: { at: Vec3; dir: Vec3; cone: number; color: string; strength: number; reach: number } | null
    ao: number
    bands: number
    warmth: number
    /** Split-tone targets: shadows lean toward shade, lights toward tint. */
    shade: string
    tint: string
    /** The reflection gradient metal and vinyl see: below, level, above. */
    env: [string, string, string]
  }
  opacity: number
  /**
   * Draw the G-buffer's ID bitmap instead of the room (chain/idmap.ts): R
   * the layer's ID, G its view depth from g1 (the nearest vertex) to g0 (the
   * farthest), B 0, A 255 where the room or a prop is (the window's glass is
   * a hole: 0), with no anti-aliasing, encoded losslessly.
   */
  id?: { r: number; g0: number; g1: number }
}
