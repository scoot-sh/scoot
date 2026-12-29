// The user picker's login line, cut to fit its row without losing what
// tells it apart: the twin of scootui's entry/login_line.rs, pinned by
// tests/fixtures/user-rows.json.
//
// A flagged row shows its login revealed under the name. Where that line is
// too wide, a plain end cut can draw two flagged logins alike (they differ
// only past it), so the cut keeps each row's points: every place its login
// first differs from another flagged login (the MAX_POINTS earliest), and
// its first escape. The cut line is at most LINE_CHARS characters, its
// final "…" included: the first HEAD_CHARS characters; then, point by point
// from the first, BEFORE_CHARS before it and the point itself, while the
// line still fits (the first point that does not fit ends the points);
// after the last point kept, as much as still fits. Every other run is one
// "…" (a lone one-character run is kept). A login's own "…" is revealed,
// so a "…" on the line is always a cut.
//
// Every choice up to a point depends only on the login up to it, and two
// flagged logins share every point before the first place they differ,
// which is a point of both: their lines match up to there and differ there
// when either keeps it. When neither does, or a line too wide in pixels is
// cut again at its end (endCut), two lines can match: the picker checks
// the lines it will draw (user-rows.ts fitLines) and, when two are the
// same, lists nobody, leaving the typed name.
//
// Finding the points is O(n log n) time and O(n) memory in the rows.

import { USER_NAME_MAX } from "../../tokens/auth"
import { revealChar, revealed } from "./text"

/** The login line's size, in px. */
export const LINE_SIZE = 12
/** The most characters a cut line has, its "…" included: the narrowest row's width in ems of the line's size, so any glyph up to one em fits. */
export const LINE_CHARS = Math.floor(USER_NAME_MAX / LINE_SIZE)
export const HEAD_CHARS = 6
export const BEFORE_CHARS = 2
/** The most points a row keeps: its earliest. More could not fit. */
export const MAX_POINTS = 8

const ELLIPSIS = "…"

/** A string's code points (a lone surrogate is one). */
export const codePoints = (s: string): number[] => Array.from(s, (ch) => ch.codePointAt(0)!)

/** How many leading code points `a` and `b` share. */
export function sharedPoints(a: readonly number[], b: readonly number[]): number {
  let i = 0
  while (i < a.length && i < b.length && a[i] === b[i]) i++
  return i
}

/** The characters revealChar writes for `cp`. */
const width = (cp: number) => (revealed(cp) ? 4 + Math.max(4, cp.toString(16).length) : 1)

/**
 * For each index of `values`, the up to MAX_POINTS smallest values met
 * walking out from it (toward the start when `left`, else toward the end),
 * ascending: the first nodes, from the root, of its chain of nearest
 * strictly smaller values. A monotonic stack finds each parent, and a node
 * extends its parent's list, so the whole is linear.
 */
function smallestMinima(values: readonly number[], left: boolean): number[][] {
  const m = values.length
  const out: number[][] = Array.from({ length: m }, () => [])
  const stack: number[] = []
  for (let step = 0; step < m; step++) {
    const i = left ? step : m - 1 - step
    while (stack.length && values[stack.at(-1)!]! >= values[i]!) stack.pop()
    const parent = stack.length ? out[stack.at(-1)!]! : []
    out[i] = parent.length < MAX_POINTS ? [...parent, values[i]!] : parent
    stack.push(i)
  }
  return out
}

/** Code point order, as the native twin compares strings (UTF-8 bytes sort as code points). */
function compare(a: readonly number[], b: readonly number[]): number {
  const s = sharedPoints(a, b)
  return s < a.length && s < b.length ? a[s]! - b[s]! : a.length - b.length
}

/**
 * Each login's points (code point indices, ascending, at most MAX_POINTS):
 * where it first differs from each other login, and its first revealed
 * character; [0] when there is neither.
 */
