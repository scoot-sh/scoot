// The quit question's twins (tokens/question.ts, tokens/strokes.ts) against
// the program's own source (src/scoot/question.blood, strokes.blood).
import { describe, expect, it } from "vitest"
import { contrastRatio } from "../src/tokens/color"
import { PRESETS } from "../src/tokens/presets"
import { compositorLook, resolveLook } from "../src/tokens/resolve"
import { QUESTION as Q, questionInks } from "../src/tokens/question"
import { readSigns, strokesOf, strokesWidth } from "../src/tokens/strokes"
import { constant, drawn, native } from "./native"

const FILE = "scoot/question.blood"

describe("the question before quitting", () => {
  it("says and measures what the program does", () => {
    const source = native(FILE)
    expect(source).toContain(`const TITLE: str = "${Q.title}"`)
    expect(source).toContain(`const WARNING: str = "${Q.warning}"`)
    expect(source).toContain(`= [${Q.keys.map(([name, does]) => `("${name}", "${does}")`).join(", ")}]`)
    expect([Q.w, Q.h, Q.pad]).toEqual(["WIDE", "HIGH", "PAD"].map((n) => constant(FILE, n)))
    expect([Q.key.top, Q.key.h, Q.key.pad, Q.key.radius]).toEqual(["KEY_TOP", "KEY_HIGH", "KEY_PAD", "KEY_ROUND"].map((n) => constant(FILE, n)))
    expect([Q.key.after, Q.key.apart]).toEqual([drawn(FILE, "x += wide + #\n"), drawn(FILE, "x += hand.width(does) * LABEL.unit + #\n")])
    for (const [name, t] of [["LARGE", Q.large], ["SMALL", Q.small], ["LABEL", Q.label]] as const) {
      const m = new RegExp(`const ${name}: Type = Type \\{ line: ([\\d.]+), unit: ([\\d.]+), pen: ([\\d.]+) \\}`).exec(source)
      expect(m?.slice(1).map(Number)).toEqual([t.line, t.unit, t.pen])
    }
    expect(Q.inks).toEqual({
      strong: drawn(FILE, "strong: mixed(paper, far, #)"),
      soft: drawn(FILE, "soft: mixed(paper, far, #)"),
      key: drawn(FILE, "key: mixed(paper, far, #)"),
      edge: drawn(FILE, "edge: mixed(paper, far, #)"),
    })
    expect(Q.middle).toBe(drawn(FILE, "light < # * "))
  })

  it("has strokes for every letter it says, and room for its longest line", () => {
    const words = [Q.title, Q.warning, ...Q.keys.flat()]
    for (const text of words) expect(strokesOf(text)).toHaveLength(text.replaceAll(" ", "").length)
    expect(Q.pad + strokesWidth(Q.warning) * Q.small.unit).toBeLessThanOrEqual(Q.w - Q.pad)
    const signs = readSigns(native("scoot/strokes.blood"))
    // Nothing is there that no word needs.
    expect([...signs.keys()].filter((c) => !words.join("").includes(c))).toEqual([])
    for (const s of signs.values()) expect(s.path).toMatch(/^(M|[AL]|[-\d. ])+$/)
  })

  it("is read on every shipped look", () => {
    for (const p of PRESETS) {
      const i = questionInks(compositorLook(p.look, resolveLook(p.look)).background.slice(0, 7))
      expect(contrastRatio(i.strong, i.key), p.name).toBeGreaterThan(7)
      expect(contrastRatio(i.soft, i.paper), p.name).toBeGreaterThan(4.5)
    }
  })
})
