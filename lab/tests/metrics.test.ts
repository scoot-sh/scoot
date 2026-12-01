// The critique's image metrics on synthetic pictures: each moves the right
// way (flat, gradient, checkerboard, a subject on a field), and the
// advisory issues fire on the picture they describe and not on a calm one.
import { describe, expect, it } from "vitest"
import { bandingRun, focalShare, sobelMean, thumbnailRead, type Pixels } from "../src/critique/metrics"
import { dominantColors, paletteDrift } from "../src/critique/kmeans"
import { ADVISORY, measure, metricIssues, type Frame } from "../src/critique/score"
import { addGrainPixels } from "../src/wallpaper/grain"
import { mixOklab } from "../src/tokens/color"

const W = 480
const H = 270

function image(w: number, h: number, px: (x: number, y: number) => [number, number, number]): Pixels {
  const data = new Uint8ClampedArray(w * h * 4)
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++) {
      const [r, g, b] = px(x, y)
      const i = (y * w + x) * 4
      data[i] = r
      data[i + 1] = g
      data[i + 2] = b
      data[i + 3] = 255
    }
  return { data, w, h }
}
const flat = (c: [number, number, number] = [40, 44, 52]) => image(W, H, () => c)
/** A vertical gradient from `a` to `b` (8-bit, so it quantizes to bands). */
const gradient = (a: number, b: number) =>
  image(W, H, (_x, y) => {
    const v = Math.round(a + ((b - a) * y) / (H - 1))
    return [v, v, v]
  })
const checker = (size: number) => image(W, H, (x, y) => ((Math.floor(x / size) + Math.floor(y / size)) % 2 ? [230, 230, 230] : [20, 20, 20]))
/** A bright disc of radius r at (cx, cy) on a dark field. */
const subject = (cx: number, cy: number, r: number, disc: [number, number, number] = [240, 200, 120], field: [number, number, number] = [30, 34, 44]) =>
  image(W, H, (x, y) => ((x - cx) ** 2 + (y - cy) ** 2 <= r * r ? disc : field))

const right = { x0: 320, x1: 480 }
const left = { x0: 0, x1: 160 }

describe("busyness under windows (Sobel mean)", () => {
  const win = [{ x: 20, y: 20, w: 200, h: 200 }]
  it("is 0 on a flat field and on a gentle gradient's interior, high on a checkerboard", () => {
    expect(sobelMean(flat(), win)).toBe(0)
    expect(sobelMean(gradient(40, 60), win)!).toBeLessThan(1)
    const fine = sobelMean(checker(2), win)!
    const coarse = sobelMean(checker(16), win)!
    expect(fine).toBeGreaterThan(500)
    expect(coarse).toBeGreaterThan(10)
    expect(fine).toBeGreaterThan(coarse)
  })
  it("only counts what the windows cover", () => {
    // Texture only on the right half (2 px blocks: a 1 px checkerboard is
    // the one pattern a 3x3 Sobel cancels out).
    const p = image(W, H, (x, y) => (x >= 240 && (Math.floor(x / 2) + Math.floor(y / 2)) % 2 ? [255, 255, 255] : [0, 0, 0]))
    expect(sobelMean(p, [{ x: 0, y: 0, w: 200, h: H }])).toBe(0)
    expect(sobelMean(p, [{ x: 260, y: 0, w: 200, h: H }])!).toBeGreaterThan(500)
  })
  it("is null when no window lands on the picture, and survives junk rects", () => {
    expect(sobelMean(flat(), [{ x: 600, y: 0, w: 100, h: 100 }])).toBeNull()
    expect(sobelMean(flat(), [{ x: Number.NaN, y: 0, w: 100, h: 100 }])).toBeNull()
    expect(sobelMean(flat(), [])).toBeNull()
    expect(sobelMean(image(2, 2, () => [0, 0, 0]), [{ x: 0, y: 0, w: 2, h: 2 }])).toBeNull()
  })
})