export function loginPoints(logins: readonly (readonly number[])[]): number[][] {
  const n = logins.length
  // Sorted, a login's first difference from another is the least of the
  // neighbours' shared runs between them: the running minima walking out
  // from it, whose smallest each side gives.
  const order = [...Array(n).keys()].sort((x, y) => compare(logins[x]!, logins[y]!))
  const shared = order.slice(1).map((row, k) => sharedPoints(logins[order[k]!]!, logins[row]!))
  const before = smallestMinima(shared, true)
  const after = smallestMinima(shared, false)
  const out: number[][] = Array.from({ length: n }, () => [])
  order.forEach((row, rank) => {
    const found = [...(rank > 0 ? before[rank - 1]! : []), ...(after[rank] ?? [])]
    const escape = logins[row]!.findIndex(revealed)
    if (escape >= 0) found.push(escape)
    const kept = [...new Set(found)].sort((a, b) => a - b).slice(0, MAX_POINTS)
    out[row] = kept.length ? kept : [0]
  })
  return out
}

/** The characters a line keeping `keep` draws up to its last kept character: the kept characters and one "…" per run left out before it. */
function bodyChars(keep: readonly boolean[], widths: readonly number[]): number {
  let chars = 0
  let gap = false
  keep.forEach((k, i) => {
    if (k) {
      chars += widths[i]! + (gap ? 1 : 0)
      gap = false
    } else gap = true
  })
  return chars
}

/**
 * The cut line of `login` (a bounded head of it, as code points; `more` when
 * the login goes on past it) keeping `points` (ascending): at most
 * LINE_CHARS characters. A login whose whole line is within that is that
 * line.
 */
export function cutLoginLine(login: readonly number[], more: boolean, points: readonly number[]): string {
  const widths = login.map(width)
  const n = widths.length
  if (!more && widths.reduce((a, b) => a + b, 0) <= LINE_CHARS) return login.map(revealChar).join("")
  let keep = Array<boolean>(n).fill(false)
  let chars = 0
  for (let i = 0; i < n; i++) {
    chars += widths[i]!
    if (chars > HEAD_CHARS) break
    keep[i] = true
  }
  // Room is always left for a final "…", so whether a point fits depends
  // only on the login up to it.
  const room = LINE_CHARS - 1
  let last: number | null = null
  const trial = [...keep]
  for (const point of points) {
    const p = Math.min(point, n)
    let j = p
    let c = 0
    while (j > 0 && c + widths[j - 1]! <= BEFORE_CHARS) {
      j--
      c += widths[j]!
      trial[j] = true
    }
    if (p < n) trial[p] = true
    if (bodyChars(trial, widths) > room) break
    keep = [...trial]
    last = p
  }
  // After the last point kept (or the head), as much as still fits.
  let t = last === null ? (keep.includes(false) ? keep.indexOf(false) : n) : last + 1
  for (; t < n; t++) {
    if (keep[t]) continue
    keep[t] = true
    const end = t + 1 === n && !more
    if (bodyChars(keep, widths) + (end ? 0 : 1) > LINE_CHARS) {
      keep[t] = false
      break
    }
  }
  // A one-character run is drawn: its "…" would hide nothing.
  for (let i = 0; i < n; i++)
    if (!keep[i] && widths[i] === 1 && (i === 0 || keep[i - 1]) && (i + 1 === n || keep[i + 1]) && (i + 1 < n || !more)) keep[i] = true
  let out = ""
  let gap = false
  login.forEach((cp, i) => {
    if (keep[i]) {
      out += revealChar(cp)
      gap = false
    } else if (!gap) {
      out += ELLIPSIS
      gap = true
    }
  })
  return more && !gap ? out + ELLIPSIS : out
}

/**
 * `line` cut at its end to `room` as `measure` measures it: whole when it
 * fits, else the longest run of whole characters and escapes (never half of
 * one) that fits with a final "…"; "" when not even "…" fits.
 */
export function endCut(line: string, room: number, measure: (s: string) => number): string {
  if (measure(line) <= room) return line
  // Where a whole character or escape starts: a "‹" on a login line always
  // opens an escape (a literal one is revealed).
  const starts: number[] = []
  let inside = false
  let at = 0
  for (const ch of line) {
    if (!inside) starts.push(at)
    if (ch === "\u2039") inside = true
    else if (ch === "\u203a") inside = false
    at += ch.length
  }
  for (let k = starts.length - 1; k >= 0; k--) {
    const out = line.slice(0, starts[k]).replace(/…+$/u, "") + ELLIPSIS
    if (measure(out) <= room) return out
  }
  return ""
}
