// Validation, ported from crates/scoot-look/src/schema.rs (validate_raw and
// validate_for_origin), allowlist.rs (check_app_value), targets.rs
// (validate_overrides), resolved.rs (required tokens) and contrast.rs.
// Error paths and messages follow scoot's wording. The parity check
// (tests/parity.test.ts) runs the real `scoot-look validate` over the
// presets, seeded looks and a list of edge cases and fails CI when the two
// verdicts disagree; what it does not cover is not guaranteed.

import { parseAspects } from "../wallpaper/aspects.ts"
import {
  checkDisplayText,
  checkGlyph,
  checkRelativePath,
  checkWallpaperUrl,
  hasControl,
  hasOwn,
  isCursorAccent,
  isDigitsIn,
  isFractionPair,
  isHexColor,
  isIdentifier,
  isImageFileName,
  isName,
  isNixAttrPath,
  isPermittedLookFile,
  isSha256Hex,
  lastSegment,
  overrideKind,
  utf8Len,
} from "./grammar"
import { formatRatio, scootPairs } from "./contrast"
import { resolveLook } from "./resolve"
import { LEAVES, PALETTE_REQUIRED, SCHEMA_VERSION, appValueKind, getLeaf, type LeafKind, type Look } from "./schema"
import { validateLab } from "./lab-ext"
import { clip } from "../clip"

export { isIdentifier, isName } from "./grammar"

export interface LookError {
  path: string
  message: string
}

/** Where a look comes from (schema.rs Origin): decides license and contrast refusals. */
export type Origin = "shipped" | "declared" | "user" | "installed"

const IDENT_MSG =
  "must be an identifier: ASCII letters, digits, space and -_.+, 1 to 64 bytes, starting with a letter or digit"

const isNumber = (v: unknown): v is number => typeof v === "number"

/** Check one value against a leaf kind; `null` when it passes. */
export function checkKind(kind: LeafKind, value: unknown): string | null {
  switch (kind.type) {
    case "color":
      return isHexColor(value) ? null : "must be exactly #rrggbb"
    case "color-alpha":
      return typeof value === "string" && /^#(?:[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$/.test(value) ? null : "must be #rrggbb or #rrggbbaa"
    case "colors16":
      if (!Array.isArray(value)) return "must be a list of 16 colors"
      if (value.length !== 16) return `must hold exactly 16 colors, found ${value.length}`
      return value.every(isHexColor) ? null : "every entry must be exactly #rrggbb"
    case "int":
      if (!isNumber(value) || !Number.isInteger(value)) return `must be a whole number from ${kind.min} to ${kind.max}`
      return value < kind.min || value > kind.max ? `must be ${kind.min} to ${kind.max}` : null
    case "float":
      if (!isNumber(value) || Number.isNaN(value)) return "must be a number"
      return value < kind.min || value > kind.max ? `must be ${kind.min} to ${kind.max}` : null
    case "enum":
      return typeof value === "string" && kind.options.includes(value) ? null : `must be one of ${kind.options.join(", ")}`
    case "text":
      return typeof value === "string" ? checkDisplayText(value, kind.max) : "must be text"
    case "name":
      return isName(value) ? null : "must match [a-z0-9-]{1,32}"
    case "ident":
      return isIdentifier(value) ? null : IDENT_MSG
    case "cursor-accent":
      return isCursorAccent(value) ? null : 'must be exactly #rrggbb or "none"'
    case "bool":
      return typeof value === "boolean" ? null : "must be true or false"
    case "fraction-pair":
      return isFractionPair(value) ? null : "must be two fractions of the width and height as `X,Y`, each 0 to 1"
    case "digits":
      return isDigitsIn(value, kind.max) ? null : `must be a whole number from 0 to ${kind.max}, as a string`
    case "glyph":
      return typeof value === "string" ? checkGlyph(value) : "must be a glyph string"
    case "image-path": {
      if (typeof value !== "string") return "must be a relative image path string"
      if (value.includes("://")) return "URL wallpapers cannot be overridden per app: a sha256 pin cannot be expressed here"
      const bad = checkRelativePath(value)
      if (bad) return bad
      return isImageFileName(lastSegment(value)) ? null : "file wallpapers must be .png, .jpg, .jpeg, .webp or .gif"
    }
    case "path": {
      if (typeof value !== "string") return "must be a path"
      if (value.startsWith("https://")) return checkWallpaperUrl(value)
      if (value.includes("://"))
        return "URL wallpapers must use https://; anything else must be a path inside the look directory"
      const bad = checkRelativePath(value)
      if (bad) return bad
      return isImageFileName(lastSegment(value)) ? null : "file wallpapers must be .png, .jpg, .jpeg, .webp or .gif"
    }
  }
}

