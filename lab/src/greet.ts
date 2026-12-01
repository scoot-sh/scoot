// scootgreet's login screen, as the lab mocks it (dev/design/scootgreet.md,
// "What the screen offers"; the UX brief dev/research/input-components-2026-12/
// ux-brief.md, §2 "Greeter in the same grammar" and §4 "Strings"): which
// direction draws it, which step of the greetd/PAM conversation it is in, and
// what that step shows. Pure, so the tests pin every state; the directions
// draw the same view model and differ only in composition.
//
// The greeter is lab-only today (no crates/scootgreet UI yet); fidelity.ts
// names it and every native effect it needs. The widgets (the secret field,
// the user and session pickers, the power confirm, the clock) are
// placeholders for the scootui input components
// (docs/scootbar/backlog/scootui-input-components.md), built from existing
// tokens so the real ones swap in without moving the composition.

/** The directions, the default first (LOOKS.md, "The greeter"). */
export const GREET_VARIANTS = ["editorial", "hero", "card", "column"] as const
export type GreetVariant = (typeof GREET_VARIANTS)[number]
export const DEFAULT_GREET_VARIANT: GreetVariant = "editorial"

export const GREET_VARIANT_TITLES: Record<GreetVariant, string> = {
  editorial: "Editorial (C)",
  hero: "Hero clock (B)",
  card: "Calm card (A)",
  column: "First column",
}

/**
 * The conversation's steps (scootgreet.md, "Conversation state machine"):
 * idle (nothing typed: the field at rest), typing, authenticating (a request
 * in flight), error (an auth_error: the buffer zeroed, shake, message),
 * lockout (too many attempts), info (a PAM info message over a live prompt),
 * otp (a second, visible prompt after the password), expired (pam_unix's
 * expired-password change: new, then retype).
 */
export const GREET_STATES = ["idle", "typing", "authenticating", "error", "lockout", "info", "otp", "expired"] as const
export type GreetStep = (typeof GREET_STATES)[number]

/** "typed": no user list (the default: nothing enumerates /etc/passwd); "list": the config's `users`. */
export const GREET_USER_MODES = ["typed", "list"] as const
export type GreetUserMode = (typeof GREET_USER_MODES)[number]

export const GREET_POWER = ["suspend", "restart", "poweroff"] as const
export type GreetPower = (typeof GREET_POWER)[number]
/** The two actions that confirm; Suspend never does (harmless, instantly reversible). */
export const GREET_CONFIRMS = ["restart", "poweroff"] as const
export type GreetConfirm = (typeof GREET_CONFIRMS)[number]
/** Button labels, tooltips and focus labels (brief §4: "Restart", never "Reboot"). */
export const POWER_LABEL: Record<GreetPower, string> = { suspend: "Suspend", restart: "Restart", poweroff: "Shut down" }
/** The inline confirm's question. */
export const CONFIRM_TEXT: Record<GreetConfirm, string> = { restart: "Restart now?", poweroff: "Shut down now?" }

export interface GreetUser {
  /** The login name. */
  name: string
  /** GECOS's first field; empty when the account has none. */
  full: string
}

/**
 * The sample world the mock shows: invented names only. The config's short
 * list includes two users who share a full name and one with none, so the
 * naming rule shows.
 */
export const GREET_SAMPLE = {
  host: "scoot-m2",
  users: [
    { name: "alex", full: "Alex Rivera" },
    { name: "sam", full: "Sam Okafor" },
    { name: "sokafor", full: "Sam Okafor" },
    { name: "build", full: "" },
  ] as readonly GreetUser[],
  typedUser: "alex",
  sessions: ["scoot", "niri", "Sway"],
  /** The keymap's groups: two, so the layout chip shows (brief §1.4: only with more than one). */
  layouts: ["EN", "DE"],
  typed: 9,
  lockoutSeconds: 600,
  otpTyped: "482 9",
} as const

/** The most dots a secret field shows before it scrolls (brief §1.3: left-aligned and scrolling once they do not fit). */
export const MAX_DOTS = 22