describe("focal weight (salience in the composition's third)", () => {
  it("is null for a flat picture", () => {
    expect(focalShare(flat(), right)).toBeNull()
  })
  it("is about a third for a texture that is the same everywhere", () => {
    const s = focalShare(checker(8), right)!
    expect(s).toBeGreaterThan(0.28)
    expect(s).toBeLessThan(0.4)
    const g = focalShare(gradient(20, 200), right)
    // A vertical gradient is the same in every column.
    if (g !== null) expect(g).toBeCloseTo(1 / 3, 1)
  })
  it("is high for a subject in that third and low for one in another", () => {
    const sun = subject(400, 150, 30)
    expect(focalShare(sun, right)!).toBeGreaterThan(0.7)
    expect(focalShare(sun, left)!).toBeLessThan(0.1)
    // A chroma-only subject (same lightness as the field) still draws salience.
    const hue = subject(400, 150, 30, [160, 60, 60], [60, 100, 160])
    expect(focalShare(hue, right)!).toBeGreaterThan(0.6)
  })
  it("leaves the bar band out", () => {
    // A bright mark under the bar in the right third, a calm field below it.
    const p = image(W, H, (x, y) => (y < 12 && x > 400 ? [255, 255, 255] : [10, 10, 10]))
    expect(focalShare(p, right, 0)!).toBeGreaterThan(0.6)
    expect(focalShare(p, right, 12)).toBeNull()
  })
})

describe("thumbnail read", () => {
  it("is high for a bright subject on a dark field, 1 for one that matches it", () => {
    const [strong] = thumbnailRead(subject(300, 140, 40), [{ x: 300, y: 140, half: 40 }], 2)
    expect(strong!).toBeGreaterThan(3)
    const [none] = thumbnailRead(flat(), [{ x: 300, y: 140, half: 40 }], 2)
    expect(none!).toBeCloseTo(1, 6)
    // A faint subject reads less than a strong one.
    const [faint] = thumbnailRead(subject(300, 140, 40, [40, 44, 56]), [{ x: 300, y: 140, half: 40 }], 2)
    expect(faint!).toBeGreaterThan(1)
    expect(faint!).toBeLessThan(strong!)
  })
  it("is null off the picture or with junk input", () => {
    expect(thumbnailRead(flat(), [{ x: -500, y: -500, half: 10 }], 2)).toEqual([null])
    expect(thumbnailRead(flat(), [{ x: Number.NaN, y: 0, half: 10 }], 2)).toEqual([null])
    // A subject whose ring would cover the whole picture still has a ring.
    expect(thumbnailRead(subject(240, 135, 100), [{ x: 240, y: 135, half: 2000 }], 2)).toEqual([null])
  })
})

describe("banding", () => {
  it("is 0 on a flat field and on hard edges", () => {
    expect(bandingRun(flat()).run).toBe(0)
    expect(bandingRun(checker(16)).run).toBe(0)
  })
  it("finds the wide steps of a shallow gradient, and longer ones the shallower it is", () => {
    const shallow = bandingRun(gradient(40, 50))
    const steep = bandingRun(gradient(0, 255))
    expect(shallow.axis).toBe("column")
    expect(shallow.run).toBeGreaterThanOrEqual(Math.floor(H / 11))
    expect(steep.run).toBeLessThanOrEqual(2)
    expect(shallow.run).toBeGreaterThan(steep.run)
  })
  it("measures across the band, whichever way the gradient runs", () => {
    // A horizontal gradient: its columns are one color edge to edge.
    const h = image(W, H, (x) => {
      const v = Math.round(40 + (10 * x) / (W - 1))
      return [v, v, v]
    })
    const b = bandingRun(h)
    expect(b.axis).toBe("row")
    expect(b.run).toBeGreaterThanOrEqual(Math.floor(W / 11))
    expect(b.run).toBeLessThanOrEqual(Math.ceil(W / 10) + 1)
    // A vertical gradient's rows are not bands.
    expect(bandingRun(gradient(40, 50)).run).toBeLessThanOrEqual(Math.ceil(H / 10) + 1)
  })
  it("a plateau between two slopes is not a stair", () => {
    // Up by one level, flat, then back down: not a gradient's staircase.
    const p = image(W, H, (_x, y) => (y >= 60 && y < 200 ? [41, 41, 41] : [40, 40, 40]))
    expect(bandingRun(p).run).toBe(0)
  })
  it("grain dithers the bands away (why it is measured before grain)", () => {
    const g = gradient(40, 50)
    const before = bandingRun(g).run
    addGrainPixels(g.data as Uint8ClampedArray, 0.04)
    expect(bandingRun(g).run).toBeLessThan(before / 2)
  })
})

