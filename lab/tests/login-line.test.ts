// The user picker's login line when it is too long for its row (the twin
// of scootui's entry/picker_login_line_tests.rs): the cut keeps where each
// flagged login differs from the others and its first escape within a hard
// width, the drawn lines are fitted, and when two flagged rows would still
// draw the same line the picker lists nobody and offers the typed name.
import { describe, expect, it } from "vitest"
import { GREET_SAMPLE, userRows as greetRows } from "../src/greet"
import { endCut, LINE_CHARS, LINE_SIZE } from "../src/scene/auth/login-line"
import { emWidth, fitLines, pickerList, userRows, type FittedRow } from "../src/scene/auth/user-rows"
import { USER_NAME_MAX } from "../src/tokens/auth"

const ZWSP = "\u200b"
const ESC_ZWSP = "\u2039U+200B\u203a"
const users = (logins: readonly string[]) => logins.map((user) => ({ user, name: "Same" }))
const same = (logins: readonly string[]) => userRows(users(logins))
const listed = (logins: readonly string[]) => pickerList(users(logins))

/** The picker's promise: listed, every flagged row draws a line of its own that fits the room; else (null) it lists nobody. */
function expectNeverDrawnAlike(rows: FittedRow[] | null, room: number, measure: (l: string) => number, label: string) {
  if (rows === null) return
  const drawn = rows.filter((r) => r.sub).map((r) => r.line)
  const seen = new Set<string>()
  for (const a of drawn) {
    if (!a.replace(/…+$/u, "") || measure(a) > room || seen.has(a)) expect.fail(`${label}: ${JSON.stringify(a)} in ${JSON.stringify(drawn.slice(0, 20))}`)
    seen.add(a)
  }
}
function expectListedApart(logins: readonly string[], label: string): FittedRow[] {
  const rows = listed(logins)
  expect(rows, label).not.toBeNull()
  expectNeverDrawnAlike(rows, USER_NAME_MAX, (l) => emWidth(l), label)
  return rows!
}

/** A small deterministic generator. */
function lcg(seed: number) {
  return (n: number) => {
    seed = (seed * 1103515245 + 12345) % 2 ** 31
    return Math.floor((seed / 2 ** 31) * n)
  }
}
/** A group of `n` distinct look-alike logins: one base over `alphabet` (from its first two letters), each with a few letters inserted. */
function lookAlikes(next: (n: number) => number, alphabet: readonly string[], n: number): string[] {
  const base = Array.from({ length: next(140) }, () => alphabet[next(2)]!).join("")
  const logins: string[] = []
  while (logins.length < n) {
    const cps = [...base]
    for (let m = 1 + next(4); m > 0; m--) cps.splice(next(cps.length + 1), 0, alphabet[next(alphabet.length)]!)
    const login = cps.join("")
    if (!logins.includes(login)) logins.push(login)
  }
  return logins
}

