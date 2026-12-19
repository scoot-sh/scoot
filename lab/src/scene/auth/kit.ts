// The auth kit showcase's own state (the `authkit` surface): which view it
// shows and the state its components are driven into, for the page's
// controls, lab.setAuthKit and screenshots. The components themselves take
// props and never read this; only the showcase does.

import { reactive } from "vue"
import { hasOwn } from "../../tokens/grammar"

export const FIELD_STATES = ["idle", "typing", "checking", "failed", "lockout", "disabled"] as const
export type FieldState = (typeof FIELD_STATES)[number]
export const VIEWS = ["sheet", "lock", "greeter"] as const
export type KitView = (typeof VIEWS)[number]
export const USER_SETS = ["one", "few", "many"] as const
export type UserSet = (typeof USER_SETS)[number]
export const ARMED = ["none", "suspend", "restart", "shutdown"] as const
export const PICKERS = ["typed", "menu", "avatars"] as const
export type Picker = (typeof PICKERS)[number]
export type Armed = (typeof ARMED)[number]

export interface AuthKitState {
  /** The component sheet, or a direction-C preview of the lock or greeter built from the kit. */
  view: KitView
  /** The previews' password field. */
  state: FieldState
  chars: number
  caps: boolean
  /** The layout chip's code ("EN"), or null for a single-layout keymap. */
  layout: string | null
  message: string | null
  lockoutSeconds: number
  focused: boolean
  /** The greeter's users: one (no list), a few (a list), many (a scrolled list). */
  users: UserSet
  /** The greeter's user picker: a typed name (the default), or a configured list as a menu or an avatar row. */
  picker: Picker
  /** The menu picker's list is open. */
  userMenuOpen: boolean
  /** Installed sessions (the chip shows only above one; zero says so). */
  sessions: number
  sessionOpen: boolean
  /** The greeter's power row: at rest or a confirm armed. */
  armed: Armed
  hour12: boolean
  highContrast: boolean
  /** 1.0 to 2.0: every size in the kit. */
  textScale: number
  /** A fixed time for screenshots (ISO local, "2026-12-01T14:07"), or null for the live minute tick. */
  time: string | null
}

export const authKit = reactive<AuthKitState>({
  view: "sheet",
  state: "typing",
  chars: 9,
  caps: false,
  layout: null,
  message: null,
  lockoutSeconds: 600,
  focused: true,
  users: "few",
  picker: "menu",
  userMenuOpen: false,
  sessions: 3,
  sessionOpen: false,
  armed: "none",
  hour12: false,
  highContrast: false,
  textScale: 1,
  time: "2026-12-01T14:07",
})

const ISO_LOCAL = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}$/

/** Set any of the kit's state; refuses (and changes nothing) on the first bad value. */
export function setAuthKit(opts: unknown): { ok: true; state: AuthKitState } | { ok: false; error: string } {
  if (!opts || typeof opts !== "object" || Array.isArray(opts)) return { ok: false, error: "takes an object" }
  const o = opts as Record<string, unknown>
  const next: Partial<AuthKitState> = {}
  const oneOf = <T extends string>(key: keyof AuthKitState, list: readonly T[]) => {
    if (!hasOwn(o, key)) return null
    if (typeof o[key] !== "string" || !list.includes(o[key] as T)) return `${key}: ${list.join(", ")}`
    ;(next as Record<string, unknown>)[key] = o[key]
    return null
  }
  const bool = (key: keyof AuthKitState) => {
    if (!hasOwn(o, key)) return null
    if (typeof o[key] !== "boolean") return `${key} must be true or false`
    ;(next as Record<string, unknown>)[key] = o[key]
    return null
  }
  const int = (key: keyof AuthKitState, min: number, max: number) => {
    if (!hasOwn(o, key)) return null
    const v = o[key]
    if (typeof v !== "number" || !Number.isInteger(v) || v < min || v > max) return `${key} must be a whole number ${min} to ${max}`
    ;(next as Record<string, unknown>)[key] = v
    return null
  }
  const known = new Set<string>(Object.keys(authKit))
  for (const k of Object.keys(o)) if (!known.has(k)) return { ok: false, error: `unknown key ${JSON.stringify(k.slice(0, 32))}: ${[...known].join(", ")}` }
  const errors = [
    oneOf("view", VIEWS),
    oneOf("state", FIELD_STATES),
    oneOf("users", USER_SETS),
    oneOf("armed", ARMED),
    oneOf("picker", PICKERS),
    int("chars", 0, 4096),
    int("lockoutSeconds", 0, 86_400),
    int("sessions", 0, 12),
    bool("caps"),
    bool("focused"),
    bool("userMenuOpen"),
    bool("sessionOpen"),
    bool("hour12"),
    bool("highContrast"),
  ].filter((e): e is string => e !== null)
  if (hasOwn(o, "layout")) {
    const v = o.layout
    if (v !== null && (typeof v !== "string" || !/^[A-Za-z]{2,3}$/.test(v))) errors.push('layout: a 2-3 letter code ("EN") or null')
    else next.layout = v === null ? null : (v as string).toUpperCase()
  }
  if (hasOwn(o, "message")) {
    const v = o.message
    if (v !== null && typeof v !== "string") errors.push("message: text or null")
    else next.message = v as string | null
  }
  if (hasOwn(o, "textScale")) {
    const v = o.textScale
    if (typeof v !== "number" || !Number.isFinite(v) || v < 1 || v > 2) errors.push("textScale must be 1.0 to 2.0")
    else next.textScale = v
  }
  if (hasOwn(o, "time")) {
    const v = o.time
    if (v !== null && (typeof v !== "string" || !ISO_LOCAL.test(v) || Number.isNaN(new Date(v).getTime()))) errors.push('time: "YYYY-MM-DDTHH:MM" or null')
    else next.time = v as string | null
  }
  if (errors.length) return { ok: false, error: errors[0]! }
  Object.assign(authKit, next)
  return { ok: true, state: { ...authKit } }
}
