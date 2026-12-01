// A small typed-field checker for the scene3d layer's nested params
// (camera, set, light, nodes): the catalog's flat ParamDef kinds plus
// vectors, optional ids and nested objects. One table per structure gives
// the validator (path-scoped errors, never a throw, defaults filled), the
// JSON Schema and the agent-facing description, so the three never drift.

import type { ColorRef } from "../../palette.ts"
import { ROLES } from "../../palette.ts"

export type Field =
  | { kind: "number"; min: number; max: number; default: number; help: string }
  | { kind: "int"; min: number; max: number; default: number; help: string }
  | { kind: "enum"; options: readonly string[]; default: string; help: string }
  | { kind: "bool"; default: boolean; help: string }
  | { kind: "color"; default: ColorRef; help: string }
  | { kind: "vec3"; min: number; max: number; default: [number, number, number]; help: string }
  | { kind: "ints2"; min: number; max: number; default: [number, number]; help: string }
  /** An optional name, absent by default. */
  | { kind: "id"; help: string }
  /** An optional whole number, absent by default. */
  | { kind: "seed"; help: string }
  /** A nested object; `nullable` ones are absent (null) unless given. */
  | { kind: "object"; fields: Record<string, Field>; nullable: boolean; help: string }

export type Fields = Record<string, Field>
export type Err = (path: string, message: string) => void

const BAD_KEYS = new Set(["__proto__", "constructor", "prototype"])
export const ID = /^[a-z][a-z0-9-]{0,23}$/

export const isPlain = (v: unknown): v is Record<string, unknown> => {
  if (typeof v !== "object" || v === null || Array.isArray(v)) return false
  const proto = Object.getPrototypeOf(v)
  return proto === Object.prototype || proto === null
}
const isNum = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v)
const isRole = (v: unknown) => typeof v === "string" && (ROLES as readonly string[]).includes(v)
const own = (o: object, k: string) => Object.prototype.hasOwnProperty.call(o, k)
const clip = (s: string) => (s.length > 40 ? `${s.slice(0, 40)}…` : s)

export function colorError(v: unknown): string | null {
  if (isRole(v)) return null
  if (isPlain(v)) {
    const keys = Object.keys(v)
    const m = v.mix
    if (keys.length === 2 && keys.includes("mix") && keys.includes("t") && Array.isArray(m) && m.length === 2 && isRole(m[0]) && isRole(m[1]) && isNum(v.t) && v.t >= 0 && v.t <= 1) return null
    return 'must be a role or { "mix": [role, role], "t": 0..1 }'
  }
  return `must be a role (${ROLES.join(", ")})`
}

/** A field's default, a fresh copy (null for a nullable object, undefined for an absent optional). */
export function defaultOf(f: Field): unknown {
  switch (f.kind) {
    case "vec3":
    case "ints2":
      return [...f.default]
    case "id":
    case "seed":
      return undefined
    case "object":
      return f.nullable ? null : defaults(f.fields)
    case "color":
      return typeof f.default === "string" ? f.default : { mix: [...f.default.mix], t: f.default.t }
    default:
      return f.default
  }
}

/** Every field's default (optional ones left out). */
export function defaults(fields: Fields): Record<string, unknown> {
  const out: Record<string, unknown> = {}
  for (const [k, f] of Object.entries(fields)) {
    const d = defaultOf(f)
    if (d !== undefined) out[k] = d
  }
  return out
}

