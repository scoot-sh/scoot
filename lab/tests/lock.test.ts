import { describe, expect, it } from "vitest"
import { GAP_BY_ID } from "../src/fidelity"
import { LOCK_GAPS, drawnGaps, state } from "../src/state"
import {
  LOCK,
  STRINGS,
  TEXT_MAX,
  alphaAt,
  cleanText,
  clockPx,
  clockText,
  effectiveVariant,
  estimate,
  fitLine,
  graphemes,
  initialsOf,
  lockChoice,
  lockLayout,
  lockStatus,
  lockoutText,
  maskCapacity,
  maskDots,
  maskScrolled,
  scrimPair,
  scrimStops,
  shakeAt,
  shownChars,
  solveScrim,
  solverInks,
  textSide,
  worstRatio,
  wrapLines,
  type LockInput,
  type LockLayout,
  type Sample,
} from "../src/scene/lock/layout"
import { SAMPLE_CHARS, SAMPLE_CHECKING_MS, nextLock, type LockModel } from "../src/scene/lock/options"

const base: LockInput = { state: "idle", chars: 0, caps: false, layout: null, lockoutSeconds: 30 }
/** The brief's §4 pam_faillock example, verbatim. */
const FAILLOCK = "Account temporarily locked due to 3 failed logins (10 minutes left to unlock)"
const ELLIPSIS = String.fromCodePoint(0x2026)
const ch = (...cps: number[]) => String.fromCodePoint(...cps)

/** The positions https://linear.app/yackey-labs/document/scootlock-visual-spec-558ee2f78234 tabulates. */
function table(l: LockLayout) {
  return {
    date: [l.date.x, l.date.y],
    clock: [l.clock.x, l.clock.y, l.clock.size],
    avatar: l.avatar && [l.avatar.x, l.avatar.y, l.avatar.w],
    name: l.name && [l.name.x, l.name.y],
    field: l.field && [l.field.x, l.field.y, l.field.w, l.field.h],
    message: l.message && [l.message.x, l.message.y, l.message.w, l.message.h],
    column: [l.column.x, l.column.y, l.column.w, l.column.h],
  }
}
/** Every drawn element's box stays inside the output, `LOCK.margin` from the top and bottom edges. */
function inBounds(l: LockLayout, w: number, h: number) {
  const boxes = [
    [l.clock.y, l.clock.y + l.clock.line],
    [l.date.y, l.date.y + l.date.line],
    l.avatar && [l.avatar.y, l.avatar.y + l.avatar.h],
    l.name && [l.name.y, l.name.y + l.name.line],
    l.field && [l.field.y, l.field.y + l.field.h],
    l.message && [l.message.y, l.message.y + l.message.h],
  ].filter(Boolean) as number[][]
  for (const [a, b] of boxes) {
    expect(a).toBeGreaterThanOrEqual(LOCK.margin)
    expect(b).toBeLessThanOrEqual(h - LOCK.margin)
  }
  for (const r of [l.field, l.message, l.column].filter(Boolean) as { x: number; w: number }[]) {
    expect(r.x).toBeGreaterThanOrEqual(0)
    expect(r.x + r.w).toBeLessThanOrEqual(w)
  }
}

