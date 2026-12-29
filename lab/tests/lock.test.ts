import { existsSync, readFileSync, readdirSync } from "node:fs"
import { describe, expect, it } from "vitest"
import { GAP_BY_ID } from "../src/fidelity"
import { LOCK_GAPS, drawnGaps, state } from "../src/state"
import {
  LOCK,
  alphaAt,
  clockPx,
  clockText,
  effectiveVariant,
  estimate,
  fitLine,
  graphemes,
  grounds,
  hexRgb,
  hintFails,
  lockChoice,
  lockLayout,
  lockSubject,
  litBy,
  messageRows,
  overRgb,
  rgbHex,
  scrimPair,
  scrimStops,
  solveScrim,
  solverInks,
  textSide,
  weakest,
  worstRatio,
  type LockLayout,
  type Sample,
} from "../src/scene/lock/layout"
import { SAMPLE_CHARS, SAMPLE_CHECKING_MS, nextLock, type LockModel } from "../src/scene/lock/options"
import { BOUNDS, boundText } from "../src/scene/auth/text"
import { contrastRatio } from "../src/tokens/color"
import { lockoutText } from "../src/tokens/auth"
import { parse } from "smol-toml"

/** Every shipped look's wallpaper scene (looks/<name>/wallpaper.scene.json), by look name. */
const LOOKS_DIR = new URL("../../looks/", import.meta.url)
const SHIPPED_SCENES: Record<string, { composition?: "left" | "center" | "right" }> = Object.fromEntries(
  readdirSync(LOOKS_DIR)
    .filter((name) => existsSync(new URL(`${name}/wallpaper.scene.json`, LOOKS_DIR)))
    .map((name) => [name, JSON.parse(readFileSync(new URL(`${name}/wallpaper.scene.json`, LOOKS_DIR), "utf8"))]),
)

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

  it("puts the glow 40 % down the clock, 1.3 times its width across", () => {
    const l = lockLayout("editorial", 1920, 1080, { time: "14:07" })
    expect(l.glow.y).toBe(l.clock.y + 64)
    expect(l.glow.r).toBe(582)
    expect(LOCK.glow).toEqual({ alphaDark: 51 / 255, alphaLight: 28 / 255, radius: 1.3, center: 0.4 })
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
  it("is the auth kit's field: the lock keeps no field, strings or mask of its own", async () => {
    const lock = await import("../src/scene/lock/layout")
    for (const gone of ["lockStatus", "STRINGS", "lockoutText", "shownChars", "maskCapacity", "cleanText", "wrapLines"]) expect(lock).not.toHaveProperty(gone)
  })

  it("says the kit's line when a lockout runs out", () => {
    expect(lockoutText(0)).toBe("You can try again now.")
    expect(lockoutText(8)).toBe("Too many attempts. Try again in 8 seconds.")
  })

  it("draws the date kicker in full foreground, so the scrim solves for the foreground alone", () => {
    expect(LOCK.kicker.alpha).toBe(1)
    expect(LOCK.kicker.weight).toBe(600)
    expect(solverInks("editorial")).toEqual(solverInks("hero"))
  })
})

describe("lock text", () => {
  const m14 = estimate(14)

  it("bounds a PAM message by the shared sanitizer to two lines of 120 characters", () => {
    expect(boundText(FAILLOCK, BOUNDS.lockMessage)).toBe(FAILLOCK)
    const long = boundText(`${FAILLOCK} ${FAILLOCK}`, BOUNDS.lockMessage)
    expect([...long]).toHaveLength(120)
    expect(long.endsWith(ELLIPSIS)).toBe(true)
    expect(boundText(`a${ch(0x202e)}b${ch(0x200f)}c`, BOUNDS.lockMessage)).toBe("a bc")
  })

  it("breaks between graphemes, never inside one, and caps by width rather than count", () => {
    const family = ch(0x1f468, 0x200d, 0x1f469, 0x200d, 0x1f467) // one grapheme, five code points
    expect(graphemes(family)).toHaveLength(1)
    const flag = ch(0x1f1e9, 0x1f1ea)
    const cut = fitLine(flag.repeat(40), 200, m14)
    expect(cut.endsWith(ELLIPSIS)).toBe(true)
    expect(graphemes(cut.slice(0, -1)).every((g) => g === flag)).toBe(true)
    // Wide graphemes fit fewer per line than narrow ones.
    const wide = (s: string) => graphemes(s).reduce((a, g) => a + (g === "W" ? 14 : 4), 0)
    expect(graphemes(fitLine("W".repeat(100), 100, wide)).length).toBeLessThan(graphemes(fitLine("i".repeat(100), 100, wide)).length)
    // Bounded work on absurd input.
    expect(graphemes(fitLine("y".repeat(100_000), 1e9, () => 0)).length).toBe(100_000)
  })

  it("fits the display name to its width on one line", () => {
    const l = lockLayout("editorial", 1920, 1080, {})
    const m20 = estimate(20)
    expect(fitLine("Alex Rivera", l.name!.w, m20)).toBe("Alex Rivera")
    const long = fitLine("Maximilian Alexander von Hohenberg-Lichtenstein", l.name!.w, m20)
    expect(long.endsWith(ELLIPSIS)).toBe(true)
    expect(m20(long)).toBeLessThanOrEqual(l.name!.w)
  })

  it("drops am/pm from the clock", () => {
    expect(clockText("9:06 pm")).toBe("9:06")
    expect(clockText("9:06 A.M.")).toBe("9:06")
    expect(clockText("21:06")).toBe("21:06")
  })
})

