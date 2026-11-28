// The contrast pairs the desktop actually draws, resolved from a Theme the
// way the scene's components resolve them: per-app colors, surface opacity
// composited over what is under it, the worse stop of a gradient fill, and
// the gap effects in force (in native mode, none). `critique()` scores these
// beside the palette-level pairs in tokens/contrast.ts, so a pair that only
// fails once a surface is translucent, a wash replaces the selection fill or
// the bar floats as islands over the wallpaper is still caught.
//
// The launcher's selected-row colors live here too, so the row the launcher
// draws and the pair critique checks are the same computation.

import { contrastRatio, mix } from "../tokens/color"
import { pair, type ContrastPair } from "../tokens/contrast"
import { cardColors } from "../tokens/notify"
import type { Palette } from "../tokens/resolve"
import type { Theme } from "./theme"

/** `fg` at `alpha` over an opaque `bg`, as the browser composites it (sRGB). */
export function over(fg: string, alpha: number, bg: string): string {
  return mix(bg, fg, Math.max(0, Math.min(1, alpha)) * 255)
}

/** Of two backgrounds, the one `fg` contrasts with less. */
const worse = (fg: string, a: string, b: string) => (contrastRatio(fg, a) <= contrastRatio(fg, b) ? a : b)

/** The first candidate with 4.5:1 on `bg`, else whichever of black and white contrasts more (always at least 4.58:1). */
export function readableOn(bg: string, candidates: string[], target = 4.5): string {
  for (const c of candidates) if (contrastRatio(c, bg) >= target) return c
  return contrastRatio("#ffffff", bg) >= contrastRatio("#000000", bg) ? "#ffffff" : "#000000"
}

/**
 * The launcher's selected row. Native: the `selection` fill with
 * `selection-text`, as scootlaunch draws it. With gap:alpha-states the row is
 * a wash of `foreground` at `alpha` over the panel, which is nearly the panel
 * itself, so `selection-text` (usually `accent-fg`, dark on a dark look) can
 * vanish on it: the text is the first of selection-text and foreground that
 * reaches 4.5:1 on the washed row, else black or white.
 */
export function selectedRow(colors: Palette, panel: string, washAlpha?: number): { bg: string; text: string; wash: boolean } {
  if (!washAlpha) return { bg: colors.selection, text: colors["selection-text"], wash: false }
  const bg = over(colors.foreground, washAlpha, panel)
  return { bg, text: readableOn(bg, [colors["selection-text"], colors.foreground]), wash: true }
}

/**
 * scootui theme.rs:99-121: match ink on the selected row is `hover` if it
 * reaches 3:1 on the row; else an inverted chip (background box, the row
 * color as text); else white or black, whichever contrasts more.
 */
export function selectedMatch(colors: Palette, row: string): { color: string; bg: string } {
  if (contrastRatio(colors.hover, row) >= 3) return { color: colors.hover, bg: "transparent" }
  if (contrastRatio(row, colors.background) >= 3) return { color: row, bg: colors.background }
  return { color: contrastRatio("#ffffff", row) >= contrastRatio("#000000", row) ? "#ffffff" : "#000000", bg: "transparent" }
}

/** The launcher panel's effective fill: the worse gradient stop at its opacity over the desktop. */
function panelFill(stops: [string, string], opacity: number, fg: string, under: string): string {
  return worse(fg, over(stops[0], opacity, under), over(stops[1], opacity, under))
}

/** The launcher's selected row and the match ink on it, for a theme. */
export function launcherSelection(t: Theme) {
  const l = t.launch
  const panel = panelFill(l.fillStops, l.opacity, l.colors.foreground, t.r.palette.background)
  const row = selectedRow(l.colors, panel, t.fx("alpha-states") ? t.lab["state-alpha"] : undefined)
  return { row, match: selectedMatch(l.colors, row.bg) }
}

export interface DrawnPair extends ContrastPair {
  surface: "bar" | "popups" | "launcher" | "notifications"
}

/**
 * Every text-on-fill pair the scene draws for `t`. `under` is what shows
 * through translucent surfaces: `bar` the wallpaper's mean color under the
 * bar band (null: the look's flat fill), `desktop` what lies under floating
 * surfaces (windows: the look's background).
 */
