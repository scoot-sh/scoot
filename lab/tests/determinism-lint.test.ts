// The wallpaper generator draws the same pixels for the same scene: nothing
// under src/wallpaper/ (or the GL determinism scenes, or the color math the
// generator mixes through, src/tokens/color.ts) may read a clock or an
// unseeded random source, except the timing guards listed here, which only
// measure or stop a draw and never feed a pixel. Checked on the syntax tree
// (TypeScript's parser), so comments and strings never count and spellings
// such as `Math["random"]`, `performance?.now`, destructuring from `Math` or
// an alias of it do. A new use fails with its file and line.
import { readdirSync, readFileSync, statSync } from "node:fs"
import { join, relative, resolve } from "node:path"
import ts from "typescript"
import { describe, expect, it } from "vitest"

const LAB = resolve(__dirname, "..")
const ROOTS = ["src/wallpaper", "scripts/gl-determinism-scenes.ts", "src/tokens/color.ts"]

/** Uses that only time or stop a draw, by file and name, with the exact count and why. */
const ALLOWED: { file: string; name: string; count: number; reason: string }[] = [
  { file: "src/wallpaper/gl/draw.ts", name: "performance.now", count: 8, reason: "times the blocking GL draws (a color job, and a G-buffer ID job) and their first compiles for the raster ceiling; the result is a duration, never an input to the job" },
  { file: "src/wallpaper/chain/run.ts", name: "performance.now", count: 8, reason: "times the style chain (its first compile, its passes, the canvas read and write) for the raster ceiling and style-check.cjs; the result is a duration, never an input to the chain" },
  { file: "src/wallpaper/render.ts", name: "performance.now", count: 1, reason: "RENDER_LIMITS.ms: the renderer's time guard stops a runaway render with an error, it never changes what a finished render draws" },
  { file: "src/wallpaper/render.ts", name: "Date", count: 1, reason: "the same time guard's fallback clock where `performance` is missing" },
]

/** Globals whose members are banned. Date is banned whole. */
const BANNED_MEMBERS = new Map<string, string[]>([
  ["Math", ["random"]],
  ["performance", ["now"]],
  ["crypto", ["getRandomValues", "randomUUID"]],
])
/** Members banned on any object (crypto reached another way: globalThis.crypto, self.crypto). */
const ANYWHERE = new Set(["getRandomValues", "randomUUID"])

interface Hit {
  name: string
  line: number
}

/** The name a member access reads, if it is a plain or string-literal key. */
function memberName(n: ts.PropertyAccessExpression | ts.ElementAccessExpression): string | null {
  if (ts.isPropertyAccessExpression(n)) return n.name.text
  const a = n.argumentExpression
  return ts.isStringLiteralLike(a) ? a.text : null
}

/** The last name of an expression: `Math` for `Math` and for `globalThis.Math`. */
function lastName(e: ts.Expression): string | null {
  if (ts.isIdentifier(e)) return e.text
  if (ts.isPropertyAccessExpression(e) || ts.isElementAccessExpression(e)) return memberName(e)
  return null
}

const inType = (n: ts.Node): boolean => {
  for (let p: ts.Node | undefined = n.parent; p; p = p.parent) if (ts.isTypeNode(p)) return true
  return false
}

/** Whether an identifier is a key (`o.Date`, `{ Date: 1 }`, `{ random: r } = x`) rather than a read of the global. */
function isKey(n: ts.Identifier): boolean {
  const p = n.parent
  if (ts.isPropertyAccessExpression(p) && p.name === n) return true
  if ((ts.isPropertyAssignment(p) || ts.isMethodDeclaration(p) || ts.isPropertyDeclaration(p) || ts.isPropertySignature(p)) && p.name === n) return true
  if (ts.isBindingElement(p) && p.propertyName === n) return true
  return false
}

