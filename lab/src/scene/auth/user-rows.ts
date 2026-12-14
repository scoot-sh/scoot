// The user picker's rows: what each listed user shows, the twin of
// scootui's UserPicker::set_users (tests/fixtures/user-rows.json pins both).
// The identity is always the raw login; the title and the login line under
// it are for display only.

import { ref, watch, type Ref } from "vue"
import { USER_NAME_MAX } from "../../tokens/auth"
import { codePoints, cutLoginLine, endCut, LINE_SIZE, loginPoints } from "./login-line"
import { boundText, BOUNDS, headBytes, nameKey, revealText } from "./text"
import type { AuthUser } from "./types"

/** The last row's title: anyone not listed. */
export const OTHER_TITLE = "Other…"

/** How much of a login its clash key folds: the head boundText reads for a name. */
const LOGIN_KEY_BYTES = BOUNDS.name.maxBytes * 8 + 64
/** A name as its clash key reads it: the same head as a login's, cleaned but never cut, so a long name is checked in full, not as the title's cut. */
const NAME_KEY = { maxBytes: LOGIN_KEY_BYTES, maxLines: 1, ellipsis: false } as const

export interface UserRow {
  /** The raw login: the identity. */
  user: string
  title: string
  /** The login line (revealText: invisibles as ‹U+XXXX›), only when the row looks like another: whole when within the name's bytes, else the cut line. */
  sub: string
  /** The login line cut to fit the row (login-line.ts), keeping where it differs from every other flagged login; drawn where `sub` is too wide. */
  cut: string
}

export interface FittedRow extends UserRow {
  /** The login line as drawn: `sub` where it fits the row, else `cut`, cut again at its end if even that is too wide; "" when `sub` is. */
  line: string
}

/** A line's width with every character one em of the line's size: what the picker fits with before it can measure text. */
export const emWidth = (line: string, size = LINE_SIZE) => size * [...line].length

/** Bounded text that draws nothing but, at most, a cut's ellipsis. */
const drawsNothing = (bounded: string) => !nameKey(bounded.replace(/…+$/u, ""))

/** Each user's row. A name that draws nothing (empty, or only fillers and
 * invisibles) shows the cleaned login as its title, and a login that
 * cleans to nothing its revealed form. Titles, names in full and logins
 * share one clash map (nameKey: ignorables and fillers removed, case
 * folded) with Other… seeded in it: when a row's key is another row's, or
 * Other…'s, every row involved shows its login line. A row's own keys
 * never clash with each other. A flagged row's cut line keeps where its
 * login differs from every other flagged row's (login-line.ts). */
export function userRows(list: readonly Pick<AuthUser, "user" | "name">[]): UserRow[] {
  // One row per login: NSS can return a user twice (/etc/passwd and LDAP or
  // SSSD); the first wins, so the repeat is no look-alike.
  const seen = new Set<string>()
  const users = list.filter((u) => !seen.has(u.user) && seen.add(u.user))
  const rows = users.map((u) => {
    const name = boundText(u.name, BOUNDS.name)
    const revealed = revealText(u.user, BOUNDS.name.maxBytes)
    const cleaned = boundText(u.user, BOUNDS.name)
    const login = typeof u.user === "string" ? headBytes(u.user, LOGIN_KEY_BYTES) : { head: "", cut: false }
    const loginKey = nameKey(login.head)
    const named = !drawsNothing(name)
    const title = named ? name : !drawsNothing(cleaned) ? cleaned : revealed
    const full = named ? nameKey(boundText(headBytes(u.name as string, LOGIN_KEY_BYTES).head, NAME_KEY)) : loginKey
    return { user: u.user, title, revealed, login, keys: [...new Set([nameKey(title), full, loginKey])] }
  })
  const counts = new Map<string, number>([[nameKey(OTHER_TITLE), 1]])
  for (const r of rows) for (const k of r.keys) counts.set(k, (counts.get(k) ?? 0) + 1)
  const flagged = rows.flatMap((r, i) => (r.keys.some((k) => (counts.get(k) ?? 0) > 1) ? [i] : []))
  const heads = flagged.map((i) => codePoints(rows[i]!.login.head))
  const points = loginPoints(heads)
  const cuts = new Map(flagged.map((i, k) => [i, cutLoginLine(heads[k]!, rows[i]!.login.cut, points[k]!)]))
  return rows.map((r, i) => {
    const cut = cuts.get(i)
    if (cut === undefined) return { user: r.user, title: r.title, sub: "", cut: "" }
    // A whole line too long for the bytes ends in the reveal's "…": a login's own "…" is revealed, so that is always a cut.
    return { user: r.user, title: r.title, sub: r.revealed === "" || r.revealed.endsWith("…") ? cut : r.revealed, cut }
  })
}