/** Check one value against a field: the normalized value, or undefined after reporting `err`. */
export function checkField(f: Field, v: unknown, path: string, err: Err): unknown {
  switch (f.kind) {
    case "number":
    case "int":
      if (!isNum(v)) return err(path, "must be a finite number")
      if (v < f.min || v > f.max) return err(path, `must be ${f.min} to ${f.max}`)
      if (f.kind === "int" && !Number.isInteger(v)) return err(path, "must be a whole number")
      return v
    case "enum":
      return typeof v === "string" && f.options.includes(v) ? v : err(path, `must be one of ${f.options.join(", ")}`)
    case "bool":
      return typeof v === "boolean" ? v : err(path, "must be true or false")
    case "color": {
      const e = colorError(v)
      return e ? err(path, e) : isPlain(v) ? { mix: [...(v.mix as string[])], t: v.t } : v
    }
    case "vec3":
    case "ints2": {
      const n = f.kind === "vec3" ? 3 : 2
      if (!Array.isArray(v) || v.length !== n || !v.every(isNum)) return err(path, `must be [${f.kind === "vec3" ? "x, y, z" : "a, b"}] numbers`)
      if (v.some((x) => x < f.min || x > f.max)) return err(path, `each must be ${f.min} to ${f.max}`)
      if (f.kind === "ints2" && !v.every((x) => Number.isInteger(x))) return err(path, "each must be a whole number")
      return [...v]
    }
    case "id":
      return typeof v === "string" && ID.test(v) ? v : err(path, "must be a name: a lowercase letter, then up to 23 lowercase letters, digits or dashes")
    case "seed":
      return isNum(v) && Number.isInteger(v) && v >= 0 && v <= 2147483647 ? v : err(path, "must be a whole number 0 to 2147483647")
    case "object":
      if (f.nullable && v === null) return null
      return checkObject(f.fields, v, path, err)
  }
}

/** Check an object against its fields: unknown and refused keys are errors, absent fields take their defaults. */
export function checkObject(fields: Fields, v: unknown, path: string, err: Err): Record<string, unknown> | undefined {
  if (!isPlain(v)) return err(path, "must be an object") as undefined
  let ok = true
  const bad: Err = (p, m) => {
    ok = false
    err(p, m)
  }
  const out: Record<string, unknown> = {}
  for (const k of Object.keys(v)) {
    if (BAD_KEYS.has(k)) bad(`${path}.${clip(k)}`, "refused key")
    else if (!own(fields, k)) bad(`${path}.${clip(k)}`, `unknown key (allowed: ${Object.keys(fields).join(", ")})`)
  }
  for (const [k, f] of Object.entries(fields)) {
    if (own(v, k)) {
      const r = checkField(f, v[k], `${path}.${k}`, bad)
      if (r !== undefined) out[k] = r
    } else {
      const d = defaultOf(f)
      if (d !== undefined) out[k] = d
    }
  }
  return ok ? out : undefined
}

const colorSchema = {
  anyOf: [
    { enum: [...ROLES] },
    { type: "object", additionalProperties: false, required: ["mix", "t"], properties: { mix: { type: "array", minItems: 2, maxItems: 2, items: { enum: [...ROLES] } }, t: { type: "number", minimum: 0, maximum: 1 } } },
  ],
}

/** A field's JSON Schema. */
export function fieldSchema(f: Field): object {
  const d = defaultOf(f)
  const base = d === undefined ? { description: f.help } : { description: f.help, default: d }
  switch (f.kind) {
    case "number":
      return { ...base, type: "number", minimum: f.min, maximum: f.max }
    case "int":
      return { ...base, type: "integer", minimum: f.min, maximum: f.max }
    case "enum":
      return { ...base, enum: [...f.options] }
    case "bool":
      return { ...base, type: "boolean" }
    case "color":
      return { ...base, ...colorSchema }
    case "vec3":
      return { ...base, type: "array", minItems: 3, maxItems: 3, items: { type: "number", minimum: f.min, maximum: f.max } }
    case "ints2":
      return { ...base, type: "array", minItems: 2, maxItems: 2, items: { type: "integer", minimum: f.min, maximum: f.max } }
    case "id":
      return { ...base, type: "string", pattern: ID.source }
    case "seed":
      return { ...base, type: "integer", minimum: 0, maximum: 2147483647 }
    case "object": {
      const obj = { type: "object", additionalProperties: false, properties: objectProperties(f.fields) }
      return f.nullable ? { description: f.help, default: null, anyOf: [obj, { type: "null" }] } : { ...base, ...obj }
    }
  }
}

export const objectProperties = (fields: Fields) => Object.fromEntries(Object.entries(fields).map(([k, f]) => [k, fieldSchema(f)]))