describe("lock geometry", () => {
  it("sizes the clock from the output height: H × 0.15 on the 8 px step held to 72..200, H × 0.12 (at least 48) under 720", () => {
    expect(clockPx(1080)).toBe(160)
    expect(clockPx(800)).toBe(120)
    expect(clockPx(1440)).toBe(200)
    expect(clockPx(2160)).toBe(200)
    expect(clockPx(720)).toBe(112)
    expect(clockPx(719)).toBe(88)
    expect(clockPx(480)).toBe(56)
    expect(clockPx(300)).toBe(48)
  })

  it("falls back from editorial to hero on a narrow output or a centred subject", () => {
    expect(effectiveVariant("editorial", 1920, 1080, "right")).toBe("editorial")
    expect(effectiveVariant("editorial", 1920, 1080, null)).toBe("editorial")
    expect(effectiveVariant("editorial", 1920, 1080, "center")).toBe("hero")
    expect(effectiveVariant("editorial", 1080, 1920, "right")).toBe("hero")
    expect(effectiveVariant("editorial", 1200, 1000, "right")).toBe("hero")
    expect(effectiveVariant("editorial", 640, 480, "right")).toBe("editorial")
    expect(effectiveVariant("card", 1080, 1920, "center")).toBe("card")
  })

  it("puts the text column in the third opposite the subject, left when unknown", () => {
    expect(textSide("right")).toBe("left")
    expect(textSide("left")).toBe("right")
    expect(textSide(null)).toBe("left")
  })

  // The spec's tables (https://linear.app/yackey-labs/document/scootlock-visual-spec-558ee2f78234), pinned.
  it("matches the spec's editorial tables at 1920x1080, 1280x800 and 2560x1440", () => {
    expect(table(lockLayout("editorial", 1920, 1080, { composition: "right" }))).toEqual({
      date: [152, 497],
      clock: [152, 532, 160],
      avatar: [152, 756, 40],
      name: [204, 764],
      field: [152, 820, 360, 48],
      message: [152, 880, 448, 40],
      column: [152, 497, 448, 423],
    })
    expect(table(lockLayout("editorial", 1280, 800, { composition: "right" }))).toEqual({
      date: [104, 368],
      clock: [104, 398, 120],
      avatar: [104, 566, 40],
      name: [156, 574],
      field: [104, 630, 320, 44],
      message: [104, 686, 400, 40],
      column: [104, 368, 400, 358],
    })
    expect(table(lockLayout("editorial", 2560, 1440, { composition: "right" }))).toEqual({
      date: [208, 662],
      clock: [208, 702, 200],
      avatar: [208, 982, 40],
      name: [260, 990],
      field: [208, 1046, 360, 48],
      message: [208, 1106, 560, 40],
      column: [208, 662, 560, 484],
    })
  })

  it("matches the spec's hero table", () => {
    expect(table(lockLayout("hero", 1920, 1080, {}))).toEqual({
      date: [960, 449],
      clock: [960, 281, 160],
      avatar: [928, 648, 64],
      name: [960, 724],
      field: [780, 764, 360, 48],
      message: [740, 824, 440, 40],
      column: [736, 281, 448, 583],
    })
    expect(table(lockLayout("hero", 1280, 800, {}))).toMatchObject({ clock: [640, 208, 120], avatar: [612, 480, 56], field: [480, 588, 320, 44], message: [440, 644, 400, 40] })
    expect(table(lockLayout("hero", 2560, 1440, {}))).toMatchObject({ clock: [1280, 374, 200], avatar: [1248, 864, 64], field: [1100, 980, 360, 48], message: [1060, 1040, 440, 40] })
  })

  it("lays the editorial column on one edge, top to bottom, the solver column around all of it", () => {
    const l = lockLayout("editorial", 1920, 1080, { composition: "right", time: "9:06" })
    expect(l.date.kind).toBe("kicker")
    expect(l.date.y).toBeLessThan(l.clock.y)
    expect(l.clock.y + l.clock.line).toBeLessThan(l.avatar!.y)
    expect(l.avatar!.y + l.avatar!.h).toBeLessThan(l.field!.y)
    expect(l.field!.y + l.field!.h).toBeLessThan(l.message!.y)
    expect(l.column.y).toBe(l.date.y)
    expect(l.column.y + l.column.h).toBe(l.message!.y + l.message!.h)
    // The message gets the column's width, wider than the field, on two lines.
    expect(l.message!.w).toBeGreaterThan(l.field!.w)
    expect(l.message!.lines).toBe(2)
  })

  it("mirrors the editorial column for a subject on the left, and caps the inset on wide outputs", () => {
    const l = lockLayout("editorial", 1920, 1080, { composition: "left" })
    expect(l.side).toBe("right")
    expect(l.field!.x + l.field!.w).toBe(1920 - 152)
    expect(l.message!.x + l.message!.w).toBe(1920 - 152)
    expect(lockLayout("editorial", 3440, 1440, {}).clock.x).toBe(LOCK.editorial.xMax)
  })

  it("fits a 640x480 output: the clock at H × 0.12, the date on its line, the column raised to the margin", () => {
    for (const v of ["editorial", "hero", "card", "column"] as const)
      for (const composition of ["left", "right"] as const) {
        const l = lockLayout(v, 640, 480, { composition })
        expect(l.clock.size).toBe(56)
        expect(l.date.kind).toBe("merged")
        inBounds(l, 640, 480)
      }
    const ed = lockLayout("editorial", 640, 480, { composition: "right" })
    expect(ed.message!.y + ed.message!.h).toBe(480 - LOCK.margin)
    // The merged date follows the time on its line, never over it.
    expect(ed.date.x).toBeGreaterThan(ed.clock.x)
    const right = lockLayout("editorial", 640, 480, { composition: "left" })
    expect(right.clock.x).toBeLessThan(right.date.x)
  })

  it("keeps every output from 640x480 to 3840x2160 inside its margins", () => {
    const sizes = [
      [640, 480],
      [800, 600],
      [1024, 768],
      [1280, 720],
      [1280, 800],
      [1366, 768],
      [1920, 1080],
      [1920, 1200],
      [2560, 1080],
      [2560, 1440],
      [3840, 2160],
    ] as const
    for (const [w, h] of sizes)
      for (const v of ["editorial", "hero", "card"] as const) inBounds(lockLayout(effectiveVariant(v, w, h, "right"), w, h, { composition: "right" }), w, h)
  })

  it("draws only the date and clock on an output without input", () => {
    for (const v of ["editorial", "hero", "card", "column"] as const) {
      const l = lockLayout(v, 1920, 1080, { output: "other" })
      expect([l.avatar, l.name, l.field, l.message, l.panel]).toEqual([null, null, null, null, null])
      expect(l.clock.size).toBe(160)
    }
  })

  it("puts the glow 40 % down the clock, 0.9 of its width across", () => {
    const l = lockLayout("editorial", 1920, 1080, { time: "14:07" })
    expect(l.glow.y).toBe(l.clock.y + 64)
    expect(l.glow.r).toBe(403)
  })

  it("centres hero, card and column on the output, 16 px from the name to the field", () => {
    for (const v of ["hero", "card", "column"] as const) {
      const l = lockLayout(v, 1920, 1080, {})
      expect(l.field!.x + l.field!.w / 2).toBe(960)
      expect(l.field!.y - (l.name!.y + l.name!.line)).toBe(16)
      expect(l.date.kind).toBe("below")
    }
    const card = lockLayout("card", 1920, 1080, {})
    expect(card.panel!.w).toBe(440)
    expect(card.message!.y + card.message!.h).toBeLessThanOrEqual(card.panel!.y + card.panel!.h - LOCK.card.pad)
  })
})

