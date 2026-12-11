// The scene in ID mode: the same layers drawn a second time, each solid
// layer in flat ID colors (gbuffer.ts says what the channels mean), for a
// style chain that reads the scene's structure (the G-buffer).
//
// ID mode, per solid layer (idrules.ts):
// - its params switch off its light (a sun's halo, a ridge's mist), which
//   never changes its shapes (the shapes' random draws do not depend on them);
// - every fill and stroke becomes the layer's ID color (R its index + 1,
//   G its depth, B the shape's sub-index), so gradients collapse to solid;
// - a shape filled with a gradient that fades (a stop under full opacity:
//   a glow, a mist band) is light, and is left out;
// - opacity, fill-opacity, stroke-opacity and filters (blur, turbulence,
//   shadows) are removed;
// - the document draws with shape-rendering="crispEdges" and pixelated
//   images: no anti-aliasing, so an edge pixel is one ID, never a blend.
// Atmosphere layers draw nothing (a 0.1-opacity pattern must not claim the
// canvas), and filter layers (duotone, pixelate, outline) leave the IDs below
// them as they are. terrain3d and scene3d ask the GL source for their ID
// bitmaps (a depth material, gl/draw.ts and gl/scene3d/draw.ts) and embed
// them like their color ones.
//
// Pure and DOM-free, like render.ts, which calls it.

import { PRIMITIVE_BY_TYPE, type Env, type Params } from "../catalog.ts"
import { document, f, makeCtx, type Composition, type Pt } from "../svg.ts"
import type { GlJob, Scene3dJob, TerrainJob } from "../gl/jobs.ts"
import { depthByte, idHex, MAX_IDS } from "./gbuffer.ts"
import { idKind, idRule, type IdSub } from "./idrules.ts"
import type { GbufferJob, IdEntry } from "./types.ts"

/** The color a solid layer's params resolve to before its markup is recolored (any valid hex). */
const PLACEHOLDER = "#808080"

const SHAPE = /<(rect|circle|ellipse|polygon|polyline|path|g|use)\b([^>]*?)(\/?)>/g
const UNSOLID = /\s(?:opacity|fill-opacity|stroke-opacity|filter)="[^"]*"/g
const PAINT = /\s(fill|stroke)="([^"]*)"/g
const GRADIENT = /<(linearGradient|radialGradient)\s+id="([^"]+)"[^>]*>([\s\S]*?)<\/\1>/g
const STOP_OPACITY = /stop-opacity="([^"]*)"/g

/** The gradients (by id) in these defs that fade: a stop under full opacity. */
export function fadingGradients(defs: readonly string[]): Set<string> {
  const out = new Set<string>()
  for (const d of defs)
    for (const m of d.matchAll(GRADIENT)) {
      for (const s of m[3]!.matchAll(STOP_OPACITY))
        if (!(Number(s[1]) >= 1)) {
          out.add(m[2]!)
          break
        }
    }
  return out
}

const attr = (attrs: string, name: string) => new RegExp(`\\s${name}="([^"]*)"`).exec(attrs)?.[1]

/**
 * One solid layer's markup in ID colors. `color(n, count)` is the ID color
 * of its n-th drawn shape of `count`. A shape filled with a fading gradient
 * (`fading`) and no stroke is left out. Exported for the tests.
 */
