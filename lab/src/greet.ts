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
  /** The keymap's groups: two, so the layout chip shows (brief §1.4: only with more than one); `name` is its tooltip. */
  layouts: [
    { short: "EN", name: "English (US)" },
    { short: "DE", name: "German" },
  ],
  /** The PAM info message the `info` state shows (pam_unix's expiry warning). */
  info: "Warning: your password will expire in 3 days",
  /** The PAM error text the `expired` state shows (pam_unix's). */
  expired: "You are required to change your password immediately (password expired)",
  typed: 9,
  lockoutSeconds: 600,
  otpTyped: "482 9",
} as const

/** The most dots a secret field shows before it scrolls (brief §1.3: left-aligned and scrolling once they do not fit). */
export const MAX_DOTS = 22

// --- untrusted text (dev/design/scootgreet.md, "Security model" and the
// client's bounds): PAM messages, GECOS names and session names come from
// outside the greeter, so each is stripped of control characters and cut to
// a byte bound before anything draws it. No markup is interpreted.

/** At most this many messages show (the newest). */
export const MAX_MESSAGES = 4
/** A message's bound, UTF-8 bytes. */
export const MESSAGE_MAX_BYTES = 512
/** A GECOS full name's, login name's or session name's bound, UTF-8 bytes. */
export const NAME_MAX_BYTES = 128
/** Accepted from an agent for `pam`: entries, and characters each (the bounds above then apply). */
export const PAM_INPUT_MAX = { entries: 16, chars: 4096 } as const

// C0, DEL, C1, and the bidi embedding, override and isolate controls (a
// name or message must not reorder the text around it).
const CONTROLS = /[\u0000-\u001f\u007f-\u009f\u202a-\u202e\u2066-\u2069]/gu
const utf8 = new TextEncoder()

/**
 * Untrusted text made safe to draw: control characters removed, runs of
 * white space collapsed, and cut at a character boundary so its UTF-8 is at
 * most `maxBytes`, with "…" (3 bytes) marking a cut.
 */
export function boundText(text: string, maxBytes: number): string {
  const clean = text.replace(CONTROLS, " ").replace(/\s+/gu, " ").trim()
  if (utf8.encode(clean).length <= maxBytes) return clean
  // Too small for even the ellipsis: nothing fits.
  if (!(maxBytes >= 3)) return ""
  const room = maxBytes - 3
  let out = ""
  let bytes = 0
  for (const ch of clean) {
    const n = utf8.encode(ch).length
    if (bytes + n > room) break
    out += ch
    bytes += n
  }
  return out.trimEnd() + "…"
}

/** A name (GECOS, login, session) bounded for drawing. */
export const boundName = (name: string) => boundText(name, NAME_MAX_BYTES)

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
  /** The lockout's remaining seconds; 0 means it is over. */
  lockoutSeconds: number
  /** PAM messages the `info` state shows, as they arrived (untrusted; bounded on the way to the screen). Null: the sample. */
  pam: string[] | null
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
    pam: null,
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
  /** The layout chip in the focused field's trailing slot (`short`, and `name` for its tooltip), or null with one group. */
  layout: { short: string; name: string } | null
  confirm: GreetConfirm | null
}

const graphemes = new Intl.Segmenter("en", { granularity: "grapheme" })
/** A word's first grapheme (a letter with its combining marks, a flag, a ZWJ sequence), or "". */
const firstGrapheme = (w: string | undefined) => (w ? (graphemes.segment(w)[Symbol.iterator]().next().value?.segment ?? "") : "")

/** Initials: the first grapheme of the full name, two for "First Last"; the login name's first when there is no full name. */
export function initialsOf(user: GreetUser): string {
  const words = boundName(user.full).split(" ").filter(Boolean)
  const s = words.length >= 2 ? firstGrapheme(words[0]) + firstGrapheme(words.at(-1)) : firstGrapheme(words[0]) || firstGrapheme(boundName(user.name))
  return s ? s.toLocaleUpperCase("en") : "?"
}

/**
 * The rows a list shows (brief §1.9): the full name; the login name in its
 * place when the full name is empty, and under it when another listed user
 * has the same full name.
 */
export function userRows(users: readonly GreetUser[], chosen: number): GreetRow[] {
  const fulls = users.map((u) => boundName(u.full))
  return users.map((u, i) => {
    const full = fulls[i]!
    const name = boundName(u.name)
    const shared = full !== "" && fulls.some((o, j) => j !== i && o === full)
    return { name, title: full || name, sub: shared ? name : null, initials: initialsOf(u), chosen: i === chosen }
  })
}

/**
 * The greeter's own lockout text, the same whatever the cause (a wrong
 * password, an unknown user, pam_faillock), so it never tells whether an
 * account exists. Seconds under a minute, else whole minutes rounded up;
 * null once the lockout is over (0 or less), never "in 0 seconds".
 */
export function lockoutText(seconds: number): string | null {
  if (!Number.isFinite(seconds)) return null
  const s = Math.ceil(seconds)
  if (s <= 0) return null
  if (s < 60) return `Too many attempts. Try again in ${s} ${s === 1 ? "second" : "seconds"}.`
  const m = Math.ceil(s / 60)
  return `Too many attempts. Try again in ${m} ${m === 1 ? "minute" : "minutes"}.`
}

