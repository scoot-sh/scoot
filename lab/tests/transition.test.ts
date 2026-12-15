// The wallpaper transitions (src/transition, scootbg's field math): the
// arrival field per kind, the per-frame blend's exact endpoints, the damage
// estimate, each look's own transition and subject position, and the chrome
// cross-fade's contrast guard.
import { describe, expect, it } from "vitest"
import {
  arrivalField,
  blendFrame,
  brightestPoint,
  changedCells,
  ease,
  equalize,
  featherOf,
  gridFor,
  KINDS,
  lumaGrid,
  MAX_FEATHER,
  sample,
  smoothstep,
  weight,
  type Field,
  type FieldInputs,
  type Grid,
  type Kind,
} from "../src/transition/field"
import { chromeProgress, isInk, mixLook, mixRing, mixRingColor } from "../src/transition/chrome"
import { checkOpts, defaultFeatherPx, positionPx } from "../src/transition/player"
import { subjectPosition, withSubjectPosition } from "../src/transition/subject"
import { PRESETS, presetByName } from "../src/tokens/presets"
import { exportLook, importLook } from "../src/tokens/toml"
import { validateLook } from "../src/tokens/validate"
import { resolveLook } from "../src/tokens/resolve"
import { contrastRatio } from "../src/tokens/color"
import { addSceneLook } from "./scene-look"
import type { Look } from "../src/tokens/schema"

const W = 320
const H = 180

/** An RGBA image of w x h from a function of (x, y) to a grey level. */
function grey(w: number, h: number, f: (x: number, y: number) => number): Uint8ClampedArray {
  const d = new Uint8ClampedArray(w * h * 4)
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++) {
      const o = (y * w + x) * 4
      const v = f(x, y)
      d[o] = d[o + 1] = d[o + 2] = v
      d[o + 3] = 255
    }
  return d
}

/** A deterministic busy picture (a photo stand-in). */
function noisy(w: number, h: number, seed = 7): Uint8ClampedArray {
  let s = seed
  const rnd = () => (s = (Math.imul(s, 1664525) + 1013904223) >>> 0) / 4294967296
  const d = new Uint8ClampedArray(w * h * 4)
  for (let i = 0; i < d.length; i += 4) {
    d[i] = rnd() * 255
    d[i + 1] = rnd() * 255
    d[i + 2] = rnd() * 255
    d[i + 3] = 255
  }
  return d
}

const BRIGHT_SPOT = grey(W, H, (x, y) => (Math.hypot(x - 250, y - 60) < 25 ? 250 : 30))

function inputs(over: Partial<FieldInputs> = {}): FieldInputs {
  return {
    w: W,
    h: H,
    luma: lumaGrid(BRIGHT_SPOT, W, H),
    origin: null,
    ...over,
  }
}

const at = (f: Grid, x: number, y: number) => sample(f, x, y)

describe("easing and weights", () => {
  it("matches scootbg's five curves at their ends and a midpoint", () => {
    for (const e of ["linear", "ease-in", "ease-out", "ease-in-out", "smooth"] as const) {
      expect(ease(e, 0)).toBe(0)
      expect(ease(e, 1)).toBe(1)
      expect(ease(e, -3)).toBe(0)
      expect(ease(e, 9)).toBe(1)
    }
    expect(ease("ease-out", 0.5)).toBeCloseTo(0.875)
    expect(ease("ease-in-out", 0.25)).toBeCloseTo(0.0625)
    expect(ease("smooth", 0.5)).toBe(0.5)
  })
  it("weights are exactly 0 at t = 0 and 1 at t = 1 for every arrival and feather", () => {
    for (const a of [0, 0.001, 0.3, 0.999, 1])
      for (const f of [1e-4, 0.08, 0.15, 1]) {
        expect(weight(a, 0, f)).toBe(0)
        expect(weight(a, 1, f)).toBe(1)
      }
  })
  it("a weight never decreases with t, and earlier arrivals lead later ones", () => {
    for (const f of [0.05, 0.12]) {
      let prev = 0
      for (let i = 0; i <= 100; i++) {
        const w = weight(0.4, i / 100, f)
        expect(w).toBeGreaterThanOrEqual(prev)
        prev = w
      }
      for (let i = 1; i < 100; i++) expect(weight(0.2, i / 100, f)).toBeGreaterThanOrEqual(weight(0.6, i / 100, f))
    }
  })
  it("smoothstep clamps", () => {
    expect(smoothstep(-1)).toBe(0)
    expect(smoothstep(2)).toBe(1)
    expect(smoothstep(0.5)).toBe(0.5)
  })
})

