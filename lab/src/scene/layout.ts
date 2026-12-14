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

/**
 * layout.rs column_width: `round((available + gap) · proportion) − gap`,
 * never below `min` (the widest window's minimum width) and never below 1.
 */
export function columnWidth(available: number, gap: number, proportion: number, min = 0): number {
  return Math.max(1, Math.max(min, Math.round((available + gap) * proportion) - gap))
}

/**
 * Split `total` among `n` windows with `gap` between (arrange.rs
 * column_heights over layout.rs distribute): as evenly as possible,
 * remainders first, every span at least its minimum and at least 1. A
 * minimum is capped so the others keep 1 each; if the capped minimums still
 * exceed the space, each span gets exactly its minimum and the result overflows.
 */
export function distribute(total: number, n: number, gap: number, mins: readonly number[] = []): number[] {
  if (n <= 0) return []
  const space = total - gap * (n - 1)
  const cap = Math.max(1, space - (n - 1))
  const m = Array.from({ length: n }, (_, i) => Math.max(1, Math.min(cap, mins[i] ?? 0)))
  const fixed = Array<boolean>(n).fill(false)
  for (;;) {
    const free = m.map((_, i) => i).filter((i) => !fixed[i])
    if (!free.length) return m
    const taken = m.reduce((sum, v, i) => (fixed[i] ? sum + v : sum), 0)
    const available = Math.max(0, space - taken)
    const share = Math.floor(available / free.length)
    const tooSmall = free.filter((i) => m[i]! > share)
    if (!tooSmall.length) {
      let spare = available - share * free.length
      const sizes = [...m]
      for (const i of free) {
        sizes[i] = share + (spare > 0 ? 1 : 0)
        spare -= 1
      }
      return sizes
    }
    for (const i of tooSmall) fixed[i] = true
  }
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
 * layout.rs scroll_into_view: the minimal scroll that brings the focused
 * column into view, clamped to the strip's ends. A column at least as wide
 * as the viewport aligns its start, never its end.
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
  if (x < v || w >= available) v = x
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
 * How the compositor cuts a window's rounded corners
 * (crates/scoot/src/compositor/rounded.rs): anti-aliased when a ring is
 * painted around the window, opaque or translucent (blended toward the
 * ring and what lies behind it), the 1 px staircase when none is: a ring
 * `width` of 0, or a `color` (`#rrggbb` or `#rrggbbaa`) with alpha 00, as
 * `Appearance::painted_ring_width` decides (on the ring's configured color,
 * before any app tint). A color the lab cannot read counts as opaque; a
 * width that is not a number (NaN) as no ring.
 */
export function windowCorners(width: number, color: string): "smooth" | "staircase" {
  if (!(width > 0)) return "staircase"
  return /^#[0-9a-fA-F]{6}00$/.test(color) ? "staircase" : "smooth"
}

/**
 * The compositor's rounded window corner as a 1 px staircase, for a window
 * with no ring painted around it (see `windowCorners`; rounded.rs: a pixel
 * is kept when its centre is inside the circle, no anti-aliasing). Returns
 * a CSS `polygon()` that clips a `w`×`h` box exactly that way.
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

/** One column as scoot's `columns` event carries it (strip coordinates). */
export interface MiniColumn {
  x: number
  width: number
  windows: number
}

/** The device lengths a minimap is laid out with. */
export interface MiniMetrics {
  /** The inner width the blocks share (the capsule less its padding). */
  inner: number
  gap: number
  minBlock: number
  /** What an overflow dot takes at a clipped side, its gap included. */
  hint: number
}

/** One drawn block, from the inner area's left edge. */
export interface MiniBlock {
  x: number
  w: number
  column: number
}

export interface MiniPlan {
  blocks: MiniBlock[]
  /** The viewport's extent, from the inner area's left edge. */
  viewport: { from: number; to: number }
  moreLeft: boolean
  moreRight: boolean
}

/** Integer division toward zero, as Rust's `/` on i64. */
const idiv = (a: number, b: number) => Math.trunc(a / Math.max(1, b))

/**
 * The minimap block to mark for a card's source: the card's 1-based
 * column when it is on this workspace, else none. A source on another
 * workspace or output is not on this bar's strip, so nothing is marked
 * (the native rule: the window id must be a column's focused window).
 */
export function minimapMark(column: number | null | undefined, columns: number, workspace: number, activeWorkspace: number): number | null {
  return workspace === activeWorkspace && column !== null && column !== undefined && Number.isInteger(column) && column >= 1 && column <= columns
    ? column - 1
    : null
}

/**
 * Whether the minimap outlines its viewport (scootbar minimap/mod.rs
 * custom_draw): not on an empty workspace, whose capsule keeps its width
 * with nothing drawn in it.
 */
export function minimapOutline(columns: number): boolean {
  return columns > 0
}

/**
 * scootbar's minimap plan (crates/scootbar/src/modules/minimap/layout.rs),
 * ported number for number so the lab draws what the bar draws: a fixed
 * capsule, blocks at their columns' share of it (the screen's share when
 * every column is shown, the strip's when it overflows), a minimum block
 * width, the blocks around focus with a dot at each clipped side when even
 * that does not fit, and the viewport through the same blocks.
 */
export function minimap(columns: MiniColumn[], focused: number | null, viewX: number, viewWidth: number, m: MiniMetrics): MiniPlan {
  const plan: MiniPlan = { blocks: [], viewport: { from: 0, to: m.inner }, moreLeft: false, moreRight: false }
  const n = columns.length
  if (n === 0 || m.inner === 0) return plan
  const minBlock = Math.max(1, m.minBlock)
  const per = minBlock + m.gap
  const fit = Math.min(128, idiv(m.inner + m.gap, per))
  let first = 0
  let last = n
  if (n > fit) {
    const room = Math.max(minBlock, m.inner - 2 * m.hint)
    const shown = Math.min(n, Math.max(1, Math.min(128, idiv(room + m.gap, per))))
    const focus = Math.min(focused ?? 0, n - 1)
    first = Math.min(Math.max(0, focus - Math.floor(shown / 2)), n - shown)
    last = first + shown
  }
  plan.moreLeft = first > 0
  plan.moreRight = last < n
  const from = plan.moreLeft ? m.hint : 0
  const to = plan.moreRight ? m.inner - m.hint : m.inner
  const shown = columns.slice(first, last)
  const count = shown.length
  const avail = Math.max(count * minBlock, to - from - m.gap * (count - 1))
  const width = (c: MiniColumn) => Math.max(1, c.width)
  const sum = Math.max(1, shown.reduce((a, c) => a + width(c), 0))
  let total = avail
  if (first === 0 && last === n) {
    const end = columns[n - 1]!.x + width(columns[n - 1]!)
    const gaps = Math.max(0, end - columns[0]!.x - sum)
    const screen = Math.max(sum, viewWidth - gaps)
    total = Math.max(count * minBlock, idiv(avail * sum, screen))
  }
  const extra = total - count * minBlock
  let x = from
  let before = 0
  let acc = 0
  shown.forEach((c, offset) => {
    acc += width(c)
    const edge = idiv(extra * acc, sum)
    const w = minBlock + edge - before
    before = edge
    if (x >= m.inner) return
    plan.blocks.push({ x, w: Math.min(w, m.inner - x), column: first + offset })
    x += w + m.gap
  })
  const map = (s: number): number => {
    const head = plan.blocks[0]
    if (!head) return 0
    if (s < columns[head.column]!.x && plan.moreLeft) return 0
    for (const b of plan.blocks) {
      const c = columns[b.column]!
      if (s <= c.x) return b.x
      if (s < c.x + width(c)) return b.x + idiv((s - c.x) * b.w, width(c))
    }
    return m.inner
  }
  const left = Math.max(0, map(viewX))
  const right = Math.max(left, map(viewX + Math.max(0, viewWidth)))
  plan.viewport = { from: left, to: right }
  return plan
}

/** The tether's cell geometry, in logical px: the twin of scootnotify's view/layout.rs. */
export const TETHER = { cell: 22, height: 14, gap: 4, minCell: 4, maxCells: 24, hint: 3, radius: 4, above: 12 } as const

export interface TetherPlan {
  /** The 0-based first column drawn. */
  first: number
  count: number
  /** Each cell's width. */
  cell: number
  moreLeft: boolean
  moreRight: boolean
}

/**
 * The columns a tether draws in `available` px: all of them when they fit
 * (cells shrink from `TETHER.cell` to `TETHER.minCell`), else at most
 * `TETHER.maxCells` around `column` with a hint dot at each clipped side.
 * Ported from crates/scootnotify/src/view/layout.rs `tether_plan`, and the
 * shared fixture pins both.
 */
export function tetherPlan(columns: number, column: number, available: number): TetherPlan {
  const empty: TetherPlan = { first: 0, count: 0, cell: 0, moreLeft: false, moreRight: false }
  if (!(columns >= 1) || !(column >= 1) || column > columns || !(available > 0)) return empty
  const fit = (width: number, room: number) =>
    Math.max(1, Math.min(TETHER.maxCells, Math.floor(Math.max(0, room + TETHER.gap) / (width + TETHER.gap))))
  const natural = Math.min(columns, fit(TETHER.cell, available))
  let count: number
  let cell: number
  if (natural >= columns) {
    count = columns
    // One column on a card narrower than a cell shrinks the cell instead
    // of overflowing the text column.
    cell = Math.max(1, Math.min(TETHER.cell, available))
  } else {
    const room = Math.max(0, available - 2 * (TETHER.hint + TETHER.gap))
    if (room < TETHER.minCell) return empty
    count = Math.max(1, Math.min(columns, fit(TETHER.minCell, room)))
    cell = Math.max(TETHER.minCell, Math.min(TETHER.cell, Math.floor(Math.max(0, room - TETHER.gap * (count - 1)) / count)))
    while (count > 1 && count * cell + TETHER.gap * (count - 1) > room) {
      count -= 1
      cell = Math.max(TETHER.minCell, Math.min(TETHER.cell, Math.floor(Math.max(0, room - TETHER.gap * (count - 1)) / count)))
    }
  }
  const index = column - 1
  const first = count >= columns ? 0 : Math.min(Math.max(0, index - Math.floor(count / 2)), columns - count)
  return { first, count, cell, moreLeft: first > 0, moreRight: first + count < columns }
}