export function drawnPairs(t: Theme, under: { bar?: string | null; desktop?: string } = {}): DrawnPair[] {
  const out: DrawnPair[] = []
  const add = (surface: DrawnPair["surface"], name: string, fg: string, bg: string, threshold: number, lc: number, where: string) =>
    out.push({ ...pair(`${surface}: ${name}`, fg, bg, threshold, lc, where), surface })
  const desk = under.desktop ?? t.r.palette.background

  // scootbar. Islands and glass draw the same bar fill over the wallpaper;
  // glass blurs it first, which leaves about its mean color.
  const b = t.bar
  const wall = under.bar ?? t.comp.background
  const barBg = panelFill(b.fillStops, b.opacity, b.colors.foreground, wall)
  const where = t.fx("bar-islands") && t.lab["bar-shape"] === "islands" ? "bar islands over the wallpaper" : t.fx("backdrop-blur") && t.lab.glass ? "glass bar over the wallpaper" : "bar over the wallpaper"
  add("bar", "text", b.colors.foreground, barBg, 4.5, 75, where)
  add("bar", "dim text", b.colors.dim, barBg, 3.0, 45, `${where}: incidental text, separators`)
  add("bar", "accent", b.colors.accent, barBg, 3.0, 45, `${where}: accent marks`)
  add("bar", "urgent", b.colors.urgent, barBg, 3.0, 45, `${where}: urgent module`)
  const underline = t.fx("workspace-underline") && t.lab["workspace-style"] === "underline"
  if (b.ws.display !== "dots") {
    if (underline) add("bar", "active workspace", b.colors.foreground, barBg, 4.5, 60, "active workspace digit (underline style)")
    else add("bar", "active workspace", b.colors.background, b.ws.activeColor, 3.0, 45, "digit on the active workspace pill")
    add("bar", "inactive workspace", b.ws.inactiveColor, barBg, 3.0, 45, "inactive workspace digits")
  } else add("bar", "active workspace dot", b.ws.activeColor, barBg, 3.0, 30, "active workspace dot")

  // Bar popups: the bar fill at the bar's opacity over the windows.
  const popBg = panelFill(b.fillStops, b.opacity, b.colors.foreground, desk)
  add("popups", "text", b.colors.foreground, popBg, 4.5, 75, "popup rows")
  add("popups", "dim text", b.colors.dim, popBg, 3.0, 45, "popup secondary text")

  // scootlaunch.
  const l = t.launch
  const panel = panelFill(l.fillStops, l.opacity, l.colors.foreground, desk)
  const row = selectedRow(l.colors, panel, t.fx("alpha-states") ? t.lab["state-alpha"] : undefined)
  add("launcher", "rows", l.colors.foreground, panel, 4.5, 75, "launcher rows")
  add("launcher", "placeholder", l.colors.dim, panel, 4.5, 60, "launcher placeholder")
  add("launcher", "matches", l.colors.match, panel, 3.0, 45, "matched characters")
  add("launcher", "selected row", row.text, row.bg, 4.5, 60, row.wash ? "selected row (foreground wash, gap:alpha-states)" : "selected row (selection fill)")
  const m = selectedMatch(l.colors, row.bg)
  add("launcher", "match on selected row", m.color, m.bg === "transparent" ? row.bg : m.bg, 3.0, 45, "matched characters on the selected row")

  // scootnotify: the native card, or the header card (gap:notify-header-card).
  const n = t.notify
  const header = t.fx("notify-header-card") && t.lab["notify-card"] === "header"
  const card = panelFill(n.fillStops, n.opacity, n.colors.foreground, desk)
  if (header) {
    const fill = t.fx("surface-levels") && t.lab["surface-2"] ? t.lab["surface-2"] : n.colors.surface
    const c = cardColors(fill, n.colors.foreground, n.colors.dim)
    add("notifications", "title and body", c.fg, c.fill, 4.5, 75, "header card text")
    add("notifications", "meta", c.muted, c.fill, 4.5, 60, "header card app name")
    add("notifications", "time and close", c.faint, c.fill, 3.0, 30, "header card time stamp, close glyph")
  } else {
    add("notifications", "body", n.colors.foreground, card, 4.5, 75, "card summary and body")
    add("notifications", "meta", n.colors.dim, card, 4.5, 60, "card app name and time")
    add("notifications", "letter badge", n.colors.background, n.colors.dim, 3.0, 45, "app letter when there is no icon")
  }
  return out
}
