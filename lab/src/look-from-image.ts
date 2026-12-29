// `lab.lookFromImage`: a whole look from an image, as
// `scoot look new NAME --from-image PATH` makes it. The generation is the
// port in tokens/from-image.ts; this file decodes the image in the browser,
// samples it to at most 256 px a side, builds the lab's Look with the same
// tokens the program writes (look.toml has `[state]` there too; the lab does not
// model that table yet, and it changes no color), and applies it to a slot.
//
// The browser's decoder and resampler are not scootbg's, so the same image
// can give slightly different pixels here than `scootbg sample-image`, and
// so a slightly different palette. Given the same pixels, the palette is
// the same (tests/from-image.test.ts).

import { applyLook, applyPreset, state } from "./state"
import { PRESETS, presetByName } from "./tokens/presets"
import { LOCK_APP, LOCK_TEXT_SIDE, lookBarOpacity, resolveLook } from "./tokens/resolve"
import { deltaE, generate, lchFromHex, MAX_SIDE, targetSize, boxDownsample, walk, type Generated, type Lch, type Pixels } from "./tokens/from-image"
import { contrastRatio } from "./tokens/color"
import { floors } from "./tokens/wallpaper-contrast"
import { hasOwn, isName } from "./tokens/grammar"
import { emptyLook, type Look, type PaletteRole } from "./tokens/schema"
import { validateLook } from "./tokens/validate"

/** The largest image accepted, as `scoot look new --from-image` caps it: 32 MiB. */
export const MAX_IMAGE_BYTES = 32 << 20

/** Display text the grammar takes: controls and bidi marks become spaces, `=[]"\` dashes (import.rs `sanitize_display`). */
export function sanitizeDisplay(s: string, maxBytes: number): string {
  let out = ""
  const enc = new TextEncoder()
  for (const ch of s) {
    const cp = ch.codePointAt(0)!
    const bidi = (cp >= 0x200b && cp <= 0x200f) || (cp >= 0x202a && cp <= 0x202e) || (cp >= 0x2066 && cp <= 0x2069) || cp === 0xfeff || cp === 0x061c
    const control = cp < 0x20 || (cp >= 0x7f && cp <= 0x9f) || cp === 0x2028 || cp === 0x2029
    const next = bidi || control ? " " : '=[]"\\'.includes(ch) ? "-" : ch
    if (enc.encode(out + next).length > maxBytes) break
    out += next
  }
  return out.trim()
}

/** The format of an image's first bytes, as scootbg sniffs it, and the extension the look saves it under. */
export function sniffImage(head: Uint8Array): { format: string; ext: string } | null {
  const at = (i: number, bytes: number[]) => bytes.every((b, k) => head[i + k] === b)
  if (at(0, [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])) return { format: "PNG", ext: "png" }
  if (at(0, [0xff, 0xd8, 0xff])) return { format: "JPEG", ext: "jpg" }
  if (at(0, [0x47, 0x49, 0x46, 0x38]) && (head[4] === 0x37 || head[4] === 0x39) && head[5] === 0x61) return { format: "GIF", ext: "gif" }
  if (at(0, [0x52, 0x49, 0x46, 0x46]) && at(8, [0x57, 0x45, 0x42, 0x50])) return { format: "WebP", ext: "webp" }
  return null
}

export interface FromPixelsOptions {
  name: string
  polarity?: "dark" | "light"
  /** The wallpaper's file name inside the look. */
  file: string
  /** The source image's name, for the description. */
  source: string
}

/** The bar opacity a complete generated look is written with (from_image.rs `BAR_OPACITY`). */
export const BAR_OPACITY = 0.9

/**
 * The busy-bar warning, as `scoot look new` prints it: only when the band is
 * busy and the bar, at `barOpacity`, lets the image show through.
 */
export function busyWarning(g: Generated, barOpacity: number = BAR_OPACITY): string | null {
  if (!g.bar.busy || barOpacity >= 1) return null
  return `the image is busy behind the bar (local lightness spread ${g.bar.local.toFixed(2)}, calm is under 0.06) and the bar is ${(barOpacity * 100).toFixed(0)} % opaque: crop the image so its top is calmer, or make the bar opaque with \`[opacity] bar = 1.0\``
}

/** base.rs NEUTRAL_CHROMA: under this chroma a base color is placed by lightness, never matched to the accent. */
export const NEUTRAL_CHROMA = 0.04
/** base.rs KEEP_CONTRAST_MAX: the most contrast a carried neutral is walked to keep. */
export const KEEP_CONTRAST_MAX = 4.5

type Roles = Generated["palette"]
/** The five roles a base can leave derived, as the generated look writes them. */
export type Written = Pick<Record<PaletteRole, string>, "hover" | "focus" | "selection" | "selection-text" | "match">

