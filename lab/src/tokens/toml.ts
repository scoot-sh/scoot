// look.toml import and export. Parsing uses smol-toml, then applies scoot's
// `deny_unknown_fields` (an unknown table or key is an error, as in
// schema.rs). Export is a hand-written writer in the layout the shipped
// looks use, so a round trip reads like a file a person wrote. Lab tokens go
// in trailing `# lab.<key> = <json>` comments: scoot ignores comments, the
// file stays valid, and import reads them back.

import { parse } from "smol-toml"
import { LAB_LEAF_BY_KEY, type LabExt } from "./lab-ext"
import { LEAF_BY_PATH, emptyLook, type Look } from "./schema"
import { validateGrammar, type LookError } from "./validate"

export interface ImportResult {
  look: Look | null
  errors: LookError[]
}

const TOP_KEYS = new Set([
  "schema",
  "name",
  "title",
  "description",
  "polarity",
  "extends",
  "license",
  "credits",
  "preview",
  "palette",
  "terminal",
  "fonts",
  "opacity",
  "shape",
  "effects",
  "cursor",
  "wallpaper",
  "icons",
  "night",
  "apps",
  "targets",
])

const TABLE_KEYS: Record<string, string[]> = {
  palette: [
    "background",
    "foreground",
    "dim",
    "accent",
    "urgent",
    "surface",
    "hover",
    "focus",
    "border",
    "accent-fg",
    "selection",
    "selection-text",
    "match",
  ],
  terminal: ["colors"],
  fonts: ["ui", "sans", "mono", "size", "popup-size", "app-size", "terminal-size", "files", "nix"],
  opacity: ["bar", "popups", "terminal"],
  shape: ["radius", "ring-width", "ring-inactive-width"],
  effects: ["shadow", "fill", "motion", "motion-duration-ms", "motion-bounce"],
  cursor: ["theme", "size", "accent", "body"],
  wallpaper: ["image", "color", "mode", "fill", "sha256", "transition"],
  icons: ["theme"],
  night: ["temperature"],
}

const isTable = (v: unknown): v is Record<string, unknown> =>
  v !== null && typeof v === "object" && !Array.isArray(v) && !(v instanceof Date)

/** Parse `# lab.<key> = <json>` comment lines into a lab block. */
export function parseLabComments(text: string): { ext: LabExt; errors: LookError[] } {
  const ext: Record<string, unknown> = {}
  const errors: LookError[] = []
  for (const line of text.split(/\r?\n/)) {
    const m = /^#\s*lab\.([a-z0-9-]+)\s*=\s*(.+?)\s*$/.exec(line)
    if (!m) continue
    const [, key, raw] = m as unknown as [string, string, string]
    if (!LAB_LEAF_BY_KEY.has(key)) {
      errors.push({ path: `lab.${key}`, message: "unknown lab token" })
      continue
    }
    try {
      ext[key] = JSON.parse(raw)
    } catch {
      errors.push({ path: `lab.${key}`, message: `not a JSON value: ${raw}` })
    }
  }
  return { ext: ext as LabExt, errors }
}

export function importLook(text: string): ImportResult {
  if (new TextEncoder().encode(text).length > 64 * 1024)
    return { look: null, errors: [{ path: "", message: "look.toml must be at most 64 KiB" }] }
  let raw: Record<string, unknown>
  try {
    raw = parse(text) as Record<string, unknown>
  } catch (e) {
    return { look: null, errors: [{ path: "", message: `TOML: ${(e as Error).message.split("\n")[0]}` }] }
  }
  const errors: LookError[] = []
  for (const key of Object.keys(raw)) if (!TOP_KEYS.has(key)) errors.push({ path: key, message: "unknown field" })
  for (const [table, keys] of Object.entries(TABLE_KEYS)) {
    const t = raw[table]
    if (t === undefined) continue
    if (!isTable(t)) {
      errors.push({ path: table, message: "must be a table" })
      continue
    }
    for (const key of Object.keys(t)) if (!keys.includes(key)) errors.push({ path: `${table}.${key}`, message: "unknown field" })
  }
  if (typeof raw.schema !== "number") errors.push({ path: "schema", message: "required" })
  if (typeof raw.name !== "string") errors.push({ path: "name", message: "required" })
  if (errors.length) return { look: null, errors }

  const look = emptyLook(raw.name as string)
  look.schema = raw.schema as number
  for (const key of ["title", "description", "polarity", "extends", "license", "preview"] as const)
    if (raw[key] !== undefined) (look as unknown as Record<string, unknown>)[key] = raw[key]
  if (raw.credits !== undefined) look.credits = raw.credits as string[]
  for (const table of ["palette", "fonts", "opacity", "shape", "effects", "cursor"] as const)
    if (isTable(raw[table])) Object.assign(look[table], raw[table])
  for (const table of ["terminal", "wallpaper", "icons", "night"] as const)
    if (isTable(raw[table])) (look as unknown as Record<string, unknown>)[table] = { ...(raw[table] as object) }
  if (isTable(raw.apps))
    for (const [app, t] of Object.entries(raw.apps)) look.apps[app] = isTable(t) ? flatten(t) : {}
  if (isTable(raw.targets))
    for (const [name, t] of Object.entries(raw.targets)) look.targets[name] = isTable(t) ? { ...t } : {}

  const lab = parseLabComments(text)
  if (Object.keys(lab.ext).length) look.lab = lab.ext
  errors.push(...lab.errors, ...validateGrammar(look))
  return { look, errors }
}

