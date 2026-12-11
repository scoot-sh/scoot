// lab.setLock's input: validated in full before anything changes, so a
// refused call leaves the mock as it was. Pure, so tests pin the rules.

import { boundText, BOUNDS } from "../auth/text"
import { LOCK_STATES, LOCK_VARIANTS, type LockOutput, type LockState, type LockVariant } from "./layout"

export interface LockOptions {
  open?: boolean
  variant?: LockVariant
  state?: LockState
  chars?: number
  message?: string | null
  caps?: boolean
  layout?: string | null
  lockoutSeconds?: number
  checkingMs?: number
  output?: LockOutput
  user?: string
  login?: string
  picture?: boolean
}

export interface LockModel {
  variant: LockVariant
  state: LockState
  chars: number
  message: string | null
  caps: boolean
  layout: string | null
  lockoutSeconds: number
  checkingMs: number
  output: LockOutput
  user: string
  /** The login name: it keys the avatar's color (scoot_look::avatar_color), as scootlock's getpwuid login does. */
  login: string
  /** Whether the user has an AccountsService picture (the lab draws the kit's sample one). */
  picture: boolean
}

/** Characters a state shows when the call names a state but no count: a few dots while typing, more once submitted. */
export const SAMPLE_CHARS: Record<LockState, number> = { idle: 0, typing: 7, checking: 11, failed: 0, lockout: 0, disabled: 0 }

/** The longest message and display name lab.setLock takes, in UTF-16 units (lab_set_lock's maxLength). */
export const MESSAGE_LIMIT = 480
export const USER_LIMIT = 64
/** A login name: what useradd accepts, up to 32 (no "/", which scootlock refuses as a picture path). */
export const LOGIN_PATTERN = "^[a-z_][a-z0-9_.-]{0,31}\\$?$"
/** A layout's short name: letters, digits and the punctuation XKB group names use ("us", "de", "fr(bepo)"), up to 12. */
export const LAYOUT_PATTERN = "^[\\p{L}\\p{N}_()+-]{1,12}$"

/** How long a check has run when the call names a state but no time: past the spinner's 300 ms delay. */
export const SAMPLE_CHECKING_MS = 1200

const has = (o: object, k: string) => Object.prototype.hasOwnProperty.call(o, k)

/** The model after `opts`, or the reason it is refused. */
export function nextLock(cur: LockModel, opts: unknown): { ok: true; lock: LockModel; open?: boolean } | { ok: false; error: string } {
  if (typeof opts !== "object" || opts === null || Array.isArray(opts)) return { ok: false, error: "takes an object" }
  const o = opts as Record<string, unknown>
  const known = ["open", "variant", "state", "chars", "message", "caps", "layout", "lockoutSeconds", "checkingMs", "output", "user", "login", "picture"]
  const unknown = Object.keys(o).filter((k) => !known.includes(k))
  if (unknown.length) return { ok: false, error: `unknown option ${unknown[0]}: ${known.join(", ")}` }
  if (has(o, "open") && typeof o.open !== "boolean") return { ok: false, error: "open must be true or false" }
  if (has(o, "variant") && !(LOCK_VARIANTS as readonly unknown[]).includes(o.variant)) return { ok: false, error: `variant: ${LOCK_VARIANTS.join(" | ")}` }
  if (has(o, "state") && !(LOCK_STATES as readonly unknown[]).includes(o.state)) return { ok: false, error: `state: ${LOCK_STATES.join(" | ")}` }
  if (has(o, "chars") && (typeof o.chars !== "number" || !Number.isInteger(o.chars) || o.chars < 0 || o.chars > 256))
    return { ok: false, error: "chars must be a whole number 0 to 256" }
  if (has(o, "message") && o.message !== null && (typeof o.message !== "string" || o.message.length > MESSAGE_LIMIT))
    return { ok: false, error: `message: text up to ${MESSAGE_LIMIT} characters (drawn on two lines, ellipsized past them), or null` }
  if (has(o, "caps") && typeof o.caps !== "boolean") return { ok: false, error: "caps must be true or false" }
  if (has(o, "layout") && o.layout !== null && (typeof o.layout !== "string" || !new RegExp(LAYOUT_PATTERN, "u").test(o.layout)))
    return { ok: false, error: 'layout: a short layout name ("us", "de", "fr(bepo)") up to 12 characters, or null for one layout' }
  if (has(o, "lockoutSeconds") && (typeof o.lockoutSeconds !== "number" || !Number.isInteger(o.lockoutSeconds) || o.lockoutSeconds < 0 || o.lockoutSeconds > 3600))
    return { ok: false, error: "lockoutSeconds must be a whole number 0 to 3600 (0: the lockout is over)" }
  if (has(o, "checkingMs") && (typeof o.checkingMs !== "number" || !Number.isInteger(o.checkingMs) || o.checkingMs < 0 || o.checkingMs > 60_000))
    return { ok: false, error: "checkingMs must be a whole number 0 to 60000" }
  if (has(o, "output") && o.output !== "focused" && o.output !== "other") return { ok: false, error: 'output: "focused" or "other"' }
  // The display name goes through the shared sanitizer (boundText, the
  // twin of scootui::bound_text) with the name bound: one line, control,
  // bidi and invisible characters gone (ellipsized to the column when drawn).
  if (has(o, "user") && (typeof o.user !== "string" || o.user.length > USER_LIMIT || !boundText(o.user, BOUNDS.name)))
    return { ok: false, error: `user: a display name, 1 to ${USER_LIMIT} characters, not only spaces or control characters` }
  if (has(o, "login") && (typeof o.login !== "string" || !new RegExp(LOGIN_PATTERN).test(o.login)))
    return { ok: false, error: 'login: a login name ("alex"): lowercase letters, digits, "_", "." and "-", up to 32' }
  if (has(o, "picture") && typeof o.picture !== "boolean") return { ok: false, error: "picture must be true or false" }
  const lock = { ...cur }
  if (has(o, "variant")) lock.variant = o.variant as LockVariant
  if (has(o, "state")) {
    lock.state = o.state as LockState
    // A new state starts from its own text and sample dots unless the call says otherwise.
    lock.message = null
    lock.chars = SAMPLE_CHARS[lock.state]
    lock.checkingMs = SAMPLE_CHECKING_MS
  }
  if (has(o, "chars")) lock.chars = o.chars as number
  if (has(o, "message")) lock.message = o.message as string | null
  if (has(o, "caps")) lock.caps = o.caps as boolean
  if (has(o, "layout")) lock.layout = o.layout as string | null
  if (has(o, "lockoutSeconds")) lock.lockoutSeconds = o.lockoutSeconds as number
  if (has(o, "checkingMs")) lock.checkingMs = o.checkingMs as number
  if (has(o, "output")) lock.output = o.output as LockOutput
  if (has(o, "user")) lock.user = boundText(o.user, BOUNDS.name)
  if (has(o, "login")) lock.login = o.login as string
  if (has(o, "picture")) lock.picture = o.picture as boolean
  return has(o, "open") ? { ok: true, lock, open: o.open as boolean } : { ok: true, lock }
}
