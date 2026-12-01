// What a WebGL layer (shader, terrain3d, scene3d) asks the GL renderer to draw: a
// plain-JSON job with every position resolved to design px and every color
// resolved to hex, so the same job draws the same pixels wherever it runs
// (the lab page, or the page scripts/wallpapers.cjs bakes in). The renderer
// (draw.ts) turns a job into a bitmap at the output size; the scene embeds
// that bitmap between its SVG layers (catalog.ts), in z-order.
//
// Pure and DOM-free: the validator, the renderer and Node import it.

import { sceneHash } from "../grain.ts"
import type { TerrainLight } from "./light.ts"
import type { TerrainShape } from "./shapes.ts"
import type { Scene3dJob } from "./scene3d/job.ts"

/** The output a job draws at: design space (W x H) mapped onto w x h px. */
export interface GlFrame {
  /** Design-space size (the SVG's viewBox). */
  W: number
  H: number
  /** Output size in px. */
  w: number
  h: number
  /** The layer's seed (the spec's seed plus the layer's place). */
  seed: number
}

export interface ShaderJob extends GlFrame {
  kind: "shader"
  program: "warp" | "contours" | "mesh" | "rain"
  /** The ramp, 2 to 5 hex colors. */
  colors: string[]
  scale: number
  warp: number
  octaves: number
  /** Degrees. */
  angle: number
  stretch: number
  contrast: number
  lines: number
  /** Output px. */
  lineWidth: number
  /** Design px, top and bottom of the band the layer covers, and the soft edge. */
  top: number
  bottom: number
  /** Design px, the hard left and right edges (left out: the canvas's edges). */
  left?: number
  right?: number
  feather: number
  /** rain only: the composition's horizon, design px (its highlights lean away from it). */
  horizon?: number
  /** rain only: drop density, drop and streak size, streak count. */
  density?: number
  size?: number
  streaks?: number
  opacity: number
}

export interface TerrainJob extends GlFrame {
  kind: "terrain3d"
  style: "solid" | "wireframe" | "contour"
  /** Design px: where the flat ground's vanishing line falls. */
  horizon: number
  /** Design px: the x the valley runs toward. */
  valleyAt: number
  fov: number
  height: number
  depth: number
  amp: number
  scale: number
  octaves: number
  ridged: number
  plains: number
  valley: number
  detail: number
  facets: boolean
  low: string
  high: string
  /** Hex, or null for no snow. */
  snow: string | null
  line: string
  lit: string
  fogColor: string
  fog: number
  /** Degrees: the light's direction from straight ahead, and its height. */
  azimuth: number
  elevation: number
  grid: number
  /** Output px. */
  lineWidth: number
  opacity: number
  /** A golden or blue hour's light; absent for day (the original one-light shading). */
  light?: TerrainLight
  /** Dunes, mesas or snowfield, with their params; absent for mountains (the original land). */
  shape?: TerrainShape
}

export type GlJob = ShaderJob | TerrainJob | Scene3dJob
export type { Scene3dJob }

/**
 * The key a job's bitmap is kept by in memory (one page session, one bake).
 * Bitmaps cached across reloads are keyed by the renderer's source hash too
 * (vite.config.ts hashes src/wallpaper/gl/), so an edit never shows a stale one.
 */
export function jobKey(job: GlJob): string {
  return `${job.kind}-${job.w}x${job.h}-${sceneHash(job)}`
}

/**
 * Where a scene gets its WebGL bitmaps: a data URL for a job, or null when
 * it has none yet (the layer is then left out and reported as pending, never
 * as an error: the caller draws the bitmaps and renders again).
 */
export type GlSource = (job: GlJob) => string | null