describe("lock field", () => {
  it("fits dots on the 14 px step beside the trailing slot, and scrolls past that", () => {
    const free = maskCapacity(360, 0)
    expect(free).toBe(23)
    expect(maskCapacity(360, 2)).toBeLessThan(free)
    expect(maskDots(40, free)).toBe(free)
    expect(maskScrolled(40, free)).toBe(true)
    expect(maskScrolled(free, free)).toBe(false)
    expect(maskDots(3.7, free)).toBe(3)
    expect(maskDots(-1, free)).toBe(0)
    expect(maskCapacity(0, 4)).toBe(0)
  })

  it("keeps dots only while typing and checking (a failure zeroes the buffer)", () => {
    expect(shownChars("typing", 7)).toBe(7)
    expect(shownChars("checking", 9)).toBe(9)
    for (const s of ["idle", "failed", "lockout", "disabled"] as const) expect(shownChars(s, 9)).toBe(0)
  })

  it("gives each state its field look and line (the brief's strings)", () => {
    expect(lockStatus(base)).toMatchObject({ fill: "rest", ring: "none", caret: true, input: true, line: { text: STRINGS.rest, weight: 400 } })
    expect(lockStatus({ ...base, state: "typing" })).toMatchObject({ fill: "full", ring: "accent", input: true, line: null })
    expect(lockStatus({ ...base, state: "failed" })).toMatchObject({ ring: "urgent", input: true, line: { text: STRINGS.failed, weight: 500 }, slot: { alert: true } })
    expect(lockStatus({ ...base, state: "lockout", lockoutSeconds: 8 })).toMatchObject({ fill: "rest", ring: "none", caret: false, input: false, line: { text: "Too many attempts. Try again in 8 seconds." } })
    expect(lockStatus({ ...base, state: "lockout", message: FAILLOCK }).line?.text).toBe(FAILLOCK)
    expect(lockStatus({ ...base, state: "disabled" })).toMatchObject({ fill: "rest", ring: "none", caret: false, input: false, line: null })
    expect(lockStatus({ ...base, state: "disabled", message: "No PAM service" }).line?.text).toBe("No PAM service")
  })

  it("drops keys while checking, shows the dim ring at once, and the spinner and text only from 300 ms, still from 10 s", () => {
    const at = (ms: number) => lockStatus({ ...base, state: "checking", checkingMs: ms })
    expect(at(0)).toMatchObject({ ring: "dim", caret: false, input: false, line: null, slot: { spinner: "none" } })
    expect(at(299).slot.spinner).toBe("none")
    expect(at(300)).toMatchObject({ line: { text: STRINGS.busy }, slot: { spinner: "spin" } })
    expect(at(10_000)).toMatchObject({ line: { text: STRINGS.still }, slot: { spinner: "still" } })
  })

  it("puts caps lock in the slot and on the line, under a state's own message", () => {
    const caps = lockStatus({ ...base, state: "typing", caps: true, layout: "de" })
    expect(caps.line).toEqual({ text: STRINGS.caps, weight: 500 })
    expect(caps.slot).toMatchObject({ caps: true, layout: "DE" })
    expect(lockStatus({ ...base, caps: true }).line?.text).toBe(STRINGS.caps)
    const failed = lockStatus({ ...base, state: "failed", caps: true })
    expect(failed.line?.text).toBe(STRINGS.failed)
    expect(failed.slot.caps).toBe(true)
  })

  it("formats a lockout in seconds, then minutes", () => {
    expect(lockoutText(1)).toBe("Too many attempts. Try again in 1 second.")
    expect(lockoutText(58.2)).toBe("Too many attempts. Try again in 59 seconds.")
    expect(lockoutText(59.2)).toBe("Too many attempts. Try again in 1 minute.")
    expect(lockoutText(600)).toBe("Too many attempts. Try again in 10 minutes.")
    expect(lockoutText(0)).toBe("Too many attempts. Try again in 1 second.")
  })

  it("shakes three damped times and ends at rest", () => {
    expect(shakeAt(0)).toBe(0)
    expect(shakeAt(LOCK.shake.ms)).toBe(0)
    expect(shakeAt(LOCK.shake.ms / 12)).toBeCloseTo(7.66, 1)
    expect(shakeAt((3 * LOCK.shake.ms) / 12)).toBeCloseTo(-4.49, 1)
    expect(shakeAt((5 * LOCK.shake.ms) / 12)).toBeCloseTo(2.64, 1)
    for (let t = 0; t <= LOCK.shake.ms; t += 5) expect(Math.abs(shakeAt(t))).toBeLessThanOrEqual(LOCK.shake.amp)
  })
})

