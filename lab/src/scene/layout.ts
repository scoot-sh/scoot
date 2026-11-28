// Scrolling-column geometry, ported from crates/scoot-core/src/layout.rs:
// column widths, stacked-window heights, scroll-into-view and the focus
// ring clamp from crates/scoot/src/compositor/decorations.rs. Pure, so the
// tests pin it to the same numbers the compositor produces.

export interface Rect {
  x: number
  y: number
  w: number
  h: number
}

/** `width = round((available + gap) · proportion) − gap`, at least 1. */
export function columnWidth(available: number, gap: number, proportion: number): number {
  return Math.max(1, Math.round((available + gap) * proportion) - gap)
}

/** Split `total` among `n` windows with `gap` between; remainders go first. */
export function distribute(total: number, n: number, gap: number): number[] {
  if (n <= 0) return []
  const free = Math.max(0, total - gap * (n - 1))
  const each = Math.floor(free / n)
  const rem = free - each * n
  return Array.from({ length: n }, (_, i) => Math.max(1, each + (i < rem ? 1 : 0)))
}

/**
 * The usable area: the output minus the bar's exclusive zone (height plus
 * the margin on its anchored edge), then inset by `gap` on every side.
 */
export function usableArea(
  output: { w: number; h: number },
  gap: number,
  bar: { edge: "top" | "bottom"; exclusive: number } | null,
): Rect {
  const top = bar && bar.edge === "top" ? bar.exclusive : 0
  const bottom = bar && bar.edge === "bottom" ? bar.exclusive : 0
  return {
    x: gap,
    y: top + gap,
    w: Math.max(1, output.w - 2 * gap),
    h: Math.max(1, output.h - top - bottom - 2 * gap),
  }
}

/** Strip x offsets of each column (relative to the strip start). */
export function columnOffsets(widths: number[], gap: number): number[] {
  const out: number[] = []
  let x = 0
  for (const w of widths) {
    out.push(x)
    x += w + gap
  }
  return out
}

/**
 * The minimal scroll that brings the focused column fully into view,
 * clamped to the strip's ends (scroll_into_view).
 */
export function scrollIntoView(
  view: number,
  widths: number[],
  gap: number,
  focused: number,
  available: number,
): number {
  if (!widths.length) return 0
  const offs = columnOffsets(widths, gap)
  const x = offs[focused] ?? 0
  const w = widths[focused] ?? 0
  let v = view
  if (x < v) v = x
  else if (x + w > v + available) v = x + w - available
  const total = (offs[offs.length - 1] ?? 0) + (widths[widths.length - 1] ?? 0)
  return Math.max(0, Math.min(v, Math.max(0, total - available)))
}

/** The ring width actually drawn: never wider than half the gap. */
export function clampRing(width: number, gap: number): number {
  return Math.max(0, Math.min(width, Math.floor(gap / 2)))
}

/** Per-window corner radius clamp: at most half the smaller side. */
export function clampRadius(radius: number, w: number, h: number): number {
  return Math.max(0, Math.min(radius, Math.floor(Math.min(w, h) / 2)))
}

/**
 * The compositor's rounded window corner as a 1 px staircase
 * (crates/scoot/src/compositor/rounded.rs: a pixel is kept when its centre
 * is inside the circle, no anti-aliasing). Returns a CSS `polygon()` that
 * clips a `w`×`h` box exactly that way.
 */
export function staircaseClip(w: number, h: number, radius: number): string {
  const r = clampRadius(radius, w, h)
  if (r <= 1) return "none"
  // inset[y] = how many pixels of row y (from the top) are cut at a corner.
  const inset: number[] = []
  for (let y = 0; y < r; y++) {
    const dy = r - (y + 0.5)
    const dx = Math.sqrt(Math.max(0, r * r - dy * dy))
    inset.push(Math.max(0, Math.ceil(r - dx - 0.5)))
  }
  const out: string[] = []
  // Clockwise from the top-left corner's lowest step, up to the top edge.
  for (let y = r - 1; y >= 0; y--) out.push(`${inset[y]}px ${y + 1}px`, `${inset[y]}px ${y}px`)
  // top-right
  for (let y = 0; y < r; y++) out.push(`calc(100% - ${inset[y]}px) ${y}px`, `calc(100% - ${inset[y]}px) ${y + 1}px`)
  // bottom-right
  for (let y = r - 1; y >= 0; y--) out.push(`calc(100% - ${inset[y]}px) calc(100% - ${y + 1}px)`, `calc(100% - ${inset[y]}px) calc(100% - ${y}px)`)
  // bottom-left
  for (let y = 0; y < r; y++) out.push(`${inset[y]}px calc(100% - ${y}px)`, `${inset[y]}px calc(100% - ${y + 1}px)`)
  return `polygon(${out.join(", ")})`
}

/** One rect of the column minimap, in minimap px. */
export interface MiniRect {
  x: number
  w: number
  focused: boolean
}

/**
 * gap:column-minimap: the strip scaled to `width` px. Columns keep their
 * proportions (at least `minCol` px each, `gap` px apart), and the viewport
 * is the window onto the strip at the same scale. Pure: the bar redraws it
 * only on focus, scroll or column changes.
 */
export function minimap(
  widths: number[],
  gap: number,
  view: number,
  available: number,
  focused: number,
  width: number,
  opts: { gap?: number; minCol?: number } = {},
): { cols: MiniRect[]; viewport: { x: number; w: number }; width: number } {
  const g = opts.gap ?? 2
  const minCol = opts.minCol ?? 3
  if (!widths.length) return { cols: [], viewport: { x: 0, w: width }, width }
  const total = widths.reduce((a, b) => a + b, 0) + gap * (widths.length - 1)
  const span = Math.max(total, available)
  const usable = Math.max(1, width - g * (widths.length - 1))
  const scale = usable / Math.max(1, span - gap * (widths.length - 1))
  const cols: MiniRect[] = []
  let x = 0
  widths.forEach((w, i) => {
    const cw = Math.max(minCol, Math.round(w * scale))
    cols.push({ x, w: cw, focused: i === focused })
    x += cw + g
  })
  const drawn = x - g
  const k = drawn / Math.max(1, total)
  const vx = Math.max(0, Math.round(view * k))
  const vw = Math.min(drawn - vx, Math.max(minCol, Math.round(available * k)))
  return { cols, viewport: { x: vx, w: vw }, width: drawn }
}
