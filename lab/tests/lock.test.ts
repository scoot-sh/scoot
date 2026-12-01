import { describe, expect, it } from "vitest"
import { GAP_BY_ID } from "../src/fidelity"
import { drawnGaps, state } from "../src/state"
import {
  LOCK,
  MESSAGE_MAX,
  STRINGS,
  cleanMessage,
  clockPx,
  clockText,
  effectiveVariant,
  initialOf,
  lockLayout,
  lockStatus,
  lockoutText,
  maskCapacity,
  maskDots,
  scrimPair,
  scrimStops,
  shakeAt,
  shownChars,
  solveScrim,
  textSide,
  worstRatio,
  type LockInput,
} from "../src/scene/lock/layout"
import { SAMPLE_CHARS, SAMPLE_CHECKING_MS, nextLock, type LockModel } from "../src/scene/lock/options"

const base: LockInput = { state: "idle", chars: 0, caps: false, layout: null, lockoutSeconds: 30 }

describe("lock geometry", () => {
  it("sizes the clock from the output height on the 8 px step, held to 72..200", () => {
    expect(clockPx(1080)).toBe(160)
    expect(clockPx(800)).toBe(120)
    expect(clockPx(1440)).toBe(200)
    expect(clockPx(300)).toBe(72)
    expect(clockPx(2160)).toBe(200)
  })

  it("falls back from editorial to hero on a narrow output or a centred subject", () => {
    expect(effectiveVariant("editorial", 1920, 1080, "right")).toBe("editorial")
    expect(effectiveVariant("editorial", 1920, 1080, null)).toBe("editorial")
    expect(effectiveVariant("editorial", 1920, 1080, "center")).toBe("hero")
    expect(effectiveVariant("editorial", 1080, 1920, "right")).toBe("hero")
    expect(effectiveVariant("editorial", 1200, 1000, "right")).toBe("hero")
    expect(effectiveVariant("card", 1080, 1920, "center")).toBe("card")
  })

  it("puts the text column in the third opposite the subject, left when unknown", () => {
    expect(textSide("right")).toBe("left")
    expect(textSide("left")).toBe("right")
    expect(textSide(null)).toBe("left")
  })

  it("lays the editorial column on one left edge at 8 % of the width", () => {
    const l = lockLayout("editorial", 1920, 1080, { composition: "right", time: "9:06" })
    expect(l.side).toBe("left")
    expect(l.clock.x).toBe(152)
    expect(l.date.kicker).toBe(true)
    expect(l.field).toMatchObject({ x: 152, w: 360, h: 48, radius: 24 })
    expect(l.avatar).toMatchObject({ x: 152, w: 40 })
    expect(l.message!.x).toBe(152)
    // Top to bottom: kicker, clock, user, field, message, all inside the output.
    expect(l.date.y).toBeLessThan(l.clock.y)
    expect(l.clock.y + l.clock.line).toBeLessThan(l.avatar!.y)
    expect(l.avatar!.y + l.avatar!.h).toBeLessThan(l.field!.y)
    expect(l.field!.y + l.field!.h).toBeLessThan(l.message!.y)
    expect(l.message!.y + l.message!.h).toBeLessThan(1080)
    // The solver's column covers every text element.
    expect(l.column.y).toBe(l.date.y)
    expect(l.column.y + l.column.h).toBe(l.message!.y + l.message!.h)
  })

  it("mirrors the editorial column for a subject on the left, and caps the inset on wide outputs", () => {
    const l = lockLayout("editorial", 1920, 1080, { composition: "left" })
    expect(l.side).toBe("right")
    expect(l.field!.x + l.field!.w).toBe(1920 - 152)
    expect(lockLayout("editorial", 3440, 1440, {}).clock.x).toBe(LOCK.editorial.xMax)
  })

  it("uses the compact field below 900 px of height", () => {
    const l = lockLayout("editorial", 1280, 800, {})
    expect(l.field).toMatchObject({ w: 320, h: 44, radius: 22 })
    expect(l.clock.size).toBe(120)
  })

  it("draws only the date and clock on an output without input", () => {
    for (const v of ["editorial", "hero", "card", "column"] as const) {
      const l = lockLayout(v, 1920, 1080, { output: "other" })
      expect([l.avatar, l.name, l.field, l.message, l.panel]).toEqual([null, null, null, null, null])
      expect(l.clock.size).toBe(160)
    }
  })

  it("centres hero, card and column on the output", () => {
    for (const v of ["hero", "card", "column"] as const) {
      const l = lockLayout(v, 1920, 1080, {})
      expect(l.field!.x + l.field!.w / 2).toBe(960)
      expect(l.clock.align).toBe("center")
      expect(l.date.kicker).toBe(false)
    }
    const card = lockLayout("card", 1920, 1080, {}).panel!
    const f = lockLayout("card", 1920, 1080, {}).field!
    expect(card.w).toBe(440)
    expect(f.y).toBeGreaterThan(card.y)
    expect(f.y + f.h).toBeLessThan(card.y + card.h)
  })
})

