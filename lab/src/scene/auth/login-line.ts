// The user picker's login line, cut to fit its row without losing what
// tells it apart: the twin of scootui's entry/login_line.rs, pinned by
// tests/fixtures/user-rows.json.
//
// A flagged row shows its login revealed under the name. Where that line is
// too wide, a plain end cut can draw two flagged logins alike (they differ
// only past it), so the cut keeps each row's points: every place its login
// first differs from another flagged login (the four earliest), and its
// first escape. Around them: the first HEAD_CHARS characters; BEFORE_CHARS
// before each point, the point and AFTER_CHARS after it; after the last
// point, as much as keeps the line within LINE_CHARS. Every other run is
// one "…" (a lone one-character run is kept). A login's own "…" is
// revealed, so a "…" on the line is always a cut.
//
// Every choice before a point depends only on the login before it, and two
// flagged logins share every point before the first place they differ,
// which is a point of both: their lines match up to there and differ
// there. (When MAX_POINTS points come first, both lose it alike: a group of
// up to four flagged rows never does.)

import { USER_NAME_MAX } from "../../tokens/auth"
import { revealChar, revealed } from "./text"

/** The login line's size, in px. */
export const LINE_SIZE = 12
/** The most characters a cut line aims at: the row's width in ems of the line's size, so any glyph up to one em fits. */
export const LINE_CHARS = Math.floor(USER_NAME_MAX / LINE_SIZE)
export const HEAD_CHARS = 6
export const BEFORE_CHARS = 2
export const AFTER_CHARS = 1
export const MAX_POINTS = 4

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
 * Each login's points (code point indices, ascending, at most MAX_POINTS):
 * where it first differs from each other login, and its first revealed
 * character; [0] when there is neither.
 */
export function loginPoints(logins: readonly (readonly number[])[]): number[][] {
  const n = logins.length
  const cmp = (a: readonly number[], b: readonly number[]) => {
    const s = sharedPoints(a, b)
    return s < a.length && s < b.length ? a[s]! - b[s]! : a.length - b.length
  }
  const order = [...Array(n).keys()].sort((x, y) => cmp(logins[x]!, logins[y]!))
  const shared = order.slice(1).map((row, k) => sharedPoints(logins[order[k]!]!, logins[row]!))
  const out: number[][] = Array.from({ length: n }, () => [])
  order.forEach((row, rank) => {
    const found = out[row]!
    let least = Infinity
    for (let k = rank - 1; k >= 0; k--) {
      least = Math.min(least, shared[k]!)
      found.push(least)
      if (least === 0) break
    }
    least = Infinity
    for (let k = rank; k < shared.length; k++) {
      least = Math.min(least, shared[k]!)
      found.push(least)
      if (least === 0) break
    }
    const escape = logins[row]!.findIndex(revealed)
    if (escape >= 0) found.push(escape)
    const kept = [...new Set(found)].sort((a, b) => a - b).slice(0, MAX_POINTS)
    out[row] = kept.length ? kept : [0]
  })
  return out
}

/** The characters a cut line keeping `keep` draws: the kept characters and one "…" per run left out. */
function lineChars(keep: readonly boolean[], widths: readonly number[], more: boolean): number {
  let chars = 0
  let gap = false
  keep.forEach((k, i) => {
    if (k) {
      chars += widths[i]!
      gap = false
    } else if (!gap) {
      chars += 1
      gap = true
    }
  })
  return chars + (more && !gap ? 1 : 0)
}

/**
 * The cut line of `login` (a bounded head of it, as code points; `more` when
 * the login goes on past it) keeping `points`. A login whose whole line is
 * within LINE_CHARS is that line.
 */
export function cutLoginLine(login: readonly number[], more: boolean, points: readonly number[]): string {
  const widths = login.map(width)
  const n = widths.length
  if (!more && widths.reduce((a, b) => a + b, 0) <= LINE_CHARS) return login.map(revealChar).join("")
  const keep = Array<boolean>(n).fill(false)
  let chars = 0
  for (let i = 0; i < n; i++) {
    chars += widths[i]!
    if (chars > HEAD_CHARS) break
    keep[i] = true
  }
  const last = Math.min(points.at(-1) ?? 0, n)
  for (const point of points) {
    const p = Math.min(point, n)
    let j = p
    let c = 0
    while (j > 0 && c + widths[j - 1]! <= BEFORE_CHARS) {
      j--
      c += widths[j]!
      keep[j] = true
    }
    if (p === n) continue
    keep[p] = true
    if (p !== last) {
      let k = p + 1
      c = 0
      while (k < n && c + widths[k]! <= AFTER_CHARS) {
        c += widths[k]!
        keep[k] = true
        k++
      }
    }
  }
  // After the last point, as much as the line holds: only past every point.
  for (let t = last + 1; t < n; t++) {
    if (keep[t]) continue
    keep[t] = true
    if (lineChars(keep, widths, more) > LINE_CHARS) {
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
