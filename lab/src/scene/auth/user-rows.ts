// The user picker's rows: what each listed user shows, the twin of
// scootui's UserPicker::set_users (tests/fixtures/user-rows.json pins both).
// The identity is always the raw login; the title and the login line under
// it are for display only.

import { boundText, BOUNDS, headBytes, nameKey, revealText } from "./text"
import type { AuthUser } from "./types"

/** The last row's title: anyone not listed. */
export const OTHER_TITLE = "Other…"

/** How much of a login its clash key folds: the head boundText reads for a name. */
const LOGIN_KEY_BYTES = BOUNDS.name.maxBytes * 8 + 64

export interface UserRow {
  title: string
  /** The login line (revealText: invisibles as ‹U+XXXX›), only when the row looks like another. */
  sub: string
}

/** Bounded text that draws nothing but, at most, a cut's ellipsis. */
const drawsNothing = (bounded: string) => !nameKey(bounded.replace(/…+$/u, ""))

/** Each user's row. A name that draws nothing (empty, or only fillers and
 * invisibles) shows the cleaned login as its title, and a login that
 * cleans to nothing its revealed form. Titles and logins share one clash
 * map (nameKey: ignorables and fillers removed, case folded) with Other…
 * seeded in it: when a row's title or login folds to another row's title
 * or login, or to Other…, every row involved shows its login line. A
 * row's own title and login never clash with each other. */
export function userRows(users: readonly Pick<AuthUser, "user" | "name">[]): UserRow[] {
  const rows = users.map((u) => {
    const name = boundText(u.name, BOUNDS.name)
    const revealed = revealText(u.user, BOUNDS.name.maxBytes)
    const cleaned = boundText(u.user, BOUNDS.name)
    const title = !drawsNothing(name) ? name : !drawsNothing(cleaned) ? cleaned : revealed
    const login = typeof u.user === "string" ? headBytes(u.user, LOGIN_KEY_BYTES).head : ""
    return { title, revealed, keys: [...new Set([nameKey(title), nameKey(login)])] }
  })
  const counts = new Map<string, number>([[nameKey(OTHER_TITLE), 1]])
  for (const r of rows) for (const k of r.keys) counts.set(k, (counts.get(k) ?? 0) + 1)
  return rows.map((r) => ({ title: r.title, sub: r.keys.some((k) => (counts.get(k) ?? 0) > 1) ? r.revealed : "" }))
}
