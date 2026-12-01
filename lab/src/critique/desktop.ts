// The desktop a preview draws over the wallpaper: a default layout's
// windows (terminals, as scoot's default config opens them) and the bar,
// from the rects and colors the lab already models, in the order scoot
// composites them. A model, not a capture of the stage: text is drawn as
// bars of its color, and the bar's modules as a few marks (LAB_APPROXIMATIONS
// "preview-desktop-model" says what differs).

import type { Rect } from "../scene/layout"
import { clampRadius, clampRing } from "../scene/layout"
import type { Theme } from "../scene/theme"
import { rgba } from "../tokens/color"

/** The part of a 2D canvas context the drawing uses (a recorder stands in for it in the tests). */
export type Paint = Pick<
  CanvasRenderingContext2D,
  "fillStyle" | "strokeStyle" | "lineWidth" | "shadowBlur" | "shadowColor" | "shadowOffsetY" | "beginPath" | "roundRect" | "fill" | "stroke" | "save" | "restore" | "createLinearGradient"
>

/** A terminal's sample lines: length as a share of the window's text width, and the ink. */
const LINES: readonly [number, "accent" | "fg" | "dim"][] = [
  [0.34, "accent"],
  [0.72, "fg"],
  [0.58, "fg"],
  [0.26, "dim"],
  [0.66, "fg"],
  [0.44, "fg"],
  [0.18, "accent"],
  [0.81, "fg"],
  [0.52, "dim"],
  [0.38, "fg"],
]

function rounded(p: Paint, x: number, y: number, w: number, h: number, r: number) {
  p.beginPath()
  p.roundRect(x, y, Math.max(0, w), Math.max(0, h), Math.max(0, Math.min(r, w / 2, h / 2)))
}

/** The ink of a mark: a solid fill, no shadow. */
function mark(p: Paint, color: string, x: number, y: number, w: number, h: number) {
  p.fillStyle = color
  rounded(p, x, y, w, h, h / 2)
  p.fill()
}

/** Scootui's shadow presets (theme.ts shadowCss) as canvas shadow settings, scaled. */
function shadow(p: Paint, kind: string, tint: string, k: number) {
  const s = kind === "soft" ? { blur: 12, y: 4, color: rgba("#000000", 92 / 255) } : kind === "deep" ? { blur: 28, y: 10, color: rgba("#000000", 140 / 255) } : kind === "glow" ? { blur: 16, y: 0, color: rgba(tint, 130 / 255) } : null
  p.shadowBlur = s ? s.blur * k : 0
  p.shadowOffsetY = s ? s.y * k : 0
  p.shadowColor = s ? s.color : "rgb(0 0 0 / 0)"
}

/** One terminal window in output px, drawn at scale `k`: its focus ring, its translucent background, sample lines. */
export function drawWindow(p: Paint, t: Theme, rect: Rect, focused: boolean, gap: number, k: number) {
  const c = t.comp
  const pal = t.r.palette
  const ring = clampRing(focused ? c.ringWidth : c.ringInactiveWidth, gap)
  const r = clampRadius(c.cornerRadius, rect.w, rect.h)
  const x = rect.x * k
  const y = rect.y * k
  const w = rect.w * k
  const h = rect.h * k
  p.save()
  if (ring > 0) {
    // The ring sits outside the window rect, as scoot draws it.
    p.strokeStyle = focused ? c.activeColor : c.inactiveColor
    p.lineWidth = ring * k
    rounded(p, x - (ring * k) / 2, y - (ring * k) / 2, w + ring * k, h + ring * k, (r + ring / 2) * k)
    p.stroke()
  }
  p.fillStyle = rgba(pal.background, t.terminalAlpha)
  rounded(p, x, y, w, h, r * k)
  p.fill()
  const font = t.r.fonts.terminalPx
  const lh = font * 1.45 * k
  const pad = 10 * k
  const ink = { accent: pal.accent, fg: pal.foreground, dim: pal.dim }
  const textW = w - 2 * pad
  const thick = Math.max(1, font * 0.5 * k)
  for (let i = 0; i < LINES.length; i++) {
    const ly = y + pad + i * lh
    if (ly + thick > y + h - pad) break
    const [share, key] = LINES[i]!
    mark(p, ink[key], x + pad, ly, Math.max(thick, textW * share), thick)
  }
  p.restore()
}

/** The bar in output px, drawn at scale `k`: its fill (flat or two-stop), shadow, radius, and its modules as marks. */
export function drawBar(p: Paint, t: Theme, out: { w: number; h: number }, k: number) {
  const b = t.bar
  const [mt, mr, mb, ml] = b.margin
  const x = ml * k
  const w = Math.max(0, out.w - ml - mr) * k
  const h = b.height * k
  const y = (b.edge === "top" ? mt : out.h - mb - b.height) * k
  p.save()
  const [top, bottom] = b.fillStops
  if (top === bottom) p.fillStyle = rgba(b.colors.background, b.opacity)
  else {
    const g = p.createLinearGradient(0, y, 0, y + h)
    g.addColorStop(0, rgba(top, b.opacity))
    g.addColorStop(1, rgba(bottom, b.opacity))
    p.fillStyle = g
  }
  shadow(p, b.shadow, b.colors.accent, k)
  rounded(p, x, y, w, h, b.radius * k)
  p.fill()
  shadow(p, "none", "", k)
  // Modules: four workspaces on the left (the first active), a title and
  // clock in the middle, status on the right.
  const inset = (b.padding + b.radius / 2) * k
  const pill = h * 0.42
  const py = y + (h - pill) / 2
  const step = pill + Math.max(2, b.spacing) * k
  for (let i = 0; i < 4; i++) mark(p, i === 0 ? b.ws.activeColor : b.ws.inactiveColor, x + inset + i * step, py, pill, pill)
  const text = Math.max(1, b.fontSize * 0.5 * k)
  const ty = y + (h - text) / 2
  mark(p, b.colors.foreground, x + w / 2 - 36 * k, ty, 72 * k, text)
  const right = [
    [28, b.colors.dim],
    [34, b.colors.foreground],
    [46, b.colors.foreground],
  ] as const
  let rx = x + w - inset
  for (const [len, color] of right) {
    rx -= len * k
    mark(p, color, rx, ty, len * k, text)
    rx -= Math.max(6, b.spacing) * k
  }
  p.restore()
}

/** The desktop over whatever the canvas holds: the windows (the last one focused, as a newly opened column is), then the bar. */
export function drawDesktop(p: Paint, t: Theme, windows: readonly Rect[], gap: number, out: { w: number; h: number }, k: number, bar: boolean) {
  windows.forEach((r, i) => drawWindow(p, t, r, i === windows.length - 1, gap, k))
  if (bar) drawBar(p, t, out, k)
}