/** The lockout text for `ms` left (milliseconds, as the countdown's timer measures it). */
export const lockoutTextMs = (ms: number) => lockoutText(Math.ceil(ms / 1000))

/**
 * How long until the lockout text changes, `ms` before the lockout ends:
 * the next whole second while a minute or less is left, else the next whole
 * minute measured back from the lockout's end (not the clock's minute). Null
 * once it is over. This is the only wake a lockout adds, and only while one
 * is active; at rest the greeter's one wake is the clock's minute tick.
 */
export function lockoutWakeMs(ms: number): number | null {
  if (!Number.isFinite(ms) || ms <= 0) return null
  if (ms <= 60_000) return ms % 1000 || 1000
  return ms % 60_000 || 60_000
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
      // The newest MAX_MESSAGES of what PAM sent (the greeter's own Caps line is added on top).
      for (const text of (s.pam ?? [GREET_SAMPLE.info]).slice(-MAX_MESSAGES)) messages.push({ tone: "info", text })
      break
    case "authenticating":
      fields.push({ ...secret("secret", "Password", GREET_SAMPLE.typed, "busy"), trail: "spinner" })
      messages.push({ tone: "busy", text: "Signing in…" })
      break
    case "error":
      fields.push({ ...secret("secret", "Password", 0, "error"), trail: "alert" })
      messages.push({ tone: "error", text: listed ? "That password didn't work. Try again." : "That username and password didn't match. Try again." })
      break
    case "lockout": {
      // Over (0 s left): the field is live again and the line is gone.
      const text = lockoutText(s.lockoutSeconds)
      fields.push(secret("secret", "Password", 0, text ? "off" : "active"))
      if (text) messages.push({ tone: "error", text })
      break
    }
    case "otp":
      done.push({ label: "Password" })
      fields.push({ id: "otp", label: "Verification code", kind: "visible", text: GREET_SAMPLE.otpTyped, dots: 0, mode: "active", trail: null })
      break
    case "expired":
      done.push({ label: "Current password" })
      fields.push(secret("new", "New password", 11, "off"))
      fields.push(secret("retype", "Retype new password", 4, "active"))
      messages.push({ tone: "info", text: GREET_SAMPLE.expired })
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
  // Untrusted text on its way to the screen: each message bounded (PAM's already cut to the newest MAX_MESSAGES).
  const shown = messages.map((m) => ({ tone: m.tone, text: boundText(m.text, MESSAGE_MAX_BYTES) }))
  return {
    user: listed ? rows[chosenIndex]! : null,
    list: listed ? rows : null,
    done,
    fields,
    messages: shown,
    shake: step === "error",
    session: boundName(GREET_SAMPLE.sessions[clampIndex(s.session, GREET_SAMPLE.sessions.length)]!),
    sessions: GREET_SAMPLE.sessions.map((name, i) => ({ name: boundName(name), chosen: i === clampIndex(s.session, GREET_SAMPLE.sessions.length) })),
    sessionChip: GREET_SAMPLE.sessions.length > 1,
    sessionOpen: s.sessionOpen && !busy,
    layout: GREET_SAMPLE.layouts.length > 1 ? { ...GREET_SAMPLE.layouts[0]! } : null,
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
  pam?: string[] | null
}

const KEYS = ["open", "variant", "state", "users", "user", "caps", "sessionOpen", "session", "confirm", "lockoutSeconds", "pam"] as const

/** The state as setGreeter's options (`step` is `state` there), so it round-trips through setGreeter. */
export function greetOptionsOf(s: GreetState, open: boolean): Required<GreetOptions> {
  return {
    open,
    variant: s.variant,
    state: s.step,
    users: s.users,
    user: s.user,
    caps: s.caps,
    sessionOpen: s.sessionOpen,
    session: s.session,
    confirm: s.confirm,
    lockoutSeconds: s.lockoutSeconds,
    pam: s.pam ? [...s.pam] : null,
  }
}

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
  if (
    o.pam !== undefined &&
    o.pam !== null &&
    (!Array.isArray(o.pam) || o.pam.length > PAM_INPUT_MAX.entries || o.pam.some((m) => typeof m !== "string" || m.length > PAM_INPUT_MAX.chars))
  )
    return { ok: false, error: `pam: null or up to ${PAM_INPUT_MAX.entries} strings of at most ${PAM_INPUT_MAX.chars} characters` }
  if (o.variant !== undefined) s.variant = o.variant as GreetVariant
  if (o.state !== undefined) s.step = o.state as GreetStep
  if (o.users !== undefined) s.users = o.users as GreetUserMode
  if (o.user !== undefined) s.user = o.user as number
  if (o.caps !== undefined) s.caps = o.caps as boolean
  if (o.sessionOpen !== undefined) s.sessionOpen = o.sessionOpen as boolean
  if (o.session !== undefined) s.session = o.session as number
  if (o.confirm !== undefined) s.confirm = o.confirm as GreetConfirm | null
  if (o.lockoutSeconds !== undefined) s.lockoutSeconds = o.lockoutSeconds as number
  if (o.pam !== undefined) s.pam = o.pam === null ? null : [...(o.pam as string[])]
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
    options: "lab.setGreeter({ open, variant, state, users, user, caps, sessionOpen, session, confirm, lockoutSeconds, pam })",
    bounds: { messages: MAX_MESSAGES, messageBytes: MESSAGE_MAX_BYTES, nameBytes: NAME_MAX_BYTES },
  }
}
