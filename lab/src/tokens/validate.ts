// Grammar and required-key checks, ported from crates/scoot-look/src/schema.rs
// and grammar.rs. Error paths and messages follow scoot's wording so a look
// the lab accepts is one `scoot look validate` accepts.

import { isHex } from "./color"
import { APP_ALLOWLIST, LEAVES, PALETTE_REQUIRED, SCHEMA_VERSION, getLeaf, type LeafKind, type Look } from "./schema"
import { validateLab } from "./lab-ext"

export interface LookError {
  path: string
  message: string
}

const IDENT_MSG =
  "must be an identifier: ASCII letters, digits, space and -_.+, 1 to 64 bytes, starting with a letter or digit"

export function isName(s: unknown): boolean {
  return typeof s === "string" && /^[a-z0-9-]{1,32}$/.test(s)
}

export function isIdentifier(s: unknown): boolean {
  return typeof s === "string" && s.length <= 64 && /^[A-Za-z0-9][A-Za-z0-9 \-_.+]*$/.test(s)
}

// eslint-disable-next-line no-control-regex
const CONTROL = /[\u0000-\u001f\u007f-\u009f]/

function utf8Len(s: string): number {
  return new TextEncoder().encode(s).length
}

function checkText(path: string, value: unknown, max: number, out: LookError[]) {
  if (typeof value !== "string") return out.push({ path, message: "must be text" })
  if (utf8Len(value) > max) out.push({ path, message: `longer than ${max} bytes` })
  else if (CONTROL.test(value)) out.push({ path, message: "must not contain control characters" })
}

function checkRelativePath(path: string, value: string): string | null {
  if (value.length === 0 || utf8Len(value) > 512) return "path must be 1 to 512 bytes"
  if (CONTROL.test(value)) return "path must not contain control characters"
  if (value.startsWith("/")) return "path must be relative, not absolute"
  if (value.split("/").some((seg) => seg === ".." || seg === "")) return "path must stay inside the look directory"
  return null
}

const IMAGE = /\.(png|jpe?g|webp|gif)$/i

/** Check one value against a leaf kind; `null` when it passes. */
export function checkKind(kind: LeafKind, value: unknown): string | null {
  switch (kind.type) {
    case "color":
      return isHex(value) ? null : "must be exactly #rrggbb"
    case "colors16":
      if (!Array.isArray(value)) return "must be a list of 16 colors"
      if (value.length !== 16) return `must hold exactly 16 colors, found ${value.length}`
      return value.every(isHex) ? null : "every entry must be exactly #rrggbb"
    case "int":
      if (typeof value !== "number" || !Number.isInteger(value)) return "must be a whole number"
      return value < kind.min || value > kind.max ? `must be ${kind.min} to ${kind.max}` : null
    case "float":
      if (typeof value !== "number" || Number.isNaN(value)) return "must be a number"
      return value < kind.min || value > kind.max ? `must be ${kind.min} to ${kind.max}` : null
    case "enum":
      return kind.options.includes(String(value)) && typeof value === "string"
        ? null
        : `must be one of ${kind.options.join(", ")}`
    case "text":
      if (typeof value !== "string") return "must be text"
      if (utf8Len(value) > kind.max) return `longer than ${kind.max} bytes`
      return CONTROL.test(value) ? "must not contain control characters" : null
    case "name":
      return isName(value) ? null : "must match [a-z0-9-]{1,32}"
    case "ident":
      return isIdentifier(value) ? null : IDENT_MSG
    case "cursor-accent":
      return value === "none" || isHex(value) ? null : 'must be exactly #rrggbb or "none"'
    case "bool":
      return typeof value === "boolean" ? null : "must be true or false"
    case "path": {
      if (typeof value !== "string") return "must be a path"
      if (value.startsWith("https://")) return null
      if (value.includes("://"))
        return "URL wallpapers must use https://; anything else must be a path inside the look directory"
      const bad = checkRelativePath("", value)
      if (bad) return bad
      return IMAGE.test(value) ? null : "file wallpapers must be .png, .jpg, .jpeg, .webp or .gif"
    }
  }
}

