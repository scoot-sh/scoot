// Echoing user input in an error: never the whole of it.

/** At most `n` characters of `v` (as text), with an ellipsis when cut. */
export function clip(v: unknown, n = 64): string {
  let s: string
  try {
    s = typeof v === "string" ? v : String(v)
  } catch {
    s = Object.prototype.toString.call(v)
  }
  return s.length > n ? `${s.slice(0, n)}…` : s
}
