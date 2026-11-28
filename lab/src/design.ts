// Whole-look design actions for agents and the editor: compose a wallpaper
// from a scene spec, build a look from three seeds, critique a look with
// machine-readable checks, and export a look as look.toml + scene JSON +
// look.nix (+ the wallpaper). Every function returns data and never throws;
// agent.ts wraps them as `lab.*` and WebMCP tools.

import { GAP_BY_ID, type CpuCost } from "./fidelity"
import { setToken, type Slot } from "./edit"
import { applyPreset, OUTPUTS, state, drawnGaps } from "./state"
import { buildTheme, type Theme } from "./scene/theme"
import { columnOffsets, columnWidth, distribute, usableArea, type Rect } from "./scene/layout"
import { geometryOf, renderFor, wallPaletteOf } from "./scene/wallpaper"
import { allPairs } from "./tokens/contrast"
import { isHex } from "./tokens/color"
import { isName } from "./tokens/grammar"
import { activeGaps, type LabExt } from "./tokens/lab-ext"
import { lookNix } from "./tokens/nix"
import { presetByName } from "./tokens/presets"
import { resolveLook } from "./tokens/resolve"
import { generateFromSeeds } from "./tokens/seeds"
import type { Look } from "./tokens/schema"
import type { DesktopConfig } from "./tokens/desktop"
import { exportLook } from "./tokens/toml"
import { validateLook } from "./tokens/validate"
import { svgDataUrl } from "./wallpaper/render.ts"
import { validateSpec, type SceneSpec } from "./wallpaper/spec.ts"

type Fail = { ok: false; error: string; errors?: string[] }
const fail = (error: string, errors?: string[]): Fail => (errors ? { ok: false, error, errors } : { ok: false, error })

function slotOf(slot: unknown): Slot | null {
  return slot === undefined || slot === "a" ? "a" : slot === "b" ? "b" : null
}
function target(slot: Slot) {
  if (slot === "a") return { look: state.look, desktop: state.desktop, basePreset: state.basePreset }
  return state.compare ? { look: state.compare.look, desktop: state.compare.desktop, basePreset: state.compare.basePreset } : null
}
function themeOf(slot: Slot): Theme | null {
  const t = target(slot)
  return t ? buildTheme(t.look, t.desktop, t.basePreset) : null
}

/** A short stable hash of a spec (FNV-1a, 8 hex digits). */
export function sceneHash(spec: unknown): string {
  let h = 0x811c9dc5
  const s = JSON.stringify(spec)
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i)
    h = Math.imul(h, 0x01000193) >>> 0
  }
  return h.toString(16).padStart(8, "0")
}

// --- compose ---------------------------------------------------------------------

/**
 * Validate a scene spec, make it the slot's wallpaper (lab.wallpaper-scene)
 * and point the look's image at the file it rasterizes to. Until that file
 * exists, native mode shows the scene's own render, which is exactly that
 * file's content.
 */
export function composeWallpaper(spec: unknown, slot: unknown = "a") {
  const s = slotOf(slot)
  if (!s) return fail('slot must be "a" or "b"')
  const t = target(s)
  if (!t) return fail("no look B: turn compare on first")
  const v = validateSpec(spec)
  if (!v.spec) return fail("the scene spec was refused", v.errors)
  const err = setToken("lab.wallpaper-scene", v.spec, s)
  if (err) return fail(err)
  const file = `wallpaper-${sceneHash(v.spec)}.webp`
  const theme = themeOf(s)!
  const r = renderFor(theme, v.spec)
  if (!r) return fail("render failed")
  if (r.errors.length) return fail("some layers failed to render", r.errors)
  state.uploads[file] = svgDataUrl(r.svg)
  const imgErr = setToken("wallpaper.image", file, s)
  if (imgErr) return fail(imgErr)
  setToken("wallpaper.mode", "fill", s)
  return { ok: true as const, file, elements: v.elements, layers: v.spec.layers.length, subjects: r.subjects.map(({ type, x, y }) => ({ type, x: Math.round(x), y: Math.round(y) })) }
}

// --- generate ----------------------------------------------------------------------

