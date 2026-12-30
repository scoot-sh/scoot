// boundText, the one sanitizer for untrusted text on the lock screen and
// the greeter (src/scene/auth/text.ts). The cases live in
// tests/fixtures/bound-text.json, which blood/scootui/draw/
// shared_tests.blood reads too, so the twins cannot drift. Hostile characters are
// built from code points so this file holds none of them literally.
import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { constant, drawn } from "./native"
import { boundText, BOUNDS, GREET_MAX_MESSAGES, headBytes, promptLabel, stripInvisible, type Bound } from "../src/scene/auth/text"

const c = (...cps: number[]) => String.fromCodePoint(...cps)
const bytes = (s: string) => new TextEncoder().encode(s).length
const read = (rel: string) => readFileSync(fileURLToPath(new URL(rel, import.meta.url)), "utf8")

interface Case {
  name: string
  input: string
  bound: { max_bytes: number; max_chars: number | null; max_lines: number; ellipsis: boolean }
  expected: string
}
const fixture = JSON.parse(read("./fixtures/bound-text.json")) as { cases: Case[] }
const toBound = (b: Case["bound"]): Bound => ({ maxBytes: b.max_bytes, ...(b.max_chars === null ? {} : { maxChars: b.max_chars }), maxLines: b.max_lines, ellipsis: b.ellipsis })

describe("boundText (the shared fixture)", () => {
  it("has the cases both twins pin", () => expect(fixture.cases.length).toBeGreaterThanOrEqual(15))
  for (const k of fixture.cases)
    it(k.name, () => {
      const out = boundText(k.input, toBound(k.bound))
      expect(out).toBe(k.expected)
      expect(bytes(out)).toBeLessThanOrEqual(k.bound.max_bytes)
    })
})

describe("boundText (the JS-only cases)", () => {
  it("is empty for anything but a string", () => {
    for (const v of [null, undefined, 42, {}, ["x"]]) expect(boundText(v, BOUNDS.name)).toBe("")
    expect(boundText("abc", { maxBytes: Number.NaN })).toBe("")
  })

  it("replaces a lone surrogate, keeps a pair", () => {
    expect(boundText(`a${String.fromCharCode(0xd800)}b`, BOUNDS.name)).toBe(`a${c(0xfffd)}b`)
    expect(boundText(`a${String.fromCharCode(0xdc00)}`, BOUNDS.name)).toBe(`a${c(0xfffd)}`)
    expect(boundText(c(0x1f600), BOUNDS.name)).toBe(c(0x1f600))
  })

  it("measures the head in UTF-8 bytes and never splits a pair", () => {
    expect(headBytes("abc", 2)).toEqual({ head: "ab", cut: true })
    expect(headBytes("abc", 3)).toEqual({ head: "abc", cut: false })
    expect(headBytes(c(0x1f600, 0x1f600), 6)).toEqual({ head: c(0x1f600), cut: true })
    expect(headBytes(`${String.fromCharCode(0xd800)}x`, 3)).toEqual({ head: String.fromCharCode(0xd800), cut: true })
    expect(headBytes("é".repeat(3), 5)).toEqual({ head: "éé", cut: true })
  })

  it("does bounded work on a huge string", () => {
    const huge = "x".repeat(50_000_000)
    // Flatten the rope outside the timer: V8 builds repeat() lazily.
    expect(huge.indexOf("y")).toBe(-1)
    const t0 = performance.now()
    const out = boundText(huge, BOUNDS.greeterMessage)
    expect(performance.now() - t0).toBeLessThan(2000)
    expect(bytes(out)).toBeLessThanOrEqual(512)
    expect(out.endsWith("…")).toBe(true)
  })

  it("strips invisibles for comparing names, keeping ZWJ", () => {
    expect(stripInvisible(`Sam${c(0x200b)} Okafor`)).toBe("Sam Okafor")
    expect(stripInvisible(c(0x1f468, 0x200d, 0x1f469))).toBe(c(0x1f468, 0x200d, 0x1f469))
  })

  it("turns PAM's prompt into a placeholder", () => {
    expect(promptLabel("Password: ")).toBe("Password")
    expect(promptLabel("Verification code:")).toBe("Verification code")
    expect(promptLabel(`New${c(0x202e)} password: `)).toBe("New password")
    expect(promptLabel("")).toBe("")
    expect(promptLabel(null)).toBe("")
    expect(promptLabel(` : ${c(0xfeff)}`)).toBe("")
    expect(promptLabel("Token :: ")).toBe("Token")
    expect([...promptLabel("p".repeat(500))].length).toBe(48)
  })
})

describe("boundText's limits (twin of blood/scootui/draw/bound.blood)", () => {
  it("keeps the screens' bounds", () => {
    const flow = "scoot-greet/flow.blood"
    const bound = "scootui/draw/bound.blood"
    // The one note of PAM and the name have no bound of characters below their bytes.
    expect(BOUNDS.greeterMessage).toEqual({ maxBytes: drawn(flow, "const NOTE: scootui.draw.bound.Bound = scootui.draw.bound.Bound { bytes: #"), maxLines: drawn(flow, "chars: 512, lines: #") })
    expect(BOUNDS.name).toEqual({ maxBytes: drawn(bound, "const NAME: Bound = Bound { bytes: #"), maxLines: drawn(bound, "chars: 128, lines: #") })
    expect(BOUNDS.lockMessage).toEqual({ maxBytes: drawn(bound, "const MESSAGE: Bound = Bound { bytes: #"), maxChars: drawn(bound, "bytes: 480, chars: #"), maxLines: drawn(bound, "chars: 120, lines: #") })
    expect(BOUNDS.prompt).toEqual({ maxBytes: drawn(flow, "const LABEL: scootui.draw.bound.Bound = scootui.draw.bound.Bound { bytes: #"), maxChars: drawn(flow, "bytes: 192, chars: #"), maxLines: drawn(flow, "chars: 48, lines: #") })
    expect(GREET_MAX_MESSAGES).toBe(constant(flow, "MAX_NOTES"))
  })
})