export interface GreetState {
  variant: GreetVariant
  step: GreetStep
  users: GreetUserMode
  /** Which listed user is chosen (list mode). */
  user: number
  /** Caps Lock is on. */
  caps: boolean
  /** The session popup is open. */
  sessionOpen: boolean
  /** Which session is chosen. */
  session: number
  /** Restart or Shut down waiting for its inline confirm, or null. */
  confirm: GreetConfirm | null
  /** The lockout's remaining seconds. */
  lockoutSeconds: number
}

export function defaultGreet(): GreetState {
  return {
    variant: DEFAULT_GREET_VARIANT,
    step: "idle",
    users: "typed",
    user: 0,
    caps: false,
    sessionOpen: false,
    session: 0,
    confirm: null,
    lockoutSeconds: GREET_SAMPLE.lockoutSeconds,
  }
}

/** A field the form shows. */
export interface GreetField {
  id: "user" | "secret" | "otp" | "new" | "retype"
  /** The placeholder: PAM's prompt with the trailing ": " stripped. */
  label: string
  kind: "visible" | "secret"
  /** Visible text, or null when empty (the placeholder shows). */
  text: string | null
  /** Dots to draw (secret only), at most MAX_DOTS. */
  dots: number
  /** "rest": quiet, 40 % fill, no ring (brief §1.3); "active": full fill and the ring; "error": the ring in urgent; "busy": the ring in dim; "off": not live. */
  mode: "rest" | "active" | "error" | "busy" | "off"
  /** What the trailing slot shows: the Caps Lock glyph, the failure "!", the spinner, or nothing. */
  trail: "caps" | "alert" | "spinner" | null
}

/** A finished step of a multi-prompt conversation, shown as a quiet check row. */
export interface GreetDone {
  label: string
}

/** One message row. Failure text is foreground, not urgent (brief §1.5): the field's ring carries the color. */
export interface GreetMessage {
  tone: "info" | "error" | "busy" | "caps"
  text: string
}

export interface GreetRow {
  name: string
  /** The name line: the full name, else the login name. */
  title: string
  /** The login name under it, only when two users share the full name. */
  sub: string | null
  initials: string
  chosen: boolean
}

export interface GreetView {
  /** The chosen user (list mode), drawn as avatar + name above the field. */
  user: GreetRow | null
  /** The config's list (list mode only); the direction draws "Other…" after it. Null when nothing is listed. */
  list: GreetRow[] | null
  done: GreetDone[]
  fields: GreetField[]
  /** The message rows under the field: Caps Lock first, then the conversation's line. */
  messages: GreetMessage[]
  /** The error shake plays once (reduced motion: none). */
  shake: boolean
  session: string
  sessions: { name: string; chosen: boolean }[]
  /** The session chip shows only when more than one session is installed. */
  sessionChip: boolean
  sessionOpen: boolean
  /** The layout chip in the focused field's trailing slot, or null with one group. */
  layout: string | null
  confirm: GreetConfirm | null
}

/** Initials: the first grapheme of the full name, two for "First Last"; the login name's first when there is no full name. */
export function initialsOf(user: GreetUser): string {
  const words = user.full.trim().split(/\s+/).filter(Boolean)
  const first = (w: string | undefined) => (w ? ([...w][0] ?? "") : "")
  const s = words.length >= 2 ? first(words[0]) + first(words.at(-1)) : first(words[0]) || first(user.name.trim())
  return s ? s.toLocaleUpperCase("en") : "?"
}

/**
 * The rows a list shows (brief §1.9): the full name; the login name in its
 * place when the full name is empty, and under it when another listed user
 * has the same full name.
 */
export function userRows(users: readonly GreetUser[], chosen: number): GreetRow[] {
  return users.map((u, i) => {
    const full = u.full.trim()
    const shared = full !== "" && users.some((o, j) => j !== i && o.full.trim() === full)
    return { name: u.name, title: full || u.name, sub: shared ? u.name : null, initials: initialsOf(u), chosen: i === chosen }
  })
}

/** "Try again in N seconds/minutes." as scoot formats a lockout itself (brief §4); minutes round up. */
export function lockoutText(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds))
  if (s < 60) return `Too many attempts. Try again in ${s} ${s === 1 ? "second" : "seconds"}.`
  const m = Math.ceil(s / 60)
  return `Too many attempts. Try again in ${m} ${m === 1 ? "minute" : "minutes"}.`
}

const clampIndex = (i: number, n: number) => Math.max(0, Math.min(n - 1, i))