describe("lock field", () => {
  it("fits dots on the 14 px step beside the trailing slot, and caps them", () => {
    const free = maskCapacity(360, 0)
    expect(free).toBe(23)
    expect(maskCapacity(360, 2)).toBeLessThan(free)
    expect(maskDots(40, free)).toBe(free)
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
    expect(lockStatus(base)).toMatchObject({ fill: "rest", ring: "none", caret: true, line: { text: STRINGS.rest, weight: 400 } })
    expect(lockStatus({ ...base, state: "typing" })).toMatchObject({ fill: "full", ring: "accent", line: null })
    expect(lockStatus({ ...base, state: "failed" })).toMatchObject({ ring: "urgent", line: { text: STRINGS.failed, weight: 500 }, slot: { alert: true } })
    expect(lockStatus({ ...base, state: "lockout", lockoutSeconds: 8 })).toMatchObject({ fill: "rest", ring: "none", caret: false, line: { text: "Too many attempts. Try again in 8 seconds." } })
    expect(lockStatus({ ...base, state: "disabled" })).toMatchObject({ fill: "rest", ring: "none", caret: false, line: null })
    expect(lockStatus({ ...base, state: "disabled", message: "No PAM service" }).line?.text).toBe("No PAM service")
  })

  it("shows checking at once (dim ring) and the spinner and text only from 300 ms, still from 10 s", () => {
    const at = (ms: number) => lockStatus({ ...base, state: "checking", checkingMs: ms })
    expect(at(0)).toMatchObject({ ring: "dim", caret: false, line: null, slot: { spinner: "none" } })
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
    expect(lockoutText(60)).toBe("Too many attempts. Try again in 1 minute.")
    expect(lockoutText(600)).toBe("Too many attempts. Try again in 10 minutes.")
    expect(lockoutText(0)).toBe("Too many attempts. Try again in 1 second.")
  })

  it("draws PAM text as one capped line with no control or bidi characters", () => {
    expect(cleanMessage("a\nb\u0007c\u202Ed")).toBe("a b c d")
    expect(cleanMessage("  ")).toBeNull()
    expect(cleanMessage(null)).toBeNull()
    const long = cleanMessage("x".repeat(500))!
    expect([...long].length).toBe(MESSAGE_MAX)
    expect(long.endsWith("\u2026")).toBe(true)
    expect(lockStatus({ ...base, state: "failed", message: "Account\ttemporarily locked" }).line?.text).toBe("Account temporarily locked")
  })

  it("shakes three damped times and ends at rest", () => {
    expect(shakeAt(0)).toBe(0)
    expect(shakeAt(LOCK.shake.ms)).toBe(0)
    const peak = shakeAt(LOCK.shake.ms / 12)
    expect(peak).toBeCloseTo(7.66, 1)
    expect(shakeAt((3 * LOCK.shake.ms) / 12)).toBeCloseTo(-4.49, 1)
    for (let t = 0; t <= LOCK.shake.ms; t += 5) expect(Math.abs(shakeAt(t))).toBeLessThanOrEqual(LOCK.shake.amp)
  })
})

