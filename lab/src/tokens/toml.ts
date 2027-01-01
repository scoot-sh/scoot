// look.toml import and export. Parsing uses smol-toml, then applies scoot's
// `deny_unknown_fields` (an unknown table or key is an error, as in
// schema.rs). Export is a hand-written writer in the layout the shipped
// looks use, so a round trip reads like a file a person wrote. Lab tokens go
// in trailing `# lab.<key> = <json>` comments: scoot ignores comments, the
// file stays valid, and import reads them back.

import { parse } from "smol-toml"
import { clip } from "../clip"
import { MAX_FILE_BYTES, hasOwn, utf8Len } from "./grammar"
import { LAB_LEAF_BY_KEY, MOVED_LAB_KEYS, RETIRED_LAB_KEYS, validateLab, type LabExt } from "./lab-ext"
import { LEAF_BY_PATH, appValueKind, emptyLook, type Look } from "./schema"
import { validateGrammar, validateLook, type LookError, type Origin } from "./validate"

export interface ImportResult {
  look: Look | null
  /** What scoot-look would refuse. Empty when the file is valid. */
  errors: LookError[]
  /** What the lab skipped without refusing (unknown or malformed `# lab.` comments). */
  warnings: LookError[]
}

/** The TOML type a schema.rs field deserializes from. */
type FieldType = "string" | "int" | "number" | "strings" | "strmap"

const TABLES: Record<string, Record<string, FieldType>> = {
  palette: Object.fromEntries(
    ["background", "foreground", "dim", "accent", "urgent", "surface", "hover", "focus", "border", "accent-fg", "selection", "selection-text", "match", "agent"].map(
      (k) => [k, "string" as const],
    ),
  ),
  terminal: { colors: "strings" },
  fonts: {
    ui: "string",
    sans: "string",
    mono: "string",
    display: "string",
    size: "number",
    "popup-size": "number",
    "app-size": "number",
    "terminal-size": "number",
    "ui-weight": "int",
    files: "strmap",
    nix: "strmap",
  },
  opacity: { bar: "number", popups: "number", terminal: "number" },
  shape: { radius: "int", "ring-width": "int", "ring-inactive-width": "int", "ring-tint": "number", "ring-glow": "number", "ring-chroma": "number", "ring-edge": "number" },
  effects: { shadow: "string", fill: "string", motion: "string", "motion-duration-ms": "int", "motion-bounce": "number", backdrop: "string", "backdrop-tint": "number", "backdrop-blur": "int" },
  cursor: { theme: "string", size: "int", accent: "string", body: "string" },
  wallpaper: { image: "string", color: "string", mode: "string", fill: "string", sha256: "string", transition: "string", "duration-ms": "int", position: "string", feather: "int", glow: "string", aspects: "string" },
  icons: { theme: "string" },
  night: { temperature: "int" },
}
/** Tables whose struct has a field without `#[serde(default)]`. */
const TABLE_REQUIRED: Record<string, string[]> = { terminal: ["colors"], icons: ["theme"], night: ["temperature"] }
const OPTIONAL_TABLES = new Set(["terminal", "wallpaper", "icons", "night"])
const TOP: Record<string, FieldType> = {
  title: "string",
  description: "string",
  polarity: "string",
  extends: "string",
  license: "string",
  credits: "strings",
  preview: "string",
}
const TOP_KEYS = new Set(["schema", "name", ...Object.keys(TOP), ...Object.keys(TABLES), "apps", "targets"])

/** Key order for export, as the shipped looks write them. */
const TABLE_KEYS: Record<string, string[]> = Object.fromEntries(Object.entries(TABLES).map(([t, keys]) => [t, Object.keys(keys)]))

const isTable = (v: unknown): v is Record<string, unknown> =>
  v !== null && typeof v === "object" && !Array.isArray(v) && !(v instanceof Date)

const I64_MIN = -(2n ** 63n)
const I64_MAX = 2n ** 63n - 1n
const isInt = (v: unknown): v is bigint => typeof v === "bigint"
const isNumeric = (v: unknown) => isInt(v) || typeof v === "number"

/** TOML value (integers as bigint) to the lab's plain values. */
function plain(v: unknown): unknown {
  if (isInt(v)) return Number(v)
  if (Array.isArray(v)) return v.map(plain)
  if (isTable(v)) {
    const out: Record<string, unknown> = {}
    for (const [k, x] of Object.entries(v)) out[k] = plain(x)
    return out
  }
  return v
}