export interface GenerateOptions {
  seeds: { base: string; accent: string; contrast?: number }
  name: string
  title?: string
  description?: string
  /** A scene spec for the wallpaper; default: the base look's scene, re-themed. */
  wallpaperSpec?: unknown
  /** The lab look to start from (fonts, shape, desktop); default hearth (dark) or linen (light). */
  from?: string
}

/** Check three seeds; null when they are usable. */
export function checkSeeds(seeds: unknown): string | null {
  if (!seeds || typeof seeds !== "object" || Array.isArray(seeds)) return "seeds must be { base, accent, contrast? }"
  const s = seeds as Record<string, unknown>
  if (!isHex(s.base)) return "seeds.base must be #rrggbb"
  if (!isHex(s.accent)) return "seeds.accent must be #rrggbb"
  if (s.contrast !== undefined && (typeof s.contrast !== "number" || !Number.isFinite(s.contrast) || s.contrast < 30 || s.contrast > 100))
    return "seeds.contrast must be a number 30 to 100"
  return null
}

/** Repaint a slot from seeds, keeping fonts, shape, effects and wallpaper. */
export function seedLook(seeds: unknown, slot: Slot = "a") {
  const bad = checkSeeds(seeds)
  if (bad) return fail(bad)
  const t = target(slot)
  if (!t) return fail("no look B: turn compare on first")
  const s = seeds as { base: string; accent: string; contrast?: number }
  const current = t.look
  const { look, surfaces } = generateFromSeeds({ base: s.base, accent: s.accent, contrast: s.contrast ?? 60 }, current.name, current)
  look.title = current.title
  look.description = current.description
  // Drop app color overrides that would fight the new palette.
  for (const table of Object.values(look.apps)) for (const k of Object.keys(table)) if (/color|^colors\./.test(k)) delete table[k]
  if (look.lab) look.lab = { ...look.lab, "surface-2": surfaces[1], "surface-3": surfaces[2] }
  if (slot === "a") state.look = look
  else state.compare!.look = look
  return { ok: true as const, palette: look.palette, errors: validateLook(look) }
}

/** Build a whole look in slot A: a base look, seeded colors, a name and a wallpaper. */
export function generateLook(opts: unknown) {
  if (!opts || typeof opts !== "object" || Array.isArray(opts)) return fail("options must be { seeds, name, title?, description?, wallpaperSpec?, from? }")
  const o = opts as GenerateOptions
  const bad = checkSeeds(o.seeds)
  if (bad) return fail(bad)
  if (!isName(o.name)) return fail("name must match [a-z0-9-]{1,32}")
  if (presetByName(o.name)) return fail(`name ${o.name} is taken by a preset; pick another`)
  for (const k of ["title", "description"] as const)
    if (o[k] !== undefined && (typeof o[k] !== "string" || o[k]!.length > 120)) return fail(`${k} must be text up to 120 characters`)
  const dark = resolveDark(o.seeds.base)
  const from = o.from ?? (dark ? "hearth" : "linen")
  const base = presetByName(from)
  if (!base || base.origin !== "lab") return fail(`from must name a lab look (hearth, linen, nocturne, ...)`)
  // Check the spec before changing anything.
  const specIn = o.wallpaperSpec ?? base.look.lab?.["wallpaper-scene"]
  const v = specIn === undefined ? null : validateSpec(specIn)
  if (v && !v.spec) return fail("the wallpaper spec was refused", v.errors)
  applyPreset(from, "a", { fresh: true })
  const seeded = seedLook(o.seeds, "a")
  if (!seeded.ok) return seeded
  const look = state.look
  look.name = o.name
  look.title = o.title ?? o.name
  look.description = o.description ?? `Seeded from ${o.seeds.base} and ${o.seeds.accent}.`
  look.polarity = dark ? "dark" : "light"
  if (look.wallpaper) look.wallpaper.fill = look.palette.background
  const composed = v?.spec ? composeWallpaper(v.spec, "a") : null
  if (composed && !composed.ok) return composed
  return { ok: true as const, name: look.name, from, palette: look.palette, validation: validateLook(look), wallpaper: composed }
}

function resolveDark(hex: string): boolean {
  const n = parseInt(hex.slice(1), 16)
  const lin = (c: number) => {
    const s = c / 255
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4
  }
  return 0.2126 * lin((n >> 16) & 255) + 0.7152 * lin((n >> 8) & 255) + 0.0722 * lin(n & 255) < 0.18
}

