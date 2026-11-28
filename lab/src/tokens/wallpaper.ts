// A look whose wallpaper owns one gradient (the Superlogical idea) takes
// its accent from that gradient instead of from a separate seed, so the
// bar, ring and launcher matches read as part of the picture. The gradient
// is data (looks/<look>/gradient.json (the repository's looks/)), shared by the wallpaper
// generator and by the test that pins the look's accent to it.

import { contrastRatio, hexToOklch, mixOklab } from "./color"
import { pushContrast } from "./seeds"

/** A gradient stop: offset 0..1 and a #rrggbb color. */
export type Stop = [number, string]

/** The color at `t` (0..1), interpolated in OKLab between the stops around it. */
export function sampleGradient(stops: readonly Stop[], t: number): string {
  if (!stops.length) throw new Error("a gradient needs at least one stop")
  const sorted = [...stops].sort((a, b) => a[0] - b[0])
  const x = Math.max(0, Math.min(1, t))
  if (x <= sorted[0]![0]) return sorted[0]![1]
  for (let i = 1; i < sorted.length; i++) {
    const [o1, c1] = sorted[i]!
    const [o0, c0] = sorted[i - 1]!
    if (x <= o1) return o1 === o0 ? c1 : mixOklab(c0, c1, (x - o0) / (o1 - o0))
  }
  return sorted[sorted.length - 1]![1]
}

/**
 * The accent a gradient wallpaper implies: sample it at `samples` evenly
 * spaced points, take the most chromatic one (the hue the eye reads as
 * "the color" of the picture), then push its lightness away from
 * `background` until it reaches `minContrast` (3:1 is scoot's bar for
 * accent and focus marks on the field). Deterministic, so a test can pin a
 * look's accent to its wallpaper.
 */
export function accentFromGradient(stops: readonly Stop[], background: string, minContrast = 3, samples = 33): string {
  let best = sampleGradient(stops, 0)
  let bestC = -1
  for (let i = 0; i < samples; i++) {
    const c = sampleGradient(stops, i / (samples - 1))
    const chroma = hexToOklch(c).c
    if (chroma > bestC + 1e-9) {
      best = c
      bestC = chroma
    }
  }
  return contrastRatio(best, background) >= minContrast ? best : pushContrast(best, background, minContrast)
}