/** The first `__proto__` key or out-of-range integer anywhere in the tree. */
function unsafe(v: unknown, path: string): LookError | null {
  if (isInt(v)) return v < I64_MIN || v > I64_MAX ? { path, message: "integer out of range for i64" } : null
  if (Array.isArray(v)) {
    for (let i = 0; i < v.length; i++) {
      const e = unsafe(v[i], `${path}[${i}]`)
      if (e) return e
    }
    return null
  }
  if (isTable(v))
    for (const [k, x] of Object.entries(v)) {
      const p = path ? `${path}.${k}` : k
      if (k === "__proto__") return { path: p, message: "unknown field" }
      const e = unsafe(x, p)
      if (e) return e
    }
  return null
}

/** `null` when `v` deserializes as `type` (serde's typed read in schema.rs). */
function typeError(type: FieldType, v: unknown): string | null {
  switch (type) {
    case "string":
      return typeof v === "string" ? null : "invalid type: expected a string"
    case "int":
      return isInt(v) ? null : "invalid type: expected an integer"
    case "number":
      return isNumeric(v) ? null : "invalid type: expected a number"
    case "strings":
      return Array.isArray(v) && v.every((x) => typeof x === "string") ? null : "invalid type: expected an array of strings"
    case "strmap":
      return isTable(v) && Object.values(v).every((x) => typeof x === "string") ? null : "invalid type: expected a table of strings"
  }
}

/** The variant enums, as serde reads them (schema.rs VariantTime, VariantScheme). */
const VARIANT_ENUMS: Record<string, readonly string[]> = { time: ["dawn", "day", "dusk", "night"], scheme: ["dark", "light"] }

/** schema.rs's typed read of `[wallpaper.variant.*]`: a table of tables, each `image` (required), `time?`, `scheme?`. */
function variantTypeErrors(v: unknown, errors: LookError[]) {
  if (!isTable(v)) {
    errors.push({ path: "wallpaper.variant", message: "invalid type: expected a table" })
    return
  }
  for (const [name, t] of Object.entries(v)) {
    const at = `wallpaper.variant.${clip(name)}`
    if (!isTable(t)) {
      errors.push({ path: at, message: "invalid type: expected a table" })
      continue
    }
    for (const [k, x] of Object.entries(t)) {
      if (k === "image") {
        if (typeof x !== "string") errors.push({ path: `${at}.image`, message: "invalid type: expected a string" })
      } else if (hasOwn(VARIANT_ENUMS, k)) {
        if (typeof x !== "string" || !VARIANT_ENUMS[k]!.includes(x)) errors.push({ path: `${at}.${k}`, message: `unknown variant: expected one of ${VARIANT_ENUMS[k]!.join(", ")}` })
      } else errors.push({ path: `${at}.${clip(k)}`, message: "unknown field" })
    }
    if (!hasOwn(t, "image")) errors.push({ path: `${at}.image`, message: "required" })
  }
}

/** The last valid `# lab.ui-weight = N` (100..900, whole) in `text`, if any. */
function retiredUiWeight(text: string): number | undefined {
  let found: number | undefined
  for (const line of text.split(/\r?\n/)) {
    const m = /^#\s*lab\.ui-weight\s*=\s*(\d{3})\s*$/.exec(line)
    const n = m ? Number(m[1]) : NaN
    if (Number.isInteger(n) && n >= 100 && n <= 900) found = n
  }
  return found
}

