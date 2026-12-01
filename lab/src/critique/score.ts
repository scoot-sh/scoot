// The image metrics a critique and a sweep report for a wallpaper, measured
// on its pixels at the critique's size, and the advisory limits that turn
// them into `issues` sentences. Advisory, like the bar band's calm: the
// heuristics are crude, and the picture is the primary artifact.
//
// The limits are calibrated against the shipped looks' scenes and the scene
// library under afterglow and linen, measured in headless Chromium
// (lab/scripts/critique-calibrate.cjs prints the table). Every shipped
// look's own scene passes all of them but matte-ink's busyness (its halftone
// field, 66). Of the 18 library cases (nine scenes, two looks), two are
// flagged, each for something visible: pixel-dusk's dither under afterglow
// (busy, 85) and gridline's sun under linen at thumbnail size (1.08:1: it
// reads by hue, not lightness). Palette drift, scored against roles and
// role mixes, is at most 2.8 across all 26 cases.

import type { Rect } from "../scene/layout"
import type { LayoutName } from "../scene/visibility"
import { dominantColors, paletteDrift, type Drift } from "./kmeans"
import { bandingRun, focalShare, lumaOf, readable, sobelMean, thumbnailRead, type Pixels } from "./metrics"

/** Width the critique measures a wallpaper at, px (the bar band's calm is sampled at the same size). */
export const CRITIQUE_W = 480

/** The advisory limits. */
export const ADVISORY = {
  /** Mean Sobel magnitude (8-bit luma levels) under a default layout's windows, at most (shipped looks: 1.5 to 66). */
  busy: 60,
  /** Share of the picture's salience in the composition's third, at least (a uniform texture scores 1/3; shipped: 0.35 to 0.73). */
  focal: 0.3,
  /** The best-reading subject's silhouette against its surround at 1/8 scale, WCAG ratio, at least (shipped: 1.46 to 3.07). */
  thumbnail: 1.25,
  /** The widest flat band in a smooth gradient, output px, at most, unless grain dithers it. */
  band: 64,
  /** Grain from which the bake's dither hides a band (triangular noise of ±grain·100 levels). */
  bandGrain: 0.02,
  /**
   * Share-weighted mean CIEDE2000 from the dominant colors to the nearest
   * palette role or mix of two roles, at most (shipped looks and library:
   * 0 to 2.8; past about 6 a color reads as a different color).
   */
  drift: 6,
} as const

/** What a wallpaper is measured against, all in output px. */
export interface Frame {
  out: { w: number; h: number }
  /** Bottom of the bar band (0 without a top bar). */
  barBottom: number
  /** The default layouts' windows; one-window and two-columns are measured. */
  layouts: readonly { name: LayoutName; label: string; windows: readonly Rect[] }[]
  /** The composition's third and its name. */
  third: { x0: number; x1: number }
  composition: "left" | "center" | "right"
  subjects: readonly { type: string; x: number; y: number; half: number }[]
  /** The palette roles the picture is judged against. */
  roles: readonly { name: string; hex: string }[]
  /** The scene's grain (0 for an image). */
  grain: number
  /** Whether the picture is a scene (its grain can be raised) rather than an image. */
  scene: boolean
}

export interface ImageMetrics {
  /** The size measured, px. */
  size: { w: number; h: number }
  /** Mean Sobel magnitude (8-bit levels) under each default layout's windows. */
  busy: { layout: LayoutName; sobel: number | null }[]
  /** Share of the picture's salience in the composition's third (null: a flat picture). */
  focal: { composition: Frame["composition"]; share: number | null }
  /** Each subject's silhouette against its surround at 1/8 scale (WCAG ratio); the issue fires when even the best one is under the floor. */
  thumbnail: { type: string; x: number; y: number; ratio: number | null }[]
  /** The longest flat band in a smooth gradient before grain, output px, and the grain that dithers it. */
  banding: { run: number; grain: number; at: { x: number; y: number; axis: "row" | "column" } | null }
  /** The dominant colors (k-means, k = 5) and their CIEDE2000 to the nearest palette role or mix of two roles. */
  palette: Drift
}

/**
 * The bar band's calm: luminance spread (stdev of relative luma, 0..1) and
 * mean color over the top `rows` rows. Calm under 0.05.
 */
export function barBand(px: Pixels, rows: number): { stdev: number; calm: boolean; mean: string } | null {
  const n = Math.min(px.h, Math.max(1, Math.round(rows))) * px.w
  if (!readable(px) || !(n > 0)) return null
  const d = px.data
  let sum = 0
  let sq = 0
  let red = 0
  let green = 0
  let blue = 0
  for (let i = 0; i < n * 4; i += 4) {
    const l = (0.2126 * d[i]! + 0.7152 * d[i + 1]! + 0.0722 * d[i + 2]!) / 255
    sum += l
    sq += l * l
    red += d[i]!
    green += d[i + 1]!
    blue += d[i + 2]!
  }
  const mean = sum / n
  const stdev = Math.sqrt(Math.max(0, sq / n - mean * mean))
  const hex = `#${[red, green, blue].map((v) => Math.round(v / n).toString(16).padStart(2, "0")).join("")}`
  return { stdev: Number(stdev.toFixed(4)), calm: stdev < 0.05, mean: hex }
}