describe("lock scrim", () => {
  const afterglow = { bg: "#141615", fg: "#f1efea" }
  const linen = { bg: "#f7f2ea", fg: "#1d2433" }

  it("keeps the base alpha when the column already reads, and raises it in 0.05 steps when not", () => {
    const dark: [number, number, number][] = [[40, 30, 50]]
    expect(solveScrim(0.55, afterglow.bg, afterglow.fg, dark)).toBe(0.55)
    const bright: [number, number, number][] = [[230, 200, 240], [250, 250, 250]]
    const a = solveScrim(0.55, afterglow.bg, afterglow.fg, bright)
    expect(a).toBeGreaterThan(0.55)
    expect(Math.round(a * 100) % 5).toBe(0)
    expect(worstRatio(afterglow.bg, a, afterglow.fg, bright)).toBeGreaterThanOrEqual(4.5)
    expect(worstRatio(afterglow.bg, a - 0.05, afterglow.fg, bright)).toBeLessThan(4.5)
  })

  it("raises a light look's scrim over a dark picture, capped at 0.8", () => {
    const black: [number, number, number][] = [[0, 0, 0]]
    const a = solveScrim(0.3, linen.bg, linen.fg, black)
    expect(worstRatio(linen.bg, a, linen.fg, black)).toBeGreaterThanOrEqual(4.5)
    expect(solveScrim(0.3, "#808080", "#7f7f7f", black)).toBe(0.8)
    expect(solveScrim(0.3, linen.bg, linen.fg, [])).toBe(0.3)
  })

  it("runs the editorial scrim from the text side to the subject side", () => {
    expect(scrimPair("editorial", false)).toEqual([0.55, 0.25])
    expect(scrimPair("editorial", true)).toEqual([0.3, 0.1])
    const left = scrimStops("left", 0.55, 0.25)
    expect(left[0]).toEqual({ at: 0, a: 0.55 })
    expect(left.at(-1)).toEqual({ at: 1, a: 0.25 })
    const right = scrimStops("right", 0.55, 0.25)
    expect(right[0]).toEqual({ at: 0, a: 0.25 })
    expect(right.at(-1)).toEqual({ at: 1, a: 0.55 })
    for (let i = 1; i < right.length; i++) expect(right[i]!.at).toBeGreaterThan(right[i - 1]!.at)
    expect(scrimStops("center", 0.55, 0.55)).toEqual([{ at: 0, a: 0.55 }, { at: 1, a: 0.55 }])
  })
})

describe("lock text", () => {
  it("drops am/pm from the hero clock and takes the name's first letter", () => {
    expect(clockText("9:06 pm")).toBe("9:06")
    expect(clockText("9:06 A.M.")).toBe("9:06")
    expect(clockText("21:06")).toBe("21:06")
    expect(initialOf("  alex rivera")).toBe("A")
    expect(initialOf("Élodie")).toBe("É")
    expect(initialOf("")).toBe("?")
  })
})

describe("lab.setLock", () => {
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

  it("applies a state with its sample dots and its own message", () => {
    const r = nextLock({ ...cur, message: "old" }, { state: "typing", caps: true, layout: "de", open: true })
    expect(r).toMatchObject({ ok: true, open: true, lock: { state: "typing", chars: SAMPLE_CHARS.typing, message: null, caps: true, layout: "de" } })
    expect(nextLock(cur, { state: "checking", chars: 3 })).toMatchObject({ ok: true, lock: { chars: 3 } })
    expect(nextLock({ ...cur, checkingMs: 100 }, { state: "checking" })).toMatchObject({ ok: true, lock: { checkingMs: SAMPLE_CHECKING_MS } })
    expect(nextLock(cur, { state: "checking", checkingMs: 100 })).toMatchObject({ ok: true, lock: { checkingMs: 100 } })
  })

  it("refuses bad input and changes nothing", () => {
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
      { message: 4 },
      { colour: "red" },
    ])
      expect(nextLock(cur, bad).ok).toBe(false)
    expect(nextLock(cur, { layout: null, message: null })).toMatchObject({ ok: true, lock: { layout: null, message: null } })
  })
})

describe("lock fidelity", () => {
  it("is a gap drawn only while the lock is open in aspirational mode", () => {
    expect(GAP_BY_ID.get("scootlock")?.surfaces).toEqual(["lock"])
    const was = state.surfaces.lock
    try {
      state.surfaces.lock = true
      expect(drawnGaps(state.look, "aspirational")).toContain("scootlock")
      expect(drawnGaps(state.look, "native")).not.toContain("scootlock")
      state.surfaces.lock = false
      expect(drawnGaps(state.look, "aspirational")).not.toContain("scootlock")
    } finally {
      state.surfaces.lock = was
    }
  })
})