describe("palette drift (k-means, CIEDE2000)", () => {
  const roles = [
    { name: "bg", hex: "#1e222c" },
    { name: "sun", hex: "#f0c878" },
  ]
  it("finds a two-color picture's colors and shares, deterministically", () => {
    const p = subject(240, 135, 60, [240, 200, 120], [30, 34, 44])
    const a = dominantColors(p, 5)
    expect(a).toEqual(dominantColors(p, 5))
    expect(a.length).toBe(2)
    expect(a[0]!.hex).toBe("#1e222c")
    expect(a[1]!.hex).toBe("#f0c878")
    expect(a[0]!.share + a[1]!.share).toBeCloseTo(1, 9)
    expect(a[1]!.share).toBeGreaterThan(0.08)
    expect(a[1]!.share).toBeLessThan(0.12)
  })
  it("is 0 when the picture is its palette, large when it is not", () => {
    const p = subject(240, 135, 60, [240, 200, 120], [30, 34, 44])
    expect(paletteDrift(dominantColors(p), roles).drift).toBeCloseTo(0, 6)
    const green = flat([40, 200, 60])
    const d = paletteDrift(dominantColors(green), roles)
    expect(d.drift!).toBeGreaterThan(30)
    expect(d.clusters[0]!.hex).toBe("#28c83c")
  })
  it("a role mix is the palette: a field of { mix: [blue, sky-mid], t: 0.3 } scores about 0", () => {
    const pal = [
      { name: "bg", hex: "#141615" },
      { name: "blue", hex: "#7aa2f7" },
      { name: "sky-mid", hex: "#6b4c7a" },
      { name: "sun", hex: "#f0c878" },
    ]
    const mixed = parseInt(mixOklab("#7aa2f7", "#6b4c7a", 0.3).slice(1), 16)
    const field = flat([(mixed >> 16) & 255, (mixed >> 8) & 255, mixed & 255])
    const d = paletteDrift(dominantColors(field), pal)
    expect(d.drift!).toBeLessThan(1)
    expect(d.clusters[0]!.mix!.roles).toEqual(["blue", "sky-mid"])
    expect(d.clusters[0]!.mix!.t).toBeCloseTo(0.3, 1)
    expect(d.clusters[0]!.role).toBe("blue+sky-mid")
    // Without the mix's second role only a farther mix (blue toward bg) comes near.
    expect(paletteDrift(dominantColors(field), pal.filter((r) => r.name !== "sky-mid")).drift!).toBeGreaterThan(3)
  })
  it("gives at most k colors for a noisy picture, and nothing for no roles", () => {
    const noisy = image(W, H, (x, y) => [(x * 7 + y * 3) & 255, (x * 13) & 255, (y * 5) & 255])
    const c = dominantColors(noisy, 5)
    expect(c.length).toBe(5)
    expect(paletteDrift(c, []).drift).toBeNull()
  })
})

