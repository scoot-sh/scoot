// Where everything in the look picker sits, logical px: the twin of
// crates/scootlaunch/src/looks/geometry.rs (tests/picker.test.ts reads that
// file and pins these numbers to it).

import { GAP, PAD } from "../../tokens/surface"

export const HEAD_H = 32
export const HEAD_GAP = 12
export const COL_PAD = 6
export const COL_GAP = GAP
export const COL_PERMILLE = 135
export const COL_MIN = 176
export const COL_MAX = 264
export const NAME_H = 20
export const LINE_H = 16
export const DESC_LINES = 2
export const ROW_H = 36
export const ROW_GAP = 4
export const ROWS = 3
export const MINI_W = 48
export const MINI_H = 27
export const FIELD_X = 124
export const FIELD_W = 240
export const FIELD_H = 30
export const COUNT_X = 68
export const TITLE_PX = 17
export const NAME_PX = 14
export const BODY_PX = 12
export const KBD_PX = 11
export const DEFAULT_ASPECT: [number, number] = [16, 9]

/** The key chips (paint.rs): height, side padding, the gaps around them. */
export const CHIP_H = 18
export const CHIP_PAD = 6
export const CHIP_GAP = 4
export const CHIP_LABEL_GAP = 5
export const HINT_GAP = 14
export const CHIP_RADIUS = 5
/** Left to right (paint.rs draws HINTS right to left). */
export const HINTS: [string[], string][] = [
  [["←", "→"], "Look"],
  [["↑", "↓"], "Wallpaper"],
  [["Enter"], "Keep"],
  [["Esc"], "Revert"],
]

export interface Input {
  paneWidth: number
  aspect: [number, number]
  maxHeight: number
  shown: number
  focus: number
  wallpapers: number
  wall: number
}

export interface Geometry {
  width: number
  height: number
  colW: number
  colH: number
  thumbW: number
  thumbH: number
  rows: number
  stripX: number
  stripY: number
  firstRow: number
}

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v))

export function geometry(input: Input): Geometry {
  const width = Math.max(input.paneWidth, 2 * PAD + COL_MIN)
  const colW = clamp(Math.floor((width * COL_PERMILLE) / 1000), COL_MIN, COL_MAX)
  const thumbW = colW - 2 * COL_PAD
  let [aw, ah] = input.aspect
  if (!aw || !ah) [aw, ah] = DEFAULT_ASPECT
  const thumbH = clamp(Math.floor((thumbW * ah + Math.floor(aw / 2)) / aw), Math.floor((thumbW * 2) / 5), thumbW)
  const fixed = (rows: number) =>
    COL_PAD + thumbH + 8 + NAME_H + 4 + DESC_LINES * LINE_H + 8 + (rows ? rows * ROW_H + (rows - 1) * ROW_GAP : 0) + COL_PAD
  const chrome = 2 * PAD + HEAD_H + HEAD_GAP
  let rows = Math.min(ROWS, input.wallpapers)
  while (rows > 1 && chrome + fixed(rows) > input.maxHeight) rows--
  const colH = fixed(rows)
  const inner = width - 2 * PAD
  const step = colW + COL_GAP
  const n = input.shown
  const total = n === 0 ? 0 : n * step - COL_GAP
  let offset: number
  if (total <= inner) offset = Math.trunc((inner - total) / 2)
  else {
    const focus = Math.min(input.focus, n - 1)
    const want = focus * step + Math.trunc(colW / 2) - Math.trunc(inner / 2)
    offset = -clamp(want, 0, total - inner)
  }
  const firstRow = input.wallpapers <= rows || rows === 0 ? 0 : Math.min(Math.max(0, input.wall - Math.floor(rows / 2)), input.wallpapers - rows)
  return { width, height: chrome + colH, colW, colH, thumbW, thumbH, rows, stripX: PAD + offset, stripY: PAD + HEAD_H + HEAD_GAP, firstRow }
}

export const columnX = (g: Geometry, i: number) => g.stripX + i * (g.colW + COL_GAP)
export const thumbY = (g: Geometry) => g.stripY + COL_PAD
export const nameY = (g: Geometry) => thumbY(g) + g.thumbH + 8
export const descY = (g: Geometry) => nameY(g) + NAME_H + 4
export const rowY = (g: Geometry, r: number) => descY(g) + DESC_LINES * LINE_H + 8 + r * (ROW_H + ROW_GAP)
export const field = (g: Geometry) => ({ x: PAD + FIELD_X, y: PAD + (HEAD_H - FIELD_H) / 2, w: Math.min(FIELD_W, g.width - 2 * PAD - FIELD_X), h: FIELD_H })