describe("lock text", () => {
  const m14 = estimate(14)

  it("cleans untrusted text to one line: control, bidi and line separators become spaces", () => {
    expect(cleanText(`a\nb${ch(7)}c${ch(0x202e)}d${ch(0x2066)}e${ch(0x200f)}f${ch(0x2028)}g`)).toBe("a b c d e f g")
    expect(cleanText("  ")).toBeNull()
    expect(cleanText(null)).toBeNull()
    expect(cleanText("Account\ttemporarily  locked")).toBe("Account temporarily locked")
  })

  it("wraps the pam_faillock message onto the two reserved lines at the column's width, whole", () => {
    const l = lockLayout("editorial", 1920, 1080, {})
    const lines = wrapLines(FAILLOCK, l.message!.w, m14, l.message!.lines)
    expect(lines).toHaveLength(2)
    expect(lines.join(" ")).toBe(FAILLOCK)
    for (const ln of lines) expect(m14(ln)).toBeLessThanOrEqual(l.message!.w)
    // On the old one-line row at the field's width it was cut.
    expect(fitLine(FAILLOCK, 360, m14).endsWith(ELLIPSIS)).toBe(true)
    // Centred layouts and the smallest output take it whole too.
    for (const [v, w, h] of [["hero", 1920, 1080], ["editorial", 1280, 800], ["editorial", 640, 480]] as const) {
      const m = lockLayout(v, w, h, {}).message!
      expect(wrapLines(FAILLOCK, m.w, m14, m.lines).join(" ")).toBe(FAILLOCK)
    }
  })

  it("ellipsizes a message only past two lines", () => {
    const long = `${FAILLOCK} ${FAILLOCK} ${FAILLOCK}`
    const lines = wrapLines(long, 448, m14, 2)
    expect(lines).toHaveLength(2)
    expect(lines[1]!.endsWith(ELLIPSIS)).toBe(true)
    for (const ln of lines) expect(m14(ln)).toBeLessThanOrEqual(448)
    expect(wrapLines("short", 448, m14, 2)).toEqual(["short"])
  })

  it("breaks between graphemes, never inside one, and caps by width rather than count", () => {
    const family = ch(0x1f468, 0x200d, 0x1f469, 0x200d, 0x1f467) // one grapheme, five code points
    expect(graphemes(family)).toHaveLength(1)
    const flag = ch(0x1f1e9, 0x1f1ea)
    const cut = fitLine(flag.repeat(40), 200, m14)
    expect(cut.endsWith(ELLIPSIS)).toBe(true)
    expect(graphemes(cut.slice(0, -1)).every((g) => g === flag)).toBe(true)
    // A long word with no spaces breaks into the lines, each within the width.
    for (const ln of wrapLines("x".repeat(120), 300, m14, 2)) expect(m14(ln)).toBeLessThanOrEqual(300)
    // Wide graphemes fit fewer per line than narrow ones.
    const wide = (s: string) => graphemes(s).reduce((a, g) => a + (g === "W" ? 14 : 4), 0)
    expect(graphemes(fitLine("W".repeat(100), 100, wide)).length).toBeLessThan(graphemes(fitLine("i".repeat(100), 100, wide)).length)
    // Bounded work on absurd input.
    expect(graphemes(fitLine("y".repeat(100_000), 1e9, () => 0)).length).toBe(100_000)
    expect(graphemes(wrapLines("y ".repeat(50_000), 100, m14, 2).join("")).length).toBeLessThanOrEqual(TEXT_MAX)
  })

  it("fits the display name to its width on one line", () => {
    const l = lockLayout("editorial", 1920, 1080, {})
    const m20 = estimate(20)
    expect(fitLine("Alex Rivera", l.name!.w, m20)).toBe("Alex Rivera")
    const long = fitLine("Maximilian Alexander von Hohenberg-Lichtenstein", l.name!.w, m20)
    expect(long.endsWith(ELLIPSIS)).toBe(true)
    expect(m20(long)).toBeLessThanOrEqual(l.name!.w)
  })

  it("draws two initials for First Last, one for one word, by grapheme", () => {
    expect(initialsOf("Alex Rivera")).toBe("AR")
    expect(initialsOf("  alex   de la rivera ")).toBe("AR")
    expect(initialsOf("Élodie")).toBe("É")
    expect(initialsOf("")).toBe("?")
    expect(initialsOf(ch(0x202e))).toBe("?")
    expect(LOCK.avatar.letter).toBe(0.4)
  })

  it("drops am/pm from the clock", () => {
    expect(clockText("9:06 pm")).toBe("9:06")
    expect(clockText("9:06 A.M.")).toBe("9:06")
    expect(clockText("21:06")).toBe("21:06")
  })
})