// --- critique ------------------------------------------------------------------------

/** The window rects of the active workspace, as the Strip lays them out. */
export function windowRects(t: Theme): Rect[] {
  const out = OUTPUTS[state.output]
  const gap = t.desktop.layout.gap
  const bar = state.surfaces.bar ? { edge: t.bar.edge, exclusive: t.bar.height + (t.bar.edge === "top" ? t.bar.margin[0] : t.bar.margin[2]) } : null
  const area = usableArea(out, gap, bar)
  const ws = state.workspaces[state.activeWorkspace]!
  const props = t.desktop.layout.columnWidths
  const widths = ws.columns.map((c) => columnWidth(area.w, gap, props[c.width % props.length] ?? 0.5))
  const offs = columnOffsets(widths, gap)
  const rects: Rect[] = []
  if (!state.surfaces.windows) return rects
  ws.columns.forEach((col, ci) => {
    const hs = distribute(area.h, col.windows.length, gap)
    let y = area.y
    col.windows.forEach((_, wi) => {
      const h = hs[wi] ?? 1
      const x = area.x + (offs[ci] ?? 0) - ws.view
      if (x + (widths[ci] ?? 0) > 0 && x < out.w) rects.push({ x, y, w: widths[ci] ?? 1, h })
      y += h + gap
    })
  })
  return rects
}

const inside = (r: Rect, x: number, y: number) => x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h

export interface Critique {
  ok: true
  look: string
  validation: { path: string; message: string }[]
  contrast: { failures: { pair: string; ratio: number; needs: number; refuses: boolean }[]; apca: { pair: string; lc: number; needs: number }[] }
  gaps: { drawn: { id: string; cost: CpuCost }[]; set: { id: string; cost: CpuCost }[]; costs: Record<CpuCost, number> }
  wallpaper: {
    scene: boolean
    elements: number | null
    bar: { band: number; stdev: number | null; calm: boolean | null; note?: string }
    subjects: { type: string; x: number; y: number; visible: boolean; covered_by: string | null }[]
    visibleShare: number
  }
  issues: string[]
}

