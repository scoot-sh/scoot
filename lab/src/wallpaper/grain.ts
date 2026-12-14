// Film grain as scootbg gets it: baked into the WebP at rasterize time as
// triangular noise from a fixed-seed LCG (also the dither that stops soft
// gradients banding), so the same scene always gives the same file.
// scripts/bake.cjs (rasterize) runs the same loop inside the browser page it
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

/**
 * JSON text with every object's keys sorted (code-unit order) at every depth,
 * so two values that differ only in key order are one text. Otherwise as
 * JSON.stringify: an undefined, function or symbol property is left out (null
 * in an array), a non-finite number is null, a `toJSON` method is honored.
 */
export function canonicalJson(value: unknown): string {
  if (value !== null && typeof value === "object" && typeof (value as { toJSON?: unknown }).toJSON === "function") value = (value as { toJSON: () => unknown }).toJSON()
  if (value === null || typeof value !== "object") {
    // undefined, a function or a symbol stringifies to undefined: the callers below drop or null it.
    return JSON.stringify(value) ?? "null"
  }
  if (Array.isArray(value)) return `[${value.map(canonicalJson).join(",")}]`
  const parts: string[] = []
  for (const k of Object.keys(value).sort()) {
    const v = (value as Record<string, unknown>)[k]
    if (v === undefined || typeof v === "function" || typeof v === "symbol") continue
    parts.push(`${JSON.stringify(k)}:${canonicalJson(v)}`)
  }
  return `{${parts.join(",")}}`
}

const fnv = (s: string) => {
  let h = 0x811c9dc5
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i)
    h = Math.imul(h, 0x01000193) >>> 0
  }
  return h.toString(16).padStart(8, "0")
}

/**
 * A short stable hash of any JSON value (FNV-1a over its canonical JSON, 8
 * hex digits): names a scene's wallpaper file and keys the bitmap caches.
 * Key order never matters (canonicalJson), so the same scene written two
 * ways is one file.
 */
export function sceneHash(value: unknown): string {
  return fnv(canonicalJson(value))
}

/**
 * The hash before key order was canonical (FNV-1a over JSON.stringify): only
 * to recognize a `wallpaper-<hash>.webp` name a look saved or exported then
 * (spec.ts legacySpecFile). Never use it for a new name or key.
 */
export function legacySceneHash(value: unknown): string {
  return fnv(JSON.stringify(value) ?? "null")
}
