// What the desktop leaves of the wallpaper: which points a window, the bar
// or a popup covers, how much of a focal subject shows, and the layouts
// scoot's default config gives a workspace (empty, one window, two
// columns), so a critique can say which of them hide a scene's subject.
// Pure: the critique (design.ts) feeds it the theme's bar and the strip.

import { columnOffsets, columnWidth, distribute, usableArea, type Rect } from "./layout.ts"

/** What covers an output point: "off-screen", "bar", "window", ..., or null when the wallpaper shows. */
export type Cover = (x: number, y: number) => string | null

const inside = (r: Rect, x: number, y: number) => x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h

/** A cover from the output, the bar band (top edge to `barBottom`), window rects and named extras (a popup). */
export function coverOf(out: { w: number; h: number }, barBottom: number, windows: readonly Rect[], extras: readonly { name: string; rect: Rect }[] = []): Cover {
  return (x, y) => {
    if (x < 0 || y < 0 || x >= out.w || y >= out.h) return "off-screen"
    if (y < barBottom) return "bar"
    if (windows.some((r) => inside(r, x, y))) return "window"
    for (const e of extras) if (inside(e.rect, x, y)) return e.name
    return null
  }
}

/** Points sampled across a subject's body. */
const SAMPLES = 9

/**
 * How much of a subject shows, in output px: of the points sampled across
 * its body (`half` either side of its center, at its center height) that
 * fall on the output, the share nothing covers, and what covers it (its
 * center's cover, else the first covered sample's). Samples past the
 * output's edge are left out: a sun the edge crops is judged on the part
 * that is on screen. A subject counts as visible from half of that up, so
 * a sun a window edge cuts down the middle is not reported as showing. A
 * subject whose center is off the output is never visible (covered by
 * "off-screen"), however much of an edge shows; `shown` still reports the
 * uncovered share of its on-screen part (0 when none of it is on screen).
 */
export function subjectShown(sub: { x: number; y: number; half: number }, cover: Cover): { shown: number; visible: boolean; covered_by: string | null } {
  const half = Number.isFinite(sub.half) && sub.half > 0 ? sub.half : 0
  let open = 0
  let onScreen = 0
  let first: string | null = null
  for (let i = 0; i < SAMPLES; i++) {
    const x = Math.round(sub.x + half * ((2 * i) / (SAMPLES - 1) - 1))
    const by = cover(x, Math.round(sub.y))
    if (by === "off-screen") continue
    onScreen++
    if (by === null) open++
    else first ??= by
  }
  const shown = onScreen ? Number((open / onScreen).toFixed(2)) : 0
  const center = cover(Math.round(sub.x), Math.round(sub.y))
  if (center === "off-screen") return { shown, visible: false, covered_by: "off-screen" }
  const visible = shown >= 0.5
  return { shown, visible, covered_by: visible ? null : (center ?? first) }
}

/** Share of the output the wallpaper shows through (a coarse 20 px grid). */
export function openShare(out: { w: number; h: number }, cover: Cover): number {
  let open = 0
  let total = 0
  for (let y = 10; y < out.h; y += 20)
    for (let x = 10; x < out.w; x += 20) {
      total++
      if (!cover(x, y)) open++
    }
  return Number((open / Math.max(1, total)).toFixed(2))
}

/** A layout scoot gives a workspace under the default config. */
export type LayoutName = "empty" | "one-window" | "two-columns"

export interface DefaultLayout {
  name: LayoutName
  /** What it is, in words, for an issue sentence. */
  label: string
  windows: Rect[]
  /** The columns span the whole usable width: only the gaps show wallpaper, so there is nothing to compose around. */
  fills: boolean
}

/** A proportion as a fraction where it is one of the usual ones. */
function fraction(p: number): string {
  for (const [v, s] of [[1 / 3, "1/3"], [1 / 2, "1/2"], [2 / 3, "2/3"], [1, "full-width"]] as const) if (Math.abs(p - v) < 1e-6) return s
  return `${Math.round(p * 100)}%`
}

/**
 * The layouts a workspace has under scoot's default layout config (pass
 * defaultDesktop().layout: gap 12, column widths 1/3, 1/2, 2/3, new columns
 * at 1/2): no window, one window, and two windows side by side. New columns
 * open at the default width from the strip's left edge (scoot-core's
 * layout.rs; the view starts at 0), each a full-height column. The bar's
 * exclusive zone is the same one the strip uses.
 */
export function defaultLayouts(
  out: { w: number; h: number },
  bar: { edge: "top" | "bottom"; exclusive: number } | null,
  layout: { gap: number; columnWidths: readonly number[]; defaultColumn: number },
): DefaultLayout[] {
  const area = usableArea(out, layout.gap, bar)
  const p = layout.columnWidths[layout.defaultColumn] ?? layout.columnWidths[0] ?? 0.5
  const w = columnWidth(area.w, layout.gap, p)
  const columns = (n: number): Rect[] => {
    const offs = columnOffsets(Array<number>(n).fill(w), layout.gap)
    const h = distribute(area.h, 1, layout.gap)[0] ?? area.h
    return offs.map((x) => ({ x: area.x + x, y: area.y, w, h })).filter((r) => r.x < out.w)
  }
  const f = fraction(p)
  const layoutOf = (name: LayoutName, label: string, n: number): DefaultLayout => {
    const windows = columns(n)
    const last = windows[windows.length - 1]
    return { name, label, windows, fills: !!last && last.x + last.w >= area.x + area.w }
  }
  return [layoutOf("empty", "an empty workspace", 0), layoutOf("one-window", `one window (a ${f} column at the left edge)`, 1), layoutOf("two-columns", `two windows (two ${f} columns)`, 2)]
}
