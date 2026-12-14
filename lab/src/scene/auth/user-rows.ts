// The user picker's rows: what each listed user shows, the twin of
// scootui's UserPicker::set_users (tests/fixtures/user-rows.json pins both).
// The identity is always the raw login; the title and the login line under
// it are for display only.

import { codePoints, cutLoginLine, loginPoints } from "./login-line"
import { boundText, BOUNDS, headBytes, nameKey, revealText } from "./text"
import type { AuthUser } from "./types"

/** The last row's title: anyone not listed. */
export const OTHER_TITLE = "Other…"

/** How much of a login its clash key folds: the head boundText reads for a name. */
const LOGIN_KEY_BYTES = BOUNDS.name.maxBytes * 8 + 64
/** A name as its clash key reads it: the same head as a login's, cleaned but never cut, so a long name is checked in full, not as the title's cut. */
const NAME_KEY = { maxBytes: LOGIN_KEY_BYTES, maxLines: 1, ellipsis: false } as const

export interface UserRow {
  title: string
  /** The login line (revealText: invisibles as ‹U+XXXX›), only when the row looks like another: whole when within the name's bytes, else the cut line. */
  sub: string
  /** The login line cut to fit the row (login-line.ts), keeping where it differs from every other flagged login; drawn where `sub` is too wide. */
  cut: string
}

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
export function userRows(users: readonly Pick<AuthUser, "user" | "name">[]): UserRow[] {
  const rows = users.map((u) => {
    const name = boundText(u.name, BOUNDS.name)
    const revealed = revealText(u.user, BOUNDS.name.maxBytes)
    const cleaned = boundText(u.user, BOUNDS.name)
    const login = typeof u.user === "string" ? headBytes(u.user, LOGIN_KEY_BYTES) : { head: "", cut: false }
    const loginKey = nameKey(login.head)
    const named = !drawsNothing(name)
    const title = named ? name : !drawsNothing(cleaned) ? cleaned : revealed
    const full = named ? nameKey(boundText(headBytes(u.name as string, LOGIN_KEY_BYTES).head, NAME_KEY)) : loginKey
    return { title, revealed, login, keys: [...new Set([nameKey(title), full, loginKey])] }
  })
  const counts = new Map<string, number>([[nameKey(OTHER_TITLE), 1]])
  for (const r of rows) for (const k of r.keys) counts.set(k, (counts.get(k) ?? 0) + 1)
  const flagged = rows.flatMap((r, i) => (r.keys.some((k) => (counts.get(k) ?? 0) > 1) ? [i] : []))
  const heads = flagged.map((i) => codePoints(rows[i]!.login.head))
  const points = loginPoints(heads)
  const cuts = new Map(flagged.map((i, k) => [i, cutLoginLine(heads[k]!, rows[i]!.login.cut, points[k]!)]))
  return rows.map((r, i) => {
    const cut = cuts.get(i)
    if (cut === undefined) return { title: r.title, sub: "", cut: "" }
    // A whole line too long for the bytes ends in the reveal's "…": a login's own "…" is revealed, so that is always a cut.
    return { title: r.title, sub: r.revealed === "" || r.revealed.endsWith("…") ? cut : r.revealed, cut }
  })
}
