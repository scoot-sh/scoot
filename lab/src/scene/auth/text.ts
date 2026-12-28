// One sanitizer for untrusted text on the lock screen and the greeter:
// PAM's prompts and messages, GECOS names, session names. The twin of
// blood/scootui/draw/bound.blood (tests/auth-text.test.ts and
// bound_tests.blood pin the same cases). Semantics match the greeter mock's first
// boundText (#1038), which this will replace
// (https://linear.app/yackey-labs/issue/YAC-503):
//
// - C0 controls, DEL, C1 controls and the bidi embeddings, overrides and
//   isolates (U+202A-202E, U+2066-2069) become spaces, so a message cannot
//   reorder what is around it or move the cursor;
// - whitespace runs fold to one space, ends trimmed; with `maxLines` above
//   one, line breaks are kept between at most that many non-empty lines;
// - a lone UTF-16 surrogate (only a JS string can hold one) becomes U+FFFD;
// - the result is cut at a character boundary to `maxBytes` of UTF-8 and
//   `maxChars` characters, the ellipsis "…" (3 bytes, 1 char) included.
//
// The work is bounded however large the input: only its first
// `budget · 8 + 64` UTF-8 bytes are read (budget: maxBytes, or maxChars·4
// when smaller), counted as the native twin counts them.

export interface Bound {
  /** UTF-8 bytes, the ellipsis included. */
  maxBytes: number
  /** Characters (code points), the ellipsis included. Default: no limit past maxBytes. */
  maxChars?: number
  /** Lines kept (1: everything on one line). Default 1. */
  maxLines?: number
  /** Mark a cut with "…". Default true. */
  ellipsis?: boolean
}

/** The surfaces' limits (brief §4 and the greeter mock). */
export const BOUNDS = {
  /** A greeter message (one of at most GREET_MAX_MESSAGES). */
  greeterMessage: { maxBytes: 512, maxLines: 1 },
  /** A name: GECOS, login, session. */
  name: { maxBytes: 128, maxLines: 1 },
  /** The lock screen's message row: two lines, so pam_faillock's lockout text keeps its wait time. */
  lockMessage: { maxBytes: 480, maxChars: 120, maxLines: 2 },
  /** PAM's prompt, as the field's placeholder or label. */
  prompt: { maxBytes: 192, maxChars: 48, maxLines: 1 },
} as const satisfies Record<string, Bound>
/** The greeter shows the newest this many PAM messages. */
export const GREET_MAX_MESSAGES = 4

const ELLIPSIS = "…"
// C0, DEL and C1 controls, and the bidi embeddings, overrides and isolates: a space.
// eslint-disable-next-line no-control-regex
const CONTROLS = /[\u0000-\u001f\u007f-\u009f\u202a-\u202e\u2066-\u2069]/gu
// Invisible format characters that can hide or reorder text: gone. ZWSP,
// LRM, RLM, ALM, the word joiner and the tag block. Never ZWJ (U+200D),
// which emoji sequences and Indic scripts need.
const INVISIBLE = /[\u200b\u200e\u200f\u061c\u2060\u{e0000}-\u{e007f}]/gu
const LONE = /[\ud800-\udbff](?![\udc00-\udfff])|(?<![\ud800-\udbff])[\udc00-\udfff]/g
const BREAKS = /\r\n|[\n\r\u2028\u2029\u0085\u000b\u000c]/

function utf8Len(cp: number): number {
  return cp < 0x80 ? 1 : cp < 0x800 ? 2 : cp < 0x10000 ? 3 : 4
}

/** Text with its invisible format characters removed (for comparing names). */
export const stripInvisible = (s: string) => s.replace(INVISIBLE, "")

// For comparison only: every default-ignorable code point (ZWJ, ZWNJ, the
// soft hyphen, CGJ, variation selectors, U+2061..., the tag block) is
// removed; the Hangul fillers and the Braille blank, which draw a blank
// the width of a letter, read as spaces (they are mapped first: the
// fillers are default-ignorable too).
const BLANKS = /[\u3164\u115f\u1160\uffa0\u2800]/gu
const IGNORABLE = /\p{Default_Ignorable_Code_Point}/gu

