// Color math for the lab. Mirrors scootui's color model where scoot has one
// (8-bit sRGB, `mix` with integer rounding, WCAG luminance with the 0.03928
// knee from crates/scootui/src/color.rs) and adds OKLab/OKLCH for the seed
// generator, which scoot does not have yet.

export type Rgb = { r: number; g: number; b: number }
export type Oklch = { l: number; c: number; h: number }

const HEX = /^#[0-9a-fA-F]{6}$/

/** scoot-look's `is_hex_color`: exactly `#rrggbb`, either case. */
export function isHex(value: unknown): value is string {
  return typeof value === "string" && HEX.test(value)
}

export function parseHex(hex: string): Rgb {
  if (!isHex(hex)) throw new Error(`not #rrggbb: ${hex}`)
  return {
    r: parseInt(hex.slice(1, 3), 16),
    g: parseInt(hex.slice(3, 5), 16),
    b: parseInt(hex.slice(5, 7), 16),
  }
}

const byte = (v: number) => Math.max(0, Math.min(255, Math.round(v)))

export function toHex({ r, g, b }: Rgb): string {
  return "#" + [r, g, b].map((v) => byte(v).toString(16).padStart(2, "0")).join("")
}

/**
 * `#rrggbbaa`: the color at a straight alpha, the alpha byte rounded from
 * `alpha` (clamped to 0..1). What scoot-look renders for an edge
 * (`shape.ring-edge`: `focus_ring_inactive_color`, render.rs edge_color).
 */
export function withAlpha(hex: string, alpha: number): string {
  parseHex(hex)
  const a = byte(Math.max(0, Math.min(1, alpha)) * 255)
  return hex + a.toString(16).padStart(2, "0")
}

