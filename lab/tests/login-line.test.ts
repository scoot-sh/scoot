// The user picker's login line when it is too long for its row (the twin
// of scootui's entry/picker_login_line_tests.rs): the cut keeps where each
// flagged login differs from the others and its first escape, and no two
// flagged rows draw the same line, cut or whole.
import { describe, expect, it } from "vitest"
import { GREET_SAMPLE, userRows as greetRows } from "../src/greet"
import { LINE_CHARS } from "../src/scene/auth/login-line"
import { userRows, type UserRow } from "../src/scene/auth/user-rows"

const ZWSP = "​"
const ESC_ZWSP = "‹U+200B›"
const same = (logins: string[]) => userRows(logins.map((user) => ({ user, name: "Same" })))

/** What each flagged row can draw (its whole line where it fits, else its cut line): no row's either may equal another's either. */
function expectNeverDrawnAlike(rows: UserRow[], label: string) {
  const drawn = rows.filter((r) => r.sub).map((r) => [r.sub, r.cut])
  drawn.forEach((a, i) => drawn.slice(i + 1).forEach((b) => a.forEach((x) => b.forEach((y) => expect(x, `${label}: ${JSON.stringify(drawn)}`).not.toBe(y)))))
}

describe("the user picker's login line, cut", () => {
  it("draws two long logins that differ only past the cut differently", () => {
    const rows = same(["x".repeat(130) + "1", "x".repeat(130) + "2"])
    expect(rows.map((r) => [r.sub, r.cut])).toEqual([
      ["xxxxxx…xx1", "xxxxxx…xx1"],
      ["xxxxxx…xx2", "xxxxxx…xx2"],
    ])
    expectNeverDrawnAlike(rows, "end")
  })

  it("keeps the escape of a long login that differs from another only by a zero width space", () => {
    const x = "abcdefghijklmnopqrstuvwxyz0123456789ABCD"
    const rows = same([x, x + ZWSP])
    expect(rows.map((r) => [r.sub, r.cut])).toEqual([
      [x, "abcdef…CD"],
      [x + ESC_ZWSP, `abcdef…CD${ESC_ZWSP}`],
    ])
    expectNeverDrawnAlike(rows, "escape")
  })

  it("keeps a difference in the middle of four long logins", () => {
    const mk = (mid: string, end: string) => "x".repeat(50) + mid + "x".repeat(49) + end
    const rows = same([mk("a", "1"), mk("b", "1"), mk("a", "2"), mk("b", "2")])
    expect(rows.map((r) => r.cut)).toEqual(["xxxxxx…xxax…xx1", "xxxxxx…xxbx…xx1", "xxxxxx…xxax…xx2", "xxxxxx…xxbx…xx2"])
    expectNeverDrawnAlike(rows, "middle")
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

  it("reveals a login's own ellipsis, so no cut reads as it", () => {
    const rows = same(["x".repeat(130) + "1", "xxxxxx…xx1"])
    expect(rows[1]!.sub).toBe("xxxxxx‹U+2026›xx1")
    expectNeverDrawnAlike(rows, "ellipsis")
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

  it("never draws two flagged rows' login lines alike", () => {
    // Groups of up to four long look-alike logins over a tiny alphabet (an
    // invisible, an ellipsis, a wide letter and a lone surrogate among
    // them), all sharing one name, so every row is flagged.
    const alphabet = ["x", "y", ZWSP, "…", "字", "‮", "\ud800"]
    let seed = 7
    const next = (n: number) => {
      seed = (seed * 1103515245 + 12345) % 2 ** 31
      return Math.floor((seed / 2 ** 31) * n)
    }
    for (let k = 0; k < 2000; k++) {
      const base = Array.from({ length: next(140) }, () => alphabet[next(2)]!).join("")
      const n = 2 + next(3)
      const logins: string[] = []
      while (logins.length < n) {
        const cps = [...base]
        for (let m = next(4); m > 0; m--) cps.splice(next(cps.length + 1), 0, alphabet[next(alphabet.length)]!)
        const login = cps.join("")
        if (login && !logins.includes(login)) logins.push(login)
      }
      const rows = same(logins)
      expect(rows.every((r) => r.cut !== "")).toBe(true)
      expectNeverDrawnAlike(rows, `case ${k}: ${JSON.stringify(logins)}`)
    }
  })
})

describe("the greeter scene's rows", () => {
  it("are the user picker's rows", () => {
    const users = [...GREET_SAMPLE.users, { name: "mallory", full: "alex" }, { name: "x".repeat(130), full: "" }]
    const kit = userRows(users.map((u) => ({ user: u.name, name: u.full })))
    expect(greetRows(users, null).map((r) => [r.title, r.sub])).toEqual(kit.map((r) => [r.title, r.sub || null]))
  })
})
