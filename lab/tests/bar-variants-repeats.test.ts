// The Bar tab's variants (src/bar/variants.ts) when seeds repeat a design. A
// file of its own: the generator is a stand-in here, one design per two seeds.
import { describe, expect, it, vi } from "vitest"
import { barVariants } from "../src/bar/variants"

vi.mock("../src/bar/generate", () => ({
  generateBar: ({ seed }: { seed: number }) => ({ ok: true, seed, mood: "dense", look: "afterglow", design: { is: Math.floor(seed / 2) }, critique: { score: 1, notes: [] } }),
}))

describe("bar variants of seeds that repeat a design", () => {
  it("shows a design once, at its first seed, and tries on for the count asked", () => {
    const r = barVariants({ seed: 0 }, 3)
    expect(r.ok && r.variants.map((v) => [v.n, v.seed])).toEqual([[1, 0], [2, 2], [3, 4]])
    expect(r.ok && r.last).toBe(4)
  })
  it("has fewer when the tries run out", () => {
    const r = barVariants({ seed: 0 }, 50, 5)
    expect(r.ok && r.variants.map((v) => v.seed)).toEqual([0, 2, 4])
    expect(r.ok && r.last).toBe(4)
  })
})
