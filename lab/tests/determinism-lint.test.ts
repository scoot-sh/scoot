// The wallpaper generator draws the same pixels for the same scene: nothing
// under src/wallpaper/ (or the scene library) may read a clock or an unseeded
// random source, except the timing guards listed here, which only measure or
// stop a draw and never feed a pixel. A new use fails with its file and line.
import { readdirSync, readFileSync, statSync } from "node:fs"
import { join, relative, resolve } from "node:path"
import { describe, expect, it } from "vitest"

const LAB = resolve(__dirname, "..")
const ROOTS = ["src/wallpaper", "src/scenes"]

/** What a render must not read: an unseeded random source or a clock. */
const BANNED: { name: string; re: RegExp }[] = [
  { name: "Math.random", re: /\bMath\.random\b/g },
  { name: "Date", re: /\bDate\b/g },
  { name: "performance.now", re: /\bperformance\.now\b/g },
  { name: "crypto.getRandomValues", re: /\bgetRandomValues\b/g },
]

/** Uses that only time or stop a draw, by file and name, with the exact count and why. */
const ALLOWED: { file: string; name: string; count: number; reason: string }[] = [
  { file: "src/wallpaper/gl/draw.ts", name: "performance.now", count: 4, reason: "times the blocking GL draw and the first compile for the raster ceiling; the result is a duration, never an input to the job" },
  { file: "src/wallpaper/render.ts", name: "performance.now", count: 1, reason: "RENDER_LIMITS.ms: the renderer's time guard stops a runaway render with an error, it never changes what a finished render draws" },
  { file: "src/wallpaper/render.ts", name: "Date", count: 1, reason: "the same time guard's fallback clock where `performance` is missing" },
]

function files(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const p = join(dir, name)
    return statSync(p).isDirectory() ? files(p) : /\.(ts|vue|js|json)$/.test(name) ? [p] : []
  })
}

/**
 * The source with comments blanked out (strings kept, so a banned name inside
 * a string still counts): prose may say "no Math.random", code may not. Line
 * breaks survive, so a hit's line number is the file's.
 */
function stripComments(src: string): string {
  return src.replace(/("(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'|`(?:\\.|[^`\\])*`)|\/\/[^\n]*|\/\*[\s\S]*?\*\//g, (m, str: string | undefined) => (str !== undefined ? m : m.replace(/[^\n]/g, " ")))
}

function hits(): Map<string, { line: number; text: string }[]> {
  const out = new Map<string, { line: number; text: string }[]>()
  for (const root of ROOTS)
    for (const path of files(join(LAB, root))) {
      const raw = readFileSync(path, "utf8")
      const code = stripComments(raw)
      const rel = relative(LAB, path)
      for (const { name, re } of BANNED)
        for (const m of code.matchAll(re)) {
          const line = code.slice(0, m.index).split("\n").length
          const key = `${rel}\0${name}`
          if (!out.has(key)) out.set(key, [])
          out.get(key)!.push({ line, text: raw.split("\n")[line - 1]!.trim() })
        }
    }
  return out
}

describe("the wallpaper generator reads no clock and no unseeded random", () => {
  it("strips comments but keeps strings and line numbers", () => {
    expect(stripComments('a // Math.random\nb /* Date\n */ "Date" `x // y`')).toBe(`a${" ".repeat(15)}\nb${" ".repeat(8)}\n${" ".repeat(4)}"Date" \`x // y\``)
  })
  it("outside the listed timing guards", () => {
    const found = hits()
    const problems: string[] = []
    for (const [key, at] of found) {
      const [file, name] = key.split("\0") as [string, string]
      const allow = ALLOWED.find((a) => a.file === file && a.name === name)
      if (!allow) problems.push(...at.map((h) => `${file}:${h.line}: ${name} (${h.text}): use the scene's seeded rng (svg.ts rng) and no clock in a render path`))
      else if (at.length !== allow.count)
        problems.push(`${file}: ${at.length} uses of ${name}, the allow-list has ${allow.count} (${allow.reason}); a new one must be a timing guard, added to ALLOWED with its reason`)
    }
    for (const a of ALLOWED) if (!found.has(`${a.file}\0${a.name}`)) problems.push(`${a.file}: the allowed ${a.name} is gone; drop it from ALLOWED`)
    expect(problems).toEqual([])
  })
  it("has every allowed guard explained", () => {
    for (const a of ALLOWED) expect(a.reason.length, `${a.file} ${a.name}`).toBeGreaterThan(20)
  })
})
