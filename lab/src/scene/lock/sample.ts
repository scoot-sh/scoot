// The lab's stand-in for the picture scootlock samples: the wallpaper as
// scootbg's lock blur makes it (scaled to 320 px on the long side, blurred
// by 3.1 % of that width), read back so the scrim solver runs on the same
// pixels natively and here. Browser-only; without a canvas (tests) or with
// an image the page may not read (a cross-origin photo), it returns null
// and the scrim keeps its base alpha.

import type { Rect, Sample } from "./layout"

const LONG_SIDE = 320
const SIGMA = 0.031
const cache = new Map<string, Promise<ImageData | null>>()

function load(url: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image()
    img.crossOrigin = "anonymous"
    img.onload = () => resolve(img)
    img.onerror = () => reject(new Error("image"))
    img.src = url
  })
}

/** The blurred small picture of `url` drawn to cover an output `w` x `h`. */
async function small(url: string, w: number, h: number): Promise<ImageData | null> {
  if (typeof document === "undefined") return null
  try {
    const img = await load(url)
    const sw = w >= h ? LONG_SIDE : Math.round((LONG_SIDE * w) / h)
    const sh = w >= h ? Math.round((LONG_SIDE * h) / w) : LONG_SIDE
    const c = document.createElement("canvas")
    c.width = sw
    c.height = sh
    const ctx = c.getContext("2d", { willReadFrequently: true })
    if (!ctx) return null
    // Cover, as scootbg's fill: scale to the larger ratio and center.
    const k = Math.max(sw / img.naturalWidth, sh / img.naturalHeight)
    const dw = img.naturalWidth * k
    const dh = img.naturalHeight * k
    ctx.filter = `blur(${(SIGMA * sw).toFixed(1)}px)`
    ctx.drawImage(img, (sw - dw) / 2, (sh - dh) / 2, dw, dh)
    return ctx.getImageData(0, 0, sw, sh)
  } catch {
    return null
  }
}

/** Every small-picture pixel under `rect` (output px), with its x across the output and y down it (0..1); null when the picture cannot be read. */
export async function sampleRect(url: string, w: number, h: number, rect: Rect): Promise<Sample[] | null> {
  const key = `${url}|${w}x${h}`
  let p = cache.get(key)
  if (!p) {
    p = small(url, w, h)
    cache.set(key, p)
  }
  const data = await p
  if (!data) return null
  const kx = data.width / w
  const ky = data.height / h
  const x0 = Math.max(0, Math.floor(rect.x * kx))
  const y0 = Math.max(0, Math.floor(rect.y * ky))
  const x1 = Math.min(data.width, Math.ceil((rect.x + rect.w) * kx))
  const y1 = Math.min(data.height, Math.ceil((rect.y + rect.h) * ky))
  const out: Sample[] = []
  for (let y = y0; y < y1; y++)
    for (let x = x0; x < x1; x++) {
      const i = (y * data.width + x) * 4
      out.push({ x: (x + 0.5) / data.width, y: (y + 0.5) / data.height, rgb: [data.data[i]!, data.data[i + 1]!, data.data[i + 2]!] })
    }
  return out
}

/** The URL inside a CSS `url("…")` background, if there is one. */
export function cssUrl(background: string | undefined): string | null {
  const m = background?.match(/url\((['"]?)(.*?)\1\)/)
  return m ? m[2]! : null
}

/** A width function for text in `font` (a CSS font shorthand), from a canvas; the estimate where there is none. */
let ctx: CanvasRenderingContext2D | null | undefined
export function canvasMeasure(font: string, fallback: (s: string) => number): (s: string) => number {
  if (typeof document === "undefined") return fallback
  ctx ??= document.createElement("canvas").getContext("2d")
  const c = ctx
  if (!c) return fallback
  return (s) => {
    c.font = font
    return c.measureText(s).width
  }
}
