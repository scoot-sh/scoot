// CIEDE2000 color difference (ΔE00), for comparing a re-baked wallpaper with
// the shipped one across browser builds (lab/scripts/verify-bakes.cjs): sRGB
// (D65) to CIELAB, then the formula as Sharma, Wu and Dalal write it ("The
// CIEDE2000 Color-Difference Formula: Implementation Notes, Supplementary
// Test Data, and Mathematical Observations", Color Research & Application
// 30(1), 2005), with kL = kC = kH = 1. Pure and DOM-free.

// sRGB channel byte to linear light, once per byte value.
const LINEAR = new Float64Array(256)
for (let i = 0; i < 256; i++) {
  const c = i / 255
  LINEAR[i] = c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
}

// D65 reference white (the sRGB matrix's own white, Y = 1).
const XN = 0.4124564 + 0.3575761 + 0.1804375
const ZN = 0.0193339 + 0.119192 + 0.9503041
const EPS = 216 / 24389
const KAPPA = 24389 / 27
const fLab = (t: number) => (t > EPS ? Math.cbrt(t) : (KAPPA * t + 16) / 116)

/** CIELAB (D65) of an sRGB byte triple, written to `out` at `o` (L, a, b): no allocation. */
export function rgbToLab(r: number, g: number, b: number, out: Float64Array | number[], o = 0): void {
  const R = LINEAR[r & 255]!
  const G = LINEAR[g & 255]!
  const B = LINEAR[b & 255]!
  const fx = fLab((0.4124564 * R + 0.3575761 * G + 0.1804375 * B) / XN)
  const fy = fLab(0.2126729 * R + 0.7151522 * G + 0.072175 * B)
  const fz = fLab((0.0193339 * R + 0.119192 * G + 0.9503041 * B) / ZN)
  out[o] = 116 * fy - 16
  out[o + 1] = 500 * (fx - fy)
  out[o + 2] = 200 * (fy - fz)
}

const DEG = Math.PI / 180
const POW25_7 = 25 ** 7

/** CIEDE2000 between two CIELAB colors, given as scalars (no allocation). */
export function ciede2000(L1: number, a1: number, b1: number, L2: number, a2: number, b2: number): number {
  const C1 = Math.hypot(a1, b1)
  const C2 = Math.hypot(a2, b2)
  const Cbar7 = ((C1 + C2) / 2) ** 7
  const G = 0.5 * (1 - Math.sqrt(Cbar7 / (Cbar7 + POW25_7)))
  const a1p = (1 + G) * a1
  const a2p = (1 + G) * a2
  const C1p = Math.hypot(a1p, b1)
  const C2p = Math.hypot(a2p, b2)
  const hue = (b: number, ap: number) => {
    if (b === 0 && ap === 0) return 0
    const h = Math.atan2(b, ap) / DEG
    return h < 0 ? h + 360 : h
  }
  const h1p = hue(b1, a1p)
  const h2p = hue(b2, a2p)
  const dLp = L2 - L1
  const dCp = C2p - C1p
  let dhp = 0
  if (C1p * C2p !== 0) {
    dhp = h2p - h1p
    if (dhp > 180) dhp -= 360
    else if (dhp < -180) dhp += 360
  }
  const dHp = 2 * Math.sqrt(C1p * C2p) * Math.sin((dhp / 2) * DEG)
  const Lbarp = (L1 + L2) / 2
  const Cbarp = (C1p + C2p) / 2
  let hbarp = h1p + h2p
  if (C1p * C2p !== 0) {
    if (Math.abs(h1p - h2p) <= 180) hbarp /= 2
    else hbarp = h1p + h2p < 360 ? (h1p + h2p + 360) / 2 : (h1p + h2p - 360) / 2
  }
  const T = 1 - 0.17 * Math.cos((hbarp - 30) * DEG) + 0.24 * Math.cos(2 * hbarp * DEG) + 0.32 * Math.cos((3 * hbarp + 6) * DEG) - 0.2 * Math.cos((4 * hbarp - 63) * DEG)
  const dTheta = 30 * Math.exp(-(((hbarp - 275) / 25) ** 2))
  const Cbarp7 = Cbarp ** 7
  const RC = 2 * Math.sqrt(Cbarp7 / (Cbarp7 + POW25_7))
  const l50 = (Lbarp - 50) ** 2
  const SL = 1 + (0.015 * l50) / Math.sqrt(20 + l50)
  const SC = 1 + 0.045 * Cbarp
  const SH = 1 + 0.015 * Cbarp * T
  const RT = -Math.sin(2 * dTheta * DEG) * RC
  const l = dLp / SL
  const c = dCp / SC
  const h = dHp / SH
  return Math.sqrt(l * l + c * c + h * h + RT * c * h)
}
