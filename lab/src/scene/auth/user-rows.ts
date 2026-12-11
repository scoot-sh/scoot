// The user picker's rows: what each listed user shows, the twin of
// scootui's UserPicker::set_users. The identity is always the raw login;
// the title and the login under it are bounded text for display only.

import { boundText, BOUNDS, nameKey } from "./text"
import type { AuthUser } from "./types"

/** The last row's title: anyone not listed. */
export const OTHER_TITLE = "Other…"

export interface UserRow {
  title: string
  /** The login under the title, only when the title looks like another row's. */
  sub: string
}

/** Each user's row. A name that draws nothing (empty, or only fillers and
 * invisibles) shows the login as its title. Two titles that look alike
 * (nameKey: ignorables and fillers removed, case folded) both show their
 * login, keyed on the title, so a name that looks like another user's
 * login, or like Other…, is caught too. */
export function userRows(users: readonly Pick<AuthUser, "user" | "name">[]): UserRow[] {
  const titles = users.map((u) => {
    const name = boundText(u.name, BOUNDS.name)
    return nameKey(name) ? name : boundText(u.user, BOUNDS.name)
  })
  const keys = titles.map(nameKey)
  const counts = new Map<string, number>([[nameKey(OTHER_TITLE), 1]])
  for (const k of keys) counts.set(k, (counts.get(k) ?? 0) + 1)
  return users.map((u, i) => ({ title: titles[i]!, sub: (counts.get(keys[i]!) ?? 0) > 1 ? boundText(u.user, BOUNDS.name) : "" }))
}
