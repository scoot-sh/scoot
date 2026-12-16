// Pure helpers for the Reference and Scene tabs: how a token's or a
// parameter's type reads to a person, the filter the long lists share, the
// scene editor's JSON parse with a position a person can find, and the
// greeter's PAM lines. No Vue and no DOM, so tests pin each rule.

/** A token's or parameter's type as one short line: "int 0–64", "enum: a, b", "color #rrggbb". */
export function kindSummary(k: Record<string, unknown>): string {
  const type = String(k.type ?? k.kind ?? "")
  const parts = [type]
  if (typeof k.min === "number" && typeof k.max === "number") parts.push(`${fmt(k.min)}–${fmt(k.max)}`)
  else if (typeof k.max === "number") parts.push(`up to ${fmt(k.max)}`)
  if (Array.isArray(k.options) && k.options.length) parts.push(`: ${k.options.map(String).join(", ")}`)
  if (typeof k.format === "string") parts.push(k.format)
  if (typeof k.maxLength === "number") parts.push(`up to ${k.maxLength} characters`)
  return parts.join(" ").replace(" :", ":")
}

/** A number as a person reads it: whole, or to at most three decimals. */
export function fmt(n: number): string {
  if (!Number.isFinite(n)) return String(n)
  return Number.isInteger(n) ? String(n) : String(Math.round(n * 1000) / 1000)
}

/** A share 0..1 as a percentage. */
export const pct = (n: number | null | undefined) => (typeof n === "number" && Number.isFinite(n) ? `${Math.round(n * 1000) / 10}%` : "–")

/** A value as short text for a table cell: JSON for arrays and objects, cut to `max` characters. */
export function brief(v: unknown, max = 60): string {
  if (v === undefined) return "–"
  const s = typeof v === "string" ? v : JSON.stringify(v)
  return s.length > max ? `${s.slice(0, max - 1)}…` : s
}

/** The longest text a schema entry shows whole, and the longest lead of one that is folded. */
export const LEAD_MAX = 180

/**
 * A description split for a folded entry: `lead` is what shows first (the
 * first sentence, or as many whole words as fit when that is longer than
 * `max`), `rest` what opening it adds. `lead + rest` is always the text,
 * and `rest` is empty when the text fits in `max`.
 */
export function splitLead(text: string, max = LEAD_MAX): { lead: string; rest: string } {
  if (text.length <= max) return { lead: text, rest: "" }
  // A sentence ends at . ! or ? before a space, but not at "e.g." or "i.e.".
  const end = /(?<!\b(?:e\.g|i\.e))[.!?](?=\s)/.exec(text)
  if (end && end.index < max) return { lead: text.slice(0, end.index + 1), rest: text.slice(end.index + 1) }
  const space = text.lastIndexOf(" ", max)
  const at = space > 0 ? space : max
  return { lead: text.slice(0, at), rest: text.slice(at) }
}

/**
 * The words of a filter, lowercased: a row matches when every word is in
 * one of its fields. An empty filter matches everything.
 */
export function filterWords(filter: string): string[] {
  return filter.toLowerCase().split(/\s+/).filter(Boolean)
}

export function matches(words: readonly string[], ...fields: (string | null | undefined)[]): boolean {
  if (!words.length) return true
  const hay = fields.filter(Boolean).join("\n").toLowerCase()
  return words.every((w) => hay.includes(w))
}

export type Parsed = { ok: true; value: unknown } | { ok: false; error: string; line: number | null; column: number | null }

/**
 * Scene JSON as typed in the editor. A parse error names the line and
 * column it was found at, whatever the engine's message gives (a
 * position, a line and column, or neither).
 */
