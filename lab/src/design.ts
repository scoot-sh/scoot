// Whole-look design actions for agents and the editor: compose a wallpaper
// from a scene spec, build a look from three seeds, critique a look with
// machine-readable checks, and export a look as look.toml + scene JSON +
// look.nix (+ the wallpaper). Every function returns data and never throws;
// agent.ts wraps them as `lab.*` and WebMCP tools.

import { GAP_BY_ID, type CpuCost } from "./fidelity"
import { setToken, type Slot } from "./edit"
import { shallowRef, toRaw } from "vue"
import { applyPreset, OUTPUTS, state, drawnGaps, type FidelityMode } from "./state"
import { drawnPairs } from "./scene/drawn"
import { buildTheme, type Theme } from "./scene/theme"
import { columnWidth, usableArea, type Rect } from "./scene/layout"
import { placeWindows, subjectSide } from "./scene/strip"
import { coverOf, defaultLayouts, openShare, subjectShown, type LayoutName } from "./scene/visibility"
import { bakedWebp, geometryOf, prerasterize, renderComplete, renderFor, wallPaletteOf } from "./scene/wallpaper"
import { glSupport, NO_WEBGL } from "./wallpaper/gl/bitmaps.ts"
import { RASTER_CEILING_MS, refuse, refusedMs } from "./scene/raster"
import { allPairs } from "./tokens/contrast"
import { contrastRatio, isHex } from "./tokens/color"
import { hasOwn, isName } from "./tokens/grammar"
import { clip } from "./clip"
import { activeGaps, type LabExt } from "./tokens/lab-ext"
import { lookNix } from "./tokens/nix"
import { PRESETS, presetByName } from "./tokens/presets"
import { LOCK_APP, LOCK_TEXT_SIDE, resolveLook } from "./tokens/resolve"
import { generateFromSeeds, seedTemplate } from "./tokens/seeds"
import type { Look } from "./tokens/schema"
import { defaultDesktop, type DesktopConfig } from "./tokens/desktop"
import { exportLook } from "./tokens/toml"
import { withSubjectPosition } from "./transition/subject"
import { validateLook } from "./tokens/validate"
import { svgDataUrl } from "./wallpaper/render.ts"
import { SUBJECT_TYPES } from "./wallpaper/catalog.ts"
import { addGrainPixels, GRAIN_SEED, sceneHash } from "./wallpaper/grain.ts"
import { barBand, CRITIQUE_W, measure, metricIssues, type ImageMetrics } from "./critique/score"
import { frameOf, stageOf } from "./critique/picture"
import { aspectVisibility, legacySpecFile, LIMITS, specFile, specHash, usesGl, validateSpec, type SceneSpec } from "./wallpaper/spec.ts"
import { styleRaster } from "./wallpaper/chain/validate.ts"
import { idView } from "./wallpaper/chain/gbuffer.ts"

type Fail = { ok: false; error: string; errors?: string[] }
const fail = (error: string, errors?: string[]): Fail => (errors ? { ok: false, error, errors } : { ok: false, error })

export function slotOf(slot: unknown): Slot | null {
  return slot === undefined || slot === "a" ? "a" : slot === "b" ? "b" : null
}
export function target(slot: Slot) {
  if (slot === "a") return { look: state.look, desktop: state.desktop, basePreset: state.basePreset }
  return state.compare ? { look: state.compare.look, desktop: state.compare.desktop, basePreset: state.compare.basePreset } : null
}
function themeOf(slot: Slot): Theme | null {
  const t = target(slot)
  return t ? buildTheme(t.look, t.desktop, t.basePreset) : null
}

export { sceneHash }

/** What a picture change dropped from a look: the credits and license that described the old picture. */
export interface DroppedCredits {
  dropped: string[]
  license?: string
}

/**
 * Looks whose license the user set (setLookToken) since their picture last
 * changed. That license is the next picture's: they typed it for the photo
 * they are about to pick, so a picture change keeps it and drops only the
 * credits. Keyed by the look itself, so loading another look, an undo or a
 * reload forgets it, and the next picture change drops the license as usual.
 */
const statedLicense = new WeakSet<Look>()

/**
 * The license a picture change last carried over, and onto which look: the
 * Look tab says so (keptLicenseNote), so a license typed for the old picture
 * is never attached to the new one unannounced.
 */
const carried = shallowRef<{ look: Look; license: string } | null>(null)

/** Forget a look's stated license and its note: what it stated is settled. */
function forgetStatedLicense(look: Look) {
  const raw = toRaw(look)
  statedLicense.delete(raw)
  if (carried.value?.look === raw) carried.value = null
}

/**
 * A picture change in the Look tab: drop the old picture's credits, and its
 * license unless the user stated one since the last picture change. A kept
 * license is announced (keptLicenseNote).
 */
function replacePicture(look: Look) {
  const keep = statedLicense.has(toRaw(look))
  const license = look.license
  dropPictureCredits(look)
  if (keep && license !== undefined) {
    look.license = license
    carried.value = { look: toRaw(look), license }
  }
}

/**
 * The Look tab's note for a slot whose last picture change kept a license
 * the user had typed, or null: it may have been the old picture's.
 */
export function keptLicenseNote(slot: Slot): string | null {
  const t = target(slot)
  const c = carried.value
  return t && c && c.look === toRaw(t.look) ? `Kept license ${c.license} for the new wallpaper: change it if it does not apply.` : null
}

/**
 * A license stated in the same batch as a new picture is that picture's:
 * nothing to announce, and the next picture change drops it as usual.
 */
export function settleLicense(slot: Slot) {
  const t = target(slot)
  if (t) forgetStatedLicense(t.look)
}

/**
 * Drop a look's `credits` and `license` in place: they described the
 * picture a change just replaced (a photographer's credit, the photo's
 * licence), as resolved.rs drops them when a child look sets [wallpaper]
 * without stating its own. Returns what went, or null when there was none.
 */
function dropPictureCredits(look: Look): DroppedCredits | null {
  forgetStatedLicense(look)
  const credits = look.credits
  const license = look.license
  if (!credits?.length && license === undefined) return null
  delete look.credits
  delete look.license
  return { dropped: credits ? [...credits] : [], ...(license !== undefined ? { license } : {}) }
}

// --- compose ---------------------------------------------------------------------

/**
 * Validate a scene spec, render it, rasterize it (timed), and only then make
 * it the slot's wallpaper (lab.wallpaper-scene) and point the look's image
 * at the file it rasterizes to. A spec that is refused, fails to render or
 * takes over RASTER_CEILING_MS to rasterize changes nothing (not the look,
 * not what the page saves); one that took too long is refused at once for
 * the rest of this page session. The slot's look must not change while the
 * raster runs, and of overlapping composes only the latest commits. Until
 * the file exists, native mode shows the scene's own render with its grain,
 * which is that file.
 */
export async function composeWallpaper(spec: unknown, slot: unknown = "a") {
  const s = slotOf(slot)
  if (!s) return fail('slot must be "a" or "b"')
  if (!target(s)) return fail("no look B: turn compare on first")
  const v = validateSpec(spec)
  if (!v.spec) return fail("the scene spec was refused", v.errors)
  if (usesGl(v.spec) && glSupport() === false) return fail(NO_WEBGL)
  const known = refusedMs(v.spec)
  if (known !== undefined) return fail(tooSlow(known, v.raster))
  const t = themeOf(s)!
  const r = renderFor(t, v.spec)
  if (!r) return fail("render failed")
  if (r.errors.length) return fail("the scene failed to render", r.errors)
  // Rasterize before anything changes: the bitmap the page will show.
  const gen = ++composing[s]
  const look = target(s)!.look
  let pre: Awaited<ReturnType<typeof prerasterize>>
  try {
    pre = await prerasterize(t, v.spec)
  } catch (e) {
    return fail(`the scene failed to rasterize: ${clip(String((e as Error)?.message ?? e), 120)}`)
  }
  if (!pre.ok && pre.error) return fail(pre.error)
  if (!pre.ok) {
    refuse(v.spec, pre.ms)
    return fail(tooSlow(pre.ms, v.raster))
  }
  if (gen !== composing[s]) return fail("a later compose replaced this one; nothing changed")
  if (target(s)?.look !== look) return fail("the look changed while composing; nothing changed")
  return atomically(() => composeInto(v.spec, s))
}

