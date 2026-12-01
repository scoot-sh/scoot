// The state ladder's one source: scoot-look's ladder.rs names the `[state]`
// keys (STATE_KEYS) and their default alphas (DEFAULT_*). The lab's LADDER
// must carry the same keys, in the same order, at round(alpha × 255).

import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { LADDER } from "../src/tokens/notify"

const rust = readFileSync(fileURLToPath(new URL("../../crates/scoot-look/src/ladder.rs", import.meta.url)), "utf8")

function stateKeys(): string[] {
  const list = rust.match(/pub const STATE_KEYS: \[&str; \d+\] = \[([^\]]*)\]/)
  if (!list) throw new Error("ladder.rs has no STATE_KEYS")
  return [...(list[1] ?? "").matchAll(/"([^"]+)"/g)].map((m) => m[1] ?? "")
}

function defaultAlpha(key: string): number {
  const found = rust.match(new RegExp(`pub const DEFAULT_${key.toUpperCase()}: f64 = ([0-9.]+);`))
  if (!found) throw new Error(`ladder.rs has no DEFAULT_${key.toUpperCase()}`)
  return Number(found[1])
}

describe("the state ladder (twin of crates/scoot-look/src/ladder.rs)", () => {
  it("has ladder.rs's keys in ladder.rs's order", () => {
    const keys = stateKeys()
    expect(keys).toHaveLength(5)
    expect(Object.keys(LADDER)).toEqual(keys)
  })

  it("has each key's default alpha as a byte", () => {
    for (const key of stateKeys()) expect(LADDER[key as keyof typeof LADDER], key).toBe(Math.round(defaultAlpha(key) * 255))
  })
})
