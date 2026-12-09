// A body's newlines, as scootnotify lays them out (view/layout.rs wrap_spans).

import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { bodyLines, capsuleLine, oneLine } from "../src/tokens/notify"

describe("a notification body's lines", () => {
  it("breaks at a newline", () => {
    expect(bodyLines("a\nb")).toBe("a\nb")
  })

  it("drops blank lines and the spaces around a break", () => {
    for (const body of ["a\n\nb", "a\n \t \nb", "\n\na\nb\n\n", "a  \n  b  \n"]) expect(bodyLines(body)).toBe("a\nb")
    expect(bodyLines("\n \n")).toBe("")
  })

  it("keeps the tags of a line that holds nothing else, without its break", () => {
    expect(bodyLines("a<b>\n</b>\nb")).toBe("a<b></b>\nb")
    expect(bodyLines("<b>\none\n</b>")).toBe("<b>one</b>")
  })

  it("breaks at CR, VT, FF and NEL as at a newline, CRLF once", () => {
    for (const c of ["\n", "\r", "\v", "\f", "\u0085"]) {
      expect(bodyLines(`a${c}b`)).toBe("a\nb")
      expect(bodyLines(`a ${c} ${c}b${c}`)).toBe("a\nb")
    }
    expect(bodyLines("a\r\nb\n\rc")).toBe("a\nb\nc")
    expect(bodyLines("\r\v ")).toBe("")
  })

  it("keeps a line of NBSP or ideographic space, as native does", () => {
    expect(bodyLines("\u00a0\na")).toBe("\u00a0\na")
    expect(bodyLines("\u3000\na")).toBe("\u3000\na")
    expect(bodyLines("a\u00a0b")).toBe("a\u00a0b")
  })

  it("draws an img's alt text as the line's text", () => {
    expect(bodyLines('a\n<img src="x" alt="pic">\nb')).toBe("a\npic\nb")
    expect(bodyLines("a\n<img alt='p q'>\nb")).toBe("a\np q\nb")
    expect(bodyLines('a\n<img src="x">\nb')).toBe("a\nb")
  })

  it("reads a summary's breaks as spaces", () => {
    for (const c of ["\n", "\r", "\v", "\f", "\u0085"]) {
      expect(oneLine(`a${c}b`)).toBe("a b")
      expect(oneLine(`a ${c} b`)).toBe("a b")
      expect(oneLine(`${c}a${c}${c}b${c}`)).toBe("a b")
    }
    expect(oneLine("a\r\nb")).toBe("a b")
    expect(oneLine("a b")).toBe("a b")
    expect(oneLine("a\u00a0b")).toBe("a\u00a0b")
  })

  it("makes a capsule's line from the summary, else the body's first line", () => {
    expect(capsuleLine({ summary: "one\rtwo", app: "x" })).toBe("one two")
    expect(capsuleLine({ summary: "\r", body: "\v\r<b>hi</b>\fyo", app: "x" })).toBe("hi")
    expect(capsuleLine({ summary: " ", body: '<img alt="pic">', app: "x" })).toBe("pic")
    expect(capsuleLine({ summary: "", app: "x" })).toBe("x")
  })

  it("is what the card and the center draw", () => {
    for (const name of ["NotifyCardBody", "NotifyCenter"]) {
      const vue = readFileSync(fileURLToPath(new URL(`../src/scene/${name}.vue`, import.meta.url)), "utf8")
      expect(vue).toContain("bodyLines(")
      expect(vue).toMatch(/\n\.body \{[^}]*white-space: pre-line;/)
    }
  })
})
