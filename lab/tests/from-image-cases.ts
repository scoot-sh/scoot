// The `--from-image` parity cases: which pixel map, which polarity. Shared by
// the fixture writer (scripts/from-image-fixtures.mjs), the port's test
// (from-image.test.ts) and the parity check against the binary.

/** A pixel map of `w` × `h` from `f(x, y)`. */
function ppm(w: number, h: number, f: (x: number, y: number) => [number, number, number]): Uint8Array {
  const head = new TextEncoder().encode(`P6\n${w} ${h}\n255\n`)
  const out = new Uint8Array(head.length + w * h * 3)
  out.set(head)
  let o = head.length
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++) {
      const [r, g, b] = f(x, y)
      out[o++] = r
      out[o++] = g
      out[o++] = b
    }
  return out
}

/** xorshift32, the same bytes every run. */
function noise(seed: number) {
  let s = seed >>> 0
  return () => {
    s ^= s << 13
    s >>>= 0
    s ^= s >>> 17
    s ^= s << 5
    s >>>= 0
    return s >>> 24
  }
}

/** Pixel maps made in code, written by the fixture script. */
export const SYNTHETIC: Record<string, () => Uint8Array> = {
  gray: () => ppm(32, 18, () => [128, 128, 128]),
  black: () => ppm(16, 9, () => [0, 0, 0]),
  white: () => ppm(16, 9, () => [255, 255, 255]),
  "one-pixel": () => ppm(1, 1, () => [200, 42, 90]),
  "two-color": () => ppm(64, 36, (_, y) => (y >= 20 && y < 25 ? [240, 120, 30] : [30, 36, 48])),
  noise: () => {
    const r = noise(99)
    return ppm(96, 54, () => [r(), r(), r()])
  },
  "busy-bar": () => ppm(128, 72, (x, y) => (y < 3 && x % 2 === 0 ? [250, 250, 250] : [20, 40, 70])),
}

export interface Case {
  name: string
  pixels: string
  polarity?: "dark" | "light"
}

export const CASES: Case[] = [
  // Real images, sampled by `scootbg sample-image`: the wallpapers of three
  // looks retired in 0.8 and afterglow's, rendered by scripts/wallpapers.cjs.
  { name: "moonrise", pixels: "moonrise.ppm" },
  { name: "music-desk", pixels: "music-desk.ppm" },
  { name: "music-desk-dark", pixels: "music-desk.ppm", polarity: "dark" },
  { name: "radial-burst", pixels: "radial-burst.ppm" },
  { name: "afterglow", pixels: "afterglow.ppm" },
  { name: "afterglow-light", pixels: "afterglow.ppm", polarity: "light" },
  // Adversarial ones.
  { name: "gray", pixels: "gray.ppm" },
  { name: "black", pixels: "black.ppm" },
  { name: "white", pixels: "white.ppm" },
  { name: "white-dark", pixels: "white.ppm", polarity: "dark" },
  { name: "one-pixel", pixels: "one-pixel.ppm" },
  { name: "two-color", pixels: "two-color.ppm" },
  { name: "noise", pixels: "noise.ppm" },
  { name: "noise-light", pixels: "noise.ppm", polarity: "light" },
  { name: "busy-bar", pixels: "busy-bar.ppm" },
]