/** The latest compose per slot; an earlier one into the same slot still rasterizing does not commit. */
const composing: Record<Slot, number> = { a: 0, b: 0 }

const tooSlow = (ms: number, raster: number) =>
  `too slow to rasterize: the scene took ${ms} ms to draw here, over the ${RASTER_CEILING_MS} ms ceiling (its estimate was ${raster} of the ${LIMITS.raster}-pass budget), so nothing changed and this spec is refused for the rest of this page session; simplify it`

function composeInto(spec: unknown, s: Slot) {
  const v = validateSpec(spec)
  if (!v.spec) return fail("the scene spec was refused", v.errors)
  const file = specFile(v.spec)
  const r = renderFor(themeOf(s)!, v.spec)
  if (!r) return fail("render failed")
  if (r.errors.length) return fail("the scene failed to render", r.errors)
  const t = target(s)!
  // The lock's text-side described the picture this scene replaces (as
  // resolved.rs drops it when a child look sets [wallpaper]): it goes, and
  // the scene's composition decides the side. A scene that replaces the
  // slot's own scene with its subject in the same third (an edit, a reseed,
  // a variant) is still that picture, so the side the look states stays.
  const lock = hasOwn(t.look.apps, LOCK_APP) ? t.look.apps[LOCK_APP] : undefined
  const side = lock && hasOwn(lock, LOCK_TEXT_SIDE) ? lock[LOCK_TEXT_SIDE] : undefined
  const old = showsScene(t.look, t.basePreset) ? t.look.lab!["wallpaper-scene"]! : null
  // Only an image had anything to credit: a solid color (a clean start's)
  // is no picture, and the look's own license (the seeds' MIT) stays.
  const hadImage = t.look.wallpaper?.image !== undefined
  const keep = !!old && (old.composition ?? "right") === (v.spec.composition ?? "right")
  const drop = side !== undefined && !keep
  const err =
    (drop ? setToken(`apps.${LOCK_APP}.${LOCK_TEXT_SIDE}`, undefined, s) : null) ??
    setToken("lab.wallpaper-scene", v.spec, s) ??
    setToken("wallpaper.image", file, s) ??
    setToken("wallpaper.mode", "fill", s)
  if (err) return fail(err)
  // So do the look's credits and license, by the same rule: a generated
  // scene has no photographer, and the old picture's licence is not its.
  const credits = keep || !hadImage ? null : dropPictureCredits(target(s)!.look)
  // A license typed under a solid color is not the scene's either: the next
  // picture change drops it.
  if (!keep) forgetStatedLicense(target(s)!.look)
  state.uploads[file] = svgDataUrl(r.svg)
  return {
    ok: true as const,
    file,
    elements: v.elements,
    raster: v.raster,
    layers: v.spec.layers.length,
    subjects: r.subjects.map(({ type, x, y }) => ({ type, x: Math.round(x), y: Math.round(y) })),
    // The look's [apps.scootlock] text-side this compose dropped, if any.
    ...(drop ? { textSide: { dropped: String(side) } } : {}),
    // The look's credits and license this compose dropped, if any.
    ...(credits ? { credits } : {}),
  }
}

/**
 * Run a change to the looks; when it fails (a `{ ok: false }` result or a
 * throw) put slot A, slot B, the desktop, the base preset and the drafts
 * back as they were, in the same tick, so the page never saves half a change.
 */
function atomically<R extends { ok: boolean }>(fn: () => R): R | Fail {
  const capture = () => JSON.stringify({ look: state.look, desktop: state.desktop, basePreset: state.basePreset, compare: state.compare, drafts: state.drafts })
  const snap = capture()
  const undo = () => {
    // A change refused before it touched anything (most refusals) is left
    // alone: writing the same state back would still save and re-render.
    if (capture() === snap) return
    const b = JSON.parse(snap) as Pick<typeof state, "look" | "desktop" | "basePreset" | "compare" | "drafts">
    state.look = b.look
    state.desktop = b.desktop
    state.basePreset = b.basePreset
    state.compare = b.compare
    state.drafts = b.drafts
  }
  try {
    const r = fn()
    if (!r.ok) undo()
    return r
  } catch (e) {
    undo()
    return fail(`nothing changed: ${(e as Error)?.message ?? String(e)}`)
  }
}

/**
 * setToken for the editor's fields, with what the picture's credits need:
 * a `wallpaper.image` that names another file, or a `wallpaper.color` (or
 * a cleared image) that replaces an image, drops the look's credits and
 * license, which described the old picture (as uploadWallpaper does). A
 * license set since the last picture change is kept: it is the new
 * picture's. A color changed under no image keeps them. Every other path
 * is setToken's. Returns why it was refused, or null.
 */
export function setLookToken(path: string, raw: unknown, slot: Slot = "a"): string | null {
  const before = target(slot)?.look.wallpaper?.image
  const err = setToken(path, raw, slot)
  if (err) return err
  const look = target(slot)!.look
  if (path === "license") {
    forgetStatedLicense(look)
    statedLicense.add(toRaw(look))
  }
  else if ((path === "wallpaper.image" || path === "wallpaper.color") && look.wallpaper?.image !== before) replacePicture(look)
  return null
}

/**
 * Make an image the user picked (its page URL, an object or data: URL) the
 * slot's wallpaper, under its file name made safe. It replaces the picture,
 * so the look's credits and license, which described the old one, go: the
 * user states their own photo's, if they want them in the look (a license
 * they set just before the upload is kept as the photo's).
 */
export function uploadWallpaper(name: string, url: string, slot: unknown = "a") {
  const s = slotOf(slot)
  if (!s) return fail('slot must be "a" or "b"')
  if (!target(s)) return fail("no look B: turn compare on first")
  const file = name.replace(/[^A-Za-z0-9._-]/g, "-")
  return atomically(() => {
    const err = setToken("wallpaper.image", file, s)
    if (err) return fail(err)
    state.uploads[file] = url
    replacePicture(target(s)!.look)
    return { ok: true as const, file }
  })
}

// --- generate ----------------------------------------------------------------------

export interface GenerateOptions {
  seeds: { base: string; accent: string; contrast?: number }
  name: string
  title?: string
  description?: string
  /** A scene spec for the wallpaper; default: the base look's scene, re-themed (none for a clean start). */
  wallpaperSpec?: unknown
  /**
   * The preset to start from (fonts, shape, effects, gap effects, desktop
   * config, wallpaper scene); default afterglow (dark seeds) or linen (light).
   * `null` is a clean start: scoot's defaults, no gap effects, no app
   * overrides, the default desktop. `base` is the same option.
   */
  from?: string | null
  base?: string | null
}