/** Machine-readable checks on a slot's look, in the scene as it stands. */
export async function critique(slot: unknown = "a"): Promise<Critique | Fail> {
  const s = slotOf(slot)
  if (!s) return fail('slot must be "a" or "b"')
  const tgt = target(s)
  if (!tgt) return fail("no look B: turn compare on first")
  const t = buildTheme(tgt.look, tgt.desktop, tgt.basePreset)
  const look = tgt.look
  const r = resolveLook(look)
  const pairs = allPairs(r)
  const issues: string[] = []
  const validation = validateLook(look)
  for (const e of validation) issues.push(`invalid: ${e.path}: ${e.message}`)
  const failures = pairs.filter((p) => !p.passWcag).map((p) => ({ pair: p.name, ratio: Number(p.ratio.toFixed(2)), needs: p.threshold, refuses: p.refuses }))
  const apca = pairs.filter((p) => !p.passApca).map((p) => ({ pair: p.name, lc: Number(p.lc.toFixed(1)), needs: p.lcTarget }))
  for (const f of failures) issues.push(`contrast: ${f.pair} is ${f.ratio}:1, needs ${f.needs}:1${f.refuses ? " (scoot refuses the look)" : ""}`)
  const costOf = (id: string) => GAP_BY_ID.get(id)?.cost ?? "free"
  const drawn = drawnGaps(look).map((id) => ({ id, cost: costOf(id) }))
  const set = activeGaps(look.lab).map((id) => ({ id, cost: costOf(id) }))
  const costs: Record<CpuCost, number> = { free: 0, cheap: 0, moderate: 0, expensive: 0 }
  for (const g of set) costs[g.cost]++
  if (costs.expensive) issues.push(`cpu: ${costs.expensive} expensive gap effect(s) set: ${set.filter((g) => g.cost === "expensive").map((g) => g.id).join(", ")}`)

  // Wallpaper: where the subjects land against what the desktop leaves visible.
  const out = OUTPUTS[state.output]
  const spec = (look.lab as LabExt | undefined)?.["wallpaper-scene"]
  const rendered = spec ? renderFor(t, spec) : null
  const k = rendered ? out.w / rendered.comp.W : 1
  const rects = windowRects(t)
  const geo = geometryOf(t)
  const notifyRect: Rect | null = state.surfaces.notifications
    ? { x: out.w - t.desktop.notify.marginPx - 400, y: geo.barBottom + t.desktop.notify.marginPx, w: 400, h: 110 * Math.max(1, Math.min(4, state.notifyCount)) + 40 }
    : null
  const coveredBy = (x: number, y: number): string | null => {
    if (y < geo.barBottom) return "bar"
    if (rects.some((rc) => inside(rc, x, y))) return "window"
    if (notifyRect && inside(notifyRect, x, y)) return "notifications"
    return null
  }
  const subjects = (rendered?.subjects ?? []).map((sub) => {
    const x = Math.round(sub.x * k)
    const y = Math.round(sub.y * k)
    const by = coveredBy(x, y)
    return { type: sub.type, x, y, visible: by === null, covered_by: by }
  })
  if (spec && !subjects.length) issues.push("wallpaper: the scene has no focal subject (sun, crescent, peak, spires or building)")
  if (subjects.length && !subjects.some((x) => x.visible)) issues.push(`wallpaper: every subject is covered (${subjects.map((x) => `${x.type} by ${x.covered_by}`).join(", ")}); move it to the open region (x: "focus")`)
  // Share of the output where wallpaper shows (a coarse grid).
  let open = 0
  let total = 0
  for (let y = 10; y < out.h; y += 20)
    for (let x = 10; x < out.w; x += 20) {
      total++
      if (!coveredBy(x, y)) open++
    }
  const bar = await barCalm(t, rendered ? svgDataUrl(rendered.svg) : t.wallpaperUrl, geo.barBottom)
  if (bar.calm === false) issues.push(`wallpaper: busy under the bar (luminance stdev ${bar.stdev}); keep the top ${geo.barBottom}px plain (sky, no stars or detail)`)
  return {
    ok: true,
    look: look.name,
    validation,
    contrast: { failures, apca },
    gaps: { drawn, set, costs },
    wallpaper: { scene: !!spec, elements: spec ? validateSpec(spec).elements : null, bar, subjects, visibleShare: Number((open / Math.max(1, total)).toFixed(2)) },
    issues,
  }
}

/** Luminance spread in the bar band of the wallpaper (needs a browser canvas). */
async function barCalm(_t: Theme, src: string | null, band: number): Promise<Critique["wallpaper"]["bar"]> {
  if (!src) return { band, stdev: null, calm: null, note: "no wallpaper image" }
  if (typeof document === "undefined" || typeof document.createElement !== "function" || typeof Image === "undefined")
    return { band, stdev: null, calm: null, note: "needs a browser canvas" }
  try {
    const out = OUTPUTS[state.output]
    const w = 480
    const h = Math.round((w * out.h) / out.w)
    const img = await loadImage(src)
    const c = document.createElement("canvas")
    c.width = w
    c.height = h
    const ctx = c.getContext("2d")
    if (!ctx) return { band, stdev: null, calm: null, note: "no 2d context" }
    // cover, as scootbg's fill mode
    const s = Math.max(w / img.width, h / img.height)
    ctx.drawImage(img, (w - img.width * s) / 2, (h - img.height * s) / 2, img.width * s, img.height * s)
    const rows = Math.max(1, Math.round((band * h) / out.h))
    const d = ctx.getImageData(0, 0, w, rows).data
    let sum = 0
    let sq = 0
    const n = d.length / 4
    for (let i = 0; i < d.length; i += 4) {
      const l = (0.2126 * d[i]! + 0.7152 * d[i + 1]! + 0.0722 * d[i + 2]!) / 255
      sum += l
      sq += l * l
    }
    const mean = sum / n
    const stdev = Math.sqrt(Math.max(0, sq / n - mean * mean))
    return { band, stdev: Number(stdev.toFixed(4)), calm: stdev < 0.05 }
  } catch (e) {
    return { band, stdev: null, calm: null, note: `could not sample: ${(e as Error).message}` }
  }
}

function loadImage(src: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image()
    img.onload = () => resolve(img)
    img.onerror = () => reject(new Error("image failed to load"))
    img.src = src
  })
}