const secret = (id: GreetField["id"], label: string, dots: number, mode: GreetField["mode"]): GreetField => ({
  id,
  label,
  kind: "secret",
  text: null,
  dots: Math.max(0, Math.min(MAX_DOTS, Math.floor(dots))),
  mode,
  trail: null,
})

/** What a state shows. Every direction draws this, nothing else. */
export function greetView(s: GreetState): GreetView {
  const listed = s.users === "list"
  const users = GREET_SAMPLE.users
  const chosenIndex = clampIndex(s.user, users.length)
  const rows = userRows(users, chosenIndex)
  const step = s.step
  const fields: GreetField[] = []
  const done: GreetDone[] = []
  const messages: GreetMessage[] = []
  // Typed mode: the name is its own field (Username, brief §4) until
  // create_session; then it stays, filled and quiet, above the prompt.
  if (!listed)
    fields.push({
      id: "user",
      label: "Username",
      kind: "visible",
      text: step === "idle" ? null : GREET_SAMPLE.typedUser,
      dots: 0,
      mode: step === "idle" ? "active" : "off",
      trail: null,
    })
  switch (step) {
    case "idle":
      // Listed: the preselected user's field is focused at rest; typed: the username takes focus.
      fields.push(secret("secret", "Password", 0, "rest"))
      break
    case "typing":
      fields.push(secret("secret", "Password", GREET_SAMPLE.typed, "active"))
      break
    case "info":
      fields.push(secret("secret", "Password", 0, "active"))
      messages.push({ tone: "info", text: "Warning: your password will expire in 3 days" })
      break
    case "authenticating":
      fields.push({ ...secret("secret", "Password", GREET_SAMPLE.typed, "busy"), trail: "spinner" })
      messages.push({ tone: "busy", text: "Signing in…" })
      break
    case "error":
      fields.push({ ...secret("secret", "Password", 0, "error"), trail: "alert" })
      messages.push({ tone: "error", text: listed ? "That password didn't work. Try again." : "That username and password didn't match. Try again." })
      break
    case "lockout":
      fields.push(secret("secret", "Password", 0, "off"))
      messages.push({ tone: "error", text: lockoutText(s.lockoutSeconds) })
      break
    case "otp":
      done.push({ label: "Password" })
      fields.push({ id: "otp", label: "Verification code", kind: "visible", text: GREET_SAMPLE.otpTyped, dots: 0, mode: "active", trail: null })
      break
    case "expired":
      done.push({ label: "Current password" })
      fields.push(secret("new", "New password", 11, "off"))
      fields.push(secret("retype", "Retype new password", 4, "active"))
      messages.push({ tone: "info", text: "You are required to change your password immediately (password expired)" })
      break
  }
  // Caps Lock: the glyph in the focused secret field's trailing slot and the
  // line under it, only while a secret field is focused (brief §1.4).
  const live = fields.find((f) => f.kind === "secret" && (f.mode === "active" || f.mode === "rest" || f.mode === "error") && (listed || step !== "idle"))
  if (s.caps && live) {
    if (!live.trail) live.trail = "caps"
    messages.unshift({ tone: "caps", text: "Caps Lock is on" })
  }
  const busy = step === "authenticating"
  return {
    user: listed ? rows[chosenIndex]! : null,
    list: listed ? rows : null,
    done,
    fields,
    messages,
    shake: step === "error",
    session: GREET_SAMPLE.sessions[clampIndex(s.session, GREET_SAMPLE.sessions.length)]!,
    sessions: GREET_SAMPLE.sessions.map((name, i) => ({ name, chosen: i === clampIndex(s.session, GREET_SAMPLE.sessions.length) })),
    sessionChip: GREET_SAMPLE.sessions.length > 1,
    sessionOpen: s.sessionOpen && !busy,
    layout: GREET_SAMPLE.layouts.length > 1 ? GREET_SAMPLE.layouts[0]! : null,
    confirm: s.confirm,
  }
}

const has = <T extends string>(list: readonly T[], v: unknown): v is T => typeof v === "string" && (list as readonly string[]).includes(v)
const isIndex = (v: unknown, n: number): v is number => typeof v === "number" && Number.isInteger(v) && v >= 0 && v < n