/** base.rs `Written::defaults`: the accent, and the text on it. */
export function writtenDefaults(r: Roles): Written {
  return { hover: r.accent, focus: r.accent, selection: r.accent, "selection-text": r["accent-fg"], match: r.accent }
}

const IMAGE_ROLES = ["background", "foreground", "dim", "accent", "urgent", "surface", "border", "accent-fg"] as const

/**
 * base.rs `carry`: a base's color, named `name` (a role, or the rest of an
 * app key), onto the generated palette by what it is: a palette color
 * becomes the role it was (the name breaks a tie); a near-neutral keeps its
 * place between background and foreground, tinted like the new background,
 * and at least the contrast it had (up to 4.5); anything else the role
 * whose base color it is closest to.
 */
export function carry(name: string, value: string, base: Partial<Record<PaletteRole, string>>, r: Roles): string {
  const same = (hex: string | undefined) => hex?.toLowerCase() === value.toLowerCase()
  const hit = IMAGE_ROLES.find((role) => role === name && same(base[role])) ?? IMAGE_ROLES.find((role) => same(base[role]))
  if (hit) return r[hit]
  const old = lchFromHex(value)
  if (old.c >= NEUTRAL_CHROMA) {
    // The role whose base color it is closest to; the first of equals wins.
    let best: [number, string] = [Infinity, r.accent]
    for (const role of IMAGE_ROLES) {
      const d = deltaE(value, base[role] ?? r[role])
      if (d < best[0]) best = [d, r[role]]
    }
    return best[1]
  }
  const oldBg = lchFromHex(base.background ?? r.background)
  const oldFg = lchFromHex(base.foreground ?? r.foreground)
  const newBg = lchFromHex(r.background)
  const newFg = lchFromHex(r.foreground)
  const span = oldFg.l - oldBg.l
  const t = Math.abs(span) < 1e-6 ? 0 : Math.max(-0.25, Math.min(1, (old.l - oldBg.l) / span))
  const start: Lch = { l: Math.max(0, Math.min(1, newBg.l + t * (newFg.l - newBg.l))), c: newBg.c, h: newBg.h }
  const keep = Math.min(contrastRatio(value, base.background ?? r.background), KEEP_CONTRAST_MAX)
  let dir = newFg.l >= newBg.l ? 1 : -1
  if (t < 0) dir = -dir
  return walk(start, dir, (hex) => contrastRatio(hex, r.background) >= keep - 1e-9)[0]
}

/** base.rs `Written::from_base`: the base's derived roles carried; the selected row's text kept readable on it. */
export function writtenFromBase(base: Partial<Record<PaletteRole, string>>, r: Roles): Written {
  const c = (name: PaletteRole) => carry(name, base[name] ?? r.accent, base, r)
  const selection = c("selection")
  const selectionText = [c("selection-text"), r.foreground, r["accent-fg"]].find((ink) => contrastRatio(ink, selection) >= 4.5) ?? r.foreground
  return { hover: c("hover"), focus: c("focus"), selection, "selection-text": selectionText, match: c("match") }
}

/** The thirteen palette roles a generated look writes (base.rs `palette_roles`). */
export function paletteRoles(r: Roles, w: Written = writtenDefaults(r)): Record<PaletteRole, string> {
  return {
    background: r.background,
    foreground: r.foreground,
    dim: r.dim,
    accent: r.accent,
    urgent: r.urgent,
    surface: r.surface,
    hover: w.hover,
    focus: w.focus,
    border: r.border,
    "accent-fg": r["accent-fg"],
    selection: w.selection,
    "selection-text": w["selection-text"],
    match: w.match,
  }
}

/** Raises the look's translucent surfaces as far as its text needs over any wallpaper (from_image.rs `look_toml`). */
function raiseOpacities(look: Look): void {
  const f = floors(look, resolveLook(look))
  if (f.bar !== null) {
    look.opacity = { ...look.opacity, bar: f.bar }
    const bar = look.apps.scootbar
    if (bar && Object.prototype.hasOwnProperty.call(bar, "bar.opacity")) bar["bar.opacity"] = f.bar
  }
  if (f.popups !== null) look.opacity = { ...look.opacity, popups: f.popups }
  if (f.terminal !== null) look.opacity = { ...look.opacity, terminal: f.terminal }
}

/**
 * The Look `--from-image` writes, from pixels already sampled. Pure. Without
 * `base` it is complete (scoot's default fonts and shape); with one (a
 * resolved preset look) it keeps everything of the base but the colors the
 * image decides, as `--base` writes it.
 */
