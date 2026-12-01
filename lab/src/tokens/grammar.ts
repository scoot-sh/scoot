// The look.toml value grammar, ported from crates/scoot-look/src/grammar.rs.
// Each predicate keeps the Rust function's name in camelCase and its exact
// rule, so a value the lab accepts is one scoot-look accepts. The parity
// check (tests/parity.test.ts) runs both over the same fixtures in CI.

/** grammar.rs MAX_FILE_BYTES: 64 KiB. */
export const MAX_FILE_BYTES = 64 * 1024
/** grammar.rs MAX_URL_BYTES. */
export const MAX_URL_BYTES = 2048

const encoder = new TextEncoder()
export const utf8Len = (s: string): number => encoder.encode(s).length

/** Rust `char::is_control`: Unicode general category Cc. */
// eslint-disable-next-line no-control-regex
const CONTROL = /[\u0000-\u001f\u007f-\u009f]/
export const hasControl = (s: string): boolean => CONTROL.test(s)

export function isHexColor(s: unknown): s is string {
  return typeof s === "string" && /^#[0-9A-Fa-f]{6}$/.test(s)
}

/** Two fractions as "X,Y", each a finite number from 0 to 1, no spaces (grammar.rs is_fraction_pair). */
export function isFractionPair(s: unknown): s is string {
  if (typeof s !== "string" || /\s/.test(s)) return false
  const parts = s.split(",")
  if (parts.length < 2) return false
  const [x, ...rest] = parts
  const y = rest.join(",")
  const fraction = (p: string) => p !== "" && /^[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?$/.test(p) && Number(p) >= 0 && Number(p) <= 1
  return fraction(x!) && fraction(y)
}

/**
 * Decimal digits as a string, 0 to max, any number of them (leading zeros
 * included), judged by the value alone: grammar.rs is_digits_in and
 * scootbg's transition::parse_digits_in hold the same rule.
 */
export function isDigitsIn(s: unknown, max: number): s is string {
  return typeof s === "string" && /^[0-9]+$/.test(s) && Number(s) <= max
}

export function isCursorAccent(s: unknown): boolean {
  return s === "none" || isHexColor(s)
}

export function isName(s: unknown): s is string {
  return typeof s === "string" && /^[a-z0-9-]{1,32}$/.test(s)
}

export function isIdentifier(s: unknown): s is string {
  return typeof s === "string" && s.length <= 64 && /^[A-Za-z0-9][A-Za-z0-9 \-_.+]*$/.test(s)
}

/** One to eight `[A-Za-z_][A-Za-z0-9_'-]{0,63}` segments joined by `.`. */
export function isNixAttrPath(s: unknown): boolean {
  if (typeof s !== "string" || s.length === 0 || s.length > 8 * 64 + 7) return false
  const segments = s.split(".")
  return segments.length <= 8 && segments.every((seg) => /^[A-Za-z_][A-Za-z0-9_'-]{0,63}$/.test(seg))
}

/** title, description, license, credits. `null` when it passes. */
export function checkDisplayText(value: string, maxBytes: number): string | null {
  if (utf8Len(value) > maxBytes) return `longer than ${maxBytes} bytes`
  if (hasControl(value)) return "must not contain control characters"
  if (/[=[\]"\\]/.test(value)) return 'must not contain `=`, `[`, `]`, `"` or `\\`'
  return null
}

const ASCII_PUNCT = /[!-/:-@[-`{-~]/
const FORMAT = /[\u200b-\u200f\u202a-\u202e\u2066-\u2069\ufeff]/

/** Allowlisted module glyphs: 1 to 8 scalar values, no control, format or ASCII punctuation. */
export function checkGlyph(value: string): string | null {
  const count = [...value].length
  if (count === 0 || count > 8) return "glyph must be 1 to 8 characters"
  if (hasControl(value) || ASCII_PUNCT.test(value) || FORMAT.test(value))
    return "glyph must not contain control, format or ASCII punctuation characters"
  return null
}

/** Relative, normalized, no `..`, no leading `/`, no backslash. */
export function checkRelativePath(value: string): string | null {
  if (value.length === 0 || utf8Len(value) > 512) return "path must be 1 to 512 bytes"
  if (hasControl(value)) return "path must not contain control characters"
  if (value.startsWith("/")) return "path must be relative, not absolute"
  const segments = value.split("/")
  if (segments.some((c) => c === "..")) return "path must not contain `..`"
  if (segments.some((c) => c === "" || c === ".")) return "path must be normalized: no `.`, `//` or trailing `/`"
  if (value.includes("\\")) return "path must not contain `\\`"
  return null
}

const basename = (s: string) => s.slice(s.lastIndexOf("/") + 1)
const IMAGE_SUFFIX = /\.(png|jpg|jpeg|webp|gif)$/i
const FONT_SUFFIX = /\.(ttf|otf)$/i

/** is_permitted_look_file: the trust boundary's file names. */
export function isPermittedLookFile(name: string): boolean {
  if (name === "look.toml" || name === "preview.png" || name === "README.md") return true
  if (name === "LICENSE" || name.startsWith("LICENSE.") || name.startsWith("LICENSE-")) return true
  if (name === "COPYING" || name.startsWith("COPYING.")) return true
  if (IMAGE_SUFFIX.test(name) || FONT_SUFFIX.test(name)) return checkRelativePath(name) === null
  return false
}

export function isImageFileName(name: string): boolean {
  return IMAGE_SUFFIX.test(name) && checkRelativePath(name) === null
}

export const lastSegment = basename

function isDottedIpv4(host: string): boolean {
  const parts = host.split(".")
  return parts.length === 4 && parts.every((p) => /^[0-9]{1,3}$/.test(p))
}

/** check_wallpaper_url: https only, a public DNS name, no port/userinfo/IP. */
export function checkWallpaperUrl(url: string): string | null {
  if (utf8Len(url) > MAX_URL_BYTES) return "URL longer than 2048 bytes"
  if (!url.startsWith("https://")) return "wallpaper URL must start with `https://`"
  const rest = url.slice("https://".length)
  if (!/^[\x21-\x7e]*$/.test(url)) return "URL must be printable ASCII with no spaces or control characters"
  if (/[?#%]/.test(url)) return "URL must not contain `?`, `#` or `%`"
  if (/["'\\<>`]/.test(url)) return "URL must be printable ASCII without space, `\"`, `'`, `\\`, `<`, `>` or backtick"
  const authority = rest.split(/[/?#]/)[0] ?? ""
  const host0 = authority.split("@").pop() ?? ""
  if (authority.includes("@")) return "URL must not contain userinfo"
  if (host0 === "") return "URL has an empty host"
  const bracketed = host0.startsWith("[") && host0.endsWith("]")
  if (!bracketed && host0.includes(":")) return "URL must not name a port"
  if (bracketed) return "URL must be a DNS name, not an IP literal"
  let host = host0.toLowerCase()
  if (host.endsWith(".")) host = host.slice(0, -1)
  if (
    host === "localhost" ||
    host.endsWith(".localhost") ||
    host.endsWith(".local") ||
    host.endsWith(".internal") ||
    host.endsWith(".home.arpa")
  )
    return "URL must not point at localhost or a local name"
  if (!host.includes(".")) return "URL host must be a DNS name with at least one dot"
  if (host.split(".").some((l) => l === "")) return "URL host has an empty label"
  if (isDottedIpv4(host)) return "URL must be a DNS name, not an IP literal"
  const last = host.split(".").pop() ?? ""
  if (last !== "" && (/^[0-9]+$/.test(last) || last.startsWith("0x"))) return "URL host looks like a numeric IP address"
  return null
}

export function isSha256Hex(s: unknown): boolean {
  return typeof s === "string" && /^[0-9A-Fa-f]{64}$/.test(s)
}

/** allowlist.rs is_output_name. */
function isOutputName(name: string): boolean {
  return /^[A-Za-z0-9 _.+-]{1,64}$/.test(name) && name !== "." && name !== ".."
}

/**
 * allowlist.rs is_wallpaper_override_key: `wallpaper.output.<OUT>[.workspace.<WS>].<leaf>`
 * or `wallpaper.workspace.<WS>.<leaf>`, leaf one of color, mode, fill, transition.
 */
export function isWallpaperOverrideKey(key: string): boolean {
  const LEAVES = ["color", "mode", "fill", "transition"]
  const split = (s: string): [string, string] | null => {
    const i = s.lastIndexOf(".")
    return i < 0 ? null : [s.slice(0, i), s.slice(i + 1)]
  }
  if (key.startsWith("wallpaper.workspace.")) {
    const rest = key.slice("wallpaper.workspace.".length)
    if (rest.includes(".workspace.")) return false
    const parts = split(rest)
    if (!parts) return false
    const [name, leaf] = parts
    if (name.includes(".") || !isOutputName(name)) return false
    return LEAVES.includes(leaf)
  }
  if (!key.startsWith("wallpaper.output.")) return false
  let rest = key.slice("wallpaper.output.".length)
  const ws = rest.indexOf(".workspace.")
  if (ws >= 0) {
    const output = rest.slice(0, ws)
    const tail = rest.slice(ws + ".workspace.".length)
    if (!isOutputName(output) || tail.includes(".workspace.")) return false
    rest = tail
  }
  const parts = split(rest)
  if (!parts) return false
  const [name, leaf] = parts
  if (name.includes(".") || !isOutputName(name)) return false
  return LEAVES.includes(leaf)
}

/** targets.rs override_kind. */
export function overrideKind(key: string): "color" | "family" | "size" | null {
  if (/^palette\.(background|foreground|dim|accent|urgent|surface|hover|focus|border|accent-fg|selection|selection-text|match)$/.test(key))
    return "color"
  if (key === "fonts.ui" || key === "fonts.sans" || key === "fonts.mono") return "family"
  if (key === "fonts.size" || key === "fonts.popup-size" || key === "fonts.app-size" || key === "fonts.terminal-size") return "size"
  const m = /^terminal\.color(\d+)$/.exec(key)
  if (m && Number(m[1]) <= 15 && String(Number(m[1])) === m[1]) return "color"
  return null
}

/** Path segments that would reach an object's prototype when walked. */
export const UNSAFE_SEGMENTS: ReadonlySet<string> = new Set(["__proto__", "constructor", "prototype"])
/**
 * An own property, never an inherited one. The `in` test comes first so a
 * Vue reactive object tracks the key (its `has` trap), and a computed that
 * found it missing re-runs once it is added.
 */
export const hasOwn = (o: object, k: string): boolean => k in o && Object.prototype.hasOwnProperty.call(o, k)
