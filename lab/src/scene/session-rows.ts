// The rows of scootlaunch's session (src/scootlaunch/session.blood): found
// only by typing, by name or by what else people call them.
export interface SessionRow {
  name: string
  words: string[]
  aside: "Session" | "System"
  /** A first Return asks, a second one does it. */
  twice: boolean
}

export const SESSION: SessionRow[] = [
  { name: "Lock", words: ["lock screen"], aside: "Session", twice: false },
  { name: "Log out", words: ["logout sign out quit exit"], aside: "Session", twice: true },
  { name: "Suspend", words: ["sleep"], aside: "System", twice: true },
  { name: "Restart", words: ["reboot"], aside: "System", twice: true },
  { name: "Shut down", words: ["shutdown power off poweroff halt"], aside: "System", twice: true },
]

/** Whether the letters of `text` are in `name` or its words, in order. */
export function finds(text: string, name: string, words: string[] = []): boolean {
  const q = text.toLowerCase()
  return [name, ...words].some((field) => {
    let i = 0
    for (const ch of field.toLowerCase()) if (ch === q[i]) i++
    return i === q.length
  })
}
