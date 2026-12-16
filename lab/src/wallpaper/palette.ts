// Palette roles. A scene spec never names a hex color: it names a role
// ("horizon", "near", "sun"), and the roles are derived from a look's
// palette and terminal colors, so the same spec re-themes with any look,
// including one the three-seed generator made. A spec may pin a role to a
// hex (`pin`); that role then stops following the look.

import { hexToOklch, isHex, mixOklab, oklchToHex } from "../tokens/color.ts"

export const ROLES = [
  "sky-top",
  "sky-mid",
  "horizon",
  "glow",
  "sun",
  "sun-low",
  "haze",
  "far",
  "mid",
  "near",
  "ground",
  "accent",
  "accent-2",
  "ink",
  "star",
  "paper",
  "bg",
  "fg",
  "white",
  "black",
  "red",
  "green",
  "yellow",
  "blue",
  "magenta",
  "cyan",
] as const

/** The JSON Schema properties of a { mix: [role, role], t } color, described. */
export const MIX_PROPERTIES = {
  mix: { type: "array", minItems: 2, maxItems: 2, items: { enum: [...ROLES] }, description: "the two palette roles to mix, from and to" },
  t: { type: "number", minimum: 0, maximum: 1, description: "how far from the first role toward the second, in OKLab (0: the first, 1: the second)" },
}
export type Role = (typeof ROLES)[number]
export type WallPalette = Record<Role, string>

export const ROLE_HELP: Record<Role, string> = {
  "sky-top": "top of the sky; sits under the bar, keep it calm",
  "sky-mid": "middle of the sky",
  horizon: "sky at the horizon, where the light is",
  glow: "halo and light pools",
  sun: "sun or moon disc, bright side",
  "sun-low": "sun disc, lower side",
  haze: "the air: far land is mixed toward it",
  far: "farthest land",
  mid: "middle-distance land",
  near: "nearest land, a silhouette",
  ground: "foreground floor, darkest (dark looks) or strongest ink (light looks)",
  accent: "the look's accent",
  "accent-2": "a second hue from the terminal palette",
  ink: "line work and small details",
  star: "stars and sparkles",
  paper: "the lightest tone: snow, white walls, moonlight",
  bg: "the look's background",
  fg: "the look's foreground",
  white: "#ffffff",
  black: "#000000",
  red: "terminal color 1 (or a red near the accent's lightness)",
  green: "terminal color 2",
  yellow: "terminal color 3",
  blue: "terminal color 4",
  magenta: "terminal color 5",
  cyan: "terminal color 6",
}

const TERM_HUES: [Role, number, number][] = [
  ["red", 1, 25],
  ["green", 2, 140],
  ["yellow", 3, 85],
  ["blue", 4, 255],
  ["magenta", 5, 320],
  ["cyan", 6, 200],
]

/** The six terminal hues, from the look's terminal colors or synthesized at the accent's lightness. */
function terminalRoles(src: PaletteSource): Record<"red" | "green" | "yellow" | "blue" | "magenta" | "cyan", string> {
  const a = hexToOklch(src.accent)
  const out = {} as Record<string, string>
  for (const [role, i, h] of TERM_HUES) {
    const c = src.terminal?.[i]
    out[role] = c && isHex(c) ? c : oklchToHex({ l: a.l, c: Math.max(0.1, a.c), h })
  }
  return out as Record<"red" | "green" | "yellow" | "blue" | "magenta" | "cyan", string>
}

/** What a palette is derived from: a look's palette, polarity and terminal colors. */
export interface PaletteSource {
  background: string
  foreground: string
  accent: string
  polarity: "dark" | "light"
  /** foot's 16 colors, when the look has them. */
  terminal?: readonly string[]
}

/** A second hue: the terminal's blue or magenta, else the accent turned 150°. */
function secondHue(src: PaletteSource): string {
  const t = src.terminal
  const a = hexToOklch(src.accent)
  for (const i of [4, 5, 6, 2, 12, 13]) {
    const c = t?.[i]
    if (c && isHex(c)) {
      const o = hexToOklch(c)
      if (o.c > 0.04 && Math.abs(((o.h - a.h + 540) % 360) - 180) > 30) return c
    }
  }
  return oklchToHex({ l: a.l, c: Math.max(0.08, a.c * 0.8), h: (a.h + 150) % 360 })
}

/** Derive every role from a look. */
export function derivePalette(src: PaletteSource): WallPalette {
  const bg = src.background
  const fg = src.foreground
  const acc = src.accent
  const acc2 = secondHue(src)
  const W = "#ffffff"
  const K = "#000000"
  if (src.polarity === "light") {
    // Paper and ink: the land is the ink, receding into paper.
    const ink = hexToOklch(acc).l < 0.55 ? acc : mixOklab(fg, acc, 0.4)
    const warm = src.terminal?.[1] && isHex(src.terminal[1]) ? src.terminal[1] : acc2
    const sun = mixOklab(warm, bg, 0.2)
    return {
      "sky-top": bg,
      "sky-mid": mixOklab(bg, sun, 0.08),
      horizon: mixOklab(bg, sun, 0.3),
      glow: mixOklab(sun, bg, 0.35),
      sun,
      "sun-low": mixOklab(sun, ink, 0.12),
      haze: mixOklab(bg, ink, 0.06),
      far: mixOklab(bg, ink, 0.2),
      mid: mixOklab(bg, ink, 0.42),
      near: mixOklab(bg, ink, 0.72),
      ground: ink,
      accent: acc,
      "accent-2": acc2,
      ink,
      star: ink,
      paper: mixOklab(bg, W, 0.6),
      bg,
      fg,
      white: W,
      black: K,
      ...terminalRoles(src),
    }
  }
  return {
    "sky-top": mixOklab(bg, K, 0.2),
    "sky-mid": mixOklab(bg, acc2, 0.14),
    horizon: mixOklab(acc, bg, 0.38),
    glow: acc,
    sun: mixOklab(acc, W, 0.42),
    "sun-low": acc,
    haze: mixOklab(acc, bg, 0.55),
    far: mixOklab(bg, acc, 0.34),
    mid: mixOklab(bg, acc, 0.16),
    near: mixOklab(bg, K, 0.4),
    ground: mixOklab(bg, K, 0.6),
    accent: acc,
    "accent-2": acc2,
    ink: fg,
    star: mixOklab(fg, W, 0.3),
    paper: mixOklab(fg, W, 0.4),
    bg,
    fg,
    white: W,
    black: K,
    ...terminalRoles(src),
  }
}

/** A color in a spec: a role, or a mix of two roles. */
export type ColorRef = Role | { mix: [Role, Role]; t: number }

export function resolveColor(p: WallPalette, v: ColorRef): string {
  if (typeof v === "string") return p[v]
  return mixOklab(p[v.mix[0]], p[v.mix[1]], v.t)
}