function checkText(path: string, value: unknown, max: number, out: LookError[]) {
  if (typeof value !== "string") return out.push({ path, message: "must be text" })
  const bad = checkDisplayText(value, max)
  if (bad) out.push({ path, message: bad })
}

/** One `[apps.<app>]` key and value (schema.rs validate_apps, allowlist.rs check_app_value). */
export function checkAppValue(app: string, key: string, value: unknown): string | null {
  if (key.length === 0 || utf8Len(key) > 128) return "key must be 1 to 128 bytes"
  const kind = appValueKind(app, key)
  if (!kind) return `key \`${key}\` is not in the \`${app}\` look allowlist`
  const bad = checkKind(kind, value)
  if (bad) return bad
  if (typeof value === "string") {
    if (hasControl(value)) return "must not contain control characters"
    if (utf8Len(value) > 512) return "must be at most 512 bytes"
  }
  return null
}

/** targets.rs validate_overrides. */
function validateTargets(targets: Look["targets"], out: LookError[]) {
  for (const [target, table] of Object.entries(targets)) {
    if (!isName(target)) {
      out.push({ path: `targets.${clip(target)}`, message: "target name must match [a-z0-9-]{1,32}" })
      continue
    }
    for (const [key, value] of Object.entries(table)) {
      const path = `targets.${clip(target)}[${clip(key, 128)}]`
      const kind = overrideKind(key)
      if (kind === null)
        out.push({
          path,
          message:
            "not an overridable token: only `palette.*` colors, `terminal.color0` to `terminal.color15`, `fonts.ui`/`fonts.sans`/`fonts.mono` and the four font sizes",
        })
      else if (kind === "color" && !isHexColor(value)) out.push({ path, message: "must be exactly #rrggbb" })
      else if (kind === "family" && !isIdentifier(value)) out.push({ path, message: IDENT_MSG })
      else if (kind === "size" && !(isNumber(value) && value >= 4 && value <= 192))
        out.push({ path, message: "must be a number from 4 to 192 points" })
    }
  }
}

