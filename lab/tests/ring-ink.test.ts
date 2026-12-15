import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { contrastRatio, mixOklab, splitAlpha } from "../src/tokens/color"
import { compositorLook, resolveLook } from "../src/tokens/resolve"
import { importLook } from "../src/tokens/toml"
import { mixRing, mixRingColor, type RingFade } from "../src/transition/chrome"

// The ring's ink rule during a look cross-fade, as scoot runs it
// (chrome_fade.rs over scoot-look's mix_on and is_ink): a ring color that
// moves against the background (the look's background_color) is never
// mixed through it; each frame it is whichever end reads better on the
// background mixed so far.

const looksDir = new URL("../../looks/", import.meta.url)

function shipped(name: string): RingFade {
  const { look } = importLook(readFileSync(fileURLToPath(new URL(`${name}/look.toml`, looksDir)), "utf8"))
  return compositorLook(look!, resolveLook(look!))
}

const ring = (activeColor: string, inactiveColor: string, background: string): RingFade => ({
  activeColor,
  inactiveColor,
  background,
  ringTint: 0,
  ringGlow: 0,
})

/** Contrast of a ring color's RGB (its alpha set aside, as scoot judges it) on the background mixed to `k`. */
function onPaper(color: string, from: RingFade, to: RingFade, k: number): number {
  return contrastRatio(splitAlpha(color).hex, mixOklab(from.background, to.background, k))
}

// The colors of scoot's own test (chrome_fade/tests.rs).
const DARK = "#141615"
const LIGHT = "#f7f2ea"
const afterglowNative = ring("#fd8c60", "#f1efea", DARK)
const linenNative = ring("#2f5596", "#1d2433", LIGHT)

describe("a look cross-fade's ring follows scoot's ink rule", () => {
  it("a ring moving against the background never fades into it", () => {
    for (const [from, to] of <[RingFade, RingFade][]>[
      [afterglowNative, linenNative],
      [linenNative, afterglowNative],
    ]) {
      let worst = Infinity
      for (let step = 0; step <= 50; step++) {
        const k = step / 50
        worst = Math.min(worst, onPaper(mixRing(from, to, k).inactiveColor, from, to, k))
      }
      expect(worst).toBeGreaterThanOrEqual(3)
    }
  })

  it("an ink ring is whichever whole end reads better on the background so far, never a mix", () => {
    for (const k of [0.1, 0.3, 0.5, 0.7, 0.9]) {
      const got = mixRing(afterglowNative, linenNative, k).inactiveColor
      const a = onPaper(afterglowNative.inactiveColor, afterglowNative, linenNative, k)
      const b = onPaper(linenNative.inactiveColor, afterglowNative, linenNative, k)
      expect(got).toBe(b >= a ? linenNative.inactiveColor : afterglowNative.inactiveColor)
    }
  })

  it("afterglow and linen, both ways: neither ring is mixed through the background at the midpoint", () => {
    const afterglow = shipped("afterglow")
    const linen = shipped("linen")
    for (const [from, to] of <[RingFade, RingFade][]>[
      [afterglow, linen],
      [linen, afterglow],
    ]) {
      const mid = mixRing(from, to, 0.5)
      // The ring this replaced: #948081 on #7b787e, about 1.17:1.
      expect(splitAlpha(mid.inactiveColor).hex).not.toBe("#948081")
      expect([from.inactiveColor, to.inactiveColor]).toContain(mid.inactiveColor)
      expect(onPaper(mid.inactiveColor, from, to, 0.5)).toBeGreaterThanOrEqual(3)
      let worst = Infinity
      for (let step = 0; step <= 50; step++) {
        const k = step / 50
        worst = Math.min(worst, onPaper(mixRing(from, to, k).inactiveColor, from, to, k))
      }
      expect(worst).toBeGreaterThanOrEqual(3)
    }
  })

  it("an 8-digit ink ring keeps its whole end, alpha included", () => {
    const from = ring("#808080", "#f1efea3d", DARK)
    const to = ring("#808080", "#1d2433e6", LIGHT)
    for (const k of [0.2, 0.5, 0.8]) expect([from.inactiveColor, to.inactiveColor]).toContain(mixRing(from, to, k).inactiveColor)
    // Same for the active ring.
    const a = ring("#f1efea80", "#000000", DARK)
    const b = ring("#1d2433", "#000000", LIGHT)
    for (const k of [0.2, 0.5, 0.8]) expect([a.activeColor, b.activeColor]).toContain(mixRing(a, b, k).activeColor)
  })

  it("a ring that is not ink still mixes with its alpha lerped, both ends exact", () => {
    // The ring moves the same way as the background: not ink.
    const from = ring("#202020", "#20202080", DARK)
    const to = ring("#e0e0e0", "#e0e0e0", LIGHT)
    expect(mixRing(from, to, 0.5).activeColor).toBe(mixRingColor("#202020", "#e0e0e0", 0.5))
    expect(mixRing(from, to, 0.5).inactiveColor).toBe(mixRingColor("#20202080", "#e0e0e0", 0.5))
    expect(mixRing(from, to, 0).inactiveColor).toBe("#20202080")
    expect(mixRing(from, to, 1).inactiveColor).toBe("#e0e0e0")
  })

  it("with a background that does not flip, nothing is ink and the ring mixes as before", () => {
    const from = ring("#f1efea", "#f1efea24", DARK)
    const to = ring("#1d2433", "#1d2433", DARK)
    expect(mixRing(from, to, 0.5).activeColor).toBe(mixRingColor("#f1efea", "#1d2433", 0.5))
    expect(mixRing(from, to, 0.5).inactiveColor).toBe(mixRingColor("#f1efea24", "#1d2433", 0.5))
  })
})
