// scootgreet's login screen, as the lab mocks it (https://linear.app/yackey-labs/document/scootgreet-design-def78e92022a,
// "What the screen offers"; the UX brief
// https://linear.app/yackey-labs/document/lock-screen-and-greeter-ux-brief-for-the-scootui-input-components-d8bf3b337bdf, §2 "Greeter in the same grammar" and §4 "Strings"): which
// direction draws it, which step of the greetd/PAM conversation it is in, and
// what that step shows. Pure, so the tests pin every state; the directions
// draw the same view model and differ only in composition.
//
// The greeter is lab-only today (no crates/scootgreet UI yet); fidelity.ts
// names it and every native effect it needs. The widgets (the secret field,
// the user and session pickers, the power confirm, the clock) are
// placeholders for the scootui input components
// (https://linear.app/yackey-labs/issue/YAC-538), built from existing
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
 * The field's own states, the names the lock screen and the scootui secret
 * field share (canonical across the auth kit): idle (nothing typed, at
 * rest), typing, checking (a request in flight), failed (an auth_error: the
 * buffer zeroed, shake), lockout (the greeter's backoff), disabled (a
 * finished prompt, such as the typed name once the conversation started).
 */
export const FIELD_STATES = ["idle", "typing", "checking", "failed", "lockout", "disabled"] as const
export type FieldState = (typeof FIELD_STATES)[number]

/**
 * Scenario presets for agents and the UI: points in the greetd/PAM
 * conversation (https://linear.app/yackey-labs/document/scootgreet-design-def78e92022a, "Conversation state machine"), each mapped
 * onto the field's states, its `echo` and `prompt`, and the message lines:
 * the six field states, plus info (a PAM info MessageLine while the field is
 * idle), otp (the same field with echo on and the prompt "Verification
 * code") and expired (the same field with the prompt "Retype new password"
 * and an info MessageLine with PAM's text).
 */
export const GREET_SCENARIOS = ["idle", "typing", "checking", "failed", "lockout", "info", "otp", "expired"] as const
export type GreetScenario = (typeof GREET_SCENARIOS)[number]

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

// --- untrusted text (https://linear.app/yackey-labs/document/scootgreet-design-def78e92022a, "Security model" and the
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
  scenario: GreetScenario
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
  /** PAM messages the `info` scenario shows, as they arrived (untrusted; bounded on the way to the screen). Null: the sample. */
  pam: string[] | null
}

