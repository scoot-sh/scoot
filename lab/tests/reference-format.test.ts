// The Reference and Scene tabs' pure helpers (src/editor/reference/format.ts).
import { describe, expect, it } from "vitest"
import { brief, filterWords, fmt, jsonErrorOffset, kindSummary, LEAD_MAX, lineColumn, matches, pamLines, parseSceneJson, pct, splitLead } from "../src/editor/reference/format"

describe("kindSummary", () => {
  it("reads a range, options, a format and a length", () => {
    expect(kindSummary({ type: "int", min: 0, max: 64 })).toBe("int 0–64")
    expect(kindSummary({ kind: "number", min: 0, max: 1, default: 0.5 })).toBe("number 0–1")
    expect(kindSummary({ type: "enum", options: ["a", "b"] })).toBe("enum: a, b")
    expect(kindSummary({ type: "color", format: "#rrggbb" })).toBe("color #rrggbb")
    expect(kindSummary({ type: "text", maxLength: 64 })).toBe("text up to 64 characters")
    expect(kindSummary({ type: "digits", max: 4 })).toBe("digits up to 4")
  })
  it("keeps decimals short", () => {
    expect(kindSummary({ type: "float", min: 0.1, max: 2.000004 })).toBe("float 0.1–2")
    expect(fmt(1 / 3)).toBe("0.333")
    expect(fmt(Infinity)).toBe("Infinity")
  })
})

describe("pct and brief", () => {
  it("formats a share, and a missing one as a dash", () => {
    expect(pct(0.358)).toBe("35.8%")
    expect(pct(1)).toBe("100%")
    expect(pct(null)).toBe("–")
    expect(pct(NaN)).toBe("–")
  })
  it("cuts long values and shows structure as JSON", () => {
    expect(brief([[0, "sky-top"]])).toBe('[[0,"sky-top"]]')
    expect(brief("x".repeat(80), 10)).toBe(`${"x".repeat(9)}…`)
    expect(brief(undefined)).toBe("–")
  })
})

describe("the filter", () => {
  it("matches when every word is in some field, case-insensitively", () => {
    const w = filterWords("  Palette  ACCENT ")
    expect(w).toEqual(["palette", "accent"])
    expect(matches(w, "palette.accent", null)).toBe(true)
    expect(matches(w, "palette", "the accent color")).toBe(true)
    expect(matches(w, "palette.background")).toBe(false)
  })
  it("matches everything when empty", () => {
    expect(matches(filterWords(""), "anything")).toBe(true)
    expect(matches(filterWords("   "))).toBe(true)
  })
})

describe("parseSceneJson", () => {
  it("parses a spec", () => {
    expect(parseSceneJson('{ "version": 1, "layers": [] }')).toEqual({ ok: true, value: { version: 1, layers: [] } })
  })
  it("refuses empty text with a hint", () => {
    const r = parseSceneJson("  \n ")
    expect(r.ok).toBe(false)
    expect(!r.ok && r.error).toMatch(/empty/)
  })
  it("says where the text stopped parsing", () => {
    const r = parseSceneJson('{\n  "version": 1,\n  "layers": [}\n}')
    expect(r.ok).toBe(false)
    if (r.ok) return
    // V8 names a line and column or a position; either way the result carries the line.
    expect(r.line).toBe(3)
    expect(r.column).toBeGreaterThan(0)
    expect(r.error).toMatch(/line 3/)
  })
  it("never throws on adversarial text", () => {
    for (const t of ["{", "]", '"\\u12"', "\u0000", "{".repeat(5000), "nul", "1e9999x"]) expect(() => parseSceneJson(t)).not.toThrow()
  })
})