describe("lock scrim", () => {
  const afterglow = { bg: "#15131a", fg: "#f1efea" }
  const linen = { bg: "#f5f1f4", fg: "#241f33" }
  const at = (x: number, rgb: [number, number, number]): Sample => ({ x, rgb })
  const dark = scrimPair("editorial", false)
  const light = scrimPair("editorial", true)
  const inks = solverInks("editorial")

  it("holds the text side's alpha to 36 % across, then falls linearly to the subject side's at 72 %", () => {
    const stops = scrimStops("left", 140 / 255, 64 / 255)
    expect(alphaAt(stops, 0)).toBe(140 / 255)
    expect(alphaAt(stops, 0.36)).toBe(140 / 255)
    expect(alphaAt(stops, 0.54)).toBeCloseTo(102 / 255, 9)
    expect(alphaAt(stops, 0.72)).toBe(64 / 255)
    expect(alphaAt(stops, 1)).toBe(64 / 255)
  })

  it("keeps the base when every ink reads, and raises only the text side in 13/255 steps when not", () => {
    expect(solveScrim(afterglow.bg, afterglow.fg, "left", dark, inks, [at(0.1, [40, 30, 50])])).toEqual({ text: dark[0], subject: dark[1] })
    const bright = [at(0.1, [230, 200, 240]), at(0.2, [250, 250, 250])]
    const { text, full } = solveScrim(afterglow.bg, afterglow.fg, "left", dark, inks, bright)
    expect(full).toBeUndefined()
    expect(text).toBeGreaterThan(dark[0])
    expect(Math.round((text - dark[0]) * 255) % 13).toBe(0)
    const stops = scrimStops("left", text, dark[1])
    expect(stops.at(-1)!.a).toBe(dark[1])
    for (const ink of inks) expect(worstRatio(afterglow.bg, afterglow.fg, stops, ink, bright)).toBeGreaterThanOrEqual(ink.ratio)
    const lower = scrimStops("left", text - 13 / 255, dark[1])
    expect(inks.some((ink) => worstRatio(afterglow.bg, afterglow.fg, lower, ink, bright) < ink.ratio)).toBe(true)
  })

  it("holds the full foreground and the 70 % colon, with the kicker in full foreground", () => {
    expect(inks).toEqual([
      { alpha: LOCK.clock.colonAlpha, ratio: 3 },
      { alpha: 1, ratio: 4.5 },
    ])
    expect(LOCK.kicker.alpha).toBe(1)
  })

  it("judges a sample on the ramp at the ramp's alpha, not the text side's", () => {
    const px: [number, number, number] = [200, 170, 200]
    const flat = solveScrim(afterglow.bg, afterglow.fg, "left", dark, inks, [at(0.1, px)]).text
    const ramp = solveScrim(afterglow.bg, afterglow.fg, "left", dark, inks, [at(0.6, px)]).text
    expect(ramp).toBeGreaterThan(flat)
  })

  it("raises a light look's scrim over a dark picture, to 204/255 and then high contrast's 217/255, and past it for a look with no contrast to spare", () => {
    const black = [at(0.1, [0, 0, 0])]
    const { text } = solveScrim(linen.bg, linen.fg, "left", light, inks, black)
    for (const ink of inks) expect(worstRatio(linen.bg, linen.fg, scrimStops("left", text, light[1]), ink, black)).toBeGreaterThanOrEqual(ink.ratio)
    expect(text).toBeLessThanOrEqual(204 / 255 + 1e-9)
    expect(solveScrim(linen.bg, linen.fg, "left", light, inks, []).text).toBe(light[0])
    // Never read: the text stands on the look's own background.
    expect(solveScrim("#808080", "#7f7f7f", "left", light, inks, black, 0.3)).toEqual({ text: 1, subject: light[1], full: true })
  })

  it("reads a look with no contrast to spare over any picture, wherever the text ends", () => {
    // Solarized dark's body text: 4.75:1 on its own background.
    const [bg, fg] = ["#002b36", "#839496"]
    const white = [at(0.1, [255, 255, 255]), at(0.45, [255, 255, 255])]
    const s = solveScrim(bg, fg, "left", dark, inks, white, 0.45)
    expect(s).toMatchObject({ subject: dark[1], full: true, hold: 0.45 })
    expect(s.text).toBeGreaterThan(217 / 255)
    const stops = scrimStops("left", s.text, s.subject, s.hold)
    expect(worstRatio(bg, fg, stops, { alpha: 1, ratio: 4.5 }, white)).toBeGreaterThanOrEqual(4.5)
    // The ramp starts where the text ends, and one that ends past it falls at once.
    expect(alphaAt(stops, 0.72)).toBe(dark[1])
    expect(alphaAt(scrimStops("left", 1, 0.25, 0.9), 0.9)).toBe(1)
    expect(alphaAt(scrimStops("left", 1, 0.25, 0.9), 0.95)).toBe(0.25)
    // Over a dark picture it needs none of that, but for the glow behind the clock.
    const black = [{ ...at(0.1, [0, 0, 0]), y: 0.5 }]
    expect(solveScrim(bg, fg, "left", dark, inks, black, 0.45).full).toBeUndefined()
    const lit = litBy(black, { x: 100, y: 50, r: 40 }, 51 / 255, 1000, 100)
    expect(lit[0]!.lit).toBe(51 / 255)
    expect(solveScrim(bg, fg, "left", dark, inks, lit, 0.45, "#268bd2")).toEqual({ full: true, text: 140 / 255, subject: dark[1] })
    expect(litBy(black, { x: 200, y: 50, r: 40 }, 51 / 255, 1000, 100)[0]!.lit).toBe(0)
  })

  it("solves a plate no stronger than its words need, and none where they read without", () => {
    const [white, black] = [[255, 255, 255], [0, 0, 0]] as [number, number, number][]
    expect(weakest(afterglow.fg, afterglow.bg, [black!], 0)).toBe(0)
    const alpha = weakest(afterglow.fg, afterglow.bg, [black!, white!], 0)
    const read = (a: number) => contrastRatio(afterglow.fg, rgbHex(overRgb(hexRgb(afterglow.bg), a, white!)))
    expect(read(alpha)).toBeGreaterThanOrEqual(4.5)
    expect(read(alpha - 13 / 255)).toBeLessThan(4.55)
    // The look's own background is all there is to give.
    expect(weakest("#808080", "#7f7f7f", [white!], 0.8)).toBe(1)
    // Made stronger for one ground, it is still read on over the one before it (3.5:1 at 130).
    const pair = [[226, 22, 170], [124, 96, 205]] as [number, number, number][]
    expect(weakest("#1a0013", "#008fd8", [pair[0]!], 0)).toBe(0)
    expect(weakest("#1a0013", "#008fd8", [pair[1]!], 0)).toBe(130 / 255)
    for (const under of [pair, [...pair].reverse()]) expect(weakest("#1a0013", "#008fd8", under, 0)).toBe(221 / 255)
    // What a place stands on: the scrim there, and the glow where it reaches.
    const stops = scrimStops("left", 1, 0)
    expect(grounds("#102030", stops, [at(0.1, white!), at(0.9, white!)])).toEqual([[16, 32, 48], [255, 255, 255]])
    expect(grounds("#000000", stops, [{ ...at(0.1, white!), lit: 0.5 }], "#ffffff")).toEqual([[127, 127, 127], [128, 128, 128]])
    // Of the two ends of the glow's dither the worse one counts.
    const lit = [{ ...at(0.1, black!), lit: 0.5 }]
    const [darker, lighter] = grounds("#000000", stops, lit, "#ffffff").map((u) => contrastRatio("#ffffff", rgbHex(u)))
    expect(lighter).toBeLessThan(darker!)
    expect(worstRatio("#000000", "#ffffff", stops, { alpha: 1, ratio: 4.5 }, lit, "#ffffff")).toBe(lighter)
  })

  it("draws a hint in full only where it would not read paler, and counts every row of a message", () => {
    const grey = (v: number): [number, number, number] => [v, v, v]
    const solved = (v: number) => {
      const s = solveScrim(linen.bg, linen.fg, "left", light, inks, [at(0.1, grey(v))])
      return hintFails(linen.fg, 219 / 255, grounds(linen.bg, scrimStops("left", s.text, s.subject), [at(0.1, grey(v))]))
    }
    expect(solved(104)).toBe(true)
    expect(solved(255)).toBe(false)
    // As the other words, with a little to spare: 4.52:1 is not enough.
    const paler = (v: number) => contrastRatio(rgbHex(overRgb(hexRgb(linen.fg), 219 / 255, grey(v))), rgbHex(grey(v)))
    const edge = [...Array(256).keys()].filter((v) => paler(v) >= 4.5 && paler(v) < 4.55)
    expect(edge.length).toBeGreaterThan(0)
    for (const v of edge) expect(hintFails(linen.fg, 219 / 255, [grey(v)])).toBe(true)
    for (let v = 128; v < 256; v++) expect(hintFails(linen.fg, 219 / 255, [grey(v)])).toBe(paler(v) < 4.55)
    const lay = lockLayout("editorial", 1280, 800)
    expect(messageRows(lay, 5)).toEqual({ x: lay.field!.x, y: lay.message!.y, w: lay.field!.w, h: 100 })
    expect(messageRows(lockLayout("editorial", 1280, 800, { output: "other" }), 5)).toBeNull()
  })

  it("starts editorial at the auth kit's pair and runs it from the text side to the subject side", () => {
    expect(dark).toEqual([140 / 255, 64 / 255])
    expect(light).toEqual([77 / 255, 26 / 255])
    expect(scrimPair("hero", false)).toEqual([140 / 255, 140 / 255])
    const right = scrimStops("right", dark[0], dark[1])
    expect(right[0]).toEqual({ at: 0, a: dark[1] })
    expect(right.at(-1)).toEqual({ at: 1, a: dark[0] })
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
    login: "alex",
    picture: false,
  }

  it("applies a state with its sample dots, its own message and a fresh check time", () => {
    const r = nextLock({ ...cur, message: "old" }, { state: "typing", caps: true, layout: "de", open: true })
    expect(r).toMatchObject({ ok: true, open: true, lock: { state: "typing", chars: SAMPLE_CHARS.typing, message: null, caps: true, layout: "de" } })
    expect(nextLock(cur, { state: "checking", chars: 3 })).toMatchObject({ ok: true, lock: { chars: 3 } })
    expect(nextLock({ ...cur, checkingMs: 100 }, { state: "checking" })).toMatchObject({ ok: true, lock: { checkingMs: SAMPLE_CHECKING_MS } })
    expect(nextLock(cur, { state: "checking", checkingMs: 100 })).toMatchObject({ ok: true, lock: { checkingMs: 100 } })
  })

  it("bounds the display name by the shared sanitizer", () => {
    expect(nextLock(cur, { user: ` Alex${ch(0x202e)}\nRivera ` })).toMatchObject({ ok: true, lock: { user: "Alex Rivera" } })
    expect(nextLock(cur, { user: `Al${ch(0x200f)}ex` })).toMatchObject({ ok: true, lock: { user: "Alex" } })
    expect(nextLock(cur, { user: `${ch(0x2066, 7)} ` }).ok).toBe(false)
  })

  it("takes the login that keys the avatar's color, and whether there is a picture", () => {
    expect(nextLock(cur, { login: "root", picture: true })).toMatchObject({ ok: true, lock: { login: "root", picture: true, user: "Alex Rivera" } })
    expect(nextLock(cur, { login: "build$" }).ok).toBe(true)
    for (const login of ["", "Alex", "a/b", "../x", "x".repeat(33), "-x", 7]) expect(nextLock(cur, { login }).ok).toBe(false)
    expect(nextLock(cur, { picture: "yes" }).ok).toBe(false)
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
      { lockoutSeconds: -1 },
      { lockoutSeconds: 3601 },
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
    // 0: the lockout is over ("You can try again now.").
    expect(nextLock(cur, { state: "lockout", lockoutSeconds: 0 })).toMatchObject({ ok: true, lock: { lockoutSeconds: 0 } })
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

  it("natively follows the subject, hero for a centred one or a narrow output, editorial for the lab-only directions", () => {
    const native = { directions: false }
    expect(lockChoice("editorial", 1920, 1080, "left", native)).toEqual({ variant: "editorial", composition: "left" })
    expect(lockChoice("editorial", 1920, 1080, "center", native)).toEqual({ variant: "hero", composition: "center" })
    expect(lockChoice("editorial", 1920, 1080, null, native)).toEqual({ variant: "editorial", composition: null })
    // Narrower than 1.25:1: hero, as scootlock's layout::editorial decides.
    expect(lockChoice("editorial", 1080, 1080, "right", native)).toEqual({ variant: "hero", composition: "right" })
    // The lab-only directions fall back to what scootlock draws.
    expect(lockChoice("card", 1920, 1080, "right", native)).toEqual({ variant: "editorial", composition: "right" })
    expect(lockChoice("column", 1920, 1080, null, native)).toEqual({ variant: "editorial", composition: null })
    // hero stays hero.
    expect(lockChoice("hero", 1920, 1080, null, native)).toEqual({ variant: "hero", composition: null })
  })

  it("aspirationally keeps every direction", () => {
    const all = { directions: true }
    expect(lockChoice("editorial", 1920, 1080, "left", all)).toEqual({ variant: "editorial", composition: "left" })
    expect(lockChoice("editorial", 1920, 1080, "center", all)).toEqual({ variant: "hero", composition: "center" })
    expect(lockChoice("card", 1920, 1080, "right", all)).toEqual({ variant: "card", composition: "right" })
    expect(lockChoice("column", 1920, 1080, null, all)).toEqual({ variant: "column", composition: null })
  })

  it("takes the look's text-side first, then the scene's composition, else no subject", () => {
    for (const photo of [false, true])
      for (const aware of [false, true]) {
        // The key wins over the scene and over a photo.
        expect(lockSubject("left", { composition: "left" }, photo, aware)).toBe("right")
        expect(lockSubject("right", { composition: "right" }, photo, aware)).toBe("left")
        expect(lockSubject("center", null, photo, aware)).toBe("center")
      }
    expect(lockSubject(undefined, { composition: "left" }, false, true)).toBe("left")
    expect(lockSubject(undefined, { composition: "center" }, false, true)).toBe("center")
    expect(lockSubject(undefined, {}, false, true)).toBe("right")
    expect(lockSubject(undefined, null, false, true)).toBe(null)
    // A value outside the key's three reads as no key.
    expect(lockSubject("top", { composition: "left" }, false, false)).toBe("left")
  })

  it("leaves a photo without a subject only in the lab; natively the look's side stands", () => {
    // gap:lock-subject-side: scootlock cannot tell a scootbg photo from the look's picture.
    expect(lockSubject(undefined, { composition: "left" }, true, true)).toBe(null)
    expect(lockSubject(undefined, { composition: "left" }, true, false)).toBe("left")
  })

  it("puts every shipped look's text on the left", () => {
    // A look's own text-side wins; a look without one follows its scene.
    // afterglow and linen wear photos (no scene): each names its side.
    const sides: Record<string, string> = {}
    for (const name of readdirSync(LOOKS_DIR).filter((n) => existsSync(new URL(`${n}/look.toml`, LOOKS_DIR)))) {
      const look = parse(readFileSync(new URL(`${name}/look.toml`, LOOKS_DIR), "utf8")) as { apps?: { scootlock?: { "text-side"?: string } } }
      const subject = lockSubject(look.apps?.scootlock?.["text-side"], SHIPPED_SCENES[name] ?? null, false, true)
      sides[name] = subject === "left" ? "right" : subject === "center" ? "center" : subject === "right" ? "left" : "none"
    }
    expect(sides).toEqual({
      afterglow: "left",
      linen: "left",
    })
  })
})