describe("arrival fields", () => {
  it("every field kind spans [0, 1]; fade is flat", () => {
    for (const kind of KINDS) {
      const f = arrivalField(kind, inputs())
      let lo = Infinity
      let hi = -Infinity
      for (const v of f.v) {
        lo = Math.min(lo, v)
        hi = Math.max(hi, v)
      }
      if (kind === "fade") expect([lo, hi]).toEqual([0, 0])
      else if (kind === "wipe" || kind === "grow") {
        // Plain distances, sampled at cell centers: within a cell of each end.
        expect(lo).toBeLessThan(0.05)
        expect(hi).toBeGreaterThan(0.95)
      } else {
        expect(lo).toBeCloseTo(0, 5)
        expect(hi).toBeCloseTo(1, 5)
      }
    }
  })
  it("wipe follows scootbg's angle: 0 from the left, 90 from the top, 180 from the right", () => {
    const left = arrivalField("wipe", inputs({ angleDeg: 0 }))
    expect(at(left, 0, 90)).toBeLessThan(at(left, W, 90))
    const top = arrivalField("wipe", inputs({ angleDeg: 90 }))
    expect(at(top, 160, 0)).toBeLessThan(at(top, 160, H))
    const right = arrivalField("wipe", inputs({ angleDeg: 180 }))
    expect(at(right, W, 90)).toBeLessThan(at(right, 0, 90))
    expect(left.rangePx).toBeCloseTo(W)
  })
  it("grow starts at the pointer and ends at the farthest corner", () => {
    const f = arrivalField("grow", inputs({ origin: { x: 300, y: 10 } }))
    expect(at(f, 300, 10)).toBeLessThan(0.05)
    expect(at(f, 0, H)).toBeGreaterThan(0.95)
    expect(f.origin).toEqual({ x: 300, y: 10 })
    // No pointer: the center, as scootbg's grow defaults.
    expect(arrivalField("grow", inputs()).origin).toEqual({ x: W / 2, y: H / 2 })
  })
  it("bloom grows from the subject it is given, else from the incoming picture's brightest region", () => {
    const given = arrivalField("bloom", inputs({ origin: { x: 40, y: 140 } }))
    expect(given.origin).toEqual({ x: 40, y: 140 })
    expect(at(given, 40, 140)).toBeLessThan(at(given, 300, 20))
    const found = arrivalField("bloom", inputs())
    expect(Math.hypot(found.origin!.x - 250, found.origin!.y - 60)).toBeLessThan(24)
    // A flat picture has no light to follow: the center.
    const flat = arrivalField("bloom", inputs({ luma: lumaGrid(grey(W, H, () => 128), W, H) }))
    expect(flat.origin).toEqual({ x: W / 2, y: H / 2 })
  })
  it("bloom pulls bright cells earlier than dark ones at the same distance", () => {
    // A bright ring and a dark one at equal distance from the origin.
    const img = grey(W, H, (x) => (x < 160 ? 240 : 20))
    const f = arrivalField("bloom", inputs({ luma: lumaGrid(img, W, H), origin: { x: 160, y: 90 } }))
    expect(at(f, 80, 90)).toBeLessThan(at(f, 240, 90))
  })
  it("dawn turns highlights first, dusk shadows first, each with its own vertical lean", () => {
    const img = grey(W, H, (x) => (x < 160 ? 230 : 25))
    const luma = lumaGrid(img, W, H)
    const dawn = arrivalField("dawn", inputs({ luma }))
    const dusk = arrivalField("dusk", inputs({ luma }))
    expect(at(dawn, 60, 90)).toBeLessThan(at(dawn, 260, 90))
    expect(at(dusk, 260, 90)).toBeLessThan(at(dusk, 60, 90))
    // Within one light level, dawn starts at the sky and dusk at the ground.
    expect(at(dawn, 60, 10)).toBeLessThan(at(dawn, 60, 170))
    expect(at(dusk, 60, 170)).toBeLessThan(at(dusk, 60, 10))
  })
  it("dawn and dusk are equalized: half the screen has turned at A = 0.5 on any picture", () => {
    for (const img of [noisy(W, H), grey(W, H, (x) => (x / W) * 40), BRIGHT_SPOT]) {
      const f = arrivalField("dawn", inputs({ luma: lumaGrid(img, W, H) }))
      const share = f.v.filter((v) => v < 0.5).length / f.v.length
      expect(share).toBeGreaterThan(0.4)
      expect(share).toBeLessThan(0.6)
    }
  })
  it("curtain drops from the top by default and follows its angle", () => {
    const top = arrivalField("curtain", inputs({ luma: null }))
    expect(at(top, 160, 0)).toBeCloseTo(0, 1)
    expect(at(top, 160, H)).toBeCloseTo(1, 1)
    const left = arrivalField("curtain", inputs({ luma: null, angleDeg: 0 }))
    expect(at(left, 0, 90)).toBeLessThan(at(left, W, 90))
    const bottom = arrivalField("curtain", inputs({ luma: null, angleDeg: 270 }))
    expect(at(bottom, 160, H)).toBeLessThan(at(bottom, 160, 0))
  })
  it("dawn softens the light: a small dark patch turns with its surroundings, not as a late cut-out", () => {
    // A bright picture with one small dark square.
    const img = grey(W, H, (x, y) => (x > 150 && x < 166 && y > 80 && y < 96 ? 10 : 220 - y / 4))
    const f = arrivalField("dawn", inputs({ luma: lumaGrid(img, W, H) }))
    // The patch arrives within a feather of its neighborhood, not last.
    expect(at(f, 158, 88) - at(f, 120, 88)).toBeLessThan(0.3)
    expect(at(f, 158, 88)).toBeLessThan(0.9)
  })
  it("a one-pixel output and a degenerate size still give a field", () => {
    for (const kind of KINDS) {
      const f = arrivalField(kind, { w: 1, h: 1, luma: null })
      expect(f.v.length).toBe(1)
      expect(Number.isFinite(f.v[0]!)).toBe(true)
      const z = arrivalField(kind, { w: 0, h: -5, luma: null })
      expect(z.v.every(Number.isFinite)).toBe(true)
    }
  })
})

