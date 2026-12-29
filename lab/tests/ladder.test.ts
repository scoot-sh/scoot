// The state ladder's one source: blood/scoot-look/tokens.blood names the
// `[state]` keys (STEPS) and their default alphas (STEP_ALPHAS). The lab's
// LADDER must carry the same keys, in the same order, at round(alpha × 255).

import { describe, expect, it } from "vitest"
import { LADDER } from "../src/tokens/notify"
import { list } from "./native"

const keys = list("scoot-look/tokens.blood", "STEPS").map((key) => JSON.parse(key) as string)
const alphas = list("scoot-look/tokens.blood", "STEP_ALPHAS").map(Number)

describe("the state ladder (twin of blood/scoot-look/tokens.blood)", () => {
  it("has the same keys in the same order", () => {
    expect(keys).toHaveLength(5)
    expect(Object.keys(LADDER)).toEqual(keys)
  })

  it("has each key's default alpha as a byte", () => {
    expect(Object.values(LADDER)).toEqual(alphas.map((alpha) => Math.round(alpha * 255)))
  })
})
