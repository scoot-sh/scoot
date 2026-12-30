// scootgreet's login screen, as the lab mocks it (https://linear.app/yackey-labs/document/scootgreet-design-def78e92022a,
// "What the screen offers"; the UX brief
// https://linear.app/yackey-labs/document/lock-screen-and-greeter-ux-brief-for-the-scootui-input-components-d8bf3b337bdf, §2 "Greeter in the same grammar" and §4 "Strings"): which
// direction draws it, which step of the greetd/PAM conversation it is in, and
// what that step shows. Pure, so the tests pin every state; the directions
// draw the same view model and differ only in composition.
//
// What ships (src/scoot-greet) is the lock screen's card, one step at a
// time: scene/greet/login.ts maps these scenarios onto it. This view is the
// rest, lab-only (fidelity/gaps/greeter.ts). The widgets are the auth
// kit's (src/scene/auth/: the password field and its message row, the user
// and session pickers, the power row, the clock), the same components the
// lock screen draws, and the text rules are the kit's too: one sanitizer
// (scene/auth/text.ts boundText) and one lockout line (tokens/auth.ts).

import { lockoutText } from "./tokens/auth"
import { boundText, BOUNDS, GREET_MAX_MESSAGES } from "./scene/auth/text"
import { OTHER_USER, type PowerAction } from "./scene/auth/types"
import { userRows as pickerRows } from "./scene/auth/user-rows"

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
 * and an info MessageLine with PAM's text), fingerprint (the field
 * closed while PAM waits for a finger, with PAM's text), and going-back
 * (another person picked, or Shift+Tab or Escape pressed, while checking: an
 * info line says that login is given up once the check is done, in place of the busy line),
 * and going-back-finger (the same while PAM waits for a finger: PAM's text,
 * then that line, in place of the hint to wait to type the password).
 */
export const GREET_SCENARIOS = ["idle", "typing", "checking", "failed", "lockout", "info", "otp", "expired", "fingerprint", "going-back", "going-back-finger"] as const
export type GreetScenario = (typeof GREET_SCENARIOS)[number]

/** greet.toml's `user-list`: "list" (the default, as natively) lists the machine's people; "typed" is `user-list = false` (and a machine with nobody to list): a Username field, nobody listed or named. */
export const GREET_USER_MODES = ["typed", "list"] as const
export type GreetUserMode = (typeof GREET_USER_MODES)[number]

export const GREET_POWER = ["suspend", "restart", "poweroff"] as const
export type GreetPower = (typeof GREET_POWER)[number]
/** The actions that confirm: all three. On a login screen focus reaches the row by Tab from the field, so a Tab then Enter from habit must land on a Cancel, never on an action. */
export const GREET_CONFIRMS = ["suspend", "restart", "poweroff"] as const
export type GreetConfirm = (typeof GREET_CONFIRMS)[number]
/** Button labels, tooltips and focus labels (brief §4: "Restart", never "Reboot"). */
export const POWER_LABEL: Record<GreetPower, string> = { suspend: "Suspend", restart: "Restart", poweroff: "Shut down" }
/** What the row says under itself when logind refuses an action because another session holds an inhibitor (scootgreet's screen/power.rs `refusal`). */
export const POWER_REFUSED: Record<GreetPower, string> = {
  suspend: "Can't suspend right now. Another session is blocking it.",
  restart: "Can't restart right now. Another session is blocking it.",
  poweroff: "Can't shut down right now. Another session is blocking it.",
}
/** The inline confirm's question. */
export const CONFIRM_TEXT: Record<GreetConfirm, string> = { suspend: "Suspend now?", restart: "Restart now?", poweroff: "Shut down now?" }

/** The greeter's confirm as the kit's PowerActions arms it ("poweroff" is the kit's "shutdown"). */
export const armedOf = (c: GreetConfirm | null): PowerAction | null => (c === "poweroff" ? "shutdown" : c)
/** The kit's armed action as the greeter's confirm. */
export const confirmOf = (a: PowerAction | null): GreetConfirm | null => (a === "shutdown" ? "poweroff" : a)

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
  /** The PAM text the `fingerprint` state shows (pam_fprintd's). */
  finger: "Place your finger on the fingerprint reader",
  typed: 9,
  lockoutSeconds: 600,
  otpTyped: "482 9",
} as const

