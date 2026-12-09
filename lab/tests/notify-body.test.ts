// A body's newlines, as scootnotify lays them out (view/layout.rs wrap_spans).

import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { bodyLines } from "../src/tokens/notify"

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

  it("is what the card and the center draw", () => {
    for (const name of ["NotifyCardBody", "NotifyCenter"]) {
      const vue = readFileSync(fileURLToPath(new URL(`../src/scene/${name}.vue`, import.meta.url)), "utf8")
      expect(vue).toContain("bodyLines(")
      expect(vue).toMatch(/\n\.body \{[^}]*white-space: pre-line;/)
    }
  })
})
