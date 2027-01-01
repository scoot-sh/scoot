// The window switcher (scoot's Alt+Tab, drawn by `scootlaunch --switcher`):
// the twin of src/scootlaunch/cards.blood and switcher.blood.
// tests/switcher.test.ts reads those files to keep the numbers equal.
//
// scoot owns the switcher (the focus history, the cycle, every key) and the
// UI draws what its `switcher` event says: a centered strip of cards on the
// output the cycle opened on, most recent first, the previous window
// selected. Each card: a small picture of the window with the app icon (or its
// letter tile in the app's color) on a corner, the title cut with an ellipsis, and where the window sits (its
// workspace number and one bar per column of that strip, its own lit in the
// app's color). The selected card is lifted off the panel, washed in its
// app's color and ringed in the color the window's focus ring takes.

import { contrastRatio, mix } from "./color"
import { PAD as SURFACE_PAD, STEP, WASH_ALPHA, washReach } from "./surface"
import type { AppColor } from "./app-color"
import type { WorkspaceModel } from "../state"

/** The most cards shown at once; past it the strip scrolls around the selection. */
export const MAX_CARDS = 7
/** A card, logical px. */
export const CARD_W = 180
export const CARD_H = 174
/** What the picture of the window has to fit in, as far from the card's sides as from its top; its corners, and its hairline out of 255 of the ink. */
export const SHOT_W = 160
export const SHOT_H = 100
export const SHOT_RADIUS = 6
export const SHOT_LINE = 36
/** The app's icon on the picture's lower left corner, and how far from its sides. */
export const ICON = 32
export const ICON_INSET = 4
/** The panel's inset around the cards and the gap between two. */
export const PAD = SURFACE_PAD
export const GAP = STEP
/** The title's inset from a card's sides. */
export const TITLE_INSET = 10
/** The position strip: at most this many column bars, each this size. */
export const MAX_BARS = 8
export const BAR_W = 8
export const BAR_H = 4
export const BAR_GAP = 3
/** The selected card's ring width (the focus ring's default). */
export const RING = 2
/** How far the selected card's fill lifts off the panel toward the ink, out of 255 (paint.rs LIFT). */
export const LIFT = 20
/** How long a held Alt+Tab waits before the strip shows, ms (scoot switcher.rs SHOW_DELAY). */
export const SHOW_DELAY_MS = 130

/** How many cards fit across `outputWidth` logical px (model.rs fit). */
export function fit(outputWidth: number): number {
  const room = Math.max(0, outputWidth - 2 * PAD - 2 * GAP)
  return Math.max(1, Math.floor((room + GAP) / (CARD_W + GAP)))
}

/** The panel's logical size for `shown` cards (model.rs panel_size). */
export function panelSize(shown: number): { w: number; h: number } {
  const n = Math.max(1, shown)
  return { w: 2 * PAD + n * CARD_W + (n - 1) * GAP, h: 2 * PAD + CARD_H }
}

/** How large the picture of a `w` by `h` window is on a card (src/scootui/portrait.blood fitted): never larger than the window. */
export function fitted(w: number, h: number): { w: number; h: number } {
  if (w <= SHOT_W && h <= SHOT_H) return { w, h }
  if (w * SHOT_H >= h * SHOT_W) return { w: SHOT_W, h: Math.max(1, Math.floor((h * SHOT_W + Math.floor(w / 2)) / w)) }
  return { w: Math.max(1, Math.floor((w * SHOT_H + Math.floor(h / 2)) / h)), h: SHOT_H }
}

/** The cards on screen: at most `fitCount` (and MAX_CARDS), the selection in view, centered as the ends allow (model.rs Model::window). */
export function windowRange(len: number, selected: number, fitCount: number): [number, number] {
  const shown = Math.min(Math.max(1, Math.min(fitCount, MAX_CARDS)), len)
  if (shown === len) return [0, len]
  const start = Math.min(Math.max(0, selected - Math.floor(shown / 2)), len - shown)
  return [start, start + shown]
}

/** The position strip's bar count and the lit bar (model.rs bars). */
export function bars(column: number | null, columns: number): { count: number; lit: number | null } {
  const count = Math.max(1, Math.min(MAX_BARS, columns))
  if (column === null) return { count, lit: null }
  const lit = columns <= MAX_BARS ? Math.min(column, count - 1) : Math.min(Math.floor((column * count) / Math.max(1, columns)), count - 1)
  return { count, lit }
}

/** The selected card's fill (paint.rs lifted). */
export const lifted = (surface: string, fg: string) => mix(surface, fg, LIFT)

/** The app wash on the selected card (paint.rs wash): the shared wash alpha, lowered until the title reads at 4.5:1 where it starts. */
export function cardWash(color: AppColor | null, base: string, ink: string, width: number, into: number): { color: string; alpha: number } | null {
  if (!color) return null
  const reach = Math.max(1, washReach(width))
  const left = Math.max(0, reach - into)
  for (let alpha = WASH_ALPHA; alpha > 0; alpha -= 8) {
    const at = Math.floor((alpha * left) / reach)
    if (contrastRatio(ink, mix(base, color.fill, at)) >= 4.5) return { color: color.fill, alpha }
  }
  return null
}

/** One switcher card: the window, its workspace, and its column (null for a floating window, as model.rs bars takes it). */
export interface SwitcherCard {
  id: string
  app: string
  title: string
  workspace: number
  column: number | null
  columns: number
  floating: boolean
}

/**
 * Every window, most recent first: the active workspace's focused window,
 * the rest of its strip and its floating layer, then the other workspaces'
 * (each strip, then its floating layer).
 */
export function switcherCards(workspaces: readonly WorkspaceModel[], active: number): SwitcherCard[] {
  const out: SwitcherCard[] = []
  const order = [active, ...workspaces.map((_, i) => i).filter((i) => i !== active)]
  for (const wi of order) {
    const ws = workspaces[wi]
    if (!ws) continue
    const cols = ws.columns.map((c, ci) => ({ c, ci }))
    const first = wi === active ? [cols[ws.focused], ...cols.filter((x) => x.ci !== ws.focused)] : cols
    for (const entry of first) {
      if (!entry) continue
      for (const w of entry.c.windows) out.push({ id: w.id, app: w.app, title: w.title, workspace: wi, column: entry.ci, columns: ws.columns.length, floating: false })
    }
    for (const f of ws.floating ?? []) out.push({ id: f.window.id, app: f.window.app, title: f.window.title, workspace: wi, column: null, columns: ws.columns.length, floating: true })
  }
  return out
}