/** Grammar checks only (what `parse_look_toml` refuses), no required keys. */
export function validateGrammar(look: Look): LookError[] {
  const out: LookError[] = []
  if (look.schema !== SCHEMA_VERSION)
    out.push({ path: "schema", message: `unknown schema ${clip(look.schema)}; this crate reads schema ${SCHEMA_VERSION}` })
  if (!isName(look.name)) out.push({ path: "name", message: "must match [a-z0-9-]{1,32}" })
  if (look.title !== undefined) checkText("title", look.title, 64, out)
  if (look.description !== undefined) checkText("description", look.description, 200, out)
  if (look.extends !== undefined) {
    if (!isName(look.extends)) out.push({ path: "extends", message: "must match [a-z0-9-]{1,32}" })
    if (look.extends === look.name) out.push({ path: "extends", message: "a look cannot extend itself" })
  }
  if (look.license !== undefined) checkText("license", look.license, 200, out)
  if (look.credits !== undefined) {
    if (!Array.isArray(look.credits)) out.push({ path: "credits", message: "must be a list of text" })
    else look.credits.forEach((c, i) => checkText(`credits[${i}]`, c, 200, out))
  }
  if (look.preview !== undefined && look.preview !== "preview.png")
    out.push({ path: "preview", message: 'must be exactly "preview.png"' })

  for (const leaf of LEAVES) {
    if (leaf.group === "meta" && leaf.path !== "polarity") continue
    const value = getLeaf(look, leaf.path)
    if (value === undefined) continue
    const bad = checkKind(leaf.kind, value)
    if (bad) out.push({ path: leaf.path, message: bad })
  }

  const wp = look.wallpaper
  if (wp) {
    if (wp.image !== undefined && wp.color !== undefined)
      out.push({ path: "wallpaper", message: "image and color are mutually exclusive: set one, never both" })
    if (wp.image === undefined && wp.color === undefined)
      out.push({ path: "wallpaper", message: "one of image or color is required" })
    const url = typeof wp.image === "string" && wp.image.startsWith("https://")
    if (url && !isSha256Hex(wp.sha256))
      out.push({ path: "wallpaper.sha256", message: "a URL wallpaper requires a sha256 pin of exactly 64 hex digits" })
    if (wp.image !== undefined && wp.sha256 !== undefined && !url)
      out.push({ path: "wallpaper.sha256", message: "sha256 pins only accompany URL wallpapers" })
    // schema.rs validate_wallpaper_transition: the tunables need a transition that animates.
    const animates = wp.transition !== undefined && wp.transition !== "none"
    for (const key of ["duration-ms", "position", "feather", "glow"] as const)
      if (wp[key] !== undefined && !animates)
        out.push({ path: `wallpaper.${key}`, message: "applies to a wallpaper transition: set `transition` to one that animates" })
    checkVariants(wp, out)
    checkAspects(wp, out)
  }

  for (const [slot, path] of Object.entries(look.fonts.files ?? {})) {
    if (!["ui", "sans", "mono"].includes(slot))
      out.push({ path: `fonts.files.${clip(slot)}`, message: "carrier slot must be ui, sans or mono" })
    const bad = typeof path === "string" ? checkRelativePath(path) : "must be a path"
    if (bad) out.push({ path: `fonts.files.${clip(slot)}`, message: bad })
    else if (!isPermittedLookFile(lastSegment(path)))
      out.push({ path: `fonts.files.${clip(slot)}`, message: "bundled fonts must be .ttf or .otf" })
  }
  for (const [slot, attr] of Object.entries(look.fonts.nix ?? {})) {
    if (!["ui", "sans", "mono"].includes(slot))
      out.push({ path: `fonts.nix.${clip(slot)}`, message: "carrier slot must be ui, sans or mono" })
    if (!isNixAttrPath(attr))
      out.push({
        path: `fonts.nix.${clip(slot)}`,
        message: "must be a Nix attribute path of one to eight [A-Za-z_][A-Za-z0-9_'-]{0,63} segments",
      })
  }

  // An unknown app with no keys passes, as in scoot-look: only keys are refused.
  for (const [app, table] of Object.entries(look.apps)) {
    if (!isName(app)) {
      out.push({ path: `apps.${clip(app)}`, message: "app name must match [a-z0-9-]{1,32}" })
      continue
    }
    for (const [key, value] of Object.entries(table)) {
      const bad = checkAppValue(app, key, value)
      if (bad) out.push({ path: `apps.${app}[${clip(key, 128)}]`, message: bad })
    }
  }
  validateTargets(look.targets, out)

  if (look.lab)
    for (const e of validateLab(look.lab)) {
      const i = e.indexOf(": ")
      out.push({ path: e.slice(0, i), message: e.slice(i + 2) })
    }
  return out
}

/**
 * Required keys after `extends` resolves (resolved.rs). A look that extends
 * another is not resolved here, as `scoot-look validate` without a catalog
 * does not resolve it either.
 */
export function validateRequired(look: Look): LookError[] {
  const out: LookError[] = []
  if (look.extends !== undefined) return out
  for (const leaf of LEAVES) {
    if (!leaf.required) continue
    if (getLeaf(look, leaf.path) === undefined) out.push({ path: leaf.path, message: "required" })
  }
  for (const role of PALETTE_REQUIRED)
    if (!hasOwn(look.palette, role) && !out.some((e) => e.path === `palette.${role}`))
      out.push({ path: `palette.${role}`, message: "required" })
  return out
}