export function defaultGreet(): GreetState {
  return {
    variant: DEFAULT_GREET_VARIANT,
    scenario: "idle",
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

/**
 * A field the form shows, with the auth kit's props: `state`, `echo` (a PAM
 * visible prompt: the typed name, an OTP) and `prompt` (PAM's prompt with
 * the trailing ": " stripped, the placeholder). What draws follows from them
 * (brief §1.3-1.6): idle is quiet (40 % fill, no ring); typing has the
 * accent ring; failed rings `urgent` with "!" in the trailing slot; checking
 * rings `dim` with the spinner; lockout and disabled are not live.
 */
export interface GreetField {
  /** "user": the typed name (typed mode only); "secret": the conversation's prompt, one field whatever PAM asks. */
  id: "user" | "secret"
  prompt: string
  echo: boolean
  state: FieldState
  /** Keyboard focus is here (the caret shows; Caps Lock reports only to a focused, non-echo field). */
  focused: boolean
  /** The echoed text, or null when empty (the prompt shows). Echo only. */
  text: string | null
  /** Dots to draw (not echoed), at most MAX_DOTS. */
  dots: number
  /** Caps Lock is on and this field shows it (the glyph in its trailing slot). */
  caps: boolean
}

/** A finished step of a multi-prompt conversation, shown as a quiet check row. */
export interface GreetDone {
  label: string
}

/**
 * One MessageLine under the field, the auth kit's kinds: info (PAM's info
 * text), error (a failure), lockout (the greeter's countdown). Drawn in
 * `foreground`, never `urgent` (brief §1.5): the field's ring carries color.
 */
export interface MessageLine {
  kind: "info" | "error" | "lockout"
  text: string
}

/** The greeter's own lines, derived from the field (not MessageLines): Caps Lock and the busy text (brief §4). */
export const CAPS_TEXT = "Caps Lock is on"
export const CHECKING_TEXT = "Signing in…"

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
  /** The field's derived lines, shown first: Caps Lock, then "Signing in…" while checking. */
  hints: string[]
  /** The conversation's MessageLines, bounded (untrusted text). */
  messages: MessageLine[]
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

const dotsOf = (n: number) => Math.max(0, Math.min(MAX_DOTS, Math.floor(n)))
const field = (id: GreetField["id"], prompt: string, state: FieldState, focused: boolean, rest: Partial<GreetField> = {}): GreetField => ({
  id,
  prompt,
  echo: false,
  state,
  focused,
  text: null,
  dots: 0,
  caps: false,
  ...rest,
})

/** What a scenario shows. Every direction draws this, nothing else. */
export function greetView(s: GreetState): GreetView {
  const listed = s.users === "list"
  const users = GREET_SAMPLE.users
  const chosenIndex = clampIndex(s.user, users.length)
  const rows = userRows(users, chosenIndex)
  const sc = s.scenario
  const fields: GreetField[] = []
  const done: GreetDone[] = []
  const messages: MessageLine[] = []
  // Typed mode: the name is its own echoed field ("Username", brief §4),
  // focused at idle; once the conversation starts it stays, filled and disabled.
  if (!listed)
    fields.push(
      sc === "idle" ? field("user", "Username", "idle", true, { echo: true }) : field("user", "Username", "disabled", false, { echo: true, text: GREET_SAMPLE.typedUser }),
    )
  // Listed: the preselected user's prompt has focus at once; typed: after the name.
  const focusPrompt = listed || sc !== "idle"
  switch (sc) {
    case "idle":
      fields.push(field("secret", "Password", "idle", focusPrompt))
      break
    case "typing":
      fields.push(field("secret", "Password", "typing", true, { dots: dotsOf(GREET_SAMPLE.typed) }))
      break
    case "info":
      // An info MessageLine while the field stays idle: the newest MAX_MESSAGES of what PAM sent.
      fields.push(field("secret", "Password", "idle", true))
      for (const text of (s.pam ?? [GREET_SAMPLE.info]).slice(-MAX_MESSAGES)) messages.push({ kind: "info", text })
      break
    case "checking":
      fields.push(field("secret", "Password", "checking", true, { dots: dotsOf(GREET_SAMPLE.typed) }))
      break
    case "failed":
      fields.push(field("secret", "Password", "failed", true))
      messages.push({ kind: "error", text: listed ? "That password didn't work. Try again." : "That username and password didn't match. Try again." })
      break
    case "lockout": {
      // Over (0 s left): the field is idle and focused again and the line is gone.
      const text = lockoutText(s.lockoutSeconds)
      fields.push(field("secret", "Password", text ? "lockout" : "idle", !text))
      if (text) messages.push({ kind: "lockout", text })
      break
    }
    case "otp":
      // The same field, echoed (a PAM visible prompt), with PAM's prompt.
      done.push({ label: "Password" })
      fields.push(field("secret", "Verification code", "typing", true, { echo: true, text: GREET_SAMPLE.otpTyped }))
      break
    case "expired":
      // The same field with another prompt, plus PAM's text as an info line.
      done.push({ label: "Current password" }, { label: "New password" })
      fields.push(field("secret", "Retype new password", "typing", true, { dots: dotsOf(4) }))
      messages.push({ kind: "info", text: GREET_SAMPLE.expired })
      break
  }
  const prompt = fields.find((f) => f.id === "secret")!
  // Caps Lock reports to a focused, non-echoed field that takes input (brief §1.4).
  prompt.caps = s.caps && prompt.focused && !prompt.echo && (prompt.state === "idle" || prompt.state === "typing" || prompt.state === "failed")
  const checking = prompt.state === "checking"
  const hints = [...(prompt.caps ? [CAPS_TEXT] : []), ...(checking ? [CHECKING_TEXT] : [])]
  return {
    user: listed ? rows[chosenIndex]! : null,
    list: listed ? rows : null,
    done,
    fields,
    hints,
    // Untrusted text on its way to the screen: each line bounded (PAM's already cut to the newest MAX_MESSAGES).
    messages: messages.map((m) => ({ kind: m.kind, text: boundText(m.text, MESSAGE_MAX_BYTES) })),
    shake: prompt.state === "failed",
    session: boundName(GREET_SAMPLE.sessions[clampIndex(s.session, GREET_SAMPLE.sessions.length)]!),
    sessions: GREET_SAMPLE.sessions.map((name, i) => ({ name: boundName(name), chosen: i === clampIndex(s.session, GREET_SAMPLE.sessions.length) })),
    sessionChip: GREET_SAMPLE.sessions.length > 1,
    sessionOpen: s.sessionOpen && !checking,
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
  scenario?: GreetScenario
  users?: GreetUserMode
  user?: number
  caps?: boolean
  sessionOpen?: boolean
  session?: number
  confirm?: GreetConfirm | null
  lockoutSeconds?: number
  pam?: string[] | null
}

const KEYS = ["open", "variant", "scenario", "users", "user", "caps", "sessionOpen", "session", "confirm", "lockoutSeconds", "pam"] as const

/** The state as setGreeter's options, under the same keys, so it round-trips through setGreeter. */
export function greetOptionsOf(s: GreetState, open: boolean): Required<GreetOptions> {
  return {
    open,
    variant: s.variant,
    scenario: s.scenario,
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
  if (o.scenario !== undefined && !has(GREET_SCENARIOS, o.scenario)) return { ok: false, error: `scenario: ${GREET_SCENARIOS.join(", ")}` }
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
  if (o.scenario !== undefined) s.scenario = o.scenario as GreetScenario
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
    scenarios: [...GREET_SCENARIOS],
    fieldStates: [...FIELD_STATES],
    users: [...GREET_USER_MODES],
    listedUsers: GREET_SAMPLE.users.map((u) => u.name),
    sessions: [...GREET_SAMPLE.sessions],
    power: [...GREET_POWER],
    confirms: [...GREET_CONFIRMS],
    options: "lab.setGreeter({ open, variant, scenario, users, user, caps, sessionOpen, session, confirm, lockoutSeconds, pam })",
    bounds: { messages: MAX_MESSAGES, messageBytes: MESSAGE_MAX_BYTES, nameBytes: NAME_MAX_BYTES },
  }
}