/**
 * A name folded for comparing two of them (the duplicate check): blanks
 * read as spaces, ignorables removed, whitespace folded, case folded.
 * Never for display: a shown name keeps its ZWJ.
 */
export const nameKey = (s: string) => s.replace(BLANKS, " ").replace(IGNORABLE, "").replace(/\s+/gu, " ").trim().toLocaleLowerCase()

/**
 * The longest prefix of `text` within `limit` UTF-8 bytes, cut at a code
 * point (a surrogate pair is never split; a lone surrogate counts as the
 * U+FFFD it becomes, 3 bytes). Reads only the prefix: O(limit).
 */
export function headBytes(text: string, limit: number): { head: string; cut: boolean } {
  let bytes = 0
  let i = 0
  while (i < text.length) {
    const cp = text.codePointAt(i)!
    const n = cp >= 0xd800 && cp <= 0xdfff ? 3 : utf8Len(cp)
    if (bytes + n > limit) break
    bytes += n
    i += cp > 0xffff ? 2 : 1
  }
  return { head: i < text.length ? text.slice(0, i) : text, cut: i < text.length }
}

/** Untrusted text bounded for drawing (see the module comment). Anything but a string is "". */
export function boundText(text: unknown, b: Bound): string {
  if (typeof text !== "string") return ""
  const maxBytes = Number.isFinite(b.maxBytes) ? Math.max(0, Math.floor(b.maxBytes)) : 0
  const maxChars = b.maxChars === undefined ? Infinity : Number.isFinite(b.maxChars) ? Math.max(0, Math.floor(b.maxChars)) : 0
  const maxLines = Math.max(1, Math.floor(b.maxLines ?? 1) || 1)
  const mark = b.ellipsis !== false
  const budget = Math.min(maxBytes, maxChars === Infinity ? maxBytes : maxChars * 4)
  // Bounded work: never read more than a generous multiple of the budget,
  // in UTF-8 bytes as the native twin counts it.
  const { head, cut } = headBytes(text, budget * 8 + 64)
  const safe = head.replace(INVISIBLE, "").replace(LONE, "�")
  const clean = (s: string) => s.replace(CONTROLS, " ").replace(/\s+/gu, " ").trim()
  let lines: string[]
  let dropped = cut
  if (maxLines === 1) lines = [clean(safe)]
  else {
    // Breaks are controls too: split on them first, then clean each line.
    const all = safe.split(BREAKS).map(clean).filter(Boolean)
    dropped ||= all.length > maxLines
    lines = all.slice(0, maxLines)
  }
  const joined = lines.join("\n")
  let bytes = 0
  let chars = 0
  for (const ch of joined) {
    bytes += utf8Len(ch.codePointAt(0)!)
    chars++
  }
  if (bytes <= maxBytes && chars <= maxChars && !(dropped && mark)) return joined
  // Cut, leaving room for the ellipsis.
  const roomBytes = mark ? maxBytes - 3 : maxBytes
  const roomChars = mark ? maxChars - 1 : maxChars
  if (roomBytes < 0 || roomChars < 0) return ""
  let out = ""
  bytes = 0
  chars = 0
  for (const ch of joined) {
    const n = utf8Len(ch.codePointAt(0)!)
    if (bytes + n > roomBytes || chars + 1 > roomChars) break
    out += ch
    bytes += n
    chars++
  }
  // A cut never ends on a space or a line break.
  return mark ? out.trimEnd() + ELLIPSIS : out.trimEnd()
}

/** PAM's prompt as a placeholder: "Password: " → "Password" (brief §4). */
export const promptLabel = (prompt: unknown) => boundText(prompt, BOUNDS.prompt).replace(/[\s:]+$/u, "")

