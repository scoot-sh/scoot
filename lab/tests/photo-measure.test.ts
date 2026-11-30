// The photo contrast measurement (src/photo/measure.ts) on synthetic
// composites whose answer is known, and the photo test set's manifest.

import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { diffBox, hexRgb, measureSurface, rampDistance, ratioRgb, type Image } from "../src/photo/measure"
import { PHOTO_SET, photoUrlError } from "../src/photo/photo"

function image(w: number, h: number, f: (x: number, y: number) => [number, number, number]): Image {
  const data = new Uint8Array(w * h * 4)
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++) {
      const [r, g, b] = f(x, y)
      data.set([r, g, b, 255], (y * w + x) * 4)
    }
  return { width: w, height: h, data }
}

/** xorshift noise, the same every run. */
function noise(seed: number) {
  let s = seed >>> 0
  return () => {
    s ^= s << 13
    s >>>= 0
    s ^= s >>> 17
    s ^= s << 5
    s >>>= 0
    return s & 255
  }
}

const blend = (f: number, u: number, a: number) => Math.floor((f * a + u * (255 - a) + 127) / 255)

/** A bar: `fill` at `alpha` over `under`, with "text" (2 px strokes) in `ink` at a few places. */
function composite(under: Image, fill: [number, number, number], alpha: number, ink: [number, number, number], rect: { x: number; y: number; width: number; height: number }) {
  return image(under.width, under.height, (x, y) => {
    const o = (y * under.width + x) * 4
    const u = [under.data[o]!, under.data[o + 1]!, under.data[o + 2]!]
    const inside = x >= rect.x && y >= rect.y && x < rect.x + rect.width && y < rect.y + rect.height
    if (!inside) return u as [number, number, number]
    const glyph = y >= rect.y + 6 && y < rect.y + 18 && x % 12 < 2 && x > rect.x + 4 && x < rect.x + rect.width - 4
    if (glyph) return ink
    return [blend(fill[0], u[0]!, alpha), blend(fill[1], u[1]!, alpha), blend(fill[2], u[2]!, alpha)]
  })
}