describe("lock scrim", () => {
  const afterglow = { bg: "#141615", fg: "#f1efea" }
  const linen = { bg: "#f7f2ea", fg: "#1d2433" }
  const at = (x: number, rgb: [number, number, number]): Sample => ({ x, rgb })

  it("interpolates the profile's alpha across the output", () => {
    const stops = scrimStops("left", 0.55, 0.25)
    expect(alphaAt(stops, 0)).toBe(0.55)
    expect(alphaAt(stops, 0.38)).toBe(0.55)
    expect(alphaAt(stops, 0.72)).toBe(0.25)
    expect(alphaAt(stops, 1)).toBe(0.25)
    expect(alphaAt(stops, 0.465)).toBeCloseTo(0.55 - 0.18 / 2, 5)
  })

  it("keeps the profile when every ink already reads, and raises it in 0.05 steps when not", () => {
    const stops = scrimStops("left", 0.55, 0.25)
    const inks = solverInks("editorial")
    expect(solveScrim(afterglow.bg, afterglow.fg, stops, inks, [at(0.1, [40, 30, 50])])).toBe(0)
    const bright = [at(0.1, [230, 200, 240]), at(0.2, [250, 250, 250])]
    const d = solveScrim(afterglow.bg, afterglow.fg, stops, inks, bright)
    expect(d).toBeGreaterThan(0)
    expect(Math.round(d * 100) % 5).toBe(0)
    for (const ink of inks) expect(worstRatio(afterglow.bg, afterglow.fg, stops, d, ink, bright)).toBeGreaterThanOrEqual(ink.ratio)
    expect(inks.some((ink) => worstRatio(afterglow.bg, afterglow.fg, stops, d - 0.05, ink, bright) < ink.ratio)).toBe(true)
  })

  it("solves for the dimmest ink, the 80 % kicker, not the full foreground", () => {
    const stops = scrimStops("left", 0.55, 0.25)
    const s = [at(0.1, [200, 200, 200])]
    const fgOnly = solveScrim(afterglow.bg, afterglow.fg, stops, [{ alpha: 1, ratio: 4.5 }], s)
    const withKicker = solveScrim(afterglow.bg, afterglow.fg, stops, solverInks("editorial"), s)
    expect(withKicker).toBeGreaterThan(fgOnly)
    expect(solverInks("hero").some((i) => i.alpha === LOCK.kicker.alpha)).toBe(false)
  })

  it("judges a sample on the ramp at the ramp's alpha, not the text side's", () => {
    const stops = scrimStops("left", 0.55, 0.25)
    const px: [number, number, number] = [200, 170, 200]
    const flat = solveScrim(afterglow.bg, afterglow.fg, stops, solverInks("editorial"), [at(0.1, px)])
    const ramp = solveScrim(afterglow.bg, afterglow.fg, stops, solverInks("editorial"), [at(0.6, px)])
    expect(ramp).toBeGreaterThan(flat)
  })

  it("raises a light look's scrim over a dark picture, capped at 0.8", () => {
    const stops = scrimStops("left", 0.3, 0.1)
    const black = [at(0.1, [0, 0, 0])]
    const d = solveScrim(linen.bg, linen.fg, stops, solverInks("editorial"), black)
    for (const ink of solverInks("editorial")) expect(worstRatio(linen.bg, linen.fg, stops, d, ink, black)).toBeGreaterThanOrEqual(ink.ratio)
    expect(0.3 + solveScrim("#808080", "#7f7f7f", stops, solverInks("editorial"), black)).toBeCloseTo(0.8, 5)
    expect(solveScrim(linen.bg, linen.fg, stops, solverInks("editorial"), [])).toBe(0)
  })

  it("runs the editorial scrim from the text side to the subject side", () => {
    expect(scrimPair("editorial", false)).toEqual([0.55, 0.25])
    expect(scrimPair("editorial", true)).toEqual([0.3, 0.1])
    const right = scrimStops("right", 0.55, 0.25)
    expect(right[0]).toEqual({ at: 0, a: 0.25 })
    expect(right.at(-1)).toEqual({ at: 1, a: 0.55 })
    for (let i = 1; i < right.length; i++) expect(right[i]!.at).toBeGreaterThan(right[i - 1]!.at)
    expect(scrimStops("center", 0.55, 0.55)).toEqual([{ at: 0, a: 0.55 }, { at: 1, a: 0.55 }])
  })
})