export function parseSceneJson(text: string): Parsed {
  if (!text.trim()) return { ok: false, error: "the scene JSON is empty: load a scene or paste one", line: null, column: null }
  try {
    return { ok: true, value: JSON.parse(text) }
  } catch (e) {
    const message = String((e as Error)?.message ?? e)
    const lc = /line (\d+) column (\d+)/i.exec(message)
    if (lc) return { ok: false, error: message, line: Number(lc[1]), column: Number(lc[2]) }
    // V8 gives a position for some errors and only a snippet for others
    // ("Unexpected token '}', ..."): find the offset ourselves then.
    const at = /position (\d+)/i.exec(message)
    const offset = at ? Number(at[1]) : jsonErrorOffset(text)
    if (offset === null) return { ok: false, error: message, line: null, column: null }
    const { line, column } = lineColumn(text, offset)
    return { ok: false, error: `${message} (line ${line}, column ${column})`, line, column }
  }
}

/**
 * Where JSON text first goes wrong (a UTF-16 offset), or null when it
 * parses. A small iterative scanner of the JSON grammar: no recursion, so
 * deep nesting cannot overflow the stack.
 */
export function jsonErrorOffset(text: string): number | null {
  let i = 0
  const n = text.length
  const ws = () => {
    while (i < n && (text[i] === " " || text[i] === "\t" || text[i] === "\n" || text[i] === "\r")) i++
  }
  const literal = (word: string) => (text.startsWith(word, i) ? ((i += word.length), true) : false)
  const string = (): boolean => {
    i++
    while (i < n) {
      const c = text.charCodeAt(i)
      if (c === 0x22) return i++, true
      if (c < 0x20) return false
      if (c === 0x5c) {
        const e = text[i + 1]
        if (e === "u") {
          if (!/^[0-9a-fA-F]{4}$/.test(text.slice(i + 2, i + 6))) return false
          i += 6
        } else if (e !== undefined && '"\\/bfnrt'.includes(e)) i += 2
        else return false
      } else i++
    }
    return false
  }
  const number = (): boolean => {
    const m = /^-?(0|[1-9]\d*)(\.\d+)?([eE][+-]?\d+)?/.exec(text.slice(i, i + 400))
    if (!m || !m[0] || m[0] === "-") return false
    i += m[0].length
    return true
  }
  /** Open containers: "{" or "[", innermost last. */
  const stack: string[] = []
  ws()
  for (;;) {
    // A value.
    const c = text[i]
    if (c === "{" || c === "[") {
      stack.push(c)
      i++
      ws()
      if (text[i] === (c === "{" ? "}" : "]")) {
        stack.pop()
        i++
      } else if (c === "{") {
        if (text[i] !== '"' || !string()) return i
        ws()
        if (text[i] !== ":") return i
        i++
        ws()
        continue
      } else continue
    } else if (c === '"') {
      if (!string()) return i
    } else if (c === "t" || c === "f" || c === "n") {
      if (!literal("true") && !literal("false") && !literal("null")) return i
    } else if (!number()) return i
    // After a value: close containers, or a comma and the next member.
    for (;;) {
      ws()
      const top = stack[stack.length - 1]
      if (top === undefined) return i < n ? i : null
      if (text[i] === (top === "{" ? "}" : "]")) {
        stack.pop()
        i++
        continue
      }
      if (text[i] !== ",") return i
      i++
      ws()
      if (top === "{") {
        if (text[i] !== '"' || !string()) return i
        ws()
        if (text[i] !== ":") return i
        i++
        ws()
      }
      break
    }
  }
}

/** The 1-based line and column of a UTF-16 offset in text. */
export function lineColumn(text: string, offset: number): { line: number; column: number } {
  const before = text.slice(0, Math.max(0, Math.min(offset, text.length)))
  const lines = before.split("\n")
  return { line: lines.length, column: lines[lines.length - 1]!.length + 1 }
}

/** The greeter's PAM messages as typed, one per line: blank lines dropped; none at all is null (the sample). */
export function pamLines(text: string): string[] | null {
  const lines = text.split("\n").map((l) => l.trim()).filter(Boolean)
  return lines.length ? lines : null
}
