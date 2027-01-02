// The letters scoot draws itself where it loads no fonts
// (src/scoot/strokes.blood): lines and parts of circles, in tenths of a
// unit, y up from the line. Read from the text the program itself draws
// from, so the two cannot drift.

const files = import.meta.glob("../../../src/scoot/strokes.blood", { query: "?raw", import: "default", eager: true }) as Record<string, string>

/** How far a space moves the pen (BLANK). */
const BLANK = 5

interface Sign {
  wide: number
  /** An SVG path of the strokes, y down from the line. */
  path: string
}

const r2 = (v: number) => Math.round(v * 1000) / 1000

function arc(cx: number, cy: number, r: number, from: number, to: number): string {
  const at = (degrees: number) => {
    const a = (degrees * Math.PI) / 180
    return `${r2(cx + r * Math.cos(a))} ${r2(-cy - r * Math.sin(a))}`
  }
  // SVG draws no arc that ends where it starts, so each goes in two halves.
  const half = (from + to) / 2
  return `M${at(from)}A${r} ${r} 0 0 0 ${at(half)}A${r} ${r} 0 0 0 ${at(to)}`
}

/** The signs of a `strokes.blood`. */
export function readSigns(source: string): Map<string, Sign> {
  const table = /const TABLE: str = """\n([\s\S]*?)"""/.exec(source)?.[1] ?? ""
  const signs = new Map<string, Sign>()
  for (const row of table.split("\n")) {
    const words = row.trim().split(/\s+/)
    if (words.length < 2) continue
    const n = (i: number) => Number(words[i]) / 10
    let path = ""
    for (let at = 2; at < words.length; ) {
      if (words[at] === "l") {
        path += `M${n(at + 1)} ${-n(at + 2)}L${n(at + 3)} ${-n(at + 4)}`
        at += 5
      } else {
        path += arc(n(at + 1), n(at + 2), n(at + 3), n(at + 4) * 10, n(at + 5) * 10)
        at += 6
      }
    }
    signs.set(words[0]!, { wide: n(1), path })
  }
  return signs
}

const SIGNS = readSigns(Object.values(files)[0] ?? "")

/** How many units wide `text` is. */
export function strokesWidth(text: string): number {
  return [...text].reduce((sum, c) => sum + (SIGNS.get(c)?.wide ?? BLANK), 0)
}

/** Each sign of `text` that has strokes, and where it starts. */
export function strokesOf(text: string): { x: number; path: string }[] {
  let x = 0
  const out: { x: number; path: string }[] = []
  for (const c of text) {
    const sign = SIGNS.get(c)
    if (sign) out.push({ x, path: sign.path })
    x += sign?.wide ?? BLANK
  }
  return out
}