// --- export ----------------------------------------------------------------------------

export interface LookBundle {
  ok: true
  name: string
  /** Folder the files go in, beside home.nix. */
  dir: string
  toml: string
  /** The scene spec JSON, or null for an image-only look. */
  scene: string | null
  nix: string
  /** The wallpaper file the look names (render it with lab.wallpaperFile()). */
  wallpaper: string | null
}

/** look.toml + scene JSON + look.nix for a look and its desktop config (pure). */
export function bundleOf(look: Look, desktop: DesktopConfig): LookBundle {
  const spec = look.lab?.["wallpaper-scene"] as SceneSpec | undefined
  const labLines = Object.entries(look.lab ?? {})
    .filter(([k]) => k !== "wallpaper-scene")
    .map(([k, v]) => `lab.${k} = ${JSON.stringify(v)}`)
  if (spec) labLines.push("lab.wallpaper-scene: see wallpaper.scene.json")
  const dir = `./scoot-looks/${look.name}`
  return {
    ok: true,
    name: look.name,
    dir,
    toml: exportLook(look),
    scene: spec ? JSON.stringify(spec, null, 2) + "\n" : null,
    nix: lookNix(look, desktop, { dir, labLines }),
    wallpaper: look.wallpaper?.image ?? null,
  }
}

/** look.toml + scene JSON + look.nix for a slot. */
export function exportBundle(slot: unknown = "a"): LookBundle | Fail {
  const s = slotOf(slot)
  if (!s) return fail('slot must be "a" or "b"')
  const t = target(s)
  if (!t) return fail("no look B: turn compare on first")
  return bundleOf(t.look, t.desktop)
}

/**
 * The wallpaper as an image data URL (WebP by default, PNG for viewing),
 * rendered from the scene, or fetched from the look's image. Browser only.
 */
export async function wallpaperFile(opts: { slot?: unknown; type?: "webp" | "png"; width?: number } = {}): Promise<{ ok: true; name: string | null; dataUrl: string; width: number; height: number } | Fail> {
  const s = slotOf(opts.slot)
  if (!s) return fail('slot must be "a" or "b"')
  const t = themeOf(s)
  if (!t) return fail("no look B: turn compare on first")
  if (opts.width !== undefined && (typeof opts.width !== "number" || !Number.isInteger(opts.width) || opts.width < 64 || opts.width > 3840)) return fail("width must be a whole number 64 to 3840")
  if (opts.type !== undefined && opts.type !== "webp" && opts.type !== "png") return fail('type must be "webp" or "png"')
  if (typeof document === "undefined" || typeof Image === "undefined") return fail("needs a browser")
  const out = OUTPUTS[state.output]
  const w = opts.width ?? out.w
  const h = Math.round((w * out.h) / out.w)
  const spec = t.look.lab?.["wallpaper-scene"]
  const r = spec ? renderFor(t, spec, { w, h }) : null
  const src = r ? svgDataUrl(r.svg) : t.wallpaperUrl
  if (!src) return fail("the look has no wallpaper image or scene")
  const img = await loadImage(src)
  const c = document.createElement("canvas")
  c.width = w
  c.height = h
  const ctx = c.getContext("2d")
  if (!ctx) return fail("no 2d context")
  const sc = Math.max(w / img.width, h / img.height)
  ctx.drawImage(img, (w - img.width * sc) / 2, (h - img.height * sc) / 2, img.width * sc, img.height * sc)
  if (r && r.grain > 0) {
    const im = ctx.getImageData(0, 0, w, h)
    const d = im.data
    let seed = 0x9e3779b9
    const rnd = () => (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 4294967296
    const amp = r.grain * 100
    for (let i = 0; i < d.length; i += 4) {
      const n = (rnd() + rnd() - 1) * amp
      d[i] = d[i]! + n
      d[i + 1] = d[i + 1]! + n
      d[i + 2] = d[i + 2]! + n
    }
    ctx.putImageData(im, 0, 0)
  }
  const type = opts.type ?? "webp"
  return { ok: true, name: t.look.wallpaper?.image ?? null, dataUrl: c.toDataURL(`image/${type}`, 0.9), width: w, height: h }
}

export { wallPaletteOf }
export type { Look }