/**
 * The lines `rows` draw in a row `room` wide as `measure` measures a line
 * (the twin of UserPicker::fit_login_lines): the whole line where it fits,
 * else its cut line, cut again at its end where even that is too wide. Null
 * when two flagged rows would draw the same line, or one draws none: the
 * picker then lists nobody and offers the typed name.
 */
export function fitLines(rows: readonly UserRow[], room: number, measure: (line: string) => number): FittedRow[] | null {
  const seen = new Set<string>()
  const out: FittedRow[] = []
  for (const r of rows) {
    if (!r.sub) {
      out.push({ ...r, line: "" })
      continue
    }
    const line = measure(r.sub) <= room ? r.sub : endCut(r.cut, room, measure)
    // A line that is only the cut's "…" tells nobody apart.
    if (!line.replace(/…+$/u, "") || seen.has(line)) return null
    seen.add(line)
    out.push({ ...r, line })
  }
  return out
}

/** The rows the picker lists, fitted with every character one em (as UserPicker::set_users does), or null when two would draw alike. */
export const pickerList = (users: readonly Pick<AuthUser, "user" | "name">[]) => fitLines(userRows(users), USER_NAME_MAX, (l) => emWidth(l))

/**
 * Whether the picker holds its list back and shows the typed name, the twin
 * of UserPicker's mode. An empty list is always held (nobody to list). A new
 * list (a new `users` array: set_users, then the painter's refit) decides
 * afresh: held when two rows draw alike as `fitted` measures them, or when
 * they draw alike at one em a character (set_users' own fit) while a name is
 * typed, since the refit in the font then keeps the typed name. A re-measure
 * of the same list (new `fitted` rows: fit_login_lines) also holds while a
 * name is typed, so it never swaps who signs in under the user. Typing or
 * clearing the field alone changes nothing: a cleared field lists the users
 * at the next re-measure that tells them apart.
 */
export function useListHold(
  users: () => readonly Pick<AuthUser, "user" | "name">[],
  fitted: () => FittedRow[] | null,
  typed: () => string,
): Readonly<Ref<boolean>> {
  const typing = () => typed() !== ""
  const fresh = (list: readonly Pick<AuthUser, "user" | "name">[], rows: FittedRow[] | null) =>
    list.length === 0 || rows === null || (typing() && pickerList(list) === null)
  const held = ref(fresh(users(), fitted()))
  watch(
    [users, fitted],
    ([list, rows], [was]) => (held.value = list === was ? list.length === 0 || rows === null || (held.value && typing()) : fresh(list, rows)),
    { flush: "sync" },
  )
  return held
}

/** The part of a FontFaceSet the picker listens to. */
export interface FontLoads {
  ready: Promise<unknown>
  addEventListener?(type: "loadingdone", fn: () => void): void
  removeEventListener?(type: "loadingdone", fn: () => void): void
}

/** Calls `onLoad` when the page's fonts are ready and after each web font loads, until the returned stop runs (on unmount). */
export function watchFontLoads(fonts: FontLoads | undefined, onLoad: () => void): () => void {
  if (!fonts) return () => {}
  let live = true
  const loaded = () => live && onLoad()
  fonts.ready.then(loaded)
  fonts.addEventListener?.("loadingdone", loaded)
  return () => {
    live = false
    fonts.removeEventListener?.("loadingdone", loaded)
  }
}
