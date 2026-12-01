// The blurred wallpaper's pixels, for the scrim solver and the contrast
// panel (./backdrop.ts): the picture the page paints, drawn small into a
// canvas the way the backdrop draws it (the same box, 60 px past each
// edge, the same blur at 1/8 scale), then cropped to the output. Browser
// only; null without a canvas, for a flat color, or for a cross-origin
// photo the canvas may not read (the showcase falls back to the brief's
// starting scrim and says so).

import type { Pixels } from "./backdrop"

export const BLUR_PX = 28
export const BLEED_PX = 60
const SCALE = 1 / 8

/** The `url(...)` inside a CSS background-image, if any. */
export function backgroundUrl(style: Record<string, string>): string | null {
  const v = style.backgroundImage ?? style.background ?? ""
  const m = /url\(\s*(["']?)(.*?)\1\s*\)/.exec(v)
  return m ? m[2]! : null
}

const cache = new Map<string, Promise<Pixels | null>>()

export function sampleWallpaper(style: Record<string, string>, w: number, h: number): Promise<Pixels | null> {
  const url = backgroundUrl(style)
  if (!url || typeof document === "undefined") return Promise.resolve(null)
  const size = style.backgroundSize ?? "cover"
  const key = `${url}|${size}|${w}x${h}`
  let p = cache.get(key)
  if (!p) {
    p = draw(url, size, w, h)
    cache.set(key, p)
    while (cache.size > 6) cache.delete(cache.keys().next().value as string)
  }
  return p
}

async function draw(url: string, size: string, w: number, h: number): Promise<Pixels | null> {
  try {
    const img = new Image()
    img.crossOrigin = "anonymous"
    img.decoding = "async"
    img.src = url
    await img.decode()
    const bw = Math.max(1, Math.round((w + 2 * BLEED_PX) * SCALE))
    const bh = Math.max(1, Math.round((h + 2 * BLEED_PX) * SCALE))
    const canvas = document.createElement("canvas")
    canvas.width = bw
    canvas.height = bh
    const ctx = canvas.getContext("2d", { willReadFrequently: true })
    if (!ctx) return null
    let dw = bw
    let dh = bh
    if (size !== "100% 100%") {
      // cover: fill the bleed box, centered, cropping the long side.
      const k = Math.max(bw / img.naturalWidth, bh / img.naturalHeight)
      dw = img.naturalWidth * k
      dh = img.naturalHeight * k
    }
    ctx.filter = `blur(${BLUR_PX * SCALE}px)`
    ctx.drawImage(img, (bw - dw) / 2, (bh - dh) / 2, dw, dh)
    const cx = Math.round(BLEED_PX * SCALE)
    const data = ctx.getImageData(cx, cx, Math.max(1, Math.round(w * SCALE)), Math.max(1, Math.round(h * SCALE)))
    return { width: data.width, height: data.height, data: data.data }
  } catch {
    return null
  }
}