describe("nextLock", () => {
  const cur: LockModel = {
    variant: "editorial",
    state: "idle",
    chars: 0,
    message: null,
    caps: false,
    layout: null,
    lockoutSeconds: 30,
    checkingMs: 1200,
    output: "focused",
    user: "Alex Rivera",
  }

  it("applies a state with its sample dots, its own message and a fresh check time", () => {
    const r = nextLock({ ...cur, message: "old" }, { state: "typing", caps: true, layout: "de", open: true })
    expect(r).toMatchObject({ ok: true, open: true, lock: { state: "typing", chars: SAMPLE_CHARS.typing, message: null, caps: true, layout: "de" } })
    expect(nextLock(cur, { state: "checking", chars: 3 })).toMatchObject({ ok: true, lock: { chars: 3 } })
    expect(nextLock({ ...cur, checkingMs: 100 }, { state: "checking" })).toMatchObject({ ok: true, lock: { checkingMs: SAMPLE_CHECKING_MS } })
    expect(nextLock(cur, { state: "checking", checkingMs: 100 })).toMatchObject({ ok: true, lock: { checkingMs: 100 } })
  })

  it("cleans the display name by the lock's one rule", () => {
    expect(nextLock(cur, { user: ` Alex${ch(0x202e)}\nRivera ` })).toMatchObject({ ok: true, lock: { user: "Alex Rivera" } })
    expect(nextLock(cur, { user: `${ch(0x2066, 7)} ` }).ok).toBe(false)
  })

  it("refuses bad input", () => {
    for (const bad of [
      null,
      [],
      { variant: "swaylock" },
      { state: "wrong" },
      { chars: -1 },
      { chars: 1.5 },
      { caps: "yes" },
      { layout: "us de" },
      { layout: "x".repeat(13) },
      { lockoutSeconds: 0 },
      { checkingMs: -5 },
      { output: "left" },
      { user: "  " },
      { user: "x".repeat(65) },
      { message: 4 },
      { message: "x".repeat(481) },
      { colr: "red" },
    ])
      expect(nextLock(cur, bad).ok).toBe(false)
    expect(nextLock(cur, { layout: null, message: null })).toMatchObject({ ok: true, lock: { layout: null, message: null } })
    expect(nextLock(cur, { layout: "fr(bepo)" }).ok).toBe(true)
  })
})

