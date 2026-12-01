// One sanitizer for untrusted text on the lock screen and the greeter:
// PAM's prompts and messages, GECOS names, session names. The twin of
// crates/scootui/src/bound_text.rs (tests/auth-text.test.ts and its Rust
// tests pin the same cases). Semantics match the greeter mock's first
// boundText (#1038), which this replaces:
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
// `(maxBytes or maxChars·4) · 8` UTF-16 units are read (whitespace folding
// can shrink a run, so a little more than the budget is taken).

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
  /** The lock screen's message line. */
  lockMessage: { maxBytes: 480, maxChars: 120, maxLines: 1 },
} as const satisfies Record<string, Bound>
/** The greeter shows the newest this many PAM messages. */
export const GREET_MAX_MESSAGES = 4

const ELLIPSIS = "…"
// C0, DEL and C1 controls, and the bidi embeddings, overrides and isolates.
// eslint-disable-next-line no-control-regex
const CONTROLS = /[\u0000-\u001f\u007f-\u009f\u202a-\u202e\u2066-\u2069]/gu
const LONE = /[\ud800-\udbff](?![\udc00-\udfff])|(?<![\ud800-\udbff])[\udc00-\udfff]/g
const BREAKS = /\r\n|[\n\r\u2028\u2029\u0085\u000b\u000c]/

function utf8Len(cp: number): number {
  return cp < 0x80 ? 1 : cp < 0x800 ? 2 : cp < 0x10000 ? 3 : 4
}

/** Untrusted text bounded for drawing (see the module comment). Anything but a string is "". */
export function boundText(text: unknown, b: Bound): string {
  if (typeof text !== "string") return ""
  const maxBytes = Number.isFinite(b.maxBytes) ? Math.max(0, Math.floor(b.maxBytes)) : 0
  const maxChars = b.maxChars === undefined ? Infinity : Number.isFinite(b.maxChars) ? Math.max(0, Math.floor(b.maxChars)) : 0
  const maxLines = Math.max(1, Math.floor(b.maxLines ?? 1) || 1)
  const mark = b.ellipsis !== false
  const budget = Math.min(maxBytes, maxChars === Infinity ? maxBytes : maxChars * 4)
  // Bounded work: never read more than a generous multiple of the budget.
  const head = text.length > budget * 8 + 64 ? text.slice(0, budget * 8 + 64) : text
  const safe = head.replace(LONE, "�")
  const clean = (s: string) => s.replace(CONTROLS, " ").replace(/\s+/gu, " ").trim()
  let lines: string[]
  let dropped = head.length < text.length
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
  return mark ? out.trimEnd() + ELLIPSIS : out
}

/** PAM's prompt as a placeholder: "Password: " → "Password" (brief §4). */
export const promptLabel = (prompt: unknown) => boundText(prompt, { maxBytes: 192, maxChars: 48 }).replace(/[\s:]+$/u, "")