describe("the user picker's login line, cut", () => {
  it("draws two long logins that differ only past the cut differently", () => {
    const logins = ["x".repeat(130) + "1", "x".repeat(130) + "2"]
    expect(same(logins).map((r) => [r.sub, r.cut])).toEqual([
      ["xxxxxx…xx1", "xxxxxx…xx1"],
      ["xxxxxx…xx2", "xxxxxx…xx2"],
    ])
    expect(expectListedApart(logins, "end")[0]!.line).toBe("xxxxxx…xx1")
  })

  it("keeps the escape of a long login that differs from another only by a zero width space", () => {
    const x = "abcdefghijklmnopqrstuvwxyz0123456789ABCD"
    expect(same([x, x + ZWSP]).map((r) => [r.sub, r.cut])).toEqual([
      [x, "abcdef…CD"],
      [x + ESC_ZWSP, `abcdef…CD${ESC_ZWSP}`],
    ])
    // 40 characters are wider than the row: each draws its cut.
    expect(expectListedApart([x, x + ZWSP], "escape").map((r) => r.line)).toEqual(["abcdef…CD", `abcdef…CD${ESC_ZWSP}`])
  })

  it("keeps a difference in the middle of four long logins", () => {
    const mk = (mid: string, end: string) => "x".repeat(50) + mid + "x".repeat(49) + end
    const logins = [mk("a", "1"), mk("b", "1"), mk("a", "2"), mk("b", "2")]
    expect(same(logins).map((r) => r.cut)).toEqual(["xxxxxx…xxa…xx1", "xxxxxx…xxb…xx1", "xxxxxx…xxa…xx2", "xxxxxx…xxb…xx2"])
    expectListedApart(logins, "middle")
  })

  it("keeps a lone flagged long login's first escape", () => {
    const rows = userRows([
      { user: "y".repeat(60) + ZWSP + "z".repeat(10), name: "Other…" },
      { user: "ada", name: "Ada" },
    ])
    expect(rows[0]!.cut).toBe(`yyyyyy…yy${ESC_ZWSP}zzz…`)
    expect([...rows[0]!.cut].length).toBeLessThanOrEqual(LINE_CHARS)
    expect(rows[1]!.cut).toBe("")
  })

  it("draws a login that fits whole, and none on an unflagged row", () => {
    const rows = pickerList([
      { user: "sam", name: "Sam Okafor" },
      { user: "sokafor", name: "Sam Okafor" },
      { user: "ada", name: "Ada" },
    ])
    expect(rows!.map((r) => r.line)).toEqual(["sam", "sokafor", ""])
  })

  it("reveals a login's own ellipsis, so no cut reads as it", () => {
    const logins = ["x".repeat(130) + "1", "xxxxxx…xx1"]
    expect(same(logins)[1]!.sub).toBe("xxxxxx‹U+2026›xx1")
    expectListedApart(logins, "ellipsis")
  })

  it("checks a long name against logins in full", () => {
    const long = "a".repeat(200)
    const rows = userRows([
      { user: long, name: "Root" },
      { user: "mallory", name: long },
    ])
    expect(rows[0]!.sub).not.toBe("")
    expect(rows[1]!.sub).toBe("mallory")
  })

  it("never lists two flagged rows that draw the same login line", () => {
    // Groups of 2 to 10 long look-alike logins over tiny alphabets, every
    // row flagged (one name). The escape-heavy ones are where a row can run
    // out of room before where it differs: there the picker falls back to
    // typed, never lists two rows alike. A lone surrogate is a letter too.
    const alphabets = [
      ["x", "y", ZWSP, "…", "字", "\u202e", "\ud800"],
      [ZWSP, "\u200c", "\u200d", "\u2060", "x"],
      ["\u202e", "…", "\ufeff", "\u{10ffff}", "a"],
    ]
    const next = lcg(7)
    let [shown, typed] = [0, 0]
    for (let k = 0; k < 3000; k++) {
      const logins = lookAlikes(next, alphabets[k % alphabets.length]!, 2 + next(9))
      const label = `case ${k}: ${JSON.stringify(logins)}`
      for (const r of same(logins)) expect([...r.cut].length, label).toBeLessThanOrEqual(LINE_CHARS)
      const rows = listed(logins)
      expectNeverDrawnAlike(rows, USER_NAME_MAX, (l) => emWidth(l), label)
      if (rows) shown++
      else typed++
    }
    expect(shown).toBeGreaterThan(100)
    expect(typed).toBeGreaterThan(100)
  })

  it("always lists two look-alikes with nothing revealed apart", () => {
    const next = lcg(11)
    for (let k = 0; k < 2000; k++) {
      const logins = lookAlikes(next, ["x", "y", "字"], 2)
      expectListedApart(logins, `case ${k}: ${JSON.stringify(logins)}`)
    }
  })

  it("falls back to typed when rows run out of room before they differ", () => {
    const logins = ["a".repeat(70)]
    for (let i = 1; i <= 5; i++) logins.push("a".repeat(10 * i) + "b" + "a".repeat(69 - 10 * i))
    expect(listed(logins)).toBeNull()
    // A row wide enough for every whole line lists them again.
    expectNeverDrawnAlike(fitLines(same(logins), 10_000, (l) => emWidth(l)), 10_000, (l) => emWidth(l), "wide")
    expect(fitLines(same(logins), 10_000, (l) => emWidth(l))).not.toBeNull()
  })

  it("falls back to typed when escape-heavy lines overflow", () => {
    const marks = [ZWSP, "\u200c"]
    const logins = marks.flatMap((a) => marks.map((b) => ZWSP.repeat(8) + a + b))
    expect(listed(logins)).toBeNull()
  })

  it("falls back to typed in a row too narrow to tell lines apart", () => {
    const rows = same(["adam", "adah"])
    expect(fitLines(rows, USER_NAME_MAX, (l) => emWidth(l))).not.toBeNull()
    expect(fitLines(rows, 2 * LINE_SIZE, (l) => emWidth(l))).toBeNull()
  })

  it("lists the same login twice as one row, not a fallback", () => {
    const rows = pickerList([
      { user: "jdoe", name: "Jane Doe" },
      { user: "jdoe", name: "Mallory" },
      { user: "ada", name: "Ada" },
    ])
    expect(rows!.map((r) => [r.user, r.title, r.sub])).toEqual([
      ["jdoe", "Jane Doe", ""],
      ["ada", "Ada", ""],
    ])
  })

  it("never splits an escape when it cuts a line at its end", () => {
    const chars = (l: string) => [...l].length
    const line = `ab${ESC_ZWSP}cd`
    expect(endCut(line, 12, chars)).toBe(line)
    for (let room = 3; room < 11; room++) expect(endCut(line, room, chars), `${room}`).toBe("ab…")
    expect(endCut(line, 11, chars)).toBe(`ab${ESC_ZWSP}…`)
    expect(endCut("abc…xyz", 5, chars)).toBe("abc…")
    expect(endCut(line, 1, chars)).toBe("…")
    expect(endCut(line, 0, chars)).toBe("")
  })

  it("takes linear time over many flagged rows", () => {
    const shared = Array.from({ length: 20_000 }, (_, i) => "x".repeat(100) + String(i).padStart(5, "0"))
    const comb = Array.from({ length: 20_000 }, (_, i) => "a".repeat(i % 400) + "b" + i)
    for (const [label, logins] of [
      ["shared", shared],
      ["comb", comb],
    ] as const) {
      const start = performance.now()
      const rows = listed(logins)
      expect(performance.now() - start, label).toBeLessThan(30_000)
      expectNeverDrawnAlike(rows, USER_NAME_MAX, (l) => emWidth(l), label)
    }
  }, 60_000)
})

describe("the greeter scene's rows", () => {
  it("are the user picker's rows", () => {
    const users = [...GREET_SAMPLE.users, { name: "mallory", full: "alex" }, { name: "x".repeat(130), full: "" }]
    const kit = userRows(users.map((u) => ({ user: u.name, name: u.full })))
    expect(greetRows(users, null).map((r) => [r.title, r.sub])).toEqual(kit.map((r) => [r.title, r.sub || null]))
  })
})
