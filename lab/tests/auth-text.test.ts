// boundText, the one sanitizer for untrusted text on the lock screen and
// the greeter (src/scene/auth/text.ts). crates/scootui/src/bound_text/
// tests.rs pins the same cases. Hostile characters are built from code
// points so this file holds none of them literally.
import { describe, expect, it } from "vitest"
import { boundText, BOUNDS, promptLabel } from "../src/scene/auth/text"

const c = (...cps: number[]) => String.fromCodePoint(...cps)
const RLO = c(0x202e)
const PDF = c(0x202c)
const LRI = c(0x2066)
const PDI = c(0x2069)
const LS = c(0x2028)
const bytes = (s: string) => new TextEncoder().encode(s).length

describe("boundText", () => {
  it("folds controls, bidi controls and whitespace into one plain line", () => {
    expect(boundText("Account temporarily locked\n\tdue to 3 failed logins", BOUNDS.greeterMessage)).toBe("Account temporarily locked due to 3 failed logins")
    expect(boundText(`a${RLO}evil${PDF} b${c(7)}`, BOUNDS.name)).toBe("a evil b")
    expect(boundText(`${LRI}x${PDI}${c(0x1b)}[31m`, BOUNDS.name)).toBe("x [31m")
    expect(boundText(`${c(0x85)}${c(0x9b)}ok${c(0x7f)}`, BOUNDS.name)).toBe("ok")
    expect(boundText(`one${LS}two`, BOUNDS.name)).toBe("one two")
    expect(boundText("   ", BOUNDS.name)).toBe("")
  })

  it("is empty for anything but a string", () => {
    for (const v of [null, undefined, 42, {}, ["x"]]) expect(boundText(v, BOUNDS.name)).toBe("")
  })

  it("cuts at a character boundary within the bytes, the ellipsis included", () => {
    expect(boundText("x".repeat(128), BOUNDS.name)).toBe("x".repeat(128))
    const cut = boundText("x".repeat(129), BOUNDS.name)
    expect(bytes(cut)).toBeLessThanOrEqual(128)
    expect(cut).toBe("x".repeat(125) + "…")
    // Four-byte characters are never split.
    const emoji = boundText(c(0x1f600).repeat(100), BOUNDS.name)
    expect(bytes(emoji)).toBeLessThanOrEqual(128)
    expect([...emoji].every((ch) => ch === c(0x1f600) || ch === "…")).toBe(true)
    // A trailing space before the cut does not survive it.
    expect(boundText("ab cdef", { maxBytes: 6 })).toBe("ab…")
    // Too small for the ellipsis: nothing.
    expect(boundText("abcdef", { maxBytes: 2 })).toBe("")
    expect(boundText("abcdef", { maxBytes: 2, ellipsis: false })).toBe("ab")
    expect(boundText("abc", { maxBytes: Number.NaN })).toBe("")
  })

  it("caps characters as well as bytes (the lock's one 120-char line)", () => {
    const long = boundText("é".repeat(300), BOUNDS.lockMessage)
    expect([...long].length).toBe(120)
    expect(long.endsWith("…")).toBe(true)
    expect(bytes(long)).toBeLessThanOrEqual(BOUNDS.lockMessage.maxBytes)
  })

  it("keeps up to maxLines lines, each cleaned, marking dropped ones", () => {
    expect(boundText("a\n\n b \r\nc", { maxBytes: 64, maxLines: 4 })).toBe("a\nb\nc")
    expect(boundText("a\nb\nc", { maxBytes: 64, maxLines: 2 })).toBe("a\nb…")
  })

  it("replaces a lone surrogate, keeps a pair", () => {
    expect(boundText(`a${String.fromCharCode(0xd800)}b`, BOUNDS.name)).toBe(`a${c(0xfffd)}b`)
    expect(boundText(`a${String.fromCharCode(0xdc00)}`, BOUNDS.name)).toBe(`a${c(0xfffd)}`)
    expect(boundText(c(0x1f600), BOUNDS.name)).toBe(c(0x1f600))
  })

  it("does bounded work on a huge string", () => {
    const huge = "x".repeat(50_000_000)
    const t0 = performance.now()
    const out = boundText(huge, BOUNDS.greeterMessage)
    expect(performance.now() - t0).toBeLessThan(50)
    expect(bytes(out)).toBeLessThanOrEqual(512)
    expect(out.endsWith("…")).toBe(true)
  })

  it("turns PAM's prompt into a placeholder", () => {
    expect(promptLabel("Password: ")).toBe("Password")
    expect(promptLabel("Verification code:")).toBe("Verification code")
    expect(promptLabel(`New${RLO} password: `)).toBe("New password")
    expect(promptLabel("")).toBe("")
    expect(promptLabel(null)).toBe("")
  })
})

describe("boundText's limits (twin of crates/scootui/src/bound_text.rs)", () => {
  it("keeps bound_text.rs's bounds", async () => {
    const { readFileSync } = await import("node:fs")
    const { fileURLToPath } = await import("node:url")
    const { GREET_MAX_MESSAGES } = await import("../src/scene/auth/text")
    const rust = readFileSync(fileURLToPath(new URL("../../crates/scootui/src/bound_text.rs", import.meta.url)), "utf8")
    const bound = (name: string) => {
      const m = new RegExp(`pub const ${name}: Bound = Bound \\{\\s*max_bytes: (\\d+),\\s*max_chars: (None|Some\\((\\d+)\\)),\\s*max_lines: (\\d+),`).exec(rust)
      if (!m) throw new Error(`no ${name} in bound_text.rs`)
      return { maxBytes: Number(m[1]), ...(m[3] ? { maxChars: Number(m[3]) } : {}), maxLines: Number(m[4]) }
    }
    expect(BOUNDS.greeterMessage).toEqual(bound("GREETER_MESSAGE"))
    expect(BOUNDS.name).toEqual(bound("NAME"))
    expect(BOUNDS.lockMessage).toEqual(bound("LOCK_MESSAGE"))
    expect(GREET_MAX_MESSAGES).toBe(Number(/pub const GREET_MAX_MESSAGES: usize = (\d+);/.exec(rust)?.[1]))
  })
})