describe("jsonErrorOffset", () => {
  it("agrees with JSON.parse on what parses", () => {
    const good = ['{"a":[1,2.5e3,-0,{"b":null}],"c":"x\\u00e9\\n"}', "[]", "{}", " 1 ", '"s"', "true", '[{"a":{}}, [[]]]']
    for (const t of good) {
      expect(() => JSON.parse(t)).not.toThrow()
      expect(jsonErrorOffset(t), t).toBeNull()
    }
  })
  it("finds where bad JSON goes wrong", () => {
    expect(jsonErrorOffset('{"a": [}')).toBe(7)
    expect(jsonErrorOffset('{"a" 1}')).toBe(5)
    expect(jsonErrorOffset("[1,]")).toBe(3)
    expect(jsonErrorOffset('{"a":1,}')).toBe(7)
    expect(jsonErrorOffset("[1 2]")).toBe(3)
    expect(jsonErrorOffset("")).toBe(0)
    expect(jsonErrorOffset("{")).toBe(1)
    expect(jsonErrorOffset("01")).toBe(1)
    expect(jsonErrorOffset('"a\\x"')).toBe(2)
    expect(jsonErrorOffset("[1] x")).toBe(4)
  })
  it("survives deep nesting without recursion", () => {
    expect(jsonErrorOffset("[".repeat(200_000))).toBe(200_000)
    expect(jsonErrorOffset("[".repeat(100_000) + "]".repeat(100_000))).toBeNull()
  })
  it("never disagrees with JSON.parse on random edits of a spec", () => {
    const base = JSON.stringify({ version: 1, seed: 3, layers: [{ type: "sky", stops: [[0, "sky-top"], [1, "horizon"]] }, { type: "sun", x: 0.7, r: 120 }] }, null, 2)
    let seed = 7
    const rnd = () => ((seed = (seed * 1103515245 + 12345) & 0x7fffffff) / 0x7fffffff)
    const chars = '{}[],:"0123456789 -.etrufalsn\\x'
    for (let k = 0; k < 2000; k++) {
      const at = Math.floor(rnd() * base.length)
      const t = rnd() < 0.5 ? base.slice(0, at) + base.slice(at + 1) : base.slice(0, at) + chars[Math.floor(rnd() * chars.length)] + base.slice(at)
      let parses = true
      try {
        JSON.parse(t)
      } catch {
        parses = false
      }
      expect(jsonErrorOffset(t) === null, t).toBe(parses)
    }
  })
})

describe("lineColumn", () => {
  it("is 1-based and clamps the offset", () => {
    expect(lineColumn("ab\ncd", 0)).toEqual({ line: 1, column: 1 })
    expect(lineColumn("ab\ncd", 4)).toEqual({ line: 2, column: 2 })
    expect(lineColumn("ab", 99)).toEqual({ line: 1, column: 3 })
    expect(lineColumn("ab", -5)).toEqual({ line: 1, column: 1 })
  })
})

describe("pamLines", () => {
  it("takes one message per line, blank lines dropped", () => {
    expect(pamLines("Warning: expires soon\n\n  Second  \n")).toEqual(["Warning: expires soon", "Second"])
  })
  it("is null (the sample) when nothing is typed", () => {
    expect(pamLines("")).toBeNull()
    expect(pamLines(" \n \n")).toBeNull()
  })
})

describe("splitLead", () => {
  const whole = (text: string, max?: number) => {
    const { lead, rest } = splitLead(text, max)
    expect(lead + rest).toBe(text)
    return { lead, rest }
  }
  it("keeps a text that fits whole, however many sentences", () => {
    expect(whole("Fill the canvas. CPU: free.")).toEqual({ lead: "Fill the canvas. CPU: free.", rest: "" })
    expect(whole("")).toEqual({ lead: "", rest: "" })
    expect(whole("One. Two.", 9).rest).toBe("")
    expect(whole("One. Two.", 8)).toEqual({ lead: "One.", rest: " Two." })
  })
  it("leads with the first sentence of a longer one, past points that end none", () => {
    expect(whole("Uses 1.4 of lab.composeWallpaper's budget, e.g. a blur. Then more text.", 60).lead).toBe("Uses 1.4 of lab.composeWallpaper's budget, e.g. a blur.")
  })
  it("cuts a first sentence that is too long between words", () => {
    expect(whole("one two three four five. Six.", 12)).toEqual({ lead: "one two", rest: " three four five. Six." })
    expect(whole("one two three", 7)).toEqual({ lead: "one two", rest: " three" })
    expect(whole("x".repeat(30), 10).lead).toBe("x".repeat(10))
  })
  it("never leads with more than the limit", () => {
    const text = "The quick brown fox jumps. Over the lazy dog, e.g. twice! Is it done? Yes."
    for (let max = 1; max <= text.length; max++) expect(whole(text, max).lead.length, String(max)).toBeLessThanOrEqual(max)
    expect(whole(`${"word ".repeat(400)}.`).lead.length).toBeLessThanOrEqual(LEAD_MAX)
  })
})
