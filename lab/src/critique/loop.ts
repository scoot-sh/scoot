// The agent's critique loop: render → score → adjust. `preview` returns a
// small PNG of the whole desktop (the wallpaper under a default layout,
// with the windows and the bar) and of the wallpaper alone; `sweep` renders
// one spec at up to eight seeds, or eight values of one parameter, and
// scores each variant without applying any. Both draw with the slot's look
// in native mode, as the stage shows what ships. Nothing here throws or
// changes the looks.

import type { Slot } from "../edit"
import { slotOf, target } from "../design"
import { OUTPUTS, state } from "../state"
import { buildTheme } from "../scene/theme"
import type { LayoutName } from "../scene/visibility"
import { refusedMs } from "../scene/raster"
import { glSupport, NO_WEBGL } from "../wallpaper/gl/bitmaps.ts"
import { LIMITS, usesGl, validateSpec } from "../wallpaper/spec.ts"
import { clip } from "../clip"
import { base64Of, frameOf, hasCanvas, layoutsOf, PREVIEW, shoot, sourceOf, score, type Fail } from "./picture"
import type { ImageMetrics } from "./score"

const fail = (error: string, errors?: string[]): Fail => (errors ? { ok: false, error, errors } : { ok: false, error })
const LAYOUTS: LayoutName[] = ["empty", "one-window", "two-columns"]
/**
 * The layout a preview shows by default: one window, as a workspace has
 * after scoot's first new column. Two default columns fill the output and
 * leave only the gaps of the wallpaper to judge.
 */
export const DEFAULT_LAYOUT: LayoutName = "one-window"
const whole = (n: unknown, min: number, max: number): n is number => typeof n === "number" && Number.isInteger(n) && n >= min && n <= max
const isPlain = (v: unknown): v is Record<string, unknown> => !!v && typeof v === "object" && !Array.isArray(v)

function sizeOf(width: unknown): { w: number; h: number } | string {
  if (width !== undefined && !whole(width, PREVIEW.min, PREVIEW.max)) return `width must be a whole number ${PREVIEW.min} to ${PREVIEW.max}`
  const out = OUTPUTS[state.output]
  const w = (width as number | undefined) ?? PREVIEW.width
  return { w, h: Math.max(1, Math.round((w * out.h) / out.w)) }
}

function themeOf(slot: Slot) {
  const t = target(slot)
  return t ? buildTheme(t.look, t.desktop, t.basePreset, "native") : null
}

// --- preview -------------------------------------------------------------------

export interface PreviewOptions {
  slot?: unknown
  width?: unknown
  layout?: unknown
}

export interface Preview {
  ok: true
  width: number
  height: number
  layout: LayoutName
  mime: "image/png"
  /** The whole desktop: the wallpaper, the layout's windows, the bar (base64 PNG). */
  desktop: string
  /** The wallpaper alone (base64 PNG). */
  wallpaper: string
  bytes: { desktop: number; wallpaper: number }
}

/** The slot's desktop and wallpaper as small PNGs, as the stage shows them in native mode. */
export async function preview(opts: PreviewOptions = {}): Promise<Preview | Fail> {
  if (!isPlain(opts)) return fail("options must be { slot?, width?, layout? }")
  const s = slotOf(opts.slot)
  if (!s) return fail('slot must be "a" or "b"')
  const size = sizeOf(opts.width)
  if (typeof size === "string") return fail(size)
  if (opts.layout !== undefined && !LAYOUTS.includes(opts.layout as LayoutName)) return fail(`layout must be ${LAYOUTS.join(", ")}`)
  const t = themeOf(s)
  if (!t) return fail("no look B: turn compare on first")
  if (!hasCanvas()) return fail("needs a browser")
  const name = (opts.layout as LayoutName | undefined) ?? DEFAULT_LAYOUT
  const layout = layoutsOf(t).find((l) => l.name === name)!
  const shot = await shoot(t, sourceOf(t), size.w, size.h, { pixels: false, images: true, windows: state.surfaces.windows ? layout.windows : [] })
  if ("ok" in shot) return shot
  const desktop = await base64Of(await shot.desktop, "desktop preview")
  if (!desktop.ok) return desktop
  const wallpaper = await base64Of(await shot.wallpaper, "wallpaper preview")
  if (!wallpaper.ok) return wallpaper
  return { ok: true, width: size.w, height: size.h, layout: name, mime: "image/png", desktop: desktop.base64, wallpaper: wallpaper.base64, bytes: { desktop: desktop.bytes, wallpaper: wallpaper.bytes } }
}

