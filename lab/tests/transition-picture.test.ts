// What a wallpaper transition shows (src/transition/player.ts): the real
// startTransition and attachCanvas path, in node, with the few browser
// pieces it touches stubbed. A look whose image the lab does not carry (an
// add-on look's photo in the public lab) transitions over the image's fill,
// as the desktop paints it (flatOf); a look whose image the lab carries
// transitions over the picture.

import { afterAll, afterEach, beforeAll, describe, expect, it, vi } from "vitest"
import { applyPreset, OUTPUTS, state } from "../src/state"
import { buildTheme } from "../src/scene/theme"
import { attachCanvas, endTransition, startTransition, tx } from "../src/transition/player"

/** What the stub context reports for a drawn picture: a color no look's fill or background uses. */
const PICTURE = "#ff00ff"

function rgbOf(hex: string): [number, number, number] {
  const m = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex)
  if (!m) throw new Error(`the stub context paints #rrggbb only, got ${hex}`)
  return [parseInt(m[1]!, 16), parseInt(m[2]!, 16), parseInt(m[3]!, 16)]
}

class StubImageData {
  readonly data: Uint8ClampedArray
  constructor(
    readonly width: number,
    readonly height: number,
  ) {
    this.data = new Uint8ClampedArray(width * height * 4)
  }
}

class StubImage {
  src = ""
  crossOrigin: string | null = null
  naturalWidth = 64
  naturalHeight = 36
  decode(): Promise<void> {
    return this.src ? Promise.resolve() : Promise.reject(new Error("no source"))
  }
}

/** A 2D context that remembers its last fill or draw, and reads back as that color. */
function stubContext() {
  let color: string | null = null
  const ctx = {
    fillStyle: "",
    imageSmoothingQuality: "low",
    shown: null as StubImageData | null,
    fillRect() {
      color = ctx.fillStyle
    },
    drawImage(img: unknown) {
      if (!(img instanceof StubImage)) throw new Error("the stub context draws stub images only")
      color = PICTURE
    },
    getImageData(_x: number, _y: number, w: number, h: number) {
      if (!color) throw new Error("read back a canvas that was never painted")
      const out = new StubImageData(w, h)
      const [r, g, b] = rgbOf(color)
      for (let i = 0; i < out.data.length; i += 4) {
        out.data[i] = r
        out.data[i + 1] = g
        out.data[i + 2] = b
        out.data[i + 3] = 255
      }
      return out
    },
    putImageData(d: StubImageData) {
      ctx.shown = d
    },
  }
  return ctx
}

function stubCanvas() {
  const ctx = stubContext()
  return { width: 0, height: 0, ctx, getContext: () => ctx }
}

/** Every pixel the player painted, as one #rrggbb when they all agree, else a description of the mismatch. */
function shownColor(shown: StubImageData | null): string {
  if (!shown) return "nothing painted"
  const d = shown.data
  const hex = (i: number) => "#" + [d[i]!, d[i + 1]!, d[i + 2]!].map((v) => v.toString(16).padStart(2, "0")).join("")
  const first = hex(0)
  for (let i = 4; i < d.length; i += 4) if (d[i] !== d[0] || d[i + 1] !== d[1] || d[i + 2] !== d[2]) return `mixed: ${first} and ${hex(i)}`
  return first
}

/** The look's wallpaper fill and compositor background, and whether the lab carries its image. */
function wallpaperOf(name: string) {
  applyPreset(name, "a", { fresh: true })
  const t = buildTheme(state.look, state.desktop, state.basePreset)
  return { fill: t.r.wallpaper.fill.toLowerCase(), background: t.comp.background.toLowerCase(), carried: t.wallpaperUrl !== null }
}

async function frameAt(from: string, to: string, t: number): Promise<string> {
  const canvas = stubCanvas()
  attachCanvas(canvas as unknown as HTMLCanvasElement)
  const r = await startTransition({ from, to, t, kind: "fade", glow: null })
  if (!r.ok) throw new Error(r.error)
  expect(canvas.width).toBe(OUTPUTS[state.output].w)
  return shownColor(canvas.ctx.shown)
}

beforeAll(() => {
  vi.stubGlobal("ImageData", StubImageData)
  vi.stubGlobal("Image", StubImage)
  vi.stubGlobal("document", {
    createElement(tag: string) {
      if (tag !== "canvas") throw new Error(`no stub for <${tag}>`)
      return stubCanvas()
    },
  })
  vi.stubGlobal("location", { origin: "http://lab.invalid" })
  vi.stubGlobal("cancelAnimationFrame", () => {})
  state.drafts = {}
  state.output = "1280x800"
})

afterEach(() => {
  endTransition()
  attachCanvas(null)
})

afterAll(() => {
  vi.unstubAllGlobals()
})

describe("the picture a transition shows", () => {
  it("the premise: evergreen's photo is missing from the lab, its fill is not its background, and afterglow's photo is carried", () => {
    const evergreen = wallpaperOf("evergreen")
    expect(evergreen.carried).toBe(false)
    expect(evergreen.fill).toBe("#dfdfdf")
    expect(evergreen.background).not.toBe(evergreen.fill)
    expect(wallpaperOf("afterglow").carried).toBe(true)
  })

  it("arrives on the incoming look's fill when the lab does not carry its image", async () => {
    expect(await frameAt("afterglow", "evergreen", 1)).toBe("#dfdfdf")
  })

  it("leaves from the outgoing look's fill when the lab does not carry its image", async () => {
    expect(await frameAt("evergreen", "afterglow", 0)).toBe("#dfdfdf")
  })

  it("shows the picture, not the fill, when the lab carries the image, leaving or arriving", async () => {
    expect(await frameAt("afterglow", "evergreen", 0)).toBe(PICTURE)
    expect(await frameAt("evergreen", "afterglow", 1)).toBe(PICTURE)
  })

  it("is halfway between the fill and the picture at the middle of a fade", async () => {
    const [fr, fg, fb] = rgbOf("#dfdfdf")
    const [pr, pg, pb] = rgbOf(PICTURE)
    const mid = await frameAt("afterglow", "evergreen", 0.5)
    const [r, g, b] = rgbOf(mid)
    for (const [v, lo, hi] of [[r, pr, fr], [g, pg, fg], [b, pb, fb]] as const) expect(Math.abs(v - (lo + hi) / 2)).toBeLessThanOrEqual(1)
  })

  it("is the incoming look at once when nothing may move, though a frame asked for is still drawn", async () => {
    applyPreset("afterglow", "a", { fresh: true })
    state.desktop.accessibility.reduceMotion = true
    expect(await startTransition({ from: "afterglow", to: "linen", kind: "fade" })).toMatchObject({ ok: true, t: 1 })
    state.reducedMotion = true
    try {
      const played = await startTransition({ from: "afterglow", to: "linen", kind: "fade" })
      expect(played).toMatchObject({ ok: true, t: 1 })
      expect(tx.active).toBe(false)
      expect(state.basePreset).toBe("linen")
      expect(await startTransition({ from: "afterglow", to: "linen", kind: "fade", t: 0.5 })).toMatchObject({ ok: true, t: 0.5 })
      expect(tx.active).toBe(true)
    } finally {
      state.reducedMotion = false
    }
  })
})
