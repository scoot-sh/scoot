// A scene's chain as the runner draws it: every stage's params resolved
// against the palette and the composition (roles to sRGB, positions and
// regions to design px), its seed, and its uniform values. Plain JSON, like
// a GL layer's job, so the bake's page gets it as is.
//
// Pure: the renderer (render.ts) builds it beside the SVG.

import { planStage } from "./validate.ts"
import { stageByType } from "./registry.ts"
import { scopeMask, type ScopeLayer } from "./gbuffer.ts"
import type { GbufferJob, StageContext, StyleJob, StyleStage } from "./types.ts"

/** What a stage's seed is offset by, per place in the chain (the layers' own step). */
export const STAGE_SEED_STEP = 7919

/** The resolvers a job needs from the renderer. */
export interface JobEnv {
  /** A color param to #rrggbb. */
  color: (v: unknown) => string
  /** A position param to design px. */
  x: (v: unknown) => number
  y: (v: unknown) => number
  W: number
  H: number
  /** The bottom of the bar band in design px. */
  bar: number
  /** Output size in px. */
  w: number
  h: number
  seed: number
  /** The spec's layers as scoping sees them (type, and whether it writes an ID). */
  layers: readonly ScopeLayer[]
  /** The scene in ID mode, when the chain reads the G-buffer (chainReadsGbuffer). */
  gbuffer: GbufferJob | null
}

/** Whether a chain reads the G-buffer: a stage that declares it, or one scoped to layers. */
export function chainReadsGbuffer(stages: readonly StyleStage[]): boolean {
  return stages.some((s) => s.layers !== undefined || s.exceptLayers !== undefined || stageByType(s.type)?.gbuffer === true)
}

const rgb = (hex: string): [number, number, number] => {
  const n = parseInt(hex.slice(1, 7), 16)
  return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255]
}

/** A stage's seed: the spec's seed + 7919 x (its index + 1), as a uint32. */
export const stageSeed = (seed: number, index: number) => (seed + STAGE_SEED_STEP * (index + 1)) >>> 0

/**
 * Resolve a validated chain. Throws on a stage that is not registered (a
 * spec validated against another registry) and on a region that comes out
 * empty in this composition (`{ "top": "horizon", "bottom": "bar" }`: the
 * validator refuses only two plain fractions out of order, since anchors
 * move with the composition). The renderer reports either as a render error.
 */
export function styleJob(stages: readonly StyleStage[], env: JobEnv): StyleJob {
  if (chainReadsGbuffer(stages) && !env.gbuffer) throw new Error("the chain reads the G-buffer, and the scene has no ID map")
  const ctx: StageContext = { k: env.w / env.W, W: env.W, H: env.H, w: env.w, h: env.h, color: (v) => rgb(env.color(v)), x: env.x, y: env.y }
  return {
    w: env.w,
    h: env.h,
    W: env.W,
    H: env.H,
    bar: env.bar,
    stages: stages.map((s, i) => {
      const def = stageByType(s.type)
      if (!def) throw new Error(`style[${i}]: no stage "${s.type}"`)
      const { params } = planStage(s)
      let region: [number, number, number] | null = null
      if (s.region) {
        const top = env.y(s.region.top)
        const bottom = env.y(s.region.bottom)
        if (!(top < bottom)) throw new Error(`style[${i}] ${s.type}: its region is empty here (top at ${Math.round(top)} design px, bottom at ${Math.round(bottom)}); set top above bottom`)
        region = [top, bottom, s.region.feather]
      }
      return {
        type: s.type,
        params,
        seed: stageSeed(env.seed, i),
        mix: s.mix,
        quiet: s.quiet,
        region,
        scope: scopeMask(s, env.layers),
        uniforms: def.uniforms(params, ctx),
      }
    }),
    gbuffer: chainReadsGbuffer(stages) ? env.gbuffer : null,
  }
}