describe("measureSurface", () => {
  const rnd = noise(7)
  const under = image(240, 40, () => [rnd(), rnd(), rnd()])
  const rect = { x: 0, y: 4, width: 240, height: 28 }
  const fill: [number, number, number] = [20, 22, 21]
  const ink: [number, number, number] = [241, 239, 234]

  it("fits the fill's opacity and finds every stroke", () => {
    const shot = composite(under, fill, 204, ink, rect)
    const v = measureSurface(shot, under, rect, [{ name: "foreground", rgb: ink, threshold: 4.5 }])
    expect(v.alpha).toBeGreaterThan(0.78)
    expect(v.alpha).toBeLessThan(0.82)
    const fg = v.inks[0]!
    expect(fg.marks).toBeGreaterThanOrEqual(15)
    // The bound is the ink against the worst backdrop beside its strokes:
    // the composite over the lightest noise pixel near any of them.
    let worst = Infinity
    for (let y = rect.y + 4; y < rect.y + 20; y++)
      for (let x = rect.x + 3; x < rect.x + rect.width - 3; x++) {
        if (Math.min(...[0, 1].map((d) => Math.abs((x - d) % 12))) > 3 && x % 12 > 3 && x % 12 < 10) continue
        const o = (y * under.width + x) * 4
        const b = [0, 1, 2].map((c) => blend(fill[c]!, under.data[o + c]!, 204))
        worst = Math.min(worst, ratioRgb(ink, b))
      }
    expect(fg.bound).toBeGreaterThan(worst - 0.25)
    expect(fg.pass).toBe(true)
  })

  it("fails a translucent fill that lets bright pixels under its text", () => {
    const bright = image(240, 40, (x) => (x % 24 < 12 ? [250, 250, 250] : [30, 30, 30]))
    const shot = composite(bright, fill, 90, ink, rect)
    const v = measureSurface(shot, bright, rect, [{ name: "foreground", rgb: ink, threshold: 4.5 }])
    expect(v.inks[0]!.marks).toBeGreaterThan(0)
    expect(v.inks[0]!.bound).toBeLessThan(4.5)
    expect(v.inks[0]!.pass).toBe(false)
  })

  it("fails closed when the text fades into the backdrop (the vanishing-ink case)", () => {
    // White text on a dark fill so translucent over a white wallpaper that
    // the text is no longer told from it: at 40/255 and 20/255 no glyph is
    // found at all. Without a required count that read as a pass on
    // nothing measured; with one (as photo-contrast.mjs requires of the
    // bar's foreground) it fails.
    const white = image(240, 40, () => [250, 250, 250])
    for (const [alpha, pass] of [[255, true], [90, false], [40, false], [20, false]] as const) {
      const shot = image(240, 40, (x, y) => {
        if (y < 4 || y >= 32) return [250, 250, 250]
        if (y >= 10 && y < 22 && x % 12 < 2 && x > 4 && x < 236) return ink
        return [0, 1, 2].map((c) => blend(fill[c]!, 250, alpha)) as [number, number, number]
      })
      const v = measureSurface(shot, white, rect, [{ name: "foreground", rgb: ink, threshold: 4.5, min: 4 }])
      expect(v.inks[0]!.pass, `alpha ${alpha}: ${v.inks[0]!.marks} marks`).toBe(pass)
      if (alpha <= 40) expect(v.inks[0]!.missing, `alpha ${alpha}`).toBe(true)
    }
  })

  it("an opaque surface measures the same over any wallpaper", () => {
    const a = measureSurface(composite(under, fill, 255, ink, rect), under, rect, [{ name: "foreground", rgb: ink, threshold: 4.5 }])
    const other = image(240, 40, (x, y) => [(x * 7) & 255, (y * 11) & 255, 128])
    const b = measureSurface(composite(other, fill, 255, ink, rect), other, rect, [{ name: "foreground", rgb: ink, threshold: 4.5 }])
    expect(a.alpha).toBeCloseTo(1, 2)
    expect(a.inks[0]!.bound).toBeCloseTo(b.inks[0]!.bound, 6)
    expect(a.inks[0]!.bound).toBeCloseTo(ratioRgb(ink, fill), 6)
  })

  it("matches a thin stroke's core to its ink's ramp, not the nearest color", () => {
    // A 50 % stroke of black text on paper is a mid gray: nearest to a gray
    // `dim`, but on black's ramp.
    const paper = [246, 232, 221]
    const core = [80, 82, 91]
    expect(rampDistance(core, paper, hexRgb("#1d2433"))).toBeLessThan(rampDistance(core, paper, hexRgb("#676b73")))
  })

  it("boxes what differs between two shots", () => {
    const a = image(50, 20, () => [10, 10, 10])
    const b = image(50, 20, (x, y) => (x >= 5 && x < 9 && y >= 3 && y < 7 ? [200, 10, 10] : [10, 10, 10]))
    expect(diffBox(a, b, { x: 0, y: 0, width: 50, height: 20 })).toEqual({ x: 5, y: 3, width: 4, height: 4 })
    expect(diffBox(a, a, { x: 0, y: 0, width: 50, height: 20 })).toBeNull()
  })
})

describe("the photo test set", () => {
  it("credits every photo and keeps each on one line for scripts/photo-wallpapers.sh", () => {
    const text = readFileSync(fileURLToPath(new URL("../photos.json", import.meta.url)), "utf8")
    expect(PHOTO_SET.length).toBeGreaterThanOrEqual(4)
    expect(PHOTO_SET.length).toBeLessThanOrEqual(6)
    for (const p of PHOTO_SET) {
      expect(p.page).toMatch(/^https:\/\/unsplash\.com\/photos\//)
      expect(p.profile).toMatch(/^https:\/\/unsplash\.com\/@/)
      expect(p.photographer.length).toBeGreaterThan(0)
      expect(p.image).toMatch(/^https:\/\/images\.unsplash\.com\//)
      expect(p.sha256).toMatch(/^[0-9a-f]{64}$/)
      const line = text.split("\n").find((l) => l.includes(`"id": "${p.id}"`))
      expect(line, p.id).toMatch(/"image": "[^"]*", "sha256": "[0-9a-f]{64}"/)
    }
  })

  it("loads only image links", () => {
    expect(photoUrlError("https://images.unsplash.com/photo-1")).toBeNull()
    expect(photoUrlError("data:image/png;base64,AAAA")).toBeNull()
    expect(photoUrlError("javascript:alert(1)")).not.toBeNull()
    expect(photoUrlError("file:///etc/passwd")).not.toBeNull()
    expect(photoUrlError("data:text/html,<b>")).not.toBeNull()
    expect(photoUrlError("not a url")).not.toBeNull()
  })
})