// --- sweep ----------------------------------------------------------------------

/** The most variants one sweep renders. */
export const SWEEP_MAX = 8
/** The longest a sweep runs, ms: variants not started by then are reported as skipped. */
export const SWEEP_MS = 20_000
/** Top-level spec keys a sweep may vary when `param.layer` is left out. */
export const SWEEP_TOP_KEYS = ["seed", "grain", "horizon", "composition"] as const
const BAD_KEYS = new Set(["__proto__", "constructor", "prototype"])

export interface SweepOptions {
  spec?: unknown
  seeds?: unknown
  param?: unknown
  width?: unknown
  images?: unknown
  layout?: unknown
  slot?: unknown
}

export interface Variant {
  /** What this variant sets: a seed, or the parameter's value. */
  set: { seed: number } | { value: unknown }
  spec: unknown
}

/** The variants a sweep renders, or why it is refused (pure: checks the arguments, never the specs). */
export function sweepVariants(o: SweepOptions): { ok: true; axis: "seeds" | "param"; variants: Variant[]; describe: string } | Fail {
  if (!isPlain(o.spec)) return fail("spec must be a scene spec object")
  const spec = o.spec
  if ((o.seeds === undefined) === (o.param === undefined)) return fail("give seeds or param: one axis per sweep")
  if (o.seeds !== undefined) {
    if (!Array.isArray(o.seeds) || o.seeds.length < 1 || o.seeds.length > SWEEP_MAX) return fail(`seeds must be 1 to ${SWEEP_MAX} whole numbers`)
    if (!o.seeds.every((x) => whole(x, 0, 2147483647))) return fail("each seed must be a whole number 0 to 2147483647")
    return { ok: true, axis: "seeds", describe: "seed", variants: (o.seeds as number[]).map((seed) => ({ set: { seed }, spec: { ...spec, seed } })) }
  }
  if (!isPlain(o.param)) return fail("param must be { layer?, key, values }")
  const p = o.param
  if (typeof p.key !== "string" || !p.key || p.key.length > 64 || BAD_KEYS.has(p.key)) return fail("param.key must name a parameter")
  if (!Array.isArray(p.values) || p.values.length < 1 || p.values.length > SWEEP_MAX) return fail(`param.values must be 1 to ${SWEEP_MAX} values`)
  const values = p.values as unknown[]
  const key = p.key
  if (p.layer === undefined) {
    if (!(SWEEP_TOP_KEYS as readonly string[]).includes(key)) return fail(`without param.layer, param.key must be a top-level key: ${SWEEP_TOP_KEYS.join(", ")}`)
    return { ok: true, axis: "param", describe: key, variants: values.map((value) => ({ set: { value }, spec: { ...spec, [key]: value } })) }
  }
  const layers = spec.layers
  if (!Array.isArray(layers)) return fail("spec.layers must be an array to vary a layer")
  let index: number
  if (typeof p.layer === "number") {
    if (!whole(p.layer, 0, layers.length - 1)) return fail(`param.layer must be a layer index 0 to ${layers.length - 1}, or a layer type`)
    index = p.layer
  } else if (typeof p.layer === "string") {
    index = layers.findIndex((l) => isPlain(l) && l.type === p.layer)
    if (index < 0) return fail(`no layer of type ${clip(p.layer)} in spec.layers`)
  } else return fail("param.layer must be a layer index or a layer type")
  const layer = layers[index]
  if (!isPlain(layer)) return fail(`spec.layers[${index}] must be an object`)
  if (key === "type") return fail("param.key cannot be type: sweep one primitive's parameters")
  const describe = `layers[${index}] (${String(layer.type)}).${key}`
  return {
    ok: true,
    axis: "param",
    describe,
    variants: values.map((value) => ({ set: { value }, spec: { ...spec, layers: layers.map((l, i) => (i === index ? { ...(l as object), [key]: value } : l)) } })),
  }
}

export type SweepVariant =
  | ({ index: number; ok: true; raster: number; elements: number; ms: number; metrics: ImageMetrics | null; bar: { stdev: number; calm: boolean } | null; subjects: { type: string; x: number; y: number; hidden_in: LayoutName[] }[]; issues: string[]; preview?: string } & Variant["set"])
  | ({ index: number; ok: false; error: string; errors?: string[]; skipped?: true } & Variant["set"])