describe("the per-frame blend", () => {
  const OLD = grey(W, H, () => 20)
  const NEW = noisy(W, H, 3)
  const run = (kind: Kind, t: number, opts: { lead?: number; scale?: number } = {}) => {
    const f = arrivalField(kind, inputs())
    const dst = new Uint8ClampedArray(W * H * 4)
    const band = blendFrame(dst, OLD, NEW, W, H, f, { t, feather: kind === "wipe" || kind === "grow" ? featherOf(f, 0, 10) : 0.12, lead: { rgb: [255, 140, 90], k: opts.lead ?? 0.1 } })
    return { dst, band, f }
  }
  it("is exactly the old picture at t = 0 and exactly the new one at t = 1, for every kind", () => {
    for (const kind of KINDS) {
      const a = run(kind, 0)
      const b = run(kind, 1)
      expect(a.band).toBe(0)
      expect(b.band).toBe(0)
      expect(Buffer.from(a.dst).equals(Buffer.from(OLD))).toBe(true)
      expect(Buffer.from(b.dst).equals(Buffer.from(NEW))).toBe(true)
    }
  })
  it("a fade is a plain lerp by t", () => {
    const { dst } = run("fade", 0.25)
    expect(dst[0]).toBe(Math.round(20 + (NEW[0]! - 20) * 0.25))
  })
  it("the lead light touches only the feather band", () => {
    for (const kind of ["bloom", "curtain"] as const) {
      const lit = run(kind, 0.4, { lead: 0.12 })
      const dark = run(kind, 0.4, { lead: 0 })
      let differ = 0
      for (let i = 0; i < lit.dst.length; i++) {
        if (lit.dst[i] === dark.dst[i]) continue
        differ++
        const p = Math.floor(i / 4)
        const w = weight(sample(lit.f, (p % W) + 0.5, Math.floor(p / W) + 0.5), 0.4, 0.12)
        expect(w).toBeGreaterThan(0)
        expect(w).toBeLessThan(1)
      }
      expect(differ).toBeGreaterThan(0)
    }
  })
  it("a half-size buffer samples the same field (scale 2)", () => {
    const f = arrivalField("grow", inputs({ origin: { x: 0, y: 0 } }))
    const w2 = W / 2
    const h2 = H / 2
    const old2 = grey(w2, h2, () => 0)
    const new2 = grey(w2, h2, () => 255)
    const dst = new Uint8ClampedArray(w2 * h2 * 4)
    blendFrame(dst, old2, new2, w2, h2, f, { t: 0.5, feather: 0.05 }, 2)
    expect(dst[0]).toBe(255)
    expect(dst[(h2 * w2 - 1) * 4]).toBe(0)
  })
  it("reuses a short scratch row safely by growing nothing: the caller sizes it", () => {
    const f = arrivalField("bloom", inputs())
    const dst = new Uint8ClampedArray(W * H * 4)
    const row = new Float32Array(f.gw)
    expect(() => blendFrame(dst, OLD, NEW, W, H, f, { t: 0.5, feather: 0.1 }, 1, row)).not.toThrow()
  })
})

