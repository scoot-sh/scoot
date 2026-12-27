// The aspect matrix: one scene baked at several output shapes, and the
// rule that picks which bake an output shows.
//
// A scene's `outputs.aspects` lists the shapes it is baked at, the first
// being the base file's own (wallpaper.webp at 16:9); each other is baked
// beside it as wallpaper.<W>x<H>.webp, and beside each variant as
// wallpaper.<variant>.<W>x<H>.webp. look.toml's `[wallpaper] aspects`
// names the same list ("16:9,16:10,21:9,9:16"), and scootbg shows each
// output the nearest.
//
// The rule is shared with scootbg (crates/scootbg/src/aspect.rs), and both
// test it against one file of cases (lab/tests/fixtures/wallpaper-aspects.json):
// an output shows the listed aspect with the smallest max(r, a) / min(r, a)
// of its ratio r and the aspect's a, compared exactly in integers; on a tie
// the one listed first; an output with no size takes the first. Pure.

export interface Aspect {
  w: number
  h: number
}

/** The most aspects one list takes; the largest side. */
export const ASPECT_LIMITS = { aspects: 8, side: 100 } as const

/** The aspects a scene names when it names none: the base alone. */
export const DEFAULT_ASPECTS = ["16:9"] as const

/** The aspects the shipped looks bake at, the base's first. */
export const SHIPPED_ASPECTS = ["16:9", "16:10", "21:9", "9:16"] as const

/** "W:H" as text. */
export const aspectText = (a: Aspect) => `${a.w}:${a.h}`

/** The tag in a file name: "21x9". */
export const aspectTag = (a: Aspect) => `${a.w}x${a.h}`

/**
 * `aspects` parsed, or why not (scootbg's grammar): comma-separated W:H,
 * each side 1 to 100, spaces around an entry allowed, 2 to 8, no two of one
 * shape. `minimum` is 1 for a scene's own list, which may name the base alone.
 */
export function parseAspects(text: string, minimum = 2): { aspects: Aspect[] } | { error: string } {
  if (text.trim() === "") return { error: "`aspects` is empty: list the image's own aspect first, then the others, as W:H" }
  const entries = text.split(",")
  if (entries.length > ASPECT_LIMITS.aspects) return { error: `\`aspects\` lists ${entries.length}; at most ${ASPECT_LIMITS.aspects} are taken` }
  const out: Aspect[] = []
  for (const [i, raw] of entries.entries()) {
    const entry = raw.replace(/^ +| +$/g, "")
    const m = /^([0-9]{1,3}):([0-9]{1,3})$/.exec(entry)
    if (!m) return { error: `\`aspects\` entry ${i + 1} is "${entry}", not W:H (such as 21:9)` }
    const a = { w: Number(m[1]), h: Number(m[2]) }
    if (a.w < 1 || a.h < 1 || a.w > ASPECT_LIMITS.side || a.h > ASPECT_LIMITS.side) return { error: `\`aspects\` entry ${i + 1} is "${entry}": each side is 1 to ${ASPECT_LIMITS.side}` }
    const same = out.findIndex((o) => o.w * a.h === a.w * o.h)
    if (same >= 0) return { error: `\`aspects\` entries ${same + 1} and ${i + 1} are the same shape; one of them would never show` }
    out.push(a)
  }
  if (out.length < minimum) return { error: "`aspects` needs at least two: the image's own aspect first, then each other file's" }
  return { aspects: out }
}

/** The index of the aspect an output of `w` x `h` shows (the shared rule). */
export function nearestAspect(list: readonly Aspect[], w: number, h: number): number {
  if (!(w > 0) || !(h > 0) || !list.length) return 0
  let best = 0
  let bn = 0n
  let bd = 0n
  list.forEach((a, i) => {
    const x = BigInt(w) * BigInt(a.h)
    const y = BigInt(h) * BigInt(a.w)
    const n = x > y ? x : y
    const d = x > y ? y : x
    if (i === 0 || n * bd < bn * d) {
      best = i
      bn = n
      bd = d
    }
  })
  return best
}

/** The file beside `image` for `a`: `.<W>x<H>` before the name's extension (scootbg's file_for). */
export function aspectFile(image: string, a: Aspect): string {
  const nameAt = image.lastIndexOf("/") + 1
  const dot = image.slice(nameAt).lastIndexOf(".")
  const tag = `.${aspectTag(a)}`
  if (dot <= 0) return `${image}${tag}`
  const at = nameAt + dot
  return `${image.slice(0, at)}${tag}${image.slice(at)}`
}

/**
 * The size an aspect is baked at: about 1.33x a common panel of that shape
 * (2560x1440 for 16:9, 2560x1600, 3440x1440, 1440x2560), else 1440 on the
 * short side.
 */
export function bakeSize(a: Aspect): [number, number] {
  const named: Record<string, [number, number]> = { "16:9": [2560, 1440], "16:10": [2560, 1600], "21:9": [3440, 1440], "9:16": [1440, 2560] }
  const hit = named[aspectText(a)]
  if (hit) return hit
  const even = (n: number) => Math.max(2, 2 * Math.round(n / 2))
  return a.w >= a.h ? [even((1440 * a.w) / a.h), 1440] : [1440, even((1440 * a.h) / a.w)]
}

/** The design-space geometry an aspect is checked at: 1920 wide (render.ts DESIGN_W), height by its shape. */
export function checkSize(a: Aspect): [number, number] {
  return [1920, Math.round((1920 * a.h) / a.w)]
}