/** Every clock or unseeded-random read in a source text. */
function scan(text: string, file = "x.ts"): Hit[] {
  const sf = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true, ts.ScriptKind.TS)
  const hits: Hit[] = []
  const at = (n: ts.Node, name: string) => hits.push({ name, line: sf.getLineAndCharacterOfPosition(n.getStart(sf)).line + 1 })
  const visit = (n: ts.Node) => {
    if (ts.isPropertyAccessExpression(n) || ts.isElementAccessExpression(n)) {
      const name = memberName(n)
      const owner = lastName(n.expression)
      if (name && owner && BANNED_MEMBERS.get(owner)?.includes(name)) at(n, `${owner}.${name}`)
      else if (name && ANYWHERE.has(name)) at(n, `crypto.${name}`)
    }
    // const { random } = Math, const { now: t } = performance
    if (ts.isVariableDeclaration(n) && n.initializer && ts.isObjectBindingPattern(n.name)) {
      const owner = lastName(n.initializer)
      for (const el of n.name.elements) {
        const key = el.propertyName && ts.isIdentifier(el.propertyName) ? el.propertyName.text : ts.isIdentifier(el.name) ? el.name.text : null
        if (owner && key && BANNED_MEMBERS.get(owner)?.includes(key)) at(el, `${owner}.${key}`)
      }
    }
    if (ts.isIdentifier(n) && !inType(n) && !isKey(n)) {
      const p = n.parent
      if (n.text === "Date") at(n, "Date")
      else if (BANNED_MEMBERS.has(n.text)) {
        // An alias (const M = Math; f(performance)) would hide every use after it.
        const reads = (ts.isPropertyAccessExpression(p) || ts.isElementAccessExpression(p)) && p.expression === n
        const destructured = ts.isVariableDeclaration(p) && p.initializer === n && ts.isObjectBindingPattern(p.name)
        if (!reads && !destructured && !ts.isTypeOfExpression(p)) at(n, `${n.text} (aliased)`)
      }
    }
    ts.forEachChild(n, visit)
  }
  visit(sf)
  return hits
}

function files(path: string): string[] {
  if (!statSync(path).isDirectory()) return /\.(ts|js)$/.test(path) ? [path] : []
  return readdirSync(path).flatMap((name) => files(join(path, name)))
}

describe("the determinism lint", () => {
  it("catches every spelling of a clock or an unseeded random read", () => {
    const names = (src: string) => scan(src).map((h) => h.name)
    expect(names("Math.random()")).toEqual(["Math.random"])
    expect(names('Math["random"]()')).toEqual(["Math.random"])
    expect(names("globalThis.Math.random()")).toEqual(["Math.random"])
    expect(names("const { random } = Math")).toEqual(["Math.random"])
    expect(names("const { random: r } = Math")).toEqual(["Math.random"])
    expect(names("const M = Math")).toEqual(["Math (aliased)"])
    expect(names("performance?.now()")).toEqual(["performance.now"])
    expect(names("const { now } = performance")).toEqual(["performance.now"])
    expect(names("crypto.randomUUID()")).toEqual(["crypto.randomUUID"])
    expect(names("globalThis.crypto.getRandomValues(a)")).toEqual(["crypto.getRandomValues"])
    expect(names("new Date()")).toEqual(["Date"])
    expect(names("Date.now()")).toEqual(["Date"])
  })
  it("leaves comments, strings, other objects' members, typeof checks and types alone", () => {
    expect(scan('// Math.random()\n/* Date */ const s = "Math.random() performance.now()"')).toEqual([])
    expect(scan("x.random(); y.now(); const { random } = rng; Math.floor(1); Math.imul(2, 3)")).toEqual([])
    expect(scan('const ok = typeof performance !== "undefined"; let d: Date | null = null; const o = { Date: 1 }; o.Date')).toEqual([])
  })
  it("reports the line of a hit", () => {
    expect(scan("const a = 1\n\nconst b = Math.random()")).toEqual([{ name: "Math.random", line: 3 }])
  })
  it("finds none in the generator outside the listed timing guards", () => {
    const found = new Map<string, number[]>()
    for (const root of ROOTS)
      for (const path of files(join(LAB, root))) {
        const rel = relative(LAB, path)
        for (const h of scan(readFileSync(path, "utf8"), path)) {
          const key = `${rel}\0${h.name}`
          found.set(key, [...(found.get(key) ?? []), h.line])
        }
      }
    const problems: string[] = []
    for (const [key, lines] of found) {
      const [file, name] = key.split("\0") as [string, string]
      const allow = ALLOWED.find((a) => a.file === file && a.name === name)
      if (!allow) problems.push(...lines.map((l) => `${file}:${l}: ${name}: use the scene's seeded rng (svg.ts rng) and no clock in a render path`))
      else if (lines.length !== allow.count)
        problems.push(`${file}: ${lines.length} uses of ${name} (lines ${lines.join(", ")}), the allow-list has ${allow.count} (${allow.reason}); a new one must be a timing guard, added to ALLOWED with its reason`)
    }
    for (const a of ALLOWED) if (!found.has(`${a.file}\0${a.name}`)) problems.push(`${a.file}: the allowed ${a.name} is gone; drop it from ALLOWED`)
    expect(problems).toEqual([])
  })
  it("has every allowed guard explained", () => {
    for (const a of ALLOWED) expect(a.reason.length, `${a.file} ${a.name}`).toBeGreaterThan(20)
  })
})
