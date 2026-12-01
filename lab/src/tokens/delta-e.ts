// CIELAB (D65) and the CIEDE2000 color difference, for judging how far a
// picture's colors sit from a look's palette. ΔE00 about 1 is a just
// noticeable difference; past about 10 two colors read as different
// colors. Pure float math, no allocation per call beyond what the caller
// passes in.

/** sRGB byte to linear light, by table (256 entries, built once). */
const LINEAR = (() => {
  const t = new Float64Array(256)
  for (let i = 0; i < 256; i++) {
    const s = i / 255
    t[i] = s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4
  }
  return t
})()

// D65 reference white: the row sums of the sRGB to XYZ matrix below, so
// sRGB white lands exactly on a = b = 0.
const XN = 0.95047
const YN = 1
const ZN = 1.08882 // 0.0193339 + 0.119192 + 0.9503041 = 1.088820
const EPS = 216 / 24389
const KAPPA = 24389 / 27
const f = (t: number) => (t > EPS ? Math.cbrt(t) : (KAPPA * t + 16) / 116)

/** CIELAB of an sRGB byte triple, written to `out` at `o` (L, a, b). */
export function rgbToLab(r: number, g: number, b: number, out: Float64Array | number[], o = 0): void {
  const lr = LINEAR[r & 255]!
  const lg = LINEAR[g & 255]!
  const lb = LINEAR[b & 255]!
  const fx = f((0.4124564 * lr + 0.3575761 * lg + 0.1804375 * lb) / XN)
  const fy = f((0.2126729 * lr + 0.7151522 * lg + 0.072175 * lb) / YN)
  const fz = f((0.0193339 * lr + 0.119192 * lg + 0.9503041 * lb) / ZN)
  out[o] = 116 * fy - 16
  out[o + 1] = 500 * (fx - fy)
  out[o + 2] = 200 * (fy - fz)
}

/**
 * CIELAB of an OKLab color, written to `out` at `o`. Linear light is
 * clamped to the sRGB gamut first (a mix of two in-gamut colors can step
 * just outside it; the palette's own mixes are gamut-mapped too).
 */
export function oklabToLab(L: number, a: number, b: number, out: Float64Array | number[], o = 0): void {
  const l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3
  const m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3
  const s = (L - 0.0894841775 * a - 1.291485548 * b) ** 3
  const clamp = (v: number) => (v < 0 ? 0 : v > 1 ? 1 : v)
  const lr = clamp(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s)
  const lg = clamp(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s)
  const lb = clamp(-0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s)
  const fx = f((0.4124564 * lr + 0.3575761 * lg + 0.1804375 * lb) / XN)
  const fy = f((0.2126729 * lr + 0.7151522 * lg + 0.072175 * lb) / YN)
  const fz = f((0.0193339 * lr + 0.119192 * lg + 0.9503041 * lb) / ZN)
  out[o] = 116 * fy - 16
  out[o + 1] = 500 * (fx - fy)
  out[o + 2] = 200 * (fy - fz)
}

/** CIELAB of `#rrggbb`. */
export function hexToLab(hex: string): [number, number, number] {
  const n = parseInt(hex.slice(1, 7), 16)
  const out: [number, number, number] = [0, 0, 0]
  rgbToLab((n >> 16) & 255, (n >> 8) & 255, n & 255, out)
  return out
}

const DEG = Math.PI / 180
const P25_7 = 25 ** 7

/** Hue angle in degrees, 0 to 360 (0 for a neutral). */
const hueOf = (b: number, a: number) => {
  if (a === 0 && b === 0) return 0
  const h = Math.atan2(b, a) / DEG
  return h < 0 ? h + 360 : h
}

/**
 * CIEDE2000 between two CIELAB colors (kL = kC = kH = 1), as Sharma, Wu
 * and Dalal give it ("The CIEDE2000 Color-Difference Formula:
 * Implementation Notes", 2005).
 */
export function ciede2000(l1: number, a1: number, b1: number, l2: number, a2: number, b2: number): number {
  const c1 = Math.hypot(a1, b1)
  const c2 = Math.hypot(a2, b2)
  const cBar7 = ((c1 + c2) / 2) ** 7
  const g = 0.5 * (1 - Math.sqrt(cBar7 / (cBar7 + P25_7)))
  const ap1 = (1 + g) * a1
  const ap2 = (1 + g) * a2
  const cp1 = Math.hypot(ap1, b1)
  const cp2 = Math.hypot(ap2, b2)
  const hp1 = hueOf(b1, ap1)
  const hp2 = hueOf(b2, ap2)
  const dL = l2 - l1
  const dC = cp2 - cp1
  let dh = 0
  if (cp1 * cp2 !== 0) {
    dh = hp2 - hp1
    if (dh > 180) dh -= 360
    else if (dh < -180) dh += 360
  }
  const dH = 2 * Math.sqrt(cp1 * cp2) * Math.sin((dh / 2) * DEG)
  const lBar = (l1 + l2) / 2
  const cpBar = (cp1 + cp2) / 2
  let hBar = hp1 + hp2
  if (cp1 * cp2 !== 0) {
    if (Math.abs(hp1 - hp2) <= 180) hBar = (hp1 + hp2) / 2
    else hBar = hp1 + hp2 < 360 ? (hp1 + hp2 + 360) / 2 : (hp1 + hp2 - 360) / 2
  }
  const t = 1 - 0.17 * Math.cos((hBar - 30) * DEG) + 0.24 * Math.cos(2 * hBar * DEG) + 0.32 * Math.cos((3 * hBar + 6) * DEG) - 0.2 * Math.cos((4 * hBar - 63) * DEG)
  const dTheta = 30 * Math.exp(-(((hBar - 275) / 25) ** 2))
  const cpBar7 = cpBar ** 7
  const rC = 2 * Math.sqrt(cpBar7 / (cpBar7 + P25_7))
  const l50 = (lBar - 50) ** 2
  const sL = 1 + (0.015 * l50) / Math.sqrt(20 + l50)
  const sC = 1 + 0.045 * cpBar
  const sH = 1 + 0.015 * cpBar * t
  const rT = -Math.sin(2 * dTheta * DEG) * rC
  const xl = dL / sL
  const xc = dC / sC
  const xh = dH / sH
  return Math.sqrt(xl * xl + xc * xc + xh * xh + rT * xc * xh)
}

/** CIEDE2000 between two `#rrggbb` colors. */
export function deltaE2000(x: string, y: string): number {
  const p = hexToLab(x)
  const q = hexToLab(y)
  return ciede2000(p[0], p[1], p[2], q[0], q[1], q[2])
}