export function lookFromPixels(p: Pixels, o: FromPixelsOptions, base?: { look: Look; palette: Record<PaletteRole, string> }): { look: Look; generated: Generated } {
  const g = generate(p, o.polarity)
  const source = sanitizeDisplay(o.source, 120)
  const description = sanitizeDisplay(`Made from ${source || "an image"}: ${g.polarity}, its colors from the image.`, 200)
  if (base) {
    const look = JSON.parse(JSON.stringify(base.look)) as Look
    const roles = paletteRoles(g.palette, writtenFromBase(base.palette, g.palette))
    look.name = o.name
    delete look.extends
    delete look.license
    delete look.credits
    delete look.preview
    look.title = o.name
    look.description = description
    look.polarity = g.polarity
    look.palette = { ...roles }
    look.terminal = { colors: [...g.terminal] }
    look.wallpaper = { image: o.file, mode: "fill" }
    for (const table of Object.values(look.apps))
      for (const [key, value] of Object.entries(table))
        if (typeof value === "string" && /^#[0-9a-fA-F]{6}$/.test(value)) table[key] = carry(key.startsWith("colors.") ? key.slice(7) : key, value, base.palette, g.palette)
    // The base's lock side sat opposite its own picture's subject; this
    // image's subject is unknown (resolved.rs drops it on a wallpaper swap).
    const lock = look.apps[LOCK_APP]
    if (lock) {
      delete lock[LOCK_TEXT_SIDE]
      if (Object.keys(lock).length === 0) delete look.apps[LOCK_APP]
    }
    // The base's scene is its wallpaper (it would draw instead of the image),
    // and its lab-only surface steps were its colors: both go.
    if (look.lab) {
      delete look.lab["wallpaper-scene"]
      delete look.lab["surface-2"]
      delete look.lab["surface-3"]
    }
    raiseOpacities(look)
    return { look, generated: g }
  }
  const look = emptyLook(o.name)
  look.title = o.name
  look.description = description
  look.polarity = g.polarity
  look.palette = { ...g.palette }
  look.terminal = { colors: [...g.terminal] }
  look.fonts = { ui: "DejaVu Sans", sans: "DejaVu Sans", mono: "DejaVu Sans Mono", size: 10 }
  look.opacity = { bar: BAR_OPACITY }
  look.shape = { radius: 10, "ring-width": 2 }
  look.cursor = { theme: "Mocu" }
  look.wallpaper = { image: o.file, mode: "fill" }
  raiseOpacities(look)
  return { look, generated: g }
}

/** The look a generated look extends when no base is named: from_image.rs `default_base`. */
export function defaultBase(polarity: "dark" | "light"): string {
  return polarity === "light" ? "linen" : "afterglow"
}

export interface LookFromImageOptions {
  file?: Blob
  dataUrl?: string
  polarity?: "dark" | "light"
  name?: string
  slot?: "a" | "b"
  /**
   * A preset (shipped or lab look) to start from, as `--base`: keeps its fonts, shape, effects, per-app keys, gap tokens and desktop config; only the colors and wallpaper change.
   * Unset starts from afterglow for a dark image and linen for a light one, as `scoot look new --from-image` does; `null` makes a complete look (`--no-base`).
   */
  base?: string | null
  /** The same as base (generateLook's name for it). */
  from?: string | null
}

type Fail = { ok: false; error: string }
const fail = (error: string): Fail => ({ ok: false, error })

/** Decodes and samples an image in the browser: EXIF orientation applied, at most 256 px a side, area-averaged. */
async function samplePixels(blob: Blob): Promise<Pixels> {
  const bitmap = await createImageBitmap(blob, { imageOrientation: "from-image" })
  try {
    const [tw, th] = targetSize(bitmap.width, bitmap.height, MAX_SIDE)
    // Draw at up to 4x the target with the browser's best filter, then
    // box-filter exactly to the target, as scootbg area-averages.
    const iw = Math.min(bitmap.width, tw * 4)
    const ih = Math.min(bitmap.height, th * 4)
    const canvas = document.createElement("canvas")
    canvas.width = iw
    canvas.height = ih
    const ctx = canvas.getContext("2d", { willReadFrequently: true })
    if (!ctx) throw new Error("no 2d context")
    // Transparency over black, as scootbg flattens it.
    ctx.fillStyle = "#000"
    ctx.fillRect(0, 0, iw, ih)
    ctx.imageSmoothingEnabled = true
    ctx.imageSmoothingQuality = "high"
    ctx.drawImage(bitmap, 0, 0, iw, ih)
    const data = ctx.getImageData(0, 0, iw, ih).data
    return { width: tw, height: th, rgb: boxDownsample(data, iw, ih, tw, th) }
  } finally {
    bitmap.close()
  }
}

/**
 * Builds a look from an image (a File/Blob, or a data: URL) and applies it to
 * a slot; the image becomes its wallpaper, and the export bundles its bytes.
 */
export async function lookFromImage(opts: LookFromImageOptions) {
  if (!opts || typeof opts !== "object") return fail("options must be { file | dataUrl, polarity?, name?, slot? }")
  const slot = opts.slot ?? "a"
  if (slot !== "a" && slot !== "b") return fail('slot must be "a" or "b"')
  if (slot === "b" && !state.compare) return fail("no look B: turn compare on first")
  if (opts.polarity !== undefined && opts.polarity !== "dark" && opts.polarity !== "light") return fail('polarity must be "dark" or "light"')
  const name = opts.name ?? "from-image"
  if (!isName(name)) return fail("name must match [a-z0-9-]{1,32}")
  if (presetByName(name)) return fail(`name ${name} is taken by a preset; pick another`)
  if ((opts.file === undefined) === (opts.dataUrl === undefined)) return fail("give one of file or dataUrl")
  if (opts.from !== undefined && opts.base !== undefined && opts.from !== opts.base) return fail("from and base are the same option: give one")
  const baseName = opts.base !== undefined ? opts.base : opts.from
  let preset = typeof baseName === "string" ? presetByName(baseName) : undefined
  if (baseName !== undefined && baseName !== null && !preset) return fail(`base must name a look (${PRESETS.map((p) => p.name).join(", ")}) or be null for a complete look`)
  let blob: Blob
  let source: string
  if (opts.file !== undefined) {
    if (typeof Blob === "undefined" || !(opts.file instanceof Blob)) return fail("file must be a File or Blob")
    blob = opts.file
    source = typeof File !== "undefined" && opts.file instanceof File ? opts.file.name : "an image"
  } else {
    if (typeof opts.dataUrl !== "string" || !opts.dataUrl.startsWith("data:")) return fail("dataUrl must be a data: URL")
    // base64 is 4 characters per 3 bytes: refuse an oversize one before decoding it.
    if (opts.dataUrl.length > Math.ceil((MAX_IMAGE_BYTES * 4) / 3) + 128) return fail(`the image is over the ${MAX_IMAGE_BYTES} byte cap`)
    blob = await (await fetch(opts.dataUrl)).blob()
    source = "an image"
  }
  if (blob.size > MAX_IMAGE_BYTES) return fail(`the image is ${blob.size} bytes, over the ${MAX_IMAGE_BYTES} byte cap`)
  const kind = sniffImage(new Uint8Array(await blob.slice(0, 12).arrayBuffer()))
  if (!kind) return fail("not an image scootbg shows (PNG, JPEG, GIF or WebP)")
  if (typeof document === "undefined" || typeof createImageBitmap === "undefined") return fail("needs a browser")
  let pixels: Pixels
  try {
    pixels = await samplePixels(blob)
  } catch (e) {
    return fail(`cannot decode the image: ${(e as Error)?.message ?? String(e)}`)
  }
  // Named after the look, not `wallpaper.<ext>` as the CLI names it: an
  // upload shadows a preset's file of the same name in this page.
  const file = `${name}.${kind.ext}`
  if (baseName === undefined) {
    // The default base follows the image's polarity (from_image.rs
    // `default_base`); without that preset the look is complete.
    const { generated } = lookFromPixels(pixels, { name, polarity: opts.polarity, file, source })
    preset = presetByName(defaultBase(generated.polarity))
  }
  const base = preset ? { look: preset.look, palette: resolveLook(preset.look).palette as Record<PaletteRole, string> } : undefined
  const { look, generated } = lookFromPixels(pixels, { name, polarity: opts.polarity, file, source }, base)
  // A rerun under the same name replaces the upload: free the old blob.
  const previous = hasOwn(state.uploads, file) ? state.uploads[file] : undefined
  if (previous?.startsWith("blob:")) URL.revokeObjectURL(previous)
  state.uploads[file] = URL.createObjectURL(blob)
  if (preset) {
    // The base's desktop config (bar geometry, gaps) with it, as generateLook does.
    applyPreset(preset.name, slot, { fresh: true })
    if (slot === "a") state.look = look
    else state.compare!.look = look
  } else applyLook(look, slot)
  // Over a base the look writes only colors: the bar is the base's.
  const barOpacity = preset ? lookBarOpacity(preset.look, resolveLook(preset.look)) : BAR_OPACITY
  const warning = busyWarning(generated, barOpacity)
  return {
    ok: true as const,
    name,
    base: preset?.name ?? null,
    file,
    format: kind.format,
    polarity: generated.polarity,
    polarityFromImage: generated.polarity_from_image,
    palette: generated.palette,
    terminal: generated.terminal,
    accentSource: generated.accent_source,
    bar: generated.bar,
    pixels: { width: pixels.width, height: pixels.height },
    warnings: warning ? [warning] : [],
    // A user look (no license), as `scoot look new` makes it.
    errors: validateLook(look, "user"),
  }
}