export interface Sweep {
  ok: true
  axis: "seeds" | "param"
  /** What varies: "seed", a top-level key, or `layers[i] (type).key`. */
  varies: string
  width: number
  height: number
  layout: LayoutName
  /** The previews' encoding, when they are included. */
  mime: "image/png"
  /** The bounds: the variants' summed raster estimate may reach passes (the per-spec budget times their count), and the sweep stops starting variants after ms. */
  budget: { passes: number; ms: number }
  ms: number
  variants: SweepVariant[]
}

let sweeping = false

/**
 * Render a spec at each seed (or each value of one parameter) at preview
 * size with the slot's look, and score each: the image metrics, the bar
 * band, the default layouts that hide each subject, the validator's cost,
 * the issues, and (unless `images: false`) a preview PNG of the desktop.
 * Never applies a variant. A refused variant is reported and the sweep
 * goes on; variants not started within SWEEP_MS are reported as skipped.
 * One sweep at a time.
 */
export async function sweep(o: SweepOptions = {}): Promise<Sweep | Fail> {
  if (!isPlain(o)) return fail("options must be { spec, seeds? | param?, width?, images?, layout?, slot? }")
  const v = sweepVariants(o)
  if (!v.ok) return v
  const s = slotOf(o.slot)
  if (!s) return fail('slot must be "a" or "b"')
  const size = sizeOf(o.width)
  if (typeof size === "string") return fail(size)
  if (o.images !== undefined && typeof o.images !== "boolean") return fail("images must be true or false")
  if (o.layout !== undefined && !LAYOUTS.includes(o.layout as LayoutName)) return fail(`layout must be ${LAYOUTS.join(", ")}`)
  const t = themeOf(s)
  if (!t) return fail("no look B: turn compare on first")
  if (!hasCanvas()) return fail("needs a browser")
  if (sweeping) return fail("a sweep is already running; wait for it")
  sweeping = true
  try {
    const images = o.images !== false
    const layouts = layoutsOf(t)
    const name = (o.layout as LayoutName | undefined) ?? DEFAULT_LAYOUT
    const windows = state.surfaces.windows ? layouts.find((l) => l.name === name)!.windows : []
    const fills = new Set(layouts.filter((l) => l.fills).map((l) => l.name))
    const started = performance.now()
    const variants: SweepVariant[] = []
    for (let index = 0; index < v.variants.length; index++) {
      const { set, spec } = v.variants[index]!
      const refused = (error: string, errors?: string[], skipped?: true): SweepVariant => ({ index, ...set, ok: false, error, ...(errors ? { errors } : {}), ...(skipped ? { skipped } : {}) })
      if (performance.now() - started > SWEEP_MS) {
        variants.push(refused(`skipped: the sweep passed its ${SWEEP_MS} ms cap`, undefined, true))
        continue
      }
      const checked = validateSpec(spec)
      if (!checked.spec) {
        variants.push(refused("the scene spec was refused", checked.errors))
        continue
      }
      if (usesGl(checked.spec) && glSupport() === false) {
        variants.push(refused(NO_WEBGL))
        continue
      }
      const slow = refusedMs(checked.spec)
      if (slow !== undefined) {
        variants.push(refused(`refused this page session: it took ${slow} ms to rasterize at the output's size`))
        continue
      }
      const t0 = performance.now()
      const shot = await shoot(t, { kind: "scene", spec: checked.spec }, size.w, size.h, { pixels: true, images, windows })
      if ("ok" in shot) {
        variants.push(refused(shot.error, shot.errors))
        continue
      }
      const frame = frameOf(t, shot.rendered, checked.spec, layouts)
      const scored = score(shot.pixels!, frame, fills)
      let png: string | undefined
      if (images) {
        const b = await base64Of(await shot.desktop, "variant preview")
        if (!b.ok) {
          variants.push(refused(b.error))
          continue
        }
        png = b.base64
      }
      variants.push({
        index,
        ...set,
        ok: true,
        raster: checked.raster,
        elements: checked.elements,
        ms: Math.round(performance.now() - t0),
        metrics: scored.metrics,
        bar: scored.bar ? { stdev: scored.bar.stdev, calm: scored.bar.calm } : null,
        subjects: scored.subjects,
        issues: scored.issues,
        ...(png !== undefined ? { preview: png } : {}),
      })
    }
    return { ok: true, axis: v.axis, varies: v.describe, width: size.w, height: size.h, layout: name, mime: "image/png", budget: { passes: LIMITS.raster * v.variants.length, ms: SWEEP_MS }, ms: Math.round(performance.now() - started), variants }
  } catch (e) {
    return fail(`sweep: ${clip(String((e as Error)?.message ?? e), 160)}`)
  } finally {
    sweeping = false
  }
}