export function idMarkup(svg: string, fading: ReadonlySet<string>, color: (n: number, count: number) => string): string {
  const isFading = (attrs: string) => {
    const fill = attr(attrs, "fill")
    const m = fill ? /^url\(#([^)]+)\)$/.exec(fill) : null
    const stroke = attr(attrs, "stroke")
    return !!m && fading.has(m[1]!) && (stroke === undefined || stroke === "none")
  }
  let count = 0
  for (const m of svg.matchAll(SHAPE)) if (m[1] !== "g" && m[1] !== "use" && !isFading(m[2]!)) count++
  let n = 0
  return svg.replace(SHAPE, (_all, tag: string, attrs: string, close: string) => {
    const shape = tag !== "g" && tag !== "use"
    if (shape && isFading(attrs)) return ""
    // A group's paint is the next shape's (it is what its children inherit).
    const hex = color(Math.min(n, Math.max(0, count - 1)), Math.max(1, count))
    if (shape) n++
    const clean = attrs.replace(UNSOLID, "").replace(PAINT, (p, k: string, v: string) => (v === "none" ? p : ` ${k}="${hex}"`))
    return `<${tag}${clean}${close}>`
  })
}

export interface IdMapEnv {
  comp: Composition
  /** Positions to design px, as the scene's renderer resolves them. */
  x: (v: unknown) => number
  y: (v: unknown) => number
  /** Output size in px. */
  w: number
  h: number
  /** The scene's GL source for layer `i`'s job, counting it among the scene's jobs (and pending layers). */
  gl: (job: GlJob, i: number) => string | null
  /** The renderer's markup guard (GL bitmaps' data URLs do not count, as in render.ts). */
  chars: number
}

/** A stack position 0..1 as a depth above the sky's: G 1..255, so no layer's far end shares the sky's 0. */
const lift = (d: number) => (1 + 254 * d) / 255

/** Each layer's depth step: [lo, hi] in 0..1, or null for a layer that writes no ID. */
function depthSteps(layers: readonly Params[]): ([number, number] | null)[] {
  const solid = layers.map((l, i) => i < MAX_IDS && idKind(l) === "solid")
  const stack = layers.filter((l, i) => solid[i] && !idRule(l.type)?.far).length
  let j = 0
  return layers.map((l, i) => {
    if (!solid[i]) return null
    if (idRule(l.type)?.far) return [0, 0]
    const step: [number, number] = [lift(j / stack), lift((j + 1) / stack)]
    j++
    return step
  })
}

/** What a layer's n-th shape of `count` writes: G and B. */
function shapeId(sub: IdSub, step: [number, number], n: number, count: number): [number, number] {
  if (sub === "bands") return [depthByte(step[0] + ((step[1] - step[0]) * (n + 1)) / count), Math.min(255, n)]
  return [depthByte(step[1]), sub === "each" ? n & 255 : 0]
}

/**
 * Draw `layers` in ID mode. Never throws: a layer that fails is reported
 * and the layers after it still draw (as the scene's renderer does).
 */
export function renderIdMap(layers: readonly Params[], seed: number, env: IdMapEnv): { gbuffer: GbufferJob; errors: string[] } {
  const { comp, w, h } = env
  const c = makeCtx(comp, seed)
  const errors: string[] = []
  const ids: IdEntry[] = []
  const out: string[] = []
  // Markup built so far; a GL bitmap's data URL is not markup (render.ts leaves it out of the limit too).
  let chars = 0
  let bitmapChars = 0
  let lines: Pt[][] = []
  const steps = depthSteps(layers)
  for (let i = 0; i < layers.length; i++) {
    const layer = layers[i]!
    const step = steps[i]
    const prim = PRIMITIVE_BY_TYPE.get(layer.type as string)
    const rule = idRule(layer.type)
    if (!step || !prim || !rule) continue
    const r = i + 1
    const sub = rule.sub ?? "one"
    const base = idHex(r, depthByte(step[1]), 0)
    const defsBefore = c.defs.length
    try {
      let svg: string
      let count = 1
      if (layer.type === "water") {
        // The surface alone: its fill fades and its mirror is a reflection.
        const y = Math.max(0, env.y(layer.y))
        svg = y < comp.H ? `<rect x="0" y="${f(y)}" width="${comp.W}" height="${f(comp.H - y)}" fill="${base}"/>` : ""
      } else {
        const p: Params = rule.params ? { ...layer, ...rule.params } : layer
        const e: Env = {
          c,
          color: () => PLACEHOLDER,
          x: env.x,
          y: env.y,
          lines,
          drawn: "",
          previous: "",
          seed: seed + i * 7919,
          frame: { w, h },
          id: true,
          gl: (job: GlJob) => {
            if (job.kind === "shader") return null
            const id = { r, g0: depthByte(step[0]), g1: depthByte(step[1]) }
            const url = env.gl(job.kind === "terrain3d" ? ({ ...job, id } satisfies TerrainJob) : ({ ...job, id } satisfies Scene3dJob), i)
            if (url !== null) bitmapChars += url.length
            return url
          },
        }
        const got = prim.render(p, e)
        const raw = typeof got === "string" ? got : got.svg
        if (typeof got !== "string" && got.lines) lines = got.lines
        const fading = fadingGradients(c.defs.slice(defsBefore))
        svg = idMarkup(raw, fading, (n, total) => {
          count = total
          const [g, b] = shapeId(sub, step, n, total)
          return idHex(r, g, b)
        })
      }
      // Filters (blur, turbulence, shadows) never draw in ID mode.
      for (let d = c.defs.length - 1; d >= defsBefore; d--) if (c.defs[d]!.startsWith("<filter")) c.defs.splice(d, 1)
      if (svg) {
        const g = `<g fill="${base}">${svg}</g>`
        chars += g.length
        for (let d = defsBefore; d < c.defs.length; d++) chars += c.defs[d]!.length
        if (chars - bitmapChars > env.chars) {
          errors.push(`layers[${i}] (${layer.type}): the ID map passed the ${env.chars}-character render limit; it stopped`)
          c.defs.length = defsBefore
          break
        }
        out.push(g)
      }
      const subs = sub === "one" ? 1 : Math.min(256, count)
      const lo = sub === "bands" ? shapeId(sub, step, 0, count)[0] : layer.type === "terrain3d" || layer.type === "scene3d" ? depthByte(step[0]) : depthByte(step[1])
      const entry: IdEntry = { r, layer: i, type: layer.type as string, subs, depth: [lo, depthByte(step[1])] }
      if (svg.includes("clip-path=")) entry.clipped = true
      ids.push(entry)
    } catch (err) {
      c.defs.length = defsBefore
      errors.push(`layers[${i}] (${layer.type}): ${(err as Error)?.message ?? String(err)}`)
    }
  }
  const svg = document(c, out.join(""), w, h).replace("<svg ", '<svg shape-rendering="crispEdges" image-rendering="pixelated" ')
  return { gbuffer: { svg, ids }, errors }
}