describe("lock fidelity", () => {
  it("draws scootlock in native mode: the lock itself is no longer a gap", () => {
    expect(GAP_BY_ID.has("scootlock" as never)).toBe(false)
  })

  it("keeps only the subject side and the extra directions aspirational, drawn while the lock is open", () => {
    for (const id of LOCK_GAPS) expect(GAP_BY_ID.get(id)?.surfaces).toEqual(["lock"])
    const was = state.surfaces.lock
    try {
      state.surfaces.lock = true
      for (const id of LOCK_GAPS) {
        expect(drawnGaps(state.look, "aspirational")).toContain(id)
        expect(drawnGaps(state.look, "native")).not.toContain(id)
      }
      state.surfaces.lock = false
      for (const id of LOCK_GAPS) expect(drawnGaps(state.look, "aspirational")).not.toContain(id)
    } finally {
      state.surfaces.lock = was
    }
  })

  it("natively puts the text column on the left whatever the subject, hero only on a narrow output", () => {
    const native = { directions: false, subjectSide: false }
    // A subject on the left (Frostline, Sumi) or centred: scootlock still draws editorial on the left.
    expect(lockChoice("editorial", 1920, 1080, "left", native)).toEqual({ variant: "editorial", composition: null })
    expect(lockChoice("editorial", 1920, 1080, "center", native)).toEqual({ variant: "editorial", composition: null })
    // Narrower than 1.25:1: hero, as scootlock's layout::editorial decides.
    expect(lockChoice("editorial", 1080, 1080, "right", native)).toEqual({ variant: "hero", composition: null })
    // The lab-only directions fall back to what scootlock draws.
    expect(lockChoice("card", 1920, 1080, "right", native)).toEqual({ variant: "editorial", composition: null })
    expect(lockChoice("column", 1920, 1080, null, native)).toEqual({ variant: "editorial", composition: null })
    // hero stays hero.
    expect(lockChoice("hero", 1920, 1080, null, native)).toEqual({ variant: "hero", composition: null })
  })

  it("aspirationally follows the subject and keeps every direction", () => {
    const all = { directions: true, subjectSide: true }
    expect(lockChoice("editorial", 1920, 1080, "left", all)).toEqual({ variant: "editorial", composition: "left" })
    expect(lockChoice("editorial", 1920, 1080, "center", all)).toEqual({ variant: "hero", composition: "center" })
    expect(lockChoice("card", 1920, 1080, "right", all)).toEqual({ variant: "card", composition: "right" })
    expect(lockChoice("column", 1920, 1080, null, all)).toEqual({ variant: "column", composition: null })
  })
})