/**
 * The label above the field: the prompt, unless it asks for what every
 * sign-in asks for, which the placeholder already says (scootui's
 * FieldView::label_text).
 */
export function labelAbove(prompt: unknown): string | null {
  const p = promptLabel(prompt)
  return ["", "password", "username"].includes(p.toLowerCase()) ? null : p
}

// What revealText escapes: every character that draws nothing, draws as a
// blank, or moves or reorders text. Explicit lists, not \p{...}, so the
// twin (bound_text.rs's `revealed`) and this agree whatever Unicode the
// runtime ships; tests/auth-text.test.ts checks them against the runtime's
// \p{Cc}, \p{Cf}, \p{White_Space} and \p{Default_Ignorable_Code_Point}.
// Controls (Cc); White_Space; Default_Ignorable_Code_Point (bound_text.rs's
// default_ignorable); the format characters (Cf) that are not
// default-ignorable; the Braille blank; the escape's own brackets.
const REVEALED = new RegExp(
  "[" +
    "\\u0000-\\u001f\\u007f-\\u009f" +
    "\\u0020\\u00a0\\u1680\\u2000-\\u200a\\u2028\\u2029\\u202f\\u205f\\u3000" +
    "\\u00ad\\u034f\\u061c\\u115f\\u1160\\u17b4\\u17b5\\u180b-\\u180f\\u200b-\\u200f\\u202a-\\u202e\\u2060-\\u206f\\u3164\\ufe00-\\ufe0f\\ufeff\\uffa0\\ufff0-\\ufff8" +
    "\\u{1bca0}-\\u{1bca3}\\u{1d173}-\\u{1d17a}\\u{e0000}-\\u{e0fff}" +
    "\\u0600-\\u0605\\u06dd\\u070f\\u0890\\u0891\\u08e2\\ufff9-\\ufffb\\u{110bd}\\u{110cd}\\u{13430}-\\u{1343f}" +
    "\\u2800" +
    // The escape's own brackets (the single guillemets, which Inter draws), so a login that spells an escape out never reads as one;
    // and the ellipsis, so a login never reads as a cut one.
    "\\u2039\\u203a\\u2026" +
    "]",
  "u",
)

/** Whether the login line escapes code point `cp` (a lone surrogate too). */
export const revealed = (cp: number) => (cp >= 0xd800 && cp <= 0xdfff) || REVEALED.test(String.fromCodePoint(cp))

/** One code point of a login line: itself, or its "‹U+XXXX›" escape when it is revealed. */
export const revealChar = (cp: number) => (revealed(cp) ? `‹U+${cp.toString(16).toUpperCase().padStart(4, "0")}›` : String.fromCodePoint(cp))

/**
 * A login as the user picker's login line shows it: every invisible,
 * format, bidi, control, whitespace or blank character, and its own "…", drawn as a visible
 * "‹U+XXXX›" (upper-case hex, at least four digits), never stripped, so
 * two logins that differ only by an invisible read differently; a lone
 * surrogate is revealed too. Then bounded to `maxBytes` of UTF-8: a cut
 * lands between whole characters or escapes and ends in "…" (inside the
 * bytes; nothing when even that does not fit). Reads only what fits. The
 * twin of scootui::bound_text::reveal_into (tests/fixtures/reveal.json).
 */
export function revealText(text: unknown, maxBytes: number): string {
  if (typeof text !== "string") return ""
  const max = Number.isFinite(maxBytes) ? Math.max(0, Math.floor(maxBytes)) : 0
  const room = max - 3
  let out = ""
  let bytes = 0
  let mark = ""
  let i = 0
  while (i < text.length) {
    const cp = text.codePointAt(i)!
    i += cp > 0xffff ? 2 : 1
    const piece = revealChar(cp)
    for (const p of piece) bytes += utf8Len(p.codePointAt(0)!)
    out += piece
    if (bytes > max) return room >= 0 ? mark + ELLIPSIS : ""
    if (room >= 0 && bytes <= room) mark = out
  }
  return out
}