/** Options `lab.setGreeter` takes; every key optional. */
export interface GreetOptions {
  open?: boolean
  variant?: GreetVariant
  state?: GreetStep
  users?: GreetUserMode
  user?: number
  caps?: boolean
  sessionOpen?: boolean
  session?: number
  confirm?: GreetConfirm | null
  lockoutSeconds?: number
}

const KEYS = ["open", "variant", "state", "users", "user", "caps", "sessionOpen", "session", "confirm", "lockoutSeconds"] as const

/**
 * Check `opts` and apply it to `s`; on any bad key nothing changes, so an
 * agent's half-right call never leaves a mixed state.
 */
export function applyGreetOptions(s: GreetState, opts: unknown): { ok: true } | { ok: false; error: string } {
  if (typeof opts !== "object" || opts === null || Array.isArray(opts)) return { ok: false, error: "takes an object" }
  const o = opts as Record<string, unknown>
  const unknown = Object.keys(o).find((k) => !(KEYS as readonly string[]).includes(k))
  if (unknown !== undefined) return { ok: false, error: `unknown key ${JSON.stringify(unknown.slice(0, 40))}; keys: ${KEYS.join(", ")}` }
  if (o.open !== undefined && typeof o.open !== "boolean") return { ok: false, error: "open must be true or false" }
  if (o.variant !== undefined && !has(GREET_VARIANTS, o.variant)) return { ok: false, error: `variant: ${GREET_VARIANTS.join(", ")}` }
  if (o.state !== undefined && !has(GREET_STATES, o.state)) return { ok: false, error: `state: ${GREET_STATES.join(", ")}` }
  if (o.users !== undefined && !has(GREET_USER_MODES, o.users)) return { ok: false, error: `users: ${GREET_USER_MODES.join(", ")}` }
  if (o.user !== undefined && !isIndex(o.user, GREET_SAMPLE.users.length)) return { ok: false, error: `user: a whole number 0 to ${GREET_SAMPLE.users.length - 1}` }
  if (o.caps !== undefined && typeof o.caps !== "boolean") return { ok: false, error: "caps must be true or false" }
  if (o.sessionOpen !== undefined && typeof o.sessionOpen !== "boolean") return { ok: false, error: "sessionOpen must be true or false" }
  if (o.session !== undefined && !isIndex(o.session, GREET_SAMPLE.sessions.length)) return { ok: false, error: `session: a whole number 0 to ${GREET_SAMPLE.sessions.length - 1}` }
  if (o.confirm !== undefined && o.confirm !== null && !has(GREET_CONFIRMS, o.confirm))
    return { ok: false, error: `confirm: ${GREET_CONFIRMS.join(", ")} or null (Suspend has no confirm)` }
  if (o.lockoutSeconds !== undefined && !isIndex(o.lockoutSeconds, 86401)) return { ok: false, error: "lockoutSeconds: a whole number 0 to 86400" }
  if (o.variant !== undefined) s.variant = o.variant as GreetVariant
  if (o.state !== undefined) s.step = o.state as GreetStep
  if (o.users !== undefined) s.users = o.users as GreetUserMode
  if (o.user !== undefined) s.user = o.user as number
  if (o.caps !== undefined) s.caps = o.caps as boolean
  if (o.sessionOpen !== undefined) s.sessionOpen = o.sessionOpen as boolean
  if (o.session !== undefined) s.session = o.session as number
  if (o.confirm !== undefined) s.confirm = o.confirm as GreetConfirm | null
  if (o.lockoutSeconds !== undefined) s.lockoutSeconds = o.lockoutSeconds as number
  return { ok: true }
}

/** What `lab.describeGreeter()` returns: every option and its values, for an agent. */
export function describeGreeter() {
  return {
    variants: GREET_VARIANTS.map((v) => ({ name: v, title: GREET_VARIANT_TITLES[v], default: v === DEFAULT_GREET_VARIANT })),
    states: [...GREET_STATES],
    users: [...GREET_USER_MODES],
    listedUsers: GREET_SAMPLE.users.map((u) => u.name),
    sessions: [...GREET_SAMPLE.sessions],
    power: [...GREET_POWER],
    confirms: [...GREET_CONFIRMS],
    options: "lab.setGreeter({ open, variant, state, users, user, caps, sessionOpen, session, confirm, lockoutSeconds })",
  }
}