/** schema.rs validate_for_origin: the license rules. */
export function validateOrigin(look: Look, origin: Origin): LookError[] {
  const out: LookError[] = []
  const licensed = typeof look.license === "string" && look.license !== ""
  if ((origin === "shipped" || origin === "installed") && !licensed)
    out.push({ path: "license", message: "shipped and installed looks require a license" })
  if (Object.keys(look.fonts.files ?? {}).length && !licensed)
    out.push({ path: "license", message: "looks bundling font files require a license" })
  return out
}

/** contrast.rs refusals: shipped and installed looks only, once the required keys are there. */
export function validateContrast(look: Look, origin: Origin): LookError[] {
  if (origin !== "shipped" && origin !== "installed") return []
  if (look.extends !== undefined || validateRequired(look).length) return []
  return scootPairs(resolveLook(look), look, origin)
    .filter((p) => p.refuses && !p.passWcag)
    .map((p) => ({ path: p.name, message: `is ${formatRatio(p.ratio)} (bar ${p.threshold})` }))
}

/**
 * Everything `scoot-look validate --origin <origin>` refuses that the look
 * itself carries. `true` (the default) is the shipped origin, the bar a look
 * made to ship must pass; `false` is the user origin.
 */
export function validateLook(look: Look, shipped: boolean | Origin = true): LookError[] {
  const origin: Origin = shipped === true ? "shipped" : shipped === false ? "user" : shipped
  const out = [...validateGrammar(look), ...validateRequired(look), ...validateOrigin(look, origin)]
  return out.length ? out : validateContrast(look, origin)
}

/** schema.rs validate_wallpaper_aspects: scootbg's grammar (wallpaper/aspects.ts), beside a file image. */
function checkAspects(wp: NonNullable<Look["wallpaper"]>, out: LookError[]) {
  if (wp.aspects === undefined) return
  const fileBase = typeof wp.image === "string" && !wp.image.includes("://") && wp.color === undefined
  if (!fileBase) out.push({ path: "wallpaper.aspects", message: "aspects need a file `image` (not a color or a URL): each is a file beside it" })
  const parsed = parseAspects(wp.aspects)
  if ("error" in parsed) out.push({ path: "wallpaper.aspects", message: parsed.error.replace(/^`aspects` /, "") })
}

/** The most variants one wallpaper may name (schema.rs MAX_WALLPAPER_VARIANTS, wallpaper/variants.ts VARIANT_LIMITS). */
export const MAX_WALLPAPER_VARIANTS = 8
const VARIANT_NAME = /^[a-z][a-z0-9-]{0,31}$/

/** schema.rs validate_wallpaper_variants: beside a file image, at most eight, bare image file names, a condition each, no two alike. */
function checkVariants(wp: NonNullable<Look["wallpaper"]>, out: LookError[]) {
  const variants = wp.variant
  if (!variants) return
  const fileBase = typeof wp.image === "string" && !wp.image.includes("://") && wp.color === undefined
  if (!fileBase) out.push({ path: "wallpaper.variant", message: "variants need a file `image` (not a color or a URL): each is a file beside it" })
  const names = Object.keys(variants).sort()
  if (names.length > MAX_WALLPAPER_VARIANTS) out.push({ path: "wallpaper.variant", message: `at most ${MAX_WALLPAPER_VARIANTS} variants` })
  const seen: [string, string][] = []
  for (const name of names) {
    const v = variants[name]!
    const at = `wallpaper.variant.${clip(name)}`
    if (!VARIANT_NAME.test(name)) out.push({ path: at, message: "a variant name is 1 to 32 lowercase letters, digits and `-`, starting with a letter" })
    const image = v.image
    if (typeof image !== "string" || image.includes("/") || image.includes("://") || !isImageFileName(image))
      out.push({ path: `${at}.image`, message: "a bare .png, .jpg, .jpeg, .webp or .gif file name beside the base image" })
    if (v.time === undefined && v.scheme === undefined) {
      out.push({ path: at, message: "needs `time`, `scheme` or both: a variant with neither would always show" })
      continue
    }
    const key = `${v.time ?? ""}/${v.scheme ?? ""}`
    const other = seen.find(([k]) => k === key)
    if (other) out.push({ path: at, message: `the same \`time\` and \`scheme\` as \`${other[1]}\`: only one of them could ever show` })
    seen.push([key, name])
  }
}
