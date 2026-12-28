// The numbers and words the programs themselves draw with, read from their
// source under blood/, so that the lab's twins cannot drift from them.
import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"

/** A file of the programs' source, by its path under blood/. */
export const native = (file: string) => readFileSync(fileURLToPath(new URL(`../../blood/${file}`, import.meta.url)), "utf8")

const literal = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")

/**
 * The number that stands at the `#` of `line`, a piece of the file's own text.
 * It must be there, and be the same wherever that text is.
 */
export function drawn(file: string, line: string): number {
  const [before, after, ...more] = line.split("#")
  if (before === undefined || after === undefined || more.length) throw new Error(`one # is needed in: ${line}`)
  const found = [...native(file).matchAll(new RegExp(`${literal(before)}(-?[0-9][0-9_]*(?:\\.[0-9_]+)?)${literal(after)}`, "g"))].map((m) => Number(m[1]!.replace(/_/g, "")))
  if (new Set(found).size !== 1) throw new Error(`${file} has ${found.length ? `${found.join(" and ")} at` : "no"} "${line}"`)
  return found[0]!
}

/** What stands in the brackets of `const name`, piece by piece. */
export function list(file: string, name: string): string[] {
  const found = new RegExp(`^(?:pub |priv )?const ${name}: \\[[^=]*\\] = \\[([^\\]]*)\\]$`, "m").exec(native(file))
  if (!found) throw new Error(`${file} has no list ${name}`)
  return found[1]!.split(/,(?![^(]*\))/).map((piece) => piece.trim()).filter(Boolean)
}

/** The value of `const name`. */
export function constant(file: string, name: string): number {
  const found = new RegExp(`^(?:pub |priv )?const ${name}: \\w+ = (-?[0-9_.]+)$`, "m").exec(native(file))
  if (!found) throw new Error(`${file} has no number ${name}`)
  return Number(found[1]!.replace(/_/g, ""))
}