/** Grammar checks only (what `parse_look_toml` refuses), no required keys. */
export function validateGrammar(look: Look): LookError[] {
  const out: LookError[] = []
  if (look.schema !== SCHEMA_VERSION)
    out.push({ path: "schema", message: `unknown schema ${look.schema}; this crate reads schema ${SCHEMA_VERSION}` })
  if (!isName(look.name)) out.push({ path: "name", message: "must match [a-z0-9-]{1,32}" })
  if (look.extends !== undefined) {
    if (!isName(look.extends)) out.push({ path: "extends", message: "must match [a-z0-9-]{1,32}" })
    if (look.extends === look.name) out.push({ path: "extends", message: "a look cannot extend itself" })
  }
  if (look.title !== undefined) checkText("title", look.title, 64, out)
  if (look.description !== undefined) checkText("description", look.description, 200, out)
  if (look.license !== undefined) checkText("license", look.license, 200, out)
  ;(look.credits ?? []).forEach((c, i) => checkText(`credits[${i}]`, c, 200, out))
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
    if (wp.image?.startsWith("https://") && !(typeof wp.sha256 === "string" && /^[0-9a-f]{64}$/i.test(wp.sha256)))
      out.push({ path: "wallpaper.sha256", message: "a URL wallpaper requires a sha256 pin of exactly 64 hex digits" })
    if (wp.sha256 !== undefined && !wp.image?.startsWith("https://"))
      out.push({ path: "wallpaper.sha256", message: "sha256 pins only accompany URL wallpapers" })
  }

  for (const [slot, path] of Object.entries(look.fonts.files ?? {})) {
    if (!["ui", "sans", "mono"].includes(slot))
      out.push({ path: `fonts.files.${slot}`, message: "carrier slot must be ui, sans or mono" })
    const bad = checkRelativePath("", path)
    if (bad) out.push({ path: `fonts.files.${slot}`, message: bad })
    else if (!/\.(ttf|otf)$/i.test(path))
      out.push({ path: `fonts.files.${slot}`, message: "bundled fonts must be .ttf or .otf" })
  }

  for (const [app, table] of Object.entries(look.apps)) {
    if (!isName(app)) {
      out.push({ path: `apps.${app}`, message: "app name must match [a-z0-9-]{1,32}" })
      continue
    }
    const allow = APP_ALLOWLIST[app]
    if (!allow) {
      out.push({ path: `apps.${app}`, message: `unknown app; known: ${Object.keys(APP_ALLOWLIST).join(", ")}` })
      continue
    }
    for (const [key, value] of Object.entries(table)) {
      const kind = allow[key]
      if (!kind) {
        out.push({ path: `apps.${app}[${key}]`, message: `not a themable key for ${app}` })
        continue
      }
      const bad = checkKind(kind, value)
      if (bad) out.push({ path: `apps.${app}[${key}]`, message: bad })
    }
  }

  if (look.lab) for (const e of validateLab(look.lab)) {
    const i = e.indexOf(": ")
    out.push({ path: e.slice(0, i), message: e.slice(i + 2) })
  }
  return out
}

/**
 * Required keys after `extends` resolves (resolved.rs). `shipped` adds the
 * license requirement that shipped and installed looks carry.
 */
export function validateRequired(look: Look, shipped = true): LookError[] {
  const out: LookError[] = []
  for (const leaf of LEAVES) {
    if (!leaf.required) continue
    if (getLeaf(look, leaf.path) === undefined) out.push({ path: leaf.path, message: "required" })
  }
  for (const role of PALETTE_REQUIRED)
    if (look.palette[role] === undefined && !out.some((e) => e.path === `palette.${role}`))
      out.push({ path: `palette.${role}`, message: "required" })
  if (shipped && look.license === undefined) out.push({ path: "license", message: "required for shipped or installed looks" })
  return out
}

export function validateLook(look: Look, shipped = true): LookError[] {
  return [...validateGrammar(look), ...validateRequired(look, shipped)]
}