describe("damage", () => {
  it("is nothing for no change, everything for a fade, and the band otherwise", () => {
    const f = arrivalField("bloom", inputs())
    expect(changedCells(f, 0.4, 0.4, 0.12)).toBe(0)
    expect(changedCells(arrivalField("fade", inputs()), 0.4, 0.5, 0)).toBe(f.v.length)
    const step = changedCells(f, 0.5, 0.5 + 1 / 60, 0.12)
    expect(step).toBeGreaterThan(0)
    expect(step).toBeLessThan(f.v.length * 0.6)
  })
  it("covers every cell whose weight changed, in either direction", () => {
    for (const kind of ["bloom", "dawn", "curtain", "grow", "wipe"] as const) {
      const f: Field = arrivalField(kind, inputs({ origin: { x: 30, y: 30 } }))
      const F = 0.1
      for (const [a, b] of [
        [0.2, 0.25],
        [0.7, 0.6],
        [0, 0.05],
        [0.97, 1],
      ] as const) {
        const changed = f.v.filter((v) => weight(v, a, F) !== weight(v, b, F)).length
        expect(changedCells(f, a, b, F)).toBeGreaterThanOrEqual(changed)
      }
    }
  })
})

describe("geometry helpers", () => {
  it("equalize ranks values (ties share their middle rank), spans [0, 1], and handles tiny grids", () => {
    const v = Float32Array.from([0.9, 0.1, 0.1, 0.5])
    equalize(v)
    expect([...v].map((x) => Math.round(x * 1000) / 1000)).toEqual([1, 0, 0, 0.6])
    const flat = Float32Array.from([0.4, 0.4, 0.4])
    equalize(flat)
    expect([...flat]).toEqual([0, 0, 0])
    const one = Float32Array.from([0.3])
    equalize(one)
    expect([...one]).toEqual([0])
  })
  it("brightestPoint finds a spot and declines a flat picture", () => {
    const p = brightestPoint(lumaGrid(BRIGHT_SPOT, W, H))!
    expect(Math.hypot(p.x - 250, p.y - 60)).toBeLessThan(24)
    expect(brightestPoint(lumaGrid(grey(W, H, () => 90), W, H))).toBeNull()
  })
  it("grids cover the output and sample clamped at its edges", () => {
    const g = gridFor(17, 9, 8)
    expect([g.gw, g.gh]).toEqual([3, 2])
    g.v.fill(0.25)
    expect(sample(g, -100, 1e6)).toBe(0.25)
  })
  it("the feathered edge defaults to 3 % of the short side, at least a pixel", () => {
    expect(defaultFeatherPx(1920, 1080)).toBe(32)
    expect(defaultFeatherPx(1280, 800)).toBe(24)
    expect(defaultFeatherPx(10, 10)).toBe(1)
  })
  it("a feather clamps to scootbg's widest, and a px feather is a share of a plain distance's range", () => {
    const wipe = arrivalField("wipe", inputs())
    expect(featherOf(wipe, 0, 32)).toBeCloseTo(32 / W)
    expect(featherOf(wipe, 0, 100_000)).toBe(MAX_FEATHER)
    expect(featherOf(arrivalField("bloom", inputs()), 0.9)).toBe(MAX_FEATHER)
    expect(featherOf(wipe, 0, 0)).toBeCloseTo(1 / 65535)
  })
  it("the light is scootbg's: integer Rec.709 weights, a byte per cell", () => {
    // Pure green: 183/256 of full, rounded to a byte, before the blur (one cell).
    const green = new Uint8ClampedArray(8 * 8 * 4).map((_, i) => (i % 4 === 1 || i % 4 === 3 ? 255 : 0))
    expect(lumaGrid(green, 8, 8).v[0]).toBeCloseTo(182 / 255, 6)
  })
})