/**
 * The lab's fixed clock ("9:06 pm", state.clock) as the moment the kit's
 * Clock draws: the sample day, Tuesday, December 1, so captures are
 * reproducible. Null (a live clock, or text that is not a time) draws the
 * live minute.
 */
export function greetNow(clock: string | null): Date | null {
  const m = clock === null ? null : /^\s*(\d{1,2}):(\d{2})\s*([ap])?\.?\s?m?\.?\s*$/i.exec(clock)
  if (!m) return null
  let h = Number(m[1])
  const min = Number(m[2])
  if (min > 59 || h > 23 || (m[3] && (h < 1 || h > 12))) return null
  if (m[3]) h = (h % 12) + (m[3].toLowerCase() === "p" ? 12 : 0)
  return new Date(2026, 11, 1, h, min)
}

/** The most dots a secret field shows before it scrolls (brief §1.3: left-aligned and scrolling once they do not fit). */
export const MAX_DOTS = 22

// --- untrusted text (https://linear.app/yackey-labs/document/scootgreet-design-def78e92022a, "Security model" and the
// client's bounds): PAM messages, GECOS names and session names come from
// outside the greeter, so each goes through the kit's shared boundText
// (scene/auth/text.ts, the twin of scootui::bound_text) before anything
// draws it: messages at BOUNDS.greeterMessage (512 bytes), names at
// BOUNDS.name (128 bytes), the newest GREET_MAX_MESSAGES (4) messages. No
// markup is interpreted.

/** Accepted from an agent for `pam`: entries, and characters each (the bounds above then apply). */
export const PAM_INPUT_MAX = { entries: 16, chars: 4096 } as const

const boundName = (name: string) => boundText(name, BOUNDS.name)

export interface GreetState {
  variant: GreetVariant
  scenario: GreetScenario
  users: GreetUserMode
  /** The chosen listed user's raw login (list mode), or OTHER_USER for "Other…": the identity, never the display name. */
  user: string
  /** Caps Lock is on. */
  caps: boolean
  /** The session popup is open. */
  sessionOpen: boolean
  /** Which session is chosen. */
  session: number
  /** Restart or Shut down waiting for its inline confirm, or null. */
  confirm: GreetConfirm | null
  /** The action logind last refused, said under the row, or null. */
  refused: GreetPower | null
  /** The lockout's remaining seconds; 0 means it is over. */
  lockoutSeconds: number
  /** PAM messages the `info` scenario shows, as they arrived (untrusted; bounded on the way to the screen). Null: the sample. */
  pam: string[] | null
}