/** A `#rrggbb` or `#rrggbbaa` color split into its `#rrggbb` and its alpha byte (255 for six digits). */
export function splitAlpha(color: string): { hex: string; alpha: number } {
  if (/^#[0-9a-fA-F]{8}$/.test(color)) return { hex: color.slice(0, 7), alpha: parseInt(color.slice(7, 9), 16) }
  parseHex(color)
  return { hex: color, alpha: 255 }
}

/** CSS `rgb()` with a straight alpha, for translucent surfaces. */
export function rgba(hex: string, alpha: number): string {
  const { r, g, b } = parseHex(hex)
  return `rgb(${r} ${g} ${b} / ${Math.max(0, Math.min(1, alpha))})`
}

/**
 * scootui `Color::mix(other, toward)`: `(c·(255−k) + t·k + 127) / 255` per
 * channel, integer division, `k` in 0..=255.
 */
export function mix(hex: string, toward: string, k: number): string {
  const a = parseHex(hex)
  const t = parseHex(toward)
  const kk = Math.max(0, Math.min(255, Math.round(k)))
  const ch = (c: number, d: number) => Math.floor((c * (255 - kk) + d * kk + 127) / 255)
  return toHex({ r: ch(a.r, t.r), g: ch(a.g, t.g), b: ch(a.b, t.b) })
}

/** WCAG relative luminance, scootui's exact formula (0.03928 knee). */
export function luminance(hex: string): number {
  const { r, g, b } = parseHex(hex)
  const ch = (v: number) => {
    const c = v / 255
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
  }
  return 0.2126 * ch(r) + 0.7152 * ch(g) + 0.0722 * ch(b)
}

/** WCAG contrast ratio, 1 (same) to 21 (black on white). */
export function contrastRatio(a: string, b: string): number {
  const x = luminance(a)
  const y = luminance(b)
  const [hi, lo] = x > y ? [x, y] : [y, x]
  return (hi + 0.05) / (lo + 0.05)
}

/**
 * APCA-W3 0.0.98G-4g lightness contrast (Lc) of `text` on `bg`. Positive for
 * dark text on light, negative for light on dark; compare `Math.abs`.
 */
export function apca(text: string, bg: string): number {
  const y = (hex: string) => {
    const { r, g, b } = parseHex(hex)
    const lin = (v: number) => (v / 255) ** 2.4
    let Y = 0.2126729 * lin(r) + 0.7151522 * lin(g) + 0.072175 * lin(b)
    if (Y < 0.022) Y += (0.022 - Y) ** 1.414
    return Y
  }
  const yt = y(text)
  const yb = y(bg)
  if (Math.abs(yb - yt) < 0.0005) return 0
  let out: number
  if (yb > yt) {
    const sapc = (yb ** 0.56 - yt ** 0.57) * 1.14
    out = sapc < 0.1 ? 0 : sapc - 0.027
  } else {
    const sapc = (yb ** 0.65 - yt ** 0.62) * 1.14
    out = sapc > -0.1 ? 0 : sapc + 0.027
  }
  return out * 100
}

// --- OKLab / OKLCH (Björn Ottosson) -------------------------------------

const toLinear = (c: number) => {
  const v = c / 255
  return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4
}
const fromLinear = (v: number) =>
  255 * (v <= 0.0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - 0.055)

export function hexToOklab(hex: string): { L: number; a: number; b: number } {
  const { r, g, b } = parseHex(hex)
  const R = toLinear(r)
  const G = toLinear(g)
  const B = toLinear(b)
  const l = Math.cbrt(0.4122214708 * R + 0.5363325363 * G + 0.0514459929 * B)
  const m = Math.cbrt(0.2119034982 * R + 0.6806995451 * G + 0.1073969566 * B)
  const s = Math.cbrt(0.0883024619 * R + 0.2817188376 * G + 0.6299787005 * B)
  return {
    L: 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    a: 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    b: 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  }
}

function oklabToLinear(L: number, a: number, b: number): [number, number, number] {
  const l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3
  const m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3
  const s = (L - 0.0894841775 * a - 1.291485548 * b) ** 3
  return [
    4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ]
}

export function hexToOklch(hex: string): Oklch {
  const { L, a, b } = hexToOklab(hex)
  const c = Math.hypot(a, b)
  let h = (Math.atan2(b, a) * 180) / Math.PI
  if (h < 0) h += 360
  return { l: L, c, h }
}

const inGamut = (rgb: [number, number, number]) =>
  rgb.every((v) => v >= -1e-4 && v <= 1 + 1e-4)

/**
 * OKLCH → `#rrggbb`, gamut-mapped by reducing chroma at fixed lightness and
 * hue (binary search), the CSS Color 4 approach without the ΔE shortcut.
 */
export function oklchToHex({ l, c, h }: Oklch): string {
  const L = Math.max(0, Math.min(1, l))
  const rad = (h * Math.PI) / 180
  const at = (chroma: number) => oklabToLinear(L, chroma * Math.cos(rad), chroma * Math.sin(rad))
  let rgb = at(c)
  if (!inGamut(rgb)) {
    let lo = 0
    let hi = c
    for (let i = 0; i < 24; i++) {
      const mid = (lo + hi) / 2
      if (inGamut(at(mid))) lo = mid
      else hi = mid
    }
    rgb = at(lo)
  }
  return toHex({
    r: fromLinear(Math.max(0, Math.min(1, rgb[0]))),
    g: fromLinear(Math.max(0, Math.min(1, rgb[1]))),
    b: fromLinear(Math.max(0, Math.min(1, rgb[2]))),
  })
}

/** Mix two colors in OKLab, `t` 0 → a, 1 → b. */
export function mixOklab(a: string, b: string, t: number): string {
  const x = hexToOklab(a)
  const y = hexToOklab(b)
  const L = x.L + (y.L - x.L) * t
  const A = x.a + (y.a - x.a) * t
  const B = x.b + (y.b - x.b) * t
  const c = Math.hypot(A, B)
  let h = (Math.atan2(B, A) * 180) / Math.PI
  if (h < 0) h += 360
  return oklchToHex({ l: L, c, h })
}

/** `effects.fill = "gradient"` stops (crates/scootui/src/effects.rs:92-93). */
export function gradientStops(surface: string): [string, string] {
  return luminance(surface) < 0.5
    ? [mix(surface, "#ffffff", 26), surface]
    : [surface, mix(surface, "#000000", 20)]
}