describe("measure and issues", () => {
  const frame = (over: Partial<Frame> = {}): Frame => ({
    out: { w: 1920, h: 1080 },
    barBottom: 48,
    layouts: [
      { name: "empty", label: "an empty workspace", windows: [] },
      { name: "one-window", label: "one window", windows: [{ x: 12, y: 60, w: 940, h: 1008 }] },
      { name: "two-columns", label: "two windows", windows: [{ x: 12, y: 60, w: 940, h: 1008 }, { x: 964, y: 60, w: 940, h: 1008 }] },
    ],
    third: { x0: 1280, x1: 1920 },
    composition: "right",
    subjects: [{ type: "sun", x: 1600, y: 600, half: 120 }],
    roles: [
      { name: "bg", hex: "#1e222c" },
      { name: "sun", hex: "#f0c878" },
    ],
    grain: 0.04,
    scene: true,
    ...over,
  })
  it("a calm picture with a clear subject in its third raises nothing", () => {
    const p = subject(400, 150, 30)
    const m = measure(p, frame())!
    expect(m.size).toEqual({ w: W, h: H })
    expect(m.busy.map((b) => b.layout)).toEqual(["one-window", "two-columns"])
    expect(m.busy[0]!.sobel).toBe(0)
    expect(m.focal.share!).toBeGreaterThan(0.7)
    expect(m.thumbnail[0]!.ratio!).toBeGreaterThan(3)
    expect(metricIssues(m, frame())).toEqual([])
  })
  it("each failing metric raises its sentence", () => {
    // Busy everywhere, a shallow banded gradient, no grain, off-palette.
    const busy = image(W, H, (x, y) => ((Math.floor(x / 2) + Math.floor(y / 2)) % 2 ? [40, 200, 60] : [10, 120, 30]))
    const issues = metricIssues(measure(busy, frame({ grain: 0 }))!, frame({ grain: 0 }))
    expect(issues.some((i) => i.startsWith("wallpaper: busy under the windows of one window"))).toBe(true)
    expect(issues.some((i) => i.startsWith("wallpaper: drifts from the look's palette"))).toBe(true)
    expect(issues.some((i) => i.startsWith("wallpaper: no subject reads at thumbnail size"))).toBe(true)
    const banded = gradient(40, 46)
    const m = measure(banded, frame({ grain: 0, subjects: [] }))!
    expect(m.banding.run).toBeGreaterThan(ADVISORY.band)
    expect(metricIssues(m, frame({ grain: 0, subjects: [] })).some((i) => i.startsWith("wallpaper: banding risk"))).toBe(true)
    // The same bands with the default grain are dithered in the bake.
    const grained = frame({ grain: 0.04, subjects: [] })
    expect(metricIssues(measure(banded, grained)!, grained).some((i) => i.startsWith("wallpaper: banding risk"))).toBe(false)
    // A subject in the left third when the composition says right.
    const off = measure(subject(80, 150, 30), frame())!
    expect(metricIssues(off, frame()).some((i) => i.startsWith("wallpaper: the subject does not draw the eye"))).toBe(true)
  })
  it("a weak subject beside one that reads is a detail, not an issue", () => {
    const two = frame({ subjects: [{ type: "sun", x: 1600, y: 600, half: 120 }, { type: "building", x: 400, y: 900, half: 40 }] })
    const m = measure(subject(400, 150, 30), two)!
    expect(m.thumbnail[0]!.ratio!).toBeGreaterThan(3)
    expect(m.thumbnail[1]!.ratio!).toBeCloseTo(1, 6)
    expect(metricIssues(m, two).some((i) => i.includes("thumbnail size"))).toBe(false)
  })
  it("refuses pixels it cannot read instead of throwing", () => {
    expect(measure({ data: new Uint8ClampedArray(10), w: 480, h: 270 }, frame())).toBeNull()
    expect(measure({ data: new Uint8ClampedArray(0), w: 0, h: 0 }, frame())).toBeNull()
    expect(measure(flat(), frame({ out: { w: 0, h: 0 } }))).toBeNull()
  })
})