/** The last valid `# lab.agent-color = "#rrggbb"` in `text`, if any. */
function retiredAgentColor(text: string): string | undefined {
  return [...text.matchAll(/^#\s*lab\.agent-color\s*=\s*"(#[0-9a-fA-F]{6})"\s*$/gm)].at(-1)?.[1]
}

/** Parse `# lab.<key> = <json>` comment lines into a lab block. Bad lines warn and are skipped. */
export function parseLabComments(text: string): { ext: LabExt; warnings: LookError[]; moved: Record<string, string> } {
  const ext: Record<string, unknown> = {}
  const warnings: LookError[] = []
  // Old lab tokens scoot now reads natively, as their `[apps.scootbar]` keys.
  const moved: Record<string, string> = {}
  for (const line of text.split(/\r?\n/)) {
    const m = /^#\s*lab\.([a-z0-9-]+)\s*=\s*(.+?)\s*$/.exec(line)
    if (!m) continue
    const [, key, raw] = m as unknown as [string, string, string]
    if (RETIRED_LAB_KEYS.has(key)) continue
    const move = MOVED_LAB_KEYS[key]
    if (move) {
      let parsed: unknown
      try {
        parsed = JSON.parse(raw)
      } catch {
        parsed = undefined
      }
      const native = move(parsed)
      if (native === undefined) {
        warnings.push({ path: `lab.${key}`, message: `not a value it takes, comment ignored: ${clip(raw)}` })
      } else if (native) {
        moved[native[0]] = native[1]
        warnings.push({
          path: `lab.${key}`,
          message: `now a native key: [apps.scootbar] "${native[0]}" = ${JSON.stringify(native[1])}, read as that key unless the look sets it; re-export to apply it in scoot (scoot ignores the comment)`,
        })
      }
      continue
    }
    if (!LAB_LEAF_BY_KEY.has(key)) {
      warnings.push({ path: `lab.${clip(key)}`, message: "not a lab token; comment ignored" })
      continue
    }
    let value: unknown
    try {
      value = JSON.parse(raw)
    } catch {
      warnings.push({ path: `lab.${key}`, message: `not a JSON value, comment ignored: ${clip(raw)}` })
      continue
    }
    const bad = validateLab({ [key]: value } as LabExt)
    if (bad.length) {
      warnings.push({ path: `lab.${key}`, message: `${bad[0]!.slice(bad[0]!.indexOf(": ") + 2)}; comment ignored` })
      continue
    }
    ext[key] = value
  }
  return { ext: ext as LabExt, warnings, moved }
}

/**
 * Read look.toml text: TOML, then schema.rs's typed read (unknown fields,
 * wrong types), then the grammar. Never throws: every failure is an error.
 */
export function importLook(text: string): ImportResult {
  try {
    return importChecked(text)
  } catch (e) {
    return { look: null, errors: [{ path: "", message: `cannot read look.toml: ${(e as Error).message}` }], warnings: [] }
  }
}

function importChecked(text: string): ImportResult {
  const fail = (errors: LookError[]): ImportResult => ({ look: null, errors, warnings: [] })
  if (typeof text !== "string") return fail([{ path: "", message: "look.toml must be text" }])
  if (utf8Len(text) > MAX_FILE_BYTES) return fail([{ path: "look.toml", message: `file larger than ${MAX_FILE_BYTES} bytes` }])
  if (text.includes("\0")) return fail([{ path: "look.toml", message: "NUL is refused everywhere" }])
  let raw: Record<string, unknown>
  try {
    raw = parse(text, { integersAsBigInt: true }) as Record<string, unknown>
  } catch (e) {
    return fail([{ path: "look.toml", message: `TOML: ${(e as Error).message.split("\n")[0]}` }])
  }
  const bad = unsafe(raw, "")
  if (bad) return fail([bad])

  const errors: LookError[] = []
  for (const key of Object.keys(raw)) if (!TOP_KEYS.has(key)) errors.push({ path: key, message: "unknown field" })
  if (!hasOwn(raw, "schema")) errors.push({ path: "schema", message: "required" })
  else if (!isInt(raw.schema) || raw.schema < 0n || raw.schema > 0xffffffffn)
    errors.push({ path: "schema", message: "invalid type: expected a u32" })
  if (!hasOwn(raw, "name")) errors.push({ path: "name", message: "required" })
  else if (typeof raw.name !== "string") errors.push({ path: "name", message: "invalid type: expected a string" })
  for (const [key, type] of Object.entries(TOP))
    if (hasOwn(raw, key)) {
      const e = typeError(type, raw[key])
      if (e) errors.push({ path: key, message: e })
    }
  for (const [table, keys] of Object.entries(TABLES)) {
    if (!hasOwn(raw, table)) continue
    const t = raw[table]
    if (!isTable(t)) {
      errors.push({ path: table, message: "invalid type: expected a table" })
      continue
    }
    for (const [key, v] of Object.entries(t)) {
      if (table === "wallpaper" && key === "variant") {
        variantTypeErrors(v, errors)
        continue
      }
      if (!hasOwn(keys, key)) errors.push({ path: `${table}.${clip(key)}`, message: "unknown field" })
      else {
        const e = typeError(keys[key]!, v)
        if (e) errors.push({ path: `${table}.${key}`, message: e })
      }
    }
    for (const key of TABLE_REQUIRED[table] ?? []) if (!hasOwn(t, key)) errors.push({ path: `${table}.${key}`, message: "required" })
  }
  // A table of tables keeps its nesting (plain() below copies it).
  for (const map of ["apps", "targets"] as const) {
    if (!hasOwn(raw, map)) continue
    const t = raw[map]
    if (!isTable(t)) {
      errors.push({ path: map, message: "invalid type: expected a table" })
      continue
    }
    for (const [name, sub] of Object.entries(t)) {
      if (!isTable(sub)) {
        errors.push({ path: `${map}.${clip(name)}`, message: "invalid type: expected a table" })
        continue
      }
      if (map === "targets")
        for (const [k, v] of Object.entries(sub))
          if (typeof v !== "string" && !isNumeric(v))
            errors.push({ path: `targets.${clip(name)}[${clip(k)}]`, message: "invalid type: expected a quoted string or a number" })
      if (map === "apps")
        for (const [k, v] of Object.entries(sub)) {
          // An integer key read as a TOML float is refused: `IntRange` takes an integer.
          const kind = appValueKind(name, k)
          if (kind?.type === "int" && typeof v === "number")
            errors.push({ path: `apps.${clip(name)}[${clip(k)}]`, message: `must be a whole number from ${kind.min} to ${kind.max}` })
        }
    }
  }
  if (errors.length) return fail(errors)

  const v = plain(raw) as Record<string, unknown>
  const look = emptyLook(v.name as string)
  look.schema = v.schema as number
  const loose = look as unknown as Record<string, unknown>
  for (const key of Object.keys(TOP)) if (hasOwn(v, key)) loose[key] = v[key]
  for (const table of Object.keys(TABLES))
    if (hasOwn(v, table)) {
      const t = v[table] as Record<string, unknown>
      if (OPTIONAL_TABLES.has(table)) loose[table] = table === "wallpaper" && isTable(t.variant) ? { ...t, variant: Object.fromEntries(Object.entries(t.variant).map(([k, x]) => [k, { ...(x as object) }])) } : { ...t }
      else Object.assign(loose[table] as object, t)
    }
  // Nested `[apps.<app>.<x>]` tables stay tables: scoot-look refuses the key `<x>`.
  if (hasOwn(v, "apps")) for (const [app, t] of Object.entries(v.apps as object)) look.apps[app] = { ...(t as object) }
  if (hasOwn(v, "targets")) for (const [name, t] of Object.entries(v.targets as object)) look.targets[name] = { ...(t as object) }

  const lab = parseLabComments(text)
  if (Object.keys(lab.ext).length) look.lab = lab.ext
  // A moved lab token is the look's own key now; the look's wins.
  for (const [k, v] of Object.entries(lab.moved)) {
    const bar = (look.apps.scootbar ??= {}) as Record<string, unknown>
    if (!hasOwn(bar, k)) bar[k] = v
  }
  // `lab.ui-weight` is native now (`fonts.ui-weight`): an old lab file's
  // value moves there unless the look already sets one.
  const weight = retiredUiWeight(text)
  if (weight !== undefined && look.fonts["ui-weight"] === undefined) look.fonts["ui-weight"] = weight
  // So is `lab.agent-color` (`palette.agent`).
  const agent = retiredAgentColor(text)
  if (agent !== undefined && look.palette.agent === undefined) look.palette.agent = agent
  return { look, errors: validateGrammar(look), warnings: lab.warnings }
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
    if (Number.isNaN(v)) return "nan"
    if (!Number.isFinite(v)) return v > 0 ? "inf" : "-inf"
    // Shortest round-trip spelling: `String` gives exactly that for a double.
    return String(v)
  }
  if (v instanceof Date) return v.toISOString()
  if (Array.isArray(v)) return "[" + v.map((x) => value(x)).join(", ") + "]"
  if (isTable(v)) return "{ " + Object.entries(v).map(([k, x]) => `${key(k)} = ${value(x)}`).join(", ") + " }"
  return JSON.stringify(String(v))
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
  if (look.wallpaper) {
    section("wallpaper", ordered("wallpaper", look.wallpaper), "wallpaper", lines)
    for (const [name, v] of Object.entries(look.wallpaper.variant ?? {}))
      section(`wallpaper.variant.${key(name)}`, [["image", v.image], ["time", v.time], ["scheme", v.scheme]], `wallpaper.variant.${name}`, lines)
  }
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

/**
 * The lab's verdict on one look.toml file, as `scoot-look validate --origin
 * <origin>` would give it for an extends-free look with no static leaves:
 * import errors, then the grammar, required, license and contrast rules.
 */
export function checkLookText(text: string, origin: Origin = "shipped"): LookError[] {
  const { look, errors } = importLook(text)
  if (!look || errors.length) return errors
  return validateLook(look, origin)
}
