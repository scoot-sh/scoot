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
import type { Program } from "./programs.ts"

/** The output a job draws at: design space (W x H) mapped onto w x h px. */
export interface GlFrame {
  /** Design-space size (the SVG's viewBox). */
  W: number
  H: number
  /**
   * The bitmap's size in px: the output size, times a shader layer's
   * `resolution` (the embed stretches it over the whole output).
   */
  w: number
  h: number
  /** The layer's seed (the spec's seed plus the layer's place). */
  seed: number
}

/** The grooves program's disc: where it sits and how it is cut. Design px unless said. */
export interface GrooveDisc {
  x: number
  y: number
  r: number
  /** 0..0.6: the record tilted away, its height 1 - tilt of its width. */
  tilt: number
  /** Hex. */
  label: string
  /** The label's radius, a fraction of r; 0 is no label and no spindle hole. */
  labelR: number
  /** Grooves across the radius. */
  grooves: number
  /** Track gaps, 0..6. */
  tracks: number
  sheen: number
  /** Degrees counterclockwise from the right: the direction the bow-tie runs. */
  sheenAngle: number
}

export interface ShaderJob extends GlFrame {
  kind: "shader"
  program: Program
  /** The ramp, 2 to 5 hex colors. */
  colors: string[]
  /** The grooves program's disc; absent for every other program (their jobs, and keys, are as before). */
  disc?: GrooveDisc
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
  /** rain only: drop density, drop and streak size, streak count. */
  density?: number
  size?: number
  streaks?: number
  opacity: number
  /** How the bitmap combines with the layers behind it (the embed's blend). */
  blend: "normal" | "add"
  /** Design px: the sun the field is lit from, and the scene's horizon (rain's highlights lean away from it). */
  sun: [number, number]
  horizon: number
  /** sea only (absent on every other program, so their keys stay as they were): wave steepness, glitter strength (0 to 1), the sun's specular exponent, haze toward the horizon. */
  swell?: number
  glint?: number
  shininess?: number
  haze?: number
  /** clouds only (absent on every other program): the share of sky covered, edge softness, the silver lining's strength, the cores' optical thickness. */
  coverage?: number
  softness?: number
  lining?: number
  thickness?: number
  /** mist only (absent on every other program): its floor (design px, y down), the height it thins by e over (px at 1080p), its optical depth at the floor, how ragged its top is. */
  floor?: number
  rise?: number
  fog?: number
  wisp?: number
  /** aurora only (absent on every other program): curtains, the lowest hem (design px, y down), how far the hems fold, the light's upward falloff (px at 1080p), how strongly it is rayed. */
  curtains?: number
  hem?: number
  fold?: number
  height?: number
  rays?: number
  /** nebula only (absent on every other program): the glow's center (design px) and reach (px at 1080p, 0: none), the dust lanes, the stars' share, size (px at 1080p) and bright share, the moon's center (design px), radius (px at 1080p, 0: none), phase and seas. */
  center?: [number, number]
  reach?: number
  dust?: number
  stars?: number
  starSize?: number
  bright?: number
  moonAt?: [number, number]
  moon?: number
  phase?: number
  maria?: number
  /** caustics only (absent on every other program): the net's cells across the width, how many nets, how far apart the red and blue nets sit. */
  cells?: number
  nets?: number
  dispersion?: number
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
  /**
   * Draw the G-buffer's ID bitmap instead of the land (chain/idmap.ts): R
   * the layer's ID, G its view depth from g1 (near) to g0 (far), B 0, A
   * 255 where land is, with no anti-aliasing, encoded losslessly.
   */
  id?: { r: number; g0: number; g1: number }
}

export type GlJob = ShaderJob | TerrainJob | Scene3dJob
export type { Scene3dJob }

/** An output-px rectangle, top-left origin. */
export interface PxRect {
  x: number
  y: number
  w: number
  h: number
}

/**
 * The part of the output a grooves disc can touch: its box (2 px of margin
 * for the edge's anti-aliasing) cut to the band (and the left and right
 * edges) the layer covers and to the
 * output. null when nothing of it is on the output, or for a job without a
 * disc. The draw is scissored to it, so a pixel outside costs nothing.
 */
export function discRect(job: ShaderJob): PxRect | null {
  const d = job.disc
  if (!d) return null
  const k = job.w / job.W
  const ry = d.r * (1 - d.tilt)
  // Cut to the hard left and right edges too, when the layer names them.
  const x0 = Math.max(0, Math.floor(Math.max(d.x - d.r, job.left ?? -Infinity) * k) - 2)
  const x1 = Math.min(job.w, Math.ceil(Math.min(d.x + d.r, job.right ?? Infinity) * k) + 2)
  const y0 = Math.max(0, Math.floor(Math.max(d.y - ry, job.top) * k) - 2)
  const y1 = Math.min(job.h, Math.ceil(Math.min(d.y + ry, job.bottom) * k) + 2)
  if (!(x1 > x0 && y1 > y0)) return null
  return { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
}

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
