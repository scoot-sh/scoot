// Contrast checks. `scootPairs` is crates/scoot-look/src/contrast.rs exactly
// (the four refusing pairs and the four report-only ones, dim/surface on
// the worse gradient stop, and ring/background for a calmed focused ring). `labPairs` adds the pairs the desktop actually
// draws text or state with, scored by WCAG 2 and APCA (Lc), so a failure
// is flagged where it shows.

import { apca, contrastRatio, gradientStops } from "./color"
import { ringActiveColor, type ResolvedLook } from "./resolve"
import type { Look } from "./schema"
import { wallpaperPairs } from "./wallpaper-contrast"
import type { Origin } from "./validate"

export interface ContrastPair {
  name: string
  fg: string
  bg: string
  ratio: number
  threshold: number
  /** APCA Lc magnitude and the target used. */
  lc: number
  lcTarget: number
  /** Refuses a shipped/installed look in scoot when it fails. */
  refuses: boolean
  where: string
  passWcag: boolean
  passApca: boolean
}

export function pair(
  name: string,
  fg: string,
  bg: string,
  threshold: number,
  lcTarget: number,
  where: string,
  refuses = false,
): ContrastPair {
  const ratio = contrastRatio(fg, bg)
  const lc = Math.abs(apca(fg, bg))
  // contrast.rs compares on the unrounded value, but prints two decimals
  // truncated; a ratio a hair under the bar fails.
  return { name, fg, bg, ratio, threshold, lc, lcTarget, refuses, where, passWcag: ratio >= threshold, passApca: lc >= lcTarget }
}

/** APCA targets for the over-any-wallpaper pairs: body text and the quiet inks. */
const WALLPAPER_LC: Record<string, number> = { foreground: 75, dim: 45, "inactive workspace": 45 }

/**
 * scoot-look's own contrast report for a resolved look. With the look
 * itself (its per-app overrides), the translucent surfaces' text over any
 * wallpaper too (contrast/wallpaper.rs).
 */
export function scootPairs(r: ResolvedLook, look?: Look, origin: Origin = "shipped"): ContrastPair[] {
  const wall = look
    ? wallpaperPairs(look, r, origin).map((w) => pair(w.name, w.fg, w.bg, w.threshold, WALLPAPER_LC[w.name.split("/")[0]!] ?? 60, "translucent surface over any wallpaper", w.refuses))
    : []
  return [...solidPairs(r), ...wall]
}

function solidPairs(r: ResolvedLook): ContrastPair[] {
  const p = r.palette
  const stops = r.effects.fill === "gradient" ? gradientStops(p.surface) : [p.surface, p.surface]
  const worst = stops.reduce((a, b) => (contrastRatio(p.dim, a) <= contrastRatio(p.dim, b) ? a : b))
  const pairs = [
    pair("foreground/background", p.foreground, p.background, 4.5, 75, "all body text", true),
    pair("accent-fg/accent", p["accent-fg"], p.accent, 4.5, 60, "text on accent chips", true),
    pair("accent/background", p.accent, p.background, 3.0, 45, "accent marks on the field", true),
    pair("focus/background", p.focus, p.background, 3.0, 30, "active focus ring", true),
    pair("dim/background", p.dim, p.background, 3.0, 45, "inactive, incidental text"),
    pair("dim/surface", p.dim, worst, 4.5, 60, "launcher placeholder, card meta"),
    pair("border/background", p.border, p.background, 3.0, 15, r.ringEdge === null ? "inactive focus ring, low-urgency card rim" : "low-urgency card rim, lock line"),
    pair("urgent/background", p.urgent, p.background, 3.0, 45, "urgent state"),
  ]
  // A calmed focused ring (shape.ring-chroma) is a color focus does not
  // name: held to the same refusing 3:1 (contrast.rs ring/background). An
  // edge (shape.ring-edge) is not measured, as scoot does not.
  if (r.ringChroma !== null) pairs.push(pair("ring/background", ringActiveColor(r), p.background, 3.0, 30, "active focus ring (calmed)", true))
  return pairs
}

/** Extra pairs the lab draws, beyond scoot's report. */
export function labPairs(r: ResolvedLook): ContrastPair[] {
  const p = r.palette
  return [
    pair("foreground/surface", p.foreground, p.surface, 4.5, 75, "launcher rows, card body"),
    pair("selection-text/selection", p["selection-text"], p.selection, 4.5, 60, "selected launcher row"),
    pair("match/surface", p.match, p.surface, 3.0, 45, "matched characters"),
    pair("background/accent", p.background, p.accent, 3.0, 45, "active workspace digit"),
    pair("urgent/surface", p.urgent, p.surface, 3.0, 45, "spawn error, critical card"),
    pair("hover/background", p.hover, p.background, 3.0, 45, "hovered bar module"),
    pair("focus/border", p.focus, p.border, 1.5, 15, "active vs inactive ring"),
  ]
}

export function allPairs(r: ResolvedLook, look?: Look): ContrastPair[] {
  return [...scootPairs(r, look), ...labPairs(r)]
}

/** Format a ratio the way contrast.rs prints it: two decimals, truncated. */
export function formatRatio(ratio: number): string {
  return (Math.floor(ratio * 100 + 1e-9) / 100).toFixed(2)
}