describe("nameKey (the duplicate-name fold)", () => {
  it("holds the shared fixture scootui::bound_text::name_key reads", async () => {
    const { nameKey } = await import("../src/scene/auth/text")
    const cases = (JSON.parse(read("./fixtures/name-key.json")) as { cases: { name: string; input: string; expected: string }[] }).cases
    expect(cases.length).toBeGreaterThanOrEqual(20)
    for (const k of cases) expect(nameKey(k.input), k.name).toBe(k.expected)
  })

  it("folds away every invisible a look-alike name could hide behind", async () => {
    const { nameKey } = await import("../src/scene/auth/text")
    const hidden = [0x200d, 0x200c, 0x00ad, 0x034f, 0xfe0f, 0x2061, 0x3164, 0x115f, 0x1160, 0xffa0, 0x200b, 0x2060, 0xe0041]
    for (const cp of hidden) expect(nameKey(`Sam${c(cp)} Okafor`), `U+${cp.toString(16)}`).toBe(nameKey("sam okafor"))
    expect(nameKey(`  SAM   OKAFOR `)).toBe("sam okafor")
    // A Hangul filler reads as a space, as a real one would.
    for (const cp of [0x3164, 0x115f, 0x1160, 0xffa0]) expect(nameKey(`Sam${c(cp)}Okafor`), `U+${cp.toString(16)}`).toBe(nameKey("Sam Okafor"))
    // The Braille blank draws nothing and reads as a space.
    expect(nameKey(`Sam${c(0x2800)}Okafor`)).toBe("sam okafor")
    expect(nameKey(`Sam${c(0x2800, 0x20)}Okafor`)).toBe("sam okafor")
    expect(nameKey("Sam Okafor")).not.toBe(nameKey("Sam Okafor2"))
  })

  it("is for comparison only: a displayed name keeps its ZWJ", () => {
    const family = c(0x1f468, 0x200d, 0x1f469)
    expect(boundText(`${family} Rivera`, BOUNDS.name)).toBe(`${family} Rivera`)
  })
})

describe("revealText (the login line: twin of scootui::bound_text::reveal_into)", () => {
  interface RevealCase {
    name: string
    input: string
    max_bytes: number
    expected: string
  }
  const cases = (JSON.parse(read("./fixtures/reveal.json")) as { cases: RevealCase[] }).cases
  const esc = (cp: number) => `‹U+${cp.toString(16).toUpperCase().padStart(4, "0")}›`

  it("holds the shared fixture", async () => {
    const { revealText } = await import("../src/scene/auth/text")
    expect(cases.length).toBeGreaterThanOrEqual(25)
    for (const k of cases) {
      const out = revealText(k.input, k.max_bytes)
      expect(out, k.name).toBe(k.expected)
      expect(bytes(out), k.name).toBeLessThanOrEqual(k.max_bytes)
    }
  })

  it("reveals every control, format, whitespace and default-ignorable character and nothing visible", async () => {
    const { revealText } = await import("../src/scene/auth/text")
    // The runtime's own Unicode tables: the twins' explicit lists must cover them.
    const hidden = /[\p{Cc}\p{Cf}\p{White_Space}\p{Default_Ignorable_Code_Point}\u3164\u115f\u1160\uffa0\u2800\u2039\u203a\u2026]/u
    for (let cp = 0; cp <= 0x10ffff; cp++) {
      if (cp >= 0xd800 && cp <= 0xdfff) continue
      const ch = String.fromCodePoint(cp)
      const out = revealText(`a${ch}b`, 128)
      if (hidden.test(ch)) expect(out, `U+${cp.toString(16)}`).toBe(`a${esc(cp)}b`)
      else if (out !== `a${ch}b`) expect.fail(`U+${cp.toString(16)} is visible but was revealed as ${out}`)
    }
  })

  it("reveals a lone surrogate (only a JS string can hold one)", async () => {
    const { revealText } = await import("../src/scene/auth/text")
    expect(revealText(`a${String.fromCharCode(0xd800)}b`, 128)).toBe(`a${esc(0xd800)}b`)
    expect(revealText(c(0x1f600), 128)).toBe(c(0x1f600))
  })

  it("bounds a 10 kB hostile login, cut after escaping, with the ellipsis", async () => {
    const { revealText } = await import("../src/scene/auth/text")
    for (const huge of [c(0x200b).repeat(3_400), "a".repeat(10_000), `${c(0).repeat(10_000)}${c(0x202e)}`]) {
      const out = revealText(huge, 128)
      expect(bytes(out)).toBeLessThanOrEqual(128)
      expect(out.endsWith("…")).toBe(true)
      const body = out.slice(0, -1)
      expect(body.split("‹").length).toBe(body.split("›").length)
    }
    expect(revealText(null, 128)).toBe("")
  })
})