describe("chrome cross-fade", () => {
  const afterglow = presetByName("afterglow")!.look
  const linen = presetByName("linen")!.look
  it("starts on the outgoing look's colors and ends on the incoming look exactly", () => {
    const start = resolveLook(mixLook(afterglow, linen, 0)).palette
    const from = resolveLook(afterglow).palette
    for (const role of ["background", "surface", "foreground", "accent", "focus", "border"] as const) expect(start[role]).toBe(from[role])
    expect(mixLook(afterglow, linen, 1)).toBe(linen)
  })
  it("keeps text legible all the way between looks of opposite polarity", () => {
    const pairs: [Look, Look][] = [
      [afterglow, linen],
      [linen, afterglow],
    ]
    for (const [a, b] of pairs) {
      let worst = Infinity
      for (let i = 0; i <= 50; i++) {
        const p = resolveLook(mixLook(a, b, i / 50)).palette
        worst = Math.min(worst, contrastRatio(p.foreground, p.background))
      }
      // A plain OKLab mix bottoms out near 1:1 here.
      expect(worst).toBeGreaterThan(3)
    }
  })
  it("mixes, rather than flips, colors that do not move against the background", () => {
    const mid = resolveLook(mixLook(afterglow, linen, 0.5)).palette
    const a = resolveLook(afterglow).palette
    const b = resolveLook(linen).palette
    expect(mid.background).not.toBe(a.background)
    expect(mid.background).not.toBe(b.background)
    // afterglow (dark) to linen (light): the paper's L rises.
    expect(isInk(a.foreground, b.foreground, { now: mid.background, dL: 0.7 })).toBe(true)
    expect(isInk(a.background, b.background, { now: mid.background, dL: 0.7 })).toBe(false)
    // The urgent ember to linen's brick moves too little in L to flip: it mixes.
    expect(isInk(a.urgent, b.urgent, { now: mid.background, dL: 0.7 })).toBe(false)
    // afterglow's gold accent to linen's ink blue drops more than INK_FLIP against a rising paper: an ink, it flips.
    expect(isInk(a.accent, b.accent, { now: mid.background, dL: 0.7 })).toBe(true)
  })
  it("fades the ring glow with the ring, in and out, as scoot fades focus_ring_glow", () => {
    const glowing = { ...afterglow, shape: { ...afterglow.shape, "ring-glow": 0.4 } }
    const { "ring-glow": _, ...plainShape } = afterglow.shape
    const plain = { ...afterglow, shape: plainShape }
    const glow = (look: Look) => resolveLook(look).ringGlow
    expect(glow(mixLook(glowing, plain, 0))).toBeCloseTo(0.4, 9)
    expect(glow(mixLook(glowing, plain, 0.25))).toBeCloseTo(0.3, 9)
    expect(glow(mixLook(plain, glowing, 0.5))).toBeCloseTo(0.2, 9)
    expect(glow(mixLook(glowing, plain, 1))).toBe(0)
    // The ring width is not faded: the incoming look's from the first frame.
    const wide = { ...plain, shape: { ...plain.shape, "ring-width": 9 } }
    expect(mixLook(glowing, wide, 0.5).shape["ring-width"]).toBe(9)
  })
  it("the strip's ring mixes its colors, app tint and glow at the ring's progress", () => {
    const a = { activeColor: "#ff0000", inactiveColor: "#000000", background: "#808080", ringTint: 0, ringGlow: 0.35 }
    const b = { activeColor: "#0000ff", inactiveColor: "#ffffff", background: "#808080", ringTint: 0.5, ringGlow: 0 }
    expect(mixRing(a, b, 0).ringTint).toBe(0)
    expect(mixRing(a, b, 0).ringGlow).toBeCloseTo(0.35, 9)
    expect(mixRing(a, b, 0.5).ringGlow).toBeCloseTo(0.175, 9)
    expect(mixRing(a, b, 0.5).ringTint).toBeCloseTo(0.25, 9)
    expect(mixRing(a, b, 1).ringGlow).toBe(0)
    expect(mixRing(a, b, 1).ringTint).toBe(0.5)
    expect(mixRing(a, b, 2).ringGlow).toBe(0)
  })
  it("an edge's alpha fades with its color, both ends exact (scoot-look mix lerps alpha)", () => {
    expect(mixRingColor("#2a2d2b", "#f1efea24", 0)).toBe("#2a2d2b")
    expect(mixRingColor("#2a2d2b", "#f1efea24", 1)).toBe("#f1efea24")
    const mid = mixRingColor("#2a2d2b", "#f1efea24", 0.5)
    expect(mid).toMatch(/^#[0-9a-f]{8}$/)
    // (255 + 36) / 2 = 145.5, rounded to 146 = 0x92.
    expect(mid.slice(7)).toBe("92")
    expect(mixRingColor("#000000", "#ffffff", 0.5)).toMatch(/^#[0-9a-f]{6}$/)
    const a = { activeColor: "#ff0000", inactiveColor: "#1d243333", background: "#808080", ringTint: 0, ringGlow: 0 }
    const b = { activeColor: "#0000ff", inactiveColor: "#f1efea24", background: "#808080", ringTint: 0, ringGlow: 0 }
    expect(mixRing(a, b, 0.5).inactiveColor.slice(7)).toBe("2c")
  })
  it("the bar leads a curtain, the clients flip once at the midpoint", () => {
    expect(chromeProgress("curtain", 0.35).bar).toBe(1)
    expect(chromeProgress("curtain", 0.35).rest).toBe(0.35)
    expect(chromeProgress("bloom", 0.49).clients).toBe(false)
    expect(chromeProgress("bloom", 0.5).clients).toBe(true)
  })
})

describe("lab.transition options", () => {
  it("refuses bad options with the reason", () => {
    expect(checkOpts(null)).toMatch(/object/)
    expect(checkOpts({ kind: "spiral", from: "afterglow", to: "linen" })).toMatch(/kind/)
    expect(checkOpts({ kind: "bloom", from: "nope", to: "linen" })).toMatch(/from/)
    expect(checkOpts({ kind: "bloom", from: "afterglow", to: "linen", t: 2 })).toMatch(/t must/)
    expect(checkOpts({ kind: "bloom", from: "afterglow", to: "linen", t: Number.NaN })).toMatch(/t must/)
    expect(checkOpts({ kind: "grow", from: "afterglow", to: "linen", origin: { x: "1" } })).toMatch(/origin/)
    expect(checkOpts({ kind: "focus", from: "afterglow", to: "linen" })).toMatch(/kind/)
    expect(checkOpts({ kind: "bloom", from: "afterglow", to: "linen", glow: "red" })).toMatch(/glow/)
    expect(checkOpts({ kind: "bloom", from: "afterglow", to: "linen", t: 0.5, origin: { x: 1, y: 2 } })).toBeNull()
    expect(checkOpts({ from: "afterglow", to: "linen", glow: null })).toBeNull()
  })
})

describe("each look's own transition", () => {
  it("every shipped look animates, and its tunables validate", () => {
    for (const p of PRESETS.filter((p) => p.origin === "shipped")) {
      const wp = p.look.wallpaper!
      expect(wp.transition, p.name).not.toBe("none")
      expect(wp.transition, p.name).not.toBe("fade")
      expect(validateLook(p.look, "shipped").filter((e) => e.path.startsWith("wallpaper")), p.name).toEqual([])
    }
  })
  it("a bloom opens from its scene's subject (or, on a photo, the subject its look names) and glows in the look's accent", () => {
    for (const p of PRESETS.filter((p) => p.origin === "shipped" && p.look.wallpaper?.transition === "bloom")) {
      const wp = p.look.wallpaper!
      // A photo has no scene to read a subject from: its look names it (afterglow's sun).
      if (p.look.lab?.["wallpaper-scene"]) expect(wp.position, p.name).toBe(subjectPosition(p.look))
      else expect(wp.position, p.name).toMatch(/^0\.\d+,0\.\d+$/)
      expect(wp.glow, p.name).toBe(p.look.palette.accent)
      expect(wp["duration-ms"], p.name).toBeGreaterThanOrEqual(900)
      expect(wp["duration-ms"], p.name).toBeLessThanOrEqual(1200)
    }
  })
  it("the export writes a bloom's subject position when the look has none", () => {
    // A catalog look wearing a scene and a bloom (the shipped looks wear photos).
    const bloom = addSceneLook().look
    expect(bloom.wallpaper?.transition).toBe("bloom")
    const bare: Look = { ...bloom, wallpaper: { ...bloom.wallpaper!, position: undefined } }
    const text = exportLook(withSubjectPosition(bare))
    const back = importLook(text).look!
    const [x, y] = back.wallpaper!.position!.split(",").map(Number)
    for (const v of [x!, y!]) expect(v >= 0 && v <= 1, back.wallpaper!.position).toBe(true)
    // A curtain has no point to open from: nothing added.
    const linen = presetByName("linen")!.look
    expect(withSubjectPosition(linen)).toBe(linen)
  })
  it("a position reads as output px", () => {
    expect(positionPx("0.83,0.47", 1920, 1080)).toEqual({ x: 0.83 * 1920, y: 0.47 * 1080 })
    expect(positionPx(undefined, 1920, 1080)).toBeNull()
  })
})