/** What a generated look took from its base, so nothing arrives unannounced. */
export interface Inherited {
  from: string | null
  fonts: Record<string, unknown>
  shape: Record<string, unknown>
  effects: Record<string, unknown>
  /** apps.<app> tables kept (color keys are dropped: the seeds repaint them). */
  apps: string[]
  /** lab.* tokens kept: gap effects that draw only in aspirational mode. */
  lab: string[]
  /** Where the desktop config (gap, bar, launcher, notifications) came from. */
  desktop: string
  wallpaper: "spec" | "base scene" | "none"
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

/**
 * A look repainted from seeds (checked already), keeping its fonts, shape,
 * effects and wallpaper (its fill and glow recolored to the new background
 * and accent): a new object, `current` untouched. seedLook applies
 * it; lab.sweep's `palette` draws variants with it and applies nothing.
 */
export function seededLook(seeds: { base: string; accent: string; contrast?: number }, current: Look): Look {
  const { look, surfaces } = generateFromSeeds({ base: seeds.base, accent: seeds.accent, contrast: seeds.contrast ?? 60 }, current.name, current)
  look.title = current.title
  look.description = current.description
  // A repaint keeps the picture, so it keeps the license that covers it
  // (afterglow's "MIT AND CC-BY-4.0", not the seeds' "MIT" alone), and the
  // credits with it (generateFromSeeds keeps those from `current`): never
  // a credit beside a license that is not the one it came with.
  if (current.wallpaper?.image !== undefined || current.credits?.length) {
    if (current.license !== undefined) look.license = current.license
    else delete look.license
  }
  // Drop app color overrides that would fight the new palette.
  for (const table of Object.values(look.apps)) for (const k of Object.keys(table)) if (/color|^colors\./.test(k)) delete table[k]
  // generateFromSeeds sets every palette role, so background, accent and hover are there.
  const p = look.palette as Required<Look["palette"]>
  if (current.palette.agent !== undefined) look.palette.agent = look.terminal?.colors?.[13] ?? p.accent
  if (look.lab) {
    const lab: LabExt = { ...look.lab, "surface-2": surfaces[1], "surface-3": surfaces[2] }
    // The lab's other color tokens were the base look's hexes: repaint them from the seeds.
    if (lab["ring-gradient"] !== undefined) lab["ring-gradient"] = [p.accent, p.hover]
    if (lab["wallpaper-gradient"] !== undefined) lab["wallpaper-gradient"] = [p.background, p.surface, p.accent]
    look.lab = lab
  }
  // The wallpaper's own colors follow the seeds too: the fill behind the
  // picture is the background, and a transition's glow the accent, never
  // the base look's.
  // A solid-color wallpaper stays a solid color, in the new background.
  if (look.wallpaper) {
    if (look.wallpaper.fill !== undefined) look.wallpaper.fill = p.background
    if (look.wallpaper.glow !== undefined) look.wallpaper.glow = p.accent
    if (look.wallpaper.color !== undefined) look.wallpaper.color = p.background
  }
  // A cursor accent hex takes the new accent ("none", no accent, stays none).
  if (look.cursor?.accent !== undefined && isHex(look.cursor.accent)) look.cursor.accent = p.accent
  // A body hex was set against the old palette, dark on a light look or
  // light on a dark one: it takes the new background or foreground, the
  // side it was on.
  if (look.cursor?.body !== undefined && isHex(look.cursor.body)) look.cursor.body = sideOf(look.cursor.body, current.palette) === "background" ? p.background : p.foreground
  return look
}

/** Whether a color sits nearer a palette's background than its foreground (by contrast ratio). */
function sideOf(hex: string, palette: Look["palette"]): "background" | "foreground" {
  const bg = palette.background, fg = palette.foreground
  if (!bg || !isHex(bg)) return "foreground"
  if (!fg || !isHex(fg)) return "background"
  return contrastRatio(hex, bg) <= contrastRatio(hex, fg) ? "background" : "foreground"
}

/**
 * Whether the slot's wallpaper is its scene: no solid color, and the image
 * is the scene's own file (wallpaper-<hash>.webp) or the base look's own
 * baked file of this same scene (afterglow's wallpaper.webp under afterglow's
 * scene). An upload (a photo) under the base file's name is not the scene. Only
 * then is the scene what the slot shows, what Seeds may redraw, and what an
 * export renders; otherwise the image is the picture.
 */
export function showsScene(look: Look, basePreset: string): boolean {
  const scene = look.lab?.["wallpaper-scene"]
  const image = look.wallpaper?.image
  if (!scene || !image || look.wallpaper?.color !== undefined) return false
  // A compose files the scene's own render under its hash name in state.uploads too.
  if (image === specFile(scene) || image === legacySpecFile(scene)) return true
  if (hasOwn(state.uploads, image)) return false
  const p = presetByName(basePreset)
  const own = p?.look.lab?.["wallpaper-scene"]
  return !!p && !!own && p.look.wallpaper?.image === image && !!p.assets && hasOwn(p.assets, image) && specHash(own) === specHash(scene)
}

/** Repaint a slot from seeds, keeping fonts, shape, effects and wallpaper. */
export function seedLook(seeds: unknown, slot: Slot = "a") {
  const bad = checkSeeds(seeds)
  if (bad) return fail(bad)
  const t = target(slot)
  if (!t) return fail("no look B: turn compare on first")
  const look = seededLook(seeds as { base: string; accent: string; contrast?: number }, t.look)
  if (slot === "a") state.look = look
  else state.compare!.look = look
  return { ok: true as const, palette: look.palette, errors: validateLook(look) }
}

/**
 * The scene without its pinned roles, so every color follows the palette it
 * is drawn with (a look's scene pins some roles to that look's hexes:
 * afterglow's sky and glow). Pure.
 */
export function unpin(spec: SceneSpec): SceneSpec {
  return Object.keys(spec.pin ?? {}).length ? { ...spec, pin: {} } : spec
}

/**
 * Repaint a slot from seeds, and its wallpaper with them: the scene the
 * slot shows (showsScene) is drawn again in the new palette (its pinned roles dropped, as they were the old
 * look's hexes) and composed as the slot's wallpaper, so the page and every
 * export show the new picture, never the base look's baked file. The redraw
 * goes through composeWallpaper: refused (the raster budget, the 2 s
 * ceiling, no WebGL2), the slot keeps its old picture and `wallpaperNote`
 * says why. An image the slot shows instead (a photo, even on a look that
 * has a scene) is kept, and so is a solid color (in the new background);
 * `wallpaperNote` says which: only a scene can be redrawn.
 */
export async function reseedLook(seeds: unknown, slot: Slot = "a") {
  const before = target(slot)
  // Asked before the repaint: whether the slot shows its scene does not depend on the colors.
  const shows = before ? showsScene(before.look, before.basePreset) : false
  const r = seedLook(seeds, slot)
  if (!r.ok) return r
  const t = target(slot)!
  const scene = t.look.lab?.["wallpaper-scene"]
  if (!shows || !scene) {
    const wp = t.look.wallpaper
    const note = wp?.color !== undefined
      ? `the wallpaper is a solid color, so it stays one, in the new background (${wp.color})`
      : wp?.image
        ? `the wallpaper ${wp.image} is an image, not a scene, so it is kept as it is: only a scene can be redrawn in the new colors`
        : undefined
    return { ...r, wallpaper: null, ...(note ? { wallpaperNote: note } : {}) }
  }
  const c = await composeWallpaper(unpin(scene), slot)
  if (!c.ok) return { ...r, wallpaper: null, wallpaperNote: `the wallpaper keeps its old picture: ${c.error}${c.errors?.length ? `: ${c.errors.join("; ")}` : ""}` }
  return { ...r, wallpaper: c }
}

/** Build a whole look in slot A: a base look (or a clean start), seeded colors, a name and a wallpaper. */
export function generateLook(opts: unknown) {
  if (!opts || typeof opts !== "object" || Array.isArray(opts)) return fail("options must be { seeds, name, title?, description?, wallpaperSpec?, from? }")
  const o = opts as GenerateOptions
  const bad = checkSeeds(o.seeds)
  if (bad) return fail(bad)
  if (!isName(o.name)) return fail("name must match [a-z0-9-]{1,32}")
  if (presetByName(o.name)) return fail(`name ${o.name} is taken by a preset; pick another`)
  for (const k of ["title", "description"] as const)
    if (o[k] !== undefined && (typeof o[k] !== "string" || o[k]!.length > 120)) return fail(`${k} must be text up to 120 characters`)
  if (o.from !== undefined && o.base !== undefined && o.from !== o.base) return fail("from and base are the same option: give one")
  const dark = resolveDark(o.seeds.base)
  const fallback = dark ? "afterglow" : "linen"
  const pick = o.from !== undefined ? o.from : o.base
  const clean = pick === null
  const from = clean ? fallback : (pick ?? fallback)
  const base = typeof from === "string" ? presetByName(from) : undefined
  if (!base) return fail(`from must name a preset (${PRESETS.map((p) => p.name).join(", ")}) or be null for a clean start`)
  // Check the spec before changing anything.
  // The base's own scene is drawn in the seeded palette alone: its pins were the base's hexes.
  const baseScene = clean ? undefined : base.look.lab?.["wallpaper-scene"]
  const specIn = o.wallpaperSpec ?? (baseScene ? unpin(baseScene) : undefined)
  const v = specIn === undefined ? null : validateSpec(specIn)
  if (v && !v.spec) return fail("the wallpaper spec was refused", v.errors)
  if (v?.spec && usesGl(v.spec) && glSupport() === false) return fail(NO_WEBGL)
  const known = v?.spec ? refusedMs(v.spec) : undefined
  if (known !== undefined) return fail(tooSlow(known, v!.raster))
  return atomically(() => {
    applyPreset(from, "a", { fresh: true })
    if (clean) {
      const fresh = seedTemplate()
      fresh.name = o.name
      state.look = fresh
      state.desktop = defaultDesktop()
    }
    const seeded = seedLook(o.seeds, "a")
    if (!seeded.ok) return seeded
    const look = state.look
    look.name = o.name
    look.title = o.title ?? o.name
    look.description = o.description ?? `Seeded from ${o.seeds.base} and ${o.seeds.accent}.`
    look.polarity = dark ? "dark" : "light"
    if (look.wallpaper) look.wallpaper.fill = look.palette.background
    if (!v?.spec && look.wallpaper?.image) {
      // The base's wallpaper file is the base's; a clean start has none.
      // The solid color replaces the picture, so its credits and license go.
      setToken("wallpaper.color", look.palette.background, "a")
      dropPictureCredits(state.look)
    }
    const composed = v?.spec ? composeInto(v.spec, "a") : null
    if (composed && !composed.ok) return composed
    const inherited: Inherited = {
      from: clean ? null : from,
      fonts: { ...look.fonts },
      shape: { ...look.shape },
      effects: { ...look.effects },
      apps: Object.keys(look.apps),
      lab: Object.keys(look.lab ?? {}).filter((k) => k !== "wallpaper-scene" && k !== "surface-2" && k !== "surface-3"),
      desktop: clean ? "scoot's defaults" : `${from}'s desktop config`,
      wallpaper: o.wallpaperSpec !== undefined ? "spec" : v?.spec ? "base scene" : "none",
    }
    const note = clean
      ? "clean start: scoot's default fonts and shape, no gap effects, the default desktop"
      : `kept from ${from}: fonts, shape, effects, ${inherited.lab.length} gap-effect token(s) (aspirational mode only), ${inherited.apps.length ? `apps.${inherited.apps.join(", apps.")} and ` : ""}its desktop config; pass from: null for a clean start`
    return { ok: true as const, name: look.name, from: clean ? null : from, inherited, note, palette: look.palette, validation: validateLook(look), wallpaper: composed }
  })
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

/** The window rects of the active workspace that reach the output, as the Strip lays them out (the floating layer included). */
export function windowRects(t: Theme): Rect[] {
  if (!state.surfaces.windows) return []
  const out = OUTPUTS[state.output]
  const gap = t.desktop.layout.gap
  const bar = state.surfaces.bar ? { edge: t.bar.edge, exclusive: t.bar.height + (t.bar.edge === "top" ? t.bar.margin[0] : t.bar.margin[2]) } : null
  const area = usableArea(out, gap, bar)
  const ws = state.workspaces[state.activeWorkspace]!
  const props = t.desktop.layout.columnWidths
  const widths = ws.columns.map((c) => columnWidth(area.w, gap, props[c.width % props.length] ?? 0.5))
  return placeWindows(ws, area, widths, gap, subjectSide(t))
    .map((p) => p.rect)
    .filter((r) => r.x + r.w > 0 && r.x < out.w)
}

export interface Critique {
  ok: true
  look: string
  /** The fidelity mode the costs and `contrast.drawn` describe. */
  mode: FidelityMode
  validation: { path: string; message: string }[]
  contrast: {
    /** Palette pairs (scoot-look's report plus the lab's), WCAG. */
    failures: { pair: string; ratio: number; needs: number; refuses: boolean }[]
    /** Palette pairs, APCA Lc. */
    apca: { pair: string; lc: number; needs: number }[]
    /** Pairs as the scene draws them (per-app colors, opacity over what is under, washes, islands), per mode. */
    drawn: Record<FidelityMode, { pair: string; fg: string; bg: string; ratio: number; needs: number; lc: number; lcNeeds: number; where: string; passWcag: boolean; passApca: boolean }[]>
  }
  gaps: {
    drawn: { id: string; cost: CpuCost }[]
    set: { id: string; cost: CpuCost }[]
    /** CPU cost of what is drawn in `mode` (native: nothing). */
    costs: Record<CpuCost, number>
    /** CPU cost of every gap effect the look sets, whatever the mode. */
    setCosts: Record<CpuCost, number>
  }
  wallpaper: {
    scene: boolean
    elements: number | null
    /** Estimated raster cost in full-canvas filter passes (the budget is LIMITS.raster). */
    raster: number | null
    bar: { band: number; stdev: number | null; calm: boolean | null; mean?: string; note?: string }
    /**
     * Each focal subject on the workspace as it stands: visible from half its
     * body up (`shown` is the share of its body nothing covers), what covers
     * it, and the default layouts (`layouts`) that hide it.
     */
    subjects: { type: string; x: number; y: number; visible: boolean; shown: number; covered_by: string | null; hidden_in: LayoutName[] }[]
    /**
     * The layouts scoot's default config gives a workspace (gap 12, new
     * columns at 1/2 from the left edge) under this bar: empty, one window,
     * two columns. `coversAll` when the columns fill the usable width (only
     * the gaps show wallpaper), so hiding a subject there is not an issue.
     */
    layouts: { name: LayoutName; label: string; windows: number; visibleShare: number; coversAll: boolean; subjects: { layer: number; type: string; shown: number; visible: boolean; covered_by: string | null }[] }[]
    /**
     * Per shape the scene bakes at (its outputs.aspects, else 16:9 alone),
     * at the check size (1920 wide) under the default bar: where each
     * subject lands and the default layouts that hide it. Empty without a
     * scene. A shape that hides a subject 16:9 shows is an issue.
     */
    aspects: { aspect: string; size: [number, number]; layouts: { name: LayoutName; label: string; coversAll: boolean }[]; subjects: { layer: number; type: string; x: number; y: number; hidden_in: LayoutName[] }[] }[]
    /** Share of the output the wallpaper shows through, on the workspace as it stands. */
    visibleShare: number
    /**
     * Image metrics on the wallpaper at the critique's size (480 px wide),
     * before grain: busyness under the default layouts' windows, the
     * salience in the composition's third, each subject at thumbnail size,
     * banding, and drift from the palette. Advisory. Null without a picture
     * or a browser canvas.
     */
    image: ImageMetrics | null
  }
  issues: string[]
}

const r2 = (n: number) => Number(n.toFixed(2))
const r1 = (n: number) => Number(n.toFixed(1))

/** Machine-readable checks on a slot's look, in the scene as it stands. */
export async function critique(slot: unknown = "a"): Promise<Critique | Fail> {
  const s = slotOf(slot)
  if (!s) return fail('slot must be "a" or "b"')
  const tgt = target(s)
  if (!tgt) return fail("no look B: turn compare on first")
  const mode = state.fidelity
  const t = buildTheme(tgt.look, tgt.desktop, tgt.basePreset, mode)
  const look = tgt.look
  const r = resolveLook(look)
  const pairs = allPairs(r, look)
  const issues: string[] = []
  const validation = validateLook(look)
  for (const e of validation) issues.push(`invalid: ${e.path}: ${e.message}`)
  const failures = pairs.filter((p) => !p.passWcag).map((p) => ({ pair: p.name, ratio: r2(p.ratio), needs: p.threshold, refuses: p.refuses }))
  const apca = pairs.filter((p) => !p.passApca).map((p) => ({ pair: p.name, lc: r1(p.lc), needs: p.lcTarget }))
  for (const f of failures) issues.push(`contrast: ${f.pair} is ${f.ratio}:1, needs ${f.needs}:1${f.refuses ? " (scoot refuses the look)" : ""}`)
  for (const a of apca) issues.push(`apca: ${a.pair} is Lc ${a.lc}, needs Lc ${a.needs}`)
  const costOf = (id: string) => GAP_BY_ID.get(id)?.cost ?? "free"
  const drawn = drawnGaps(look, mode).map((id) => ({ id, cost: costOf(id) }))
  const set = activeGaps(look.lab).map((id) => ({ id, cost: costOf(id) }))
  const tally = (gs: { cost: CpuCost }[]) => {
    const c: Record<CpuCost, number> = { free: 0, cheap: 0, moderate: 0, expensive: 0 }
    for (const g of gs) c[g.cost]++
    return c
  }
  const costs = tally(drawn)
  const setCosts = tally(set)
  if (costs.expensive) issues.push(`cpu: ${costs.expensive} expensive gap effect(s) drawn: ${drawn.filter((g) => g.cost === "expensive").map((g) => g.id).join(", ")}`)

  // Wallpaper: where the subjects land against what the desktop leaves visible.
  const out = OUTPUTS[state.output]
  const spec = (look.lab as LabExt | undefined)?.["wallpaper-scene"]
  // With its GL layers drawn, so the bar band is judged on the whole picture.
  const complete = spec ? await renderComplete(t, spec) : null
  const rendered = complete?.r ?? null
  if (complete?.error) issues.push(`wallpaper: ${complete.error}`)
  if (rendered?.errors.length) for (const e of rendered.errors) issues.push(`wallpaper: ${e}`)
  const k = rendered ? out.w / rendered.comp.W : 1
  const rects = windowRects(t)
  const geo = geometryOf(t)
  const notifyRect: Rect | null = state.surfaces.notifications
    ? { x: out.w - t.desktop.notify.marginPx - 400, y: geo.barBottom + t.desktop.notify.marginPx, w: 400, h: 110 * Math.max(1, Math.min(4, state.notifyCount)) + 40 }
    : null
  const coveredBy = coverOf(out, geo.barBottom, rects, notifyRect ? [{ name: "notifications", rect: notifyRect }] : [])
  // Each subject in output px, its body's half-width included.
  const placed = (rendered?.subjects ?? []).map((sub) => ({ layer: sub.layer, type: sub.type, x: Math.round(sub.x * k), y: Math.round(sub.y * k), half: sub.half * k }))
  // The layouts scoot's default config gives a workspace, under this bar.
  const bandBar = state.surfaces.bar ? { edge: t.bar.edge, exclusive: t.bar.height + (t.bar.edge === "top" ? t.bar.margin[0] : t.bar.margin[2]) } : null
  const defaults = defaultLayouts(out, bandBar, defaultDesktop().layout)
  const layouts = defaults.map((l) => {
    const cover = coverOf(out, geo.barBottom, l.windows)
    const share = openShare(out, cover)
    return {
      name: l.name,
      label: l.label,
      windows: l.windows.length,
      visibleShare: share,
      // Nothing to compose around: the columns fill the usable width.
      coversAll: l.fills,
      subjects: placed.map((p) => ({ layer: p.layer, type: p.type, ...subjectShown(p, cover) })),
    }
  })
  const subjects = placed.map((p, i) => {
    const s = subjectShown(p, coveredBy)
    return { type: p.type, x: p.x, y: p.y, visible: s.visible, shown: s.shown, covered_by: s.covered_by, hidden_in: layouts.filter((l) => !l.subjects[i]!.visible).map((l) => l.name) }
  })
  if (spec && !subjects.length) issues.push(`wallpaper: the scene has no focal subject (${SUBJECT_TYPES}, or a shader with program grooves: the record sun)`)
  const checked = spec ? validateSpec(spec) : null
  const side = checked?.spec?.composition ?? "right"
  for (const sub of subjects)
    if (!sub.visible) issues.push(`wallpaper: the ${sub.type} at (${sub.x}, ${sub.y}) is ${sub.covered_by === "off-screen" ? "off-screen" : `covered by the ${sub.covered_by}`}; put it at x: "focus" in a third the windows leave open, or choose another "composition"`)
  if (subjects.length && !subjects.some((x) => x.visible)) issues.push("wallpaper: no subject is visible on this workspace")
  // Default layouts that leave wallpaper showing but hide a subject: one
  // sentence per set of layouts, naming every subject they hide.
  const bySet = new Map<string, string[]>()
  for (const sub of subjects) {
    const key = layouts.filter((l) => !l.coversAll && sub.hidden_in.includes(l.name)).map((l) => l.name).join(",")
    const have = bySet.get(key) ?? []
    if (key && !have.includes(sub.type)) bySet.set(key, [...have, sub.type])
  }
  for (const [key, types] of bySet) {
    const names = key.split(",")
    const hiding = layouts.filter((l) => names.includes(l.name))
    const shows = layouts.filter((l) => !l.coversAll && !names.includes(l.name))
    const what = types.length === 1 ? `the ${types[0]} is` : `the ${types.slice(0, -1).join(", ")} and ${types[types.length - 1]} are`
    issues.push(`wallpaper: ${what} hidden on ${hiding.map((l) => l.label).join(" and ")} under scoot's default layout (composition "${side}")${shows.length ? `; visible on ${shows.map((l) => l.label).join(" and ")}` : ""}`)
  }
  // Each shape the scene bakes at: a layout that hides a subject there but
  // not at 16:9 is named once, for that shape.
  const aspects = checked?.spec ? aspectVisibility(checked.spec) : []
  const base = aspects[0]
  for (const a of aspects.slice(1))
    for (const sub of a.subjects) {
      const before = base?.subjects.find((b) => b.layer === sub.layer)?.hidden_in ?? []
      const newly = a.layouts.filter((l) => !l.coversAll && sub.hidden_in.includes(l.name) && !before.includes(l.name))
      if (newly.length) issues.push(`wallpaper: at ${a.aspect}: the ${sub.type} is hidden on ${newly.map((l) => l.label).join(" and ")} under scoot's default layout, though ${base!.aspect} shows it`)
    }
  const open = openShare(out, coveredBy)
  const sampled = await sampleWallpaper(rendered ? svgDataUrl(rendered.svg) : t.wallpaperUrl, geo.barBottom)
  const bar = sampled.bar
  if (bar.calm === false) issues.push(`wallpaper: busy under the bar (luminance stdev ${bar.stdev}); keep the top ${geo.barBottom}px plain (sky, no stars or detail)`)
  const frame = frameOf(t, rendered, checked?.spec ?? null, stageOf(t), defaults)
  const image = sampled.pixels ? measure(sampled.pixels, frame) : null
  if (image) issues.push(...metricIssues(image, frame))

  // Contrast as drawn, in both modes: the bar over the sampled wallpaper,
  // floating surfaces over the windows.
  const drawnBy = {} as Critique["contrast"]["drawn"]
  for (const m of ["native", "aspirational"] as const) {
    const tm = m === mode ? t : buildTheme(tgt.look, tgt.desktop, tgt.basePreset, m)
    drawnBy[m] = drawnPairs(tm, { bar: bar.mean ?? null }).map((p) => ({
      pair: p.name,
      fg: p.fg,
      bg: p.bg,
      ratio: r2(p.ratio),
      needs: p.threshold,
      lc: r1(p.lc),
      lcNeeds: p.lcTarget,
      where: p.where,
      passWcag: p.passWcag,
      passApca: p.passApca,
    }))
  }
  // Report each drawn failure once: unlabelled when both modes draw it, else with its mode.
  const key = (p: { pair: string; fg: string; bg: string }) => `${p.pair}|${p.fg}|${p.bg}`
  const failing = (m: FidelityMode) => drawnBy[m].filter((p) => !p.passWcag || !p.passApca)
  const nativeFails = new Set(failing("native").map(key))
  const aspFails = new Set(failing("aspirational").map(key))
  for (const m of ["native", "aspirational"] as const)
    for (const p of failing(m)) {
      const both = nativeFails.has(key(p)) && aspFails.has(key(p))
      if (both && m === "aspirational") continue
      const l = both ? "" : ` in ${m} mode`
      if (!p.passWcag) issues.push(`contrast: ${p.pair} draws ${p.fg} on ${p.bg} at ${p.ratio}:1, needs ${p.needs}:1${l} (${p.where})`)
      else issues.push(`apca: ${p.pair} draws ${p.fg} on ${p.bg} at Lc ${p.lc}, needs Lc ${p.lcNeeds}${l} (${p.where})`)
    }
  return {
    ok: true,
    look: look.name,
    mode,
    validation,
    contrast: { failures, apca, drawn: drawnBy },
    gaps: { drawn, set, costs, setCosts },
    wallpaper: { scene: !!spec, elements: checked ? checked.elements : null, raster: checked ? checked.raster : null, bar, subjects, layouts, aspects, visibleShare: open, image },
    issues,
  }
}

/**
 * The wallpaper drawn at the critique's size (cover, as scootbg's fill
 * mode), read back once: the bar band's luminance spread and mean color,
 * and the pixels the image metrics measure. Needs a browser canvas.
 */
async function sampleWallpaper(src: string | null, band: number): Promise<{ bar: Critique["wallpaper"]["bar"]; pixels: { data: Uint8ClampedArray; w: number; h: number } | null }> {
  const none = (note: string) => ({ bar: { band, stdev: null, calm: null, note }, pixels: null })
  if (!src) return none("no wallpaper image")
  if (typeof document === "undefined" || typeof document.createElement !== "function" || typeof Image === "undefined") return none("needs a browser canvas")
  try {
    const out = OUTPUTS[state.output]
    const w = CRITIQUE_W
    const h = Math.round((w * out.h) / out.w)
    const img = await loadImage(src)
    const c = document.createElement("canvas")
    c.width = w
    c.height = h
    const ctx = c.getContext("2d", { willReadFrequently: true })
    if (!ctx) return none("no 2d context")
    // cover, as scootbg's fill mode
    const s = Math.max(w / img.width, h / img.height)
    ctx.drawImage(img, (w - img.width * s) / 2, (h - img.height * s) / 2, img.width * s, img.height * s)
    const pixels = { data: ctx.getImageData(0, 0, w, h).data, w, h }
    const rows = Math.max(1, Math.round((band * h) / out.h))
    const b = barBand(pixels, rows)
    if (!b) return none("could not sample: empty picture")
    return { bar: { band, ...b }, pixels }
  } catch (e) {
    return none(`could not sample: ${(e as Error).message}`)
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
  /** The wallpaper file the look names. */
  wallpaper: string | null
  /** How to produce that file's bytes (null for an image the look already has, or none). */
  wallpaperFile: WallpaperRecipe | null
}

/** A scene for wallpaper.scene.json: `composition` right after `horizon`, before `pin` and `layers`, as the shipped files have it. */
function exportOrder(spec: SceneSpec): SceneSpec {
  if (spec.composition === undefined) return spec
  const out: Record<string, unknown> = {}
  for (const [k, v] of Object.entries(spec)) {
    if (k === "composition") continue
    out[k] = v
    if (k === "horizon") out.composition = spec.composition
  }
  return out as unknown as SceneSpec
}

/** The width of the WebP an export bundles; its height follows the output's aspect. */
export const EXPORT_WALLPAPER_WIDTH = 1920

/**
 * look.toml + scene JSON + look.nix for a look and its desktop config (pure).
 * `output` is the lab's output size: the exported WebP is
 * EXPORT_WALLPAPER_WIDTH wide at its aspect (1920x1200 at 1280x800).
 */
export function bundleOf(look: Look, desktop: DesktopConfig, output: { w: number; h: number } = OUTPUTS["1920x1080"], basePreset: string = look.name): LookBundle {
  const fileW = EXPORT_WALLPAPER_WIDTH
  const fileH = Math.round((fileW * output.h) / output.w)
  // Decided on the look as the slot has it: an uploaded photo under a scene look is the photo.
  const rendered = showsScene(look, basePreset)
  look = withSceneNamed(look)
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
    // A bloom or grow opens from the scene's subject (`position`), which
    // scootbg cannot see in the pixels.
    // The bundle bakes one file, at the output's shape, and no aspect
    // files beside it: a rendered scene's look drops `aspects`.
    toml: exportLook(withSubjectPosition(rendered ? withoutAspects(look) : look)),
    scene: spec ? JSON.stringify(exportOrder(spec), null, 2) + "\n" : null,
    nix: lookNix(look, desktop, { dir, labLines }),
    wallpaper: look.wallpaper?.image ?? null,
    wallpaperFile:
      rendered && look.wallpaper?.image
        ? {
            name: look.wallpaper.image,
            options: { type: "webp", width: fileW },
            width: fileW,
            height: fileH,
            how: `In the page: await lab.wallpaperFile({ type: "webp", width: ${fileW} }) at the ${output.w}x${output.h} output gives ${fileW}x${fileH} (dataUrl). Over WebMCP: lab_wallpaper_file { type: "webp", width: ${fileW}, offset: 0 }, then again with offset = next until next is null; concatenate data and base64-decode. width 2560 or 3840 renders the same scene sharper for larger outputs, unless its raster cost scaled by its pixels passes the budget.`,
          }
        : null,
  }
}

/** The look without `[wallpaper] aspects` (pure). */
function withoutAspects(look: Look): Look {
  if (look.wallpaper?.aspects === undefined) return look
  const { aspects: _aspects, ...wallpaper } = look.wallpaper
  return { ...look, wallpaper }
}

/**
 * The look as it exports, its scene named for it: a scene's name and
 * description were written for the look it came from ("Afterglow: a poster
 * sun ..."), and a seeded, restyled or renamed look's scene is not that
 * picture any more. So the scene is named after the look (its title, else
 * its name) and its description dropped. (No shipped look wears a scene, so
 * none exports one under its own name.) The name is part of the scene's hash, so an
 * image that was the scene's own file (wallpaper-<hash>.webp) is renamed to
 * match, and the export stays the scene's own file. Pure.
 */
export function withSceneNamed(look: Look): Look {
  const spec = look.lab?.["wallpaper-scene"] as SceneSpec | undefined
  if (!spec) return look
  const { description: _d, ...rest } = spec
  const named: SceneSpec = { ...rest, name: (look.title || look.name).slice(0, 200) }
  if (specHash(named) === specHash(spec)) return look
  const image = look.wallpaper?.image
  const ownFile = !!image && (image === specFile(spec) || image === legacySpecFile(spec))
  return {
    ...look,
    lab: { ...look.lab, "wallpaper-scene": named },
    ...(ownFile ? { wallpaper: { ...look.wallpaper, image: specFile(named) } } : {}),
  }
}

/** look.toml + scene JSON + look.nix for a slot. */
export function exportBundle(slot: unknown = "a"): LookBundle | Fail {
  const s = slotOf(slot)
  if (!s) return fail('slot must be "a" or "b"')
  const t = target(s)
  if (!t) return fail("no look B: turn compare on first")
  return bundleOf(t.look, t.desktop, OUTPUTS[state.output], t.basePreset)
}

/**
 * The files of an export bundle, in the folder look.nix expects
 * (`scoot-looks/<name>/`): look.toml, look.nix, the scene JSON when there is
 * one, and the wallpaper's bytes when given. Pure, so a test can check the
 * zip holds the image itself, not only its name.
 */
export function bundleEntries(b: LookBundle, wallpaper: Uint8Array | null): { name: string; data: Uint8Array }[] {
  const enc = new TextEncoder()
  const dir = `scoot-looks/${b.name}`
  const files: { name: string; data: Uint8Array }[] = [
    { name: `${dir}/look.toml`, data: enc.encode(b.toml) },
    { name: `${dir}/look.nix`, data: enc.encode(b.nix) },
  ]
  if (b.scene) files.push({ name: `${dir}/wallpaper.scene.json`, data: enc.encode(b.scene) })
  if (b.wallpaper && wallpaper) files.push({ name: `${dir}/${b.wallpaper}`, data: wallpaper })
  return files
}

/** The bytes behind a URL the page holds (an upload's object or data: URL, a preset's asset), as they are. */
export async function urlBytes(url: string): Promise<Uint8Array> {
  const r = await fetch(url)
  if (!r.ok) throw new Error(`cannot read ${url.slice(0, 40)}: ${r.status}`)
  return new Uint8Array(await r.arrayBuffer())
}

/**
 * The wallpaper bytes an export bundles: a scene's WebP, rendered; an image
 * (an upload, a preset's file) read back byte for byte, never re-encoded,
 * so a JPEG stays the JPEG its name says, at its full size.
 */
export async function wallpaperBytes(slot: unknown = "a", file: typeof wallpaperFile = wallpaperFile): Promise<{ ok: true; name: string; data: Uint8Array } | Fail> {
  const b = exportBundle(slot)
  if (!b.ok) return b
  if (!b.wallpaper) return fail("the look names no wallpaper image")
  if (b.wallpaperFile) {
    // The slot's own scene: the recipe's options name no slot, and slot a is wallpaperFile's default.
    const w = await file({ ...b.wallpaperFile.options, slot: slotOf(slot) ?? "a" })
    if (!w.ok) return w
    if (!("dataUrl" in w)) return fail("no image")
    return { ok: true, name: b.wallpaper, data: Uint8Array.from(atob(w.dataUrl.split(",")[1] ?? ""), (c) => c.charCodeAt(0)) }
  }
  const url = themeOf(slotOf(slot) ?? "a")?.wallpaperUrl
  if (!url) return fail(`no bytes for ${b.wallpaper}: upload the image again (uploads last one page session)`)
  try {
    return { ok: true, name: b.wallpaper, data: await urlBytes(url) }
  } catch (e) {
    return fail((e as Error)?.message ?? String(e))
  }
}

/** The wallpaper file a look names, and exactly how to produce its bytes. */
export interface WallpaperRecipe {
  name: string | null
  /** lab.wallpaperFile options that write this file (WebP, quality 0.9, the spec's grain). */
  options: { type: "webp"; width: number }
  width: number
  height: number
  /** In WebMCP, fetch it in chunks: lab_wallpaper_file with offset/length until next is null. */
  how: string
}

export interface WallpaperOptions {
  slot?: unknown
  type?: "webp" | "png"
  width?: number
  /** Chunked retrieval: a slice of the base64 payload (characters). */
  offset?: number
  length?: number
}

/** The largest chunk of base64 one call returns. */
export const CHUNK_MAX = 1_000_000

let fileCache: { key: string; mime: string; base64: string; width: number; height: number } | null = null

/**
 * The wallpaper as an image, rendered from the scene (with its grain, as
 * scootbg gets it) or read from the look's image. Browser only.
 *
 * Without `offset`/`length` it returns the whole file as `dataUrl`. With
 * either, it returns `data`, a slice of the base64 payload starting at
 * `offset` (default 0) of at most `length` characters (default and cap
 * CHUNK_MAX), plus `total` and `next` (the next offset, or null at the end),
 * for transports that cut long results. The file a look names is
 * `{ type: "webp", width: 1920 }` at the 1920x1080 output.
 */
export interface WallpaperWhole {
  ok: true
  name: string | null
  type: "webp" | "png"
  dataUrl: string
  width: number
  height: number
}
export interface WallpaperChunk {
  ok: true
  name: string | null
  type: "webp" | "png"
  mime: string
  encoding: "base64"
  width: number
  height: number
  /** Decoded file size. */
  bytes: number
  /** Length of the whole base64 payload. */
  total: number
  offset: number
  length: number
  /** The offset to ask for next, or null when this chunk ends the file. */
  next: number | null
  data: string
}

export async function wallpaperFile(opts: WallpaperOptions = {}): Promise<WallpaperWhole | WallpaperChunk | Fail> {
  const s = slotOf(opts.slot)
  if (!s) return fail('slot must be "a" or "b"')
  const t = themeOf(s)
  if (!t) return fail("no look B: turn compare on first")
  const whole = (n: unknown, min: number, max: number) => typeof n === "number" && Number.isInteger(n) && n >= min && n <= max
  if (opts.width !== undefined && !whole(opts.width, 64, 3840)) return fail("width must be a whole number 64 to 3840")
  if (opts.type !== undefined && opts.type !== "webp" && opts.type !== "png") return fail('type must be "webp" or "png"')
  if (opts.offset !== undefined && !whole(opts.offset, 0, Number.MAX_SAFE_INTEGER)) return fail("offset must be a whole number from 0")
  if (opts.length !== undefined && !whole(opts.length, 1, CHUNK_MAX)) return fail(`length must be a whole number 1 to ${CHUNK_MAX}`)
  if (typeof document === "undefined" || typeof Image === "undefined") return fail("needs a browser")
  const out = OUTPUTS[state.output]
  const w = opts.width ?? out.w
  const h = Math.round((w * out.h) / out.w)
  const type = opts.type ?? "webp"
  // The scene only when the slot shows it: an uploaded photo or a solid color under a scene look is the picture.
  const spec = showsScene(t.look, target(s)!.basePreset) ? t.look.lab?.["wallpaper-scene"] : undefined
  // The name the export gives it (withSceneNamed), so a download and the bundle agree.
  const name = withSceneNamed(t.look).wallpaper?.image ?? null
  const key = sceneHash({ spec: spec ? specHash(spec) : null, palette: t.r.palette, src: spec ? null : t.wallpaperUrl, w, h, type, output: state.output, bar: geometryOf(t).barBottom, renderer: __RENDERER__ })
  if (fileCache?.key !== key) {
    const made = await makeFile(t, spec, w, h, type)
    if (!made.ok) return made
    fileCache = { key, mime: made.mime, base64: made.base64, width: w, height: h }
  }
  const f = fileCache
  if (opts.offset === undefined && opts.length === undefined) return { ok: true as const, name, type, dataUrl: `data:${f.mime};base64,${f.base64}`, width: w, height: h }
  const offset = Math.min(opts.offset ?? 0, f.base64.length)
  const length = opts.length ?? CHUNK_MAX
  const data = f.base64.slice(offset, offset + length)
  const next = offset + data.length < f.base64.length ? offset + data.length : null
  return { ok: true as const, name, type, mime: f.mime, encoding: "base64" as const, width: w, height: h, bytes: Math.floor((f.base64.length * 3) / 4) - (f.base64.endsWith("==") ? 2 : f.base64.endsWith("=") ? 1 : 0), total: f.base64.length, offset, length: data.length, next, data }
}

// --- the ID map ----------------------------------------------------------------------

export interface IdMapOptions {
  /** A scene spec to map; default: the slot's own scene. */
  spec?: unknown
  slot?: unknown
  /** Pixels; height follows the output's aspect. Default 960, at most 1920. */
  width?: unknown
  /** color: the false-color view (a hue per layer, lighter nearer, edges dark); raw: the G-buffer's own bytes (R ID, G depth, B sub-index, A coverage). */
  view?: unknown
}

/**
 * The scene's G-buffer, the structure map a style chain reads
 * (chain/gbuffer.ts), as a PNG, and every ID in it with the share of the
 * canvas it covers: for designing a styled scene (which layers a `layers`
 * scope can name, where edges fall). Works for any scene, styled or not;
 * drawing it changes nothing.
 */
export async function wallpaperIdMap(opts: IdMapOptions = {}) {
  const s = slotOf(opts.slot)
  if (!s) return fail('slot must be "a" or "b"')
  const t = themeOf(s)
  if (!t) return fail("no look B: turn compare on first")
  if (opts.width !== undefined && !(typeof opts.width === "number" && Number.isInteger(opts.width) && opts.width >= 64 && opts.width <= 1920)) return fail("width must be a whole number 64 to 1920")
  if (opts.view !== undefined && opts.view !== "color" && opts.view !== "raw") return fail('view must be "color" or "raw"')
  const spec = opts.spec ?? t.look.lab?.["wallpaper-scene"]
  if (spec === undefined) return fail("the look has no wallpaper scene: pass a spec")
  const v = validateSpec(spec)
  if (!v.spec) return fail("the scene spec was refused", v.errors)
  if (typeof document === "undefined" || typeof Image === "undefined") return fail("needs a browser")
  if (usesGl(v.spec) && glSupport() === false) return fail(NO_WEBGL)
  const out = OUTPUTS[state.output]
  const w = (opts.width as number | undefined) ?? 960
  const h = Math.max(1, Math.round((w * out.h) / out.w))
  const { r, error } = await renderComplete(t, v.spec, { w, h }, undefined, { idMap: true })
  if (error) return fail(error)
  if (!r?.ids) return fail("render failed")
  if (r.errors.length) return fail("the scene failed to render", r.errors)
  if (r.gl.pending.length) return fail("needs a browser")
  const ids = r.ids
  const run = await import("./wallpaper/chain/run.ts")
  const job = { w, h, W: r.comp.W, H: r.comp.H, bar: r.comp.barBottom, stages: [], gbuffer: ids }
  let px: Uint8Array
  try {
    px = run.idPixels(await loadImage(svgDataUrl(ids.svg)), w, h, job)
  } catch (e) {
    return fail(`the ID map could not be drawn: ${clip(String((e as Error)?.message ?? e), 160)}`)
  }
  const counts = new Map<number, number>()
  for (let i = 0; i < px.length; i += 4) if (px[i + 3]) counts.set(px[i]!, (counts.get(px[i]!) ?? 0) + 1)
  const c = document.createElement("canvas")
  c.width = w
  c.height = h
  const ctx = c.getContext("2d")
  if (!ctx) return fail("no 2d context")
  const view = opts.view === "raw" ? new Uint8ClampedArray(px.buffer, px.byteOffset, px.byteLength) : idView(px, w, h)
  ctx.putImageData(new ImageData(new Uint8ClampedArray(view), w, h), 0, 0)
  const dataUrl = c.toDataURL("image/png")
  c.width = c.height = 0
  const share = (n: number) => Math.round((n / (w * h)) * 1000) / 1000
  const covered = [...counts.values()].reduce((a, b) => a + b, 0)
  return {
    ok: true as const,
    width: w,
    height: h,
    view: (opts.view as string | undefined) ?? "color",
    dataUrl,
    ids: ids.ids.map((e) => ({ ...e, share: share(counts.get(e.r) ?? 0) })),
    uncovered: share(w * h - covered),
    channels: "R = layer index + 1 (0 none), G = depth 0 far .. 255 near, B = sub-index in the layer, A = coverage",
  }
}

/**
 * Make the wallpaper file without blocking the page for long. The scene's
 * WebP at the output size is the bitmap the page already baked (or cached):
 * no raster. Any other size or type rasterizes once, and is refused when the
 * scene's cost scaled by its pixels passes the raster budget (a 3840-wide
 * export costs 4x the 1080p estimate, and its style chain's taps grow with
 * the width too); the grain runs in strips between
 * frames, and the encode (toBlob) runs off the main thread.
 */
async function makeFile(t: Theme, spec: SceneSpec | undefined, w: number, h: number, type: "webp" | "png"): Promise<{ ok: true; mime: string; base64: string } | Fail> {
  const out = OUTPUTS[state.output]
  let blob: Blob | null = null
  if (spec) {
    const v = validateSpec(spec)
    if (!v.spec) return fail("the scene spec was refused", v.errors)
    if (w === out.w && h === out.h && type === "webp") blob = await bakedWebp(t, v.spec)
    if (!blob) {
      // A style chain's kernels are in design px: at a wider output each pixel takes more taps.
      const style = v.spec.style ?? []
      const cost = ((v.raster - styleRaster(style, 1) + styleRaster(style, w / 1920)) * (w * h)) / (1920 * 1080)
      if (cost > LIMITS.raster)
        return fail(
          `too slow to rasterize at ${w}x${h}: the scene costs about ${cost.toFixed(1)} passes at that size (${v.raster} at 1920x1080, scaled by its pixels), over the ${LIMITS.raster}-pass budget; export the ${out.w}-wide WebP, a smaller width, or simplify the scene`,
        )
      const { r, error } = await renderComplete(t, v.spec, { w, h })
      if (error) return fail(error)
      if (!r) return fail("render failed")
      if (r.errors.length) return fail("the scene failed to render", r.errors)
      if (r.gl.pending.length) return fail("needs a browser")
      const c = await drawTo(await loadImage(svgDataUrl(r.svg)), w, h)
      if (!c) return fail("no 2d context")
      if (r.style) {
        const style = r.style
        const run = await import("./wallpaper/chain/run.ts").catch(() => null)
        if (!run) return fail("the style chain could not load")
        try {
          run.styleCanvas(c, style, await run.idImage(style))
        } catch (e) {
          return fail(`the style chain failed: ${clip(String((e as Error)?.message ?? e), 160)}`)
        }
      }
      await grainInStrips(c, r.grain)
      blob = await toBlob(c, type)
    }
  } else {
    if (!t.wallpaperUrl) return fail("the look has no wallpaper image or scene")
    const c = await drawTo(await loadImage(t.wallpaperUrl), w, h)
    if (!c) return fail("no 2d context")
    blob = await toBlob(c, type)
  }
  if (!blob) return fail("could not encode the image")
  const url = await new Promise<string | null>((res) => {
    const fr = new FileReader()
    fr.onload = () => res(typeof fr.result === "string" ? fr.result : null)
    fr.onerror = () => res(null)
    fr.readAsDataURL(blob)
  })
  if (!url) return fail("could not read the image")
  return { ok: true, mime: url.slice(5, url.indexOf(";")), base64: url.slice(url.indexOf(",") + 1) }
}

/** An image drawn over a w x h canvas, covering it (centered). */
async function drawTo(img: HTMLImageElement, w: number, h: number): Promise<HTMLCanvasElement | null> {
  const c = document.createElement("canvas")
  c.width = w
  c.height = h
  const ctx = c.getContext("2d")
  if (!ctx) return null
  const sc = Math.max(w / img.width, h / img.height)
  ctx.drawImage(img, (w - img.width * sc) / 2, (h - img.height * sc) / 2, img.width * sc, img.height * sc)
  return c
}

const toBlob = (c: HTMLCanvasElement, type: "webp" | "png") => new Promise<Blob | null>((res) => c.toBlob(res, `image/${type}`, 0.9))

/** The spec's film grain over a canvas, exactly as the WebP gets it, about 0.5 MP per task. */
async function grainInStrips(c: HTMLCanvasElement, grain: number) {
  const ctx = c.getContext("2d")
  if (!ctx || !(grain > 0)) return
  const rows = Math.max(1, Math.floor(500_000 / c.width))
  let seed = GRAIN_SEED
  for (let y = 0; y < c.height; y += rows) {
    const n = Math.min(rows, c.height - y)
    const im = ctx.getImageData(0, y, c.width, n)
    seed = addGrainPixels(im.data, grain, seed)
    ctx.putImageData(im, 0, y)
    await new Promise((r) => setTimeout(r, 0))
  }
}

export { wallPaletteOf }
export type { Look }
