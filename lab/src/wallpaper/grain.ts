// Film grain as scootbg gets it: baked into the WebP at rasterize time as
// triangular noise from a fixed-seed LCG (also the dither that stops soft
// gradients banding), so the same scene always gives the same file.
// scripts/wallpapers.cjs runs the same loop inside the browser page it
// rasterizes in; keep the two identical.

/** The grain generator's first state. */
export const GRAIN_SEED = 0x9e3779b9

/**
 * Add `grain` (0..0.2) to RGBA pixels in place. `seed` continues an earlier
 * call (its return value), so an image can be grained a strip at a time
 * with the same result as all at once.
 */
export function addGrainPixels(d: Uint8ClampedArray, grain: number, start: number = GRAIN_SEED): number {
  if (!(grain > 0)) return start
  let seed = start
  const rnd = () => (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 4294967296
  const amp = grain * 100
  for (let i = 0; i < d.length; i += 4) {
    const n = (rnd() + rnd() - 1) * amp
    d[i] = d[i]! + n
    d[i + 1] = d[i + 1]! + n
    d[i + 2] = d[i + 2]! + n
  }
  return seed
}

/** A short stable hash of any JSON value (FNV-1a, 8 hex digits): names a scene's wallpaper file. */
export function sceneHash(value: unknown): string {
  let h = 0x811c9dc5
  const s = JSON.stringify(value)
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i)
    h = Math.imul(h, 0x01000193) >>> 0
  }
  return h.toString(16).padStart(8, "0")
}

/** The file name a scene rasterizes to. */
export const sceneFile = (spec: unknown) => `wallpaper-${sceneHash(spec)}.webp`
