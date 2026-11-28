// A whole look from three seeds: base, accent, contrast. The method follows
// Linear's generator (base color, accent color, contrast 30-100; elevations
// as lightness offsets) and Rune's Kit::from_palette (layers stepped in OKLab
// lightness away from the base, secondary text with contrast floors). All
// math is OKLCH; every output is gamut-mapped `#rrggbb`, and the pairs
// scoot refuses on are pushed until they pass.

import { contrastRatio, hexToOklch, oklchToHex, type Oklch } from "./color"
import { emptyLook, type Look } from "./schema"

export interface Seeds {
  base: string
  accent: string
  /** 30 (soft) to 100 (maximum). */
  contrast: number
}

const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v))

/**
 * Step a color's OKLCH lightness away from `bg` until it reaches `target`
 * contrast (or the end of the lightness range). Keeps hue and chroma.
 */
export function pushContrast(color: string, bg: string, target: number): string {
  if (contrastRatio(color, bg) >= target) return color
  const c = hexToOklch(color)
  const up = hexToOklch(bg).l < 0.6
  let best = color
  for (let i = 1; i <= 100; i++) {
    const l = up ? c.l + i * 0.01 : c.l - i * 0.01
    if (l > 1 || l < 0) break
    best = oklchToHex({ ...c, l })
    if (contrastRatio(best, bg) >= target) return best
  }
  return best
}

/** Of the candidates, the first with `target` contrast on `bg`, else the best. */
function firstReaching(candidates: string[], bg: string, target: number): string {
  for (const c of candidates) if (contrastRatio(c, bg) >= target) return c
  return candidates.reduce((a, b) => (contrastRatio(a, bg) >= contrastRatio(b, bg) ? a : b))
}

const ANSI_HUES = { red: 27, green: 142, yellow: 85, blue: 255, magenta: 330, cyan: 200 } as const

export interface SeedOutput {
  look: Look
  /** Surface ladder for the lab's proposed `surface-2/3` tokens. */
  surfaces: [string, string, string]
}

/** Non-color tokens a seeded look keeps when no template is given. */
export function seedTemplate(): Look {
  const t = emptyLook("seeded")
  t.fonts = { ui: "Inter", sans: "Inter", mono: "JetBrains Mono", size: 10 }
  t.shape = { radius: 10, "ring-width": 2 }
  t.cursor = { theme: "Mocu", size: 24 }
  return t
}

/**
 * Generate a look from seeds. Colors come from the seeds; everything else
 * (fonts, shape, effects, cursor, wallpaper, apps, lab) is kept from
 * `template`, so seeding the current look only repaints it.
 */
export function generateFromSeeds(seeds: Seeds, name = "seeded", template: Look = seedTemplate()): SeedOutput {
  const k = clamp((seeds.contrast - 30) / 70, 0, 1)
  const base = hexToOklch(seeds.base)
  const dark = base.l < 0.6
  const dir = dark ? 1 : -1
  // Linear's lesson: cap how much hue leaks into the neutrals.
  const neutralC = Math.min(base.c, 0.02)
  const neutral = (l: number, c = neutralC): string => oklchToHex({ l: clamp(l, 0, 1), c, h: base.h })

  const background = seeds.base.toLowerCase()
  // Elevation steps grow a little with contrast (≈1.5-3 L* per step).
  const step = 0.022 + 0.014 * k
  const surface = neutral(base.l + dir * step, Math.min(base.c, 0.03))
  const surface2 = neutral(base.l + dir * step * 2, Math.min(base.c, 0.03))
  const surface3 = neutral(base.l + dir * step * 3, Math.min(base.c, 0.03))

  const fgL = dark ? 0.84 + 0.14 * k : 0.34 - 0.18 * k
  const foreground = pushContrast(neutral(fgL, neutralC * 0.6), background, 4.5 + 2.5 * k)
  // Secondary text: Rune's floors (4.5 muted, 3 faint), scaled by contrast.
  const dimL = base.l + (hexToOklch(foreground).l - base.l) * (0.48 + 0.12 * k)
  const dim = pushContrast(neutral(dimL, neutralC * 0.8), surface, 3.2 + 1.3 * k)

  const acc = hexToOklch(seeds.accent)
  const accent = pushContrast(seeds.accent.toLowerCase(), background, 3.0 + 0.6 * k)
  const accL = hexToOklch(accent).l
  const hover = oklchToHex({ l: clamp(accL + dir * 0.09, 0, 1), c: acc.c * 0.9, h: acc.h + 8 })
  const focus = pushContrast(oklchToHex({ l: clamp(accL + dir * 0.03, 0, 1), c: acc.c, h: acc.h }), background, 3.0 + k)
  // Pure black last: some mid-luminance accent reaches 4.5:1 with neither
  // #0b0b0c nor white, but every color reaches 4.58:1 with black or white.
  const accentFg = firstReaching([background, "#0b0b0c", "#ffffff", "#000000"], accent, 4.5)
  const border = oklchToHex({
    l: clamp(base.l + dir * (0.12 + 0.14 * k), 0, 1),
    c: Math.min(acc.c * 0.35, 0.05),
    h: acc.h,
  })
  const urgent = pushContrast(oklchToHex({ l: dark ? 0.68 : 0.55, c: 0.16, h: ANSI_HUES.red }), background, 3.0 + 0.5 * k)

  // ANSI 16, tinted toward the accent hue a little so they sit together.
  const tint = (h: number) => h + (((acc.h - h + 540) % 360) - 180) * 0.08
  const ansi = (h: number, bright: boolean): string => {
    const o: Oklch = { l: dark ? (bright ? 0.8 : 0.7) : bright ? 0.55 : 0.48, c: bright ? 0.13 : 0.12, h: tint(h) }
    return pushContrast(oklchToHex(o), background, 3.0)
  }
  const colors = [
    surface2,
    ansi(ANSI_HUES.red, false),
    ansi(ANSI_HUES.green, false),
    ansi(ANSI_HUES.yellow, false),
    ansi(ANSI_HUES.blue, false),
    ansi(ANSI_HUES.magenta, false),
    ansi(ANSI_HUES.cyan, false),
    dim,
    neutral(base.l + dir * (step * 6)),
    ansi(ANSI_HUES.red, true),
    ansi(ANSI_HUES.green, true),
    ansi(ANSI_HUES.yellow, true),
    ansi(ANSI_HUES.blue, true),
    ansi(ANSI_HUES.magenta, true),
    ansi(ANSI_HUES.cyan, true),
    foreground,
  ]

  const look: Look = JSON.parse(JSON.stringify(template)) as Look
  look.name = name
  delete look.extends
  look.title = "Seeded look"
  look.description = `Generated from base ${seeds.base}, accent ${seeds.accent}, contrast ${Math.round(seeds.contrast)}.`
  look.polarity = dark ? "dark" : "light"
  look.license = "MIT"
  look.palette = {
    background,
    foreground,
    dim,
    accent,
    urgent,
    surface,
    hover,
    focus,
    border,
    "accent-fg": accentFg,
  }
  look.terminal = { colors }
  return { look, surfaces: [surface, surface2, surface3] }
}