/**
 * `apps.<app>` keys are dotted strings ("bar.padding"). A file may write
 * them quoted (flat) or as nested tables; flatten either to the quoted form.
 */
function flatten(t: Record<string, unknown>, prefix = ""): Record<string, unknown> {
  const out: Record<string, unknown> = {}
  for (const [k, v] of Object.entries(t)) {
    const key = prefix ? `${prefix}.${k}` : k
    if (isTable(v)) Object.assign(out, flatten(v, key))
    else out[key] = v
  }
  return out
}

// --- export ---------------------------------------------------------------

const BARE_KEY = /^[A-Za-z0-9_-]+$/

function key(k: string): string {
  return BARE_KEY.test(k) ? k : JSON.stringify(k)
}

function value(v: unknown, intKind = false): string {
  if (typeof v === "string") return JSON.stringify(v)
  if (typeof v === "boolean") return v ? "true" : "false"
  if (typeof v === "number") {
    if (intKind || Number.isInteger(v)) return String(Math.round(v))
    return String(Number(v.toFixed(4)))
  }
  if (Array.isArray(v)) return "[" + v.map((x) => value(x)).join(", ") + "]"
  if (isTable(v)) return "{ " + Object.entries(v).map(([k, x]) => `${key(k)} = ${value(x)}`).join(", ") + " }"
  throw new Error(`cannot write ${String(v)} as TOML`)
}

function isIntLeaf(path: string): boolean {
  const leaf = LEAF_BY_PATH.get(path)
  return leaf?.kind.type === "int"
}

function section(name: string, entries: [string, unknown][], prefix: string, lines: string[]) {
  const set = entries.filter(([, v]) => v !== undefined)
  if (!set.length) return
  lines.push("", `[${name}]`)
  for (const [k, v] of set) lines.push(`${key(k)} = ${value(v, isIntLeaf(`${prefix}.${k}`))}`)
}

/** Write a look as look.toml text (valid for scoot; lab tokens as comments). */
export function exportLook(look: Look, opts: { lab?: boolean; header?: string } = {}): string {
  const lines: string[] = []
  if (opts.header) for (const h of opts.header.split("\n")) lines.push(`# ${h}`.trimEnd())
  lines.push(`schema = ${look.schema}`)
  lines.push(`name = ${value(look.name)}`)
  for (const k of ["title", "description", "polarity", "extends", "license", "preview"] as const)
    if (look[k] !== undefined) lines.push(`${k} = ${value(look[k])}`)
  if (look.credits?.length) lines.push(`credits = ${value(look.credits)}`)

  const ordered = (table: string, obj: object | undefined) =>
    (TABLE_KEYS[table] ?? []).map((k) => [k, (obj as Record<string, unknown> | undefined)?.[k]] as [string, unknown])

  section("palette", ordered("palette", look.palette), "palette", lines)
  if (look.terminal?.colors) {
    lines.push("", "[terminal]", `colors = ${value(look.terminal.colors)}`)
  }
  const { files, nix, ...fonts } = look.fonts
  section("fonts", ordered("fonts", fonts).filter(([k]) => k !== "files" && k !== "nix"), "fonts", lines)
  if (files && Object.keys(files).length) section("fonts.files", Object.entries(files), "fonts.files", lines)
  if (nix && Object.keys(nix).length) section("fonts.nix", Object.entries(nix), "fonts.nix", lines)
  section("opacity", ordered("opacity", look.opacity), "opacity", lines)
  section("shape", ordered("shape", look.shape), "shape", lines)
  section("effects", ordered("effects", look.effects), "effects", lines)
  section("cursor", ordered("cursor", look.cursor), "cursor", lines)
  if (look.wallpaper) section("wallpaper", ordered("wallpaper", look.wallpaper), "wallpaper", lines)
  if (look.icons) section("icons", ordered("icons", look.icons), "icons", lines)
  if (look.night) section("night", ordered("night", look.night), "night", lines)
  for (const [app, table] of Object.entries(look.apps)) {
    const entries = Object.entries(table)
    if (!entries.length) continue
    lines.push("", `[apps.${key(app)}]`)
    for (const [k, v] of entries) lines.push(`${JSON.stringify(k)} = ${value(v)}`)
  }
  for (const [name, table] of Object.entries(look.targets)) {
    const entries = Object.entries(table)
    if (!entries.length) continue
    lines.push("", `[targets.${key(name)}]`)
    for (const [k, v] of entries) lines.push(`${key(k)} = ${value(v)}`)
  }
  if (opts.lab !== false && look.lab) {
    const entries = Object.entries(look.lab).filter(([, v]) => v !== undefined)
    if (entries.length) {
      lines.push(
        "",
        "# --- scoot design lab: proposed tokens (gap effects; scoot ignores comments) ---",
      )
      for (const [k, v] of entries) lines.push(`# lab.${k} = ${JSON.stringify(v)}`)
    }
  }
  return lines.join("\n") + "\n"
}