const r2 = (n: number) => Math.round(n * 100) / 100
const r3 = (n: number) => Math.round(n * 1000) / 1000

/** Measure a wallpaper's pixels (before grain) against a frame. Null when the pixels are unreadable. */
export function measure(px: Pixels, frame: Frame): ImageMetrics | null {
  if (!readable(px) || !(frame.out.w > 0) || !(frame.out.h > 0)) return null
  const k = px.w / frame.out.w
  const luma = lumaOf(px)
  const scaled = (r: Rect): Rect => ({ x: r.x * k, y: r.y * k, w: r.w * k, h: r.h * k })
  const busy = frame.layouts
    .filter((l) => l.name !== "empty")
    .map((l) => {
      const s = sobelMean(px, l.windows.map(scaled), luma)
      return { layout: l.name, sobel: s === null ? null : r2(s) }
    })
  const share = focalShare(px, { x0: frame.third.x0 * k, x1: frame.third.x1 * k }, frame.barBottom * k)
  // 1/8 of the output's scale: image px per thumbnail px.
  const factor = Math.max(1, Math.round(8 * k))
  const ratios = thumbnailRead(
    px,
    frame.subjects.map((s) => ({ x: s.x * k, y: s.y * k, half: s.half * k })),
    factor,
  )
  const band = bandingRun(px)
  const palette = paletteDrift(dominantColors(px, 5), frame.roles)
  return {
    size: { w: px.w, h: px.h },
    busy,
    focal: { composition: frame.composition, share: share === null ? null : r3(share) },
    thumbnail: frame.subjects.map((s, i) => ({ type: s.type, x: Math.round(s.x), y: Math.round(s.y), ratio: ratios[i] === null ? null : r2(ratios[i]!) })),
    banding: { run: Math.round(band.run / k), grain: frame.grain, at: band.axis ? { x: Math.round(band.x / k), y: Math.round(band.y / k), axis: band.axis } : null },
    palette: { drift: palette.drift === null ? null : r2(palette.drift), clusters: palette.clusters.map((c) => ({ ...c, share: r3(c.share), deltaE: r2(c.deltaE) })) },
  }
}

/** The advisory issues a measured wallpaper raises, one sentence each, in the critique's style. */
export function metricIssues(m: ImageMetrics, frame: Frame): string[] {
  const issues: string[] = []
  for (const b of m.busy) {
    if (b.sobel === null || b.sobel <= ADVISORY.busy) continue
    const label = frame.layouts.find((l) => l.name === b.layout)?.label ?? b.layout
    issues.push(`wallpaper: busy under the windows of ${label} (Sobel mean ${b.sobel}, advisory limit ${ADVISORY.busy}); keep what the windows cover calm: less texture, fewer stars, lines or edges there`)
  }
  if (m.focal.share !== null && frame.subjects.length && m.focal.share < ADVISORY.focal)
    issues.push(
      `wallpaper: the subject does not draw the eye: ${Math.round(m.focal.share * 100)}% of the picture's salience falls in the ${m.focal.composition} third (advisory floor ${Math.round(ADVISORY.focal * 100)}%); give the subject more contrast or size there, or quiet the rest`,
    )
  // A scene reads at thumbnail size when one subject does: a cabin beside
  // a strong sun is a detail, not a failure.
  const read = m.thumbnail.filter((t) => t.ratio !== null)
  const best = read.reduce<(typeof read)[number] | null>((a, t) => (a === null || t.ratio! > a.ratio! ? t : a), null)
  if (best && best.ratio! < ADVISORY.thumbnail)
    issues.push(
      `wallpaper: no subject reads at thumbnail size: the strongest, the ${best.type} at (${best.x}, ${best.y}), is ${best.ratio}:1 against its surround at 1/8 scale (advisory floor ${ADVISORY.thumbnail}:1); set it apart from what is around it in lightness, or make it larger`,
    )
  if (m.banding.run > ADVISORY.band && m.banding.grain < ADVISORY.bandGrain)
    issues.push(`wallpaper: banding risk: a smooth gradient steps in flat bands up to ${m.banding.run}px wide (advisory limit ${ADVISORY.band}px)${frame.scene ? ` and grain ${m.banding.grain} does not dither them; set "grain" to ${ADVISORY.bandGrain} or more` : "; the image carries them, and scootbg shows it as it is"}`)
  if (m.palette.drift !== null && m.palette.drift > ADVISORY.drift) {
    const far = m.palette.clusters.reduce((a, c) => (c.deltaE * c.share > a.deltaE * a.share ? c : a), m.palette.clusters[0]!)
    issues.push(
      `wallpaper: drifts from the look's palette: its dominant colors sit ΔE00 ${m.palette.drift} from the nearest roles and role mixes on average (advisory limit ${ADVISORY.drift}), most of it ${far.hex} (${Math.round(far.share * 100)}% of the picture, ΔE00 ${far.deltaE} from ${far.mix ? `${Math.round(far.mix.t * 100)}% of the way from ${far.mix.roles[0]} to ${far.mix.roles[1]}` : far.role}); keep pins near the palette, and look for a filter, blend or opacity that moves colors away from the roles`,
    )
  }
  return issues
}