export function defaultGreet(): GreetState {
  return {
    variant: DEFAULT_GREET_VARIANT,
    scenario: "idle",
    users: "list",
    user: GREET_SAMPLE.users[0]!.name,
    caps: false,
    sessionOpen: false,
    session: 0,
    confirm: null,
    refused: null,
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
/** Shift+Tab or Escape pressed while PAM checks: that login is given up once it is done (flow.blood `GOING_BACK`). */
export const GOING_BACK_TEXT = "Going back once this check is done."

export interface GreetRow {
  /** The raw login: the row's identity. */
  login: string
  /** The login, bounded for display. */
  name: string
  /** The name line: the full name, else the login name. */
  title: string
  /** The login line under it (the user picker's: the login revealed), only when the row looks like another user's name or login, or Other…. */
  sub: string | null
  initials: string
  chosen: boolean
}

export interface GreetView {
  /**
   * The name is typed, not picked: no list, or "Other…" chosen from one.
   * Such a name is not known to exist, so a failure names the username too
   * and a lockout shows only the greeter's own line. Decided by how the user
   * was chosen, never by how many are listed.
   */
  typed: boolean
  /** The chosen login in list mode (OTHER_USER for "Other…"), else null. */
  chosen: string | null
  /** The chosen listed user (list mode, not Other…), drawn as avatar + name above the field. */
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
 * The rows a list shows (brief §1.9): the user picker's own rows
 * (scene/auth/user-rows.ts, the twin of scootui's UserPicker::set_users),
 * so the title is the full name, or the login where it draws nothing, and
 * the login line shows under it when it looks like another user's name or
 * login, or Other….
 */
export function userRows(users: readonly GreetUser[], chosen: string | null): GreetRow[] {
  // One row per login: a repeated login is dropped, the first wins.
  const byLogin = new Map<string, GreetUser>()
  for (const u of users) if (!byLogin.has(u.name)) byLogin.set(u.name, u)
  return pickerRows(users.map((u) => ({ user: u.name, name: u.full }))).map(({ user, title, sub }) => {
    const u = byLogin.get(user)!
    return { login: u.name, name: boundName(u.name), title, sub: sub || null, initials: initialsOf(u), chosen: u.name === chosen }
  })
}

/**
 * The greeter's own lockout line for `ms` left (milliseconds, as its
 * countdown's timer measures it): the kit's text (tokens/auth.ts
 * lockoutText), the same whatever the cause (a wrong password, an unknown
 * user, pam_faillock), so it never tells whether an account exists.
 * Seconds under a minute, else whole minutes rounded up; once it is over,
 * "You can try again now.", never "in 0 seconds".
 */
export const lockoutTextMs = (ms: number) => lockoutText(Number.isFinite(ms) ? Math.ceil(ms / 1000) : 0)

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
const isListed = (login: unknown): login is string => typeof login === "string" && GREET_SAMPLE.users.some((u) => u.name === login)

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
  const chosen = listed ? (s.user === OTHER_USER || isListed(s.user) ? s.user : GREET_SAMPLE.users[0]!.name) : null
  // How the user was chosen, never how many are listed: no list, or Other….
  const typed = !listed || chosen === OTHER_USER
  const rows = userRows(GREET_SAMPLE.users, chosen)
  const sc = s.scenario
  const fields: GreetField[] = []
  const done: GreetDone[] = []
  const messages: MessageLine[] = []
  // A typed name is its own echoed field ("Username", brief §4), focused at
  // idle; once the conversation starts it stays, filled and disabled.
  if (typed)
    fields.push(
      sc === "idle" ? field("user", "Username", "idle", true, { echo: true }) : field("user", "Username", "disabled", false, { echo: true, text: GREET_SAMPLE.typedUser }),
    )
  // A picked user's prompt has focus at once; a typed name's after the name.
  const focusPrompt = !typed || sc !== "idle"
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
      for (const text of (s.pam ?? [GREET_SAMPLE.info]).slice(-GREET_MAX_MESSAGES)) messages.push({ kind: "info", text })
      break
    case "checking":
      fields.push(field("secret", "Password", "checking", true, { dots: dotsOf(GREET_SAMPLE.typed) }))
      break
    case "failed":
      fields.push(field("secret", "Password", "failed", true))
      messages.push({ kind: "error", text: typed ? "Wrong username or password. Try again." : "That password didn't work. Try again." })
      break
    case "lockout": {
      // The greeter's own backoff, whatever the cause: its countdown, never
      // PAM's text (which, for a typed name, would confirm the account).
      // Over (0 s left): the field is idle and focused again, and the row
      // says so until the next key, as on the lock screen.
      const over = !(s.lockoutSeconds > 0)
      fields.push(field("secret", "Password", over ? "idle" : "lockout", over))
      messages.push(over ? { kind: "info", text: lockoutText(0) } : { kind: "lockout", text: lockoutText(s.lockoutSeconds) })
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
    case "fingerprint":
      // PAM waits for a finger and reads nothing typed.
      fields.push(field("secret", "Password", "disabled", false))
      messages.push({ kind: "info", text: GREET_SAMPLE.finger })
      break
    case "going-back":
      // A back pressed while PAM checks waits for its answer, and says so.
      fields.push(field("secret", "Password", "checking", true, { dots: dotsOf(GREET_SAMPLE.typed) }))
      messages.push({ kind: "info", text: GOING_BACK_TEXT })
      break
    case "going-back-finger":
      // The same while PAM waits for a finger: its text stays, the line after it.
      fields.push(field("secret", "Password", "disabled", false))
      messages.push({ kind: "info", text: `${GREET_SAMPLE.finger}. ${GOING_BACK_TEXT}` })
      break
  }
  const prompt = fields.find((f) => f.id === "secret")!
  // Caps Lock reports to a focused, non-echoed field that takes input (brief §1.4).
  prompt.caps = s.caps && prompt.focused && !prompt.echo && (prompt.state === "idle" || prompt.state === "typing" || prompt.state === "failed")
  const checking = prompt.state === "checking"
  // A back waiting says so in place of the busy line.
  const hints = [...(prompt.caps ? [CAPS_TEXT] : []), ...(checking && sc !== "going-back" ? [CHECKING_TEXT] : [])]
  return {
    typed,
    chosen,
    user: rows.find((r) => r.chosen) ?? null,
    list: listed ? rows : null,
    done,
    fields,
    hints,
    // Untrusted text on its way to the screen: each line bounded (PAM's already cut to the newest MAX_MESSAGES).
    messages: messages.map((m) => ({ kind: m.kind, text: boundText(m.text, BOUNDS.greeterMessage) })),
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
const listedLogins = () => [...GREET_SAMPLE.users.map((u) => u.name), OTHER_USER]

/** Options `lab.setGreeter` takes; every key optional. */
export interface GreetOptions {
  open?: boolean
  variant?: GreetVariant
  scenario?: GreetScenario
  users?: GreetUserMode
  /** A listed login, or OTHER_USER. */
  user?: string
  caps?: boolean
  sessionOpen?: boolean
  session?: number
  confirm?: GreetConfirm | null
  refused?: GreetPower | null
  lockoutSeconds?: number
  pam?: string[] | null
}

const KEYS = ["open", "variant", "scenario", "users", "user", "caps", "sessionOpen", "session", "confirm", "refused", "lockoutSeconds", "pam"] as const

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
    refused: s.refused,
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
  if (o.user !== undefined && o.user !== OTHER_USER && !isListed(o.user))
    return { ok: false, error: `user: a listed login (${GREET_SAMPLE.users.map((u) => u.name).join(", ")}) or "\\u0000other" for Other…` }
  if (o.caps !== undefined && typeof o.caps !== "boolean") return { ok: false, error: "caps must be true or false" }
  if (o.sessionOpen !== undefined && typeof o.sessionOpen !== "boolean") return { ok: false, error: "sessionOpen must be true or false" }
  if (o.session !== undefined && !isIndex(o.session, GREET_SAMPLE.sessions.length)) return { ok: false, error: `session: a whole number 0 to ${GREET_SAMPLE.sessions.length - 1}` }
  if (o.confirm !== undefined && o.confirm !== null && !has(GREET_CONFIRMS, o.confirm))
    return { ok: false, error: `confirm: ${GREET_CONFIRMS.join(", ")} or null` }
  if (o.refused !== undefined && o.refused !== null && !has(GREET_POWER, o.refused)) return { ok: false, error: `refused: ${GREET_POWER.join(", ")} or null` }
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
  if (o.user !== undefined) s.user = o.user as string
  if (o.caps !== undefined) s.caps = o.caps as boolean
  if (o.sessionOpen !== undefined) s.sessionOpen = o.sessionOpen as boolean
  if (o.session !== undefined) s.session = o.session as number
  if (o.confirm !== undefined) s.confirm = o.confirm as GreetConfirm | null
  if (o.refused !== undefined) s.refused = o.refused as GreetPower | null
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
    /** The logins `user` takes; the last is OTHER_USER ("\u0000other"), "Other…". */
    listedUsers: listedLogins(),
    sessions: [...GREET_SAMPLE.sessions],
    power: [...GREET_POWER],
    confirms: [...GREET_CONFIRMS],
    options: "lab.setGreeter({ open, variant, scenario, users, user, caps, sessionOpen, session, confirm, refused, lockoutSeconds, pam })",
    bounds: { messages: GREET_MAX_MESSAGES, messageBytes: BOUNDS.greeterMessage.maxBytes, nameBytes: BOUNDS.name.maxBytes },
  }
}
