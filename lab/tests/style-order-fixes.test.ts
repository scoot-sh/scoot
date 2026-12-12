// The ordering error's fixes, for every stage whose place in the chain is
// subtle (film spans classes; paper is material, class 4; riso is a print,
// class 6, that adds noise unless it is a duotone): each suggestion
// the error gives is read from its text as a user would, applied to the
// chain, and the result checked. A property over every registered stage, in
// both orders, so a new stage is covered by registering it.
import { afterAll, beforeAll, describe, expect, it } from "vitest"
import { LIMITS, validateSpec } from "../src/wallpaper/spec"
import { planChain, planCost } from "../src/wallpaper/chain/plan"
import { planStage } from "../src/wallpaper/chain/validate"
import { allStages } from "../src/wallpaper/chain/registry"
import { film } from "../src/wallpaper/chain/stages/film"
import { registerFixtureStages } from "./chain/fixture-stages"

let off: () => void
beforeAll(() => (off = registerFixtureStages()))
afterAll(() => off())

const styled = (style: unknown) => validateSpec({ version: 1, seed: 3, grain: 0, layers: [{ type: "sky" }], style })

// Every fix an ordering error offers must work: the property below reads each
// suggestion as a user would, applies it to the chain, and checks the result.
type Raw = Record<string, unknown>
const ORDER_ERROR = /^style\[(\d+)\]: `\w+` \(\w+\) comes after style\[(\d+)\] `\w+` \([^)]*\): the order is [a-z, ]+; (.*)$/
const SPLIT_TAIL = ": give it grain 0 and end the chain with a second `film` that has only grain (bloom, halation and vignette 0)"
const NOISE_ERROR = /adds noise, and so does/
const BUDGET_ERROR = /^layers: too slow to rasterize: /

/**
 * Whether a chain is over the raster budget as it stands, ordered or not: its
 * stages priced in place (the validator reports the budget only once the
 * order is right, so an ordering error hides it).
 */
function overBudget(chain: readonly Raw[]): boolean {
  const filled = chain.map((s) => styled([s]).spec?.style?.[0])
  if (filled.some((s) => !s)) return false
  return styled([]).raster + planCost(planChain(filled.map((s) => planStage(s!)), 1)) > LIMITS.raster
}

/** The stage a suggestion names: `type` (it must be the only one) or style[i]. */
function refer(chain: readonly Raw[], ref: string): Raw {
  const at = /^style\[(\d+)\]$/.exec(ref)
  if (at) return chain[Number(at[1])]!
  const type = /^`(\w+)`$/.exec(ref)?.[1]
  const hits = chain.filter((s) => s.type === type)
  if (hits.length !== 1) throw new Error(`"${ref}" names ${hits.length} stages`)
  return hits[0]!
}

/** A suggestion applied to `chain`: "move X before Y", optionally "and" a fix, or a fix alone. */
function apply(chain: readonly Raw[], advice: string): Raw[] {
  let out = [...chain]
  let rest = advice
  let move: [Raw, Raw] | null = null
  const m = /^move (`\w+`|style\[\d+\]) before (`\w+`|style\[\d+\])(?: and (.*))?$/.exec(advice)
  if (m) {
    move = [refer(chain, m[1]!), refer(chain, m[2]!)]
    rest = m[3] ?? ""
  }
  const swap = (from: Raw, to: Raw) => {
    out = out.map((s) => (s === from ? to : s))
    if (move) move = [move[0] === from ? to : move[0], move[1] === from ? to : move[1]]
  }
  if (rest) {
    const split = new RegExp(`^split (\`\\w+\`|style\\[\\d+\\])${SPLIT_TAIL.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}$`).exec(rest)
    const drop = /^give (`\w+`|style\[\d+\]) grain 0 \([^)]*\)$/.exec(rest)
    if (split) {
      const x = refer(chain, split[1]!)
      swap(x, { ...x, grain: 0 })
      out.push({ type: "film", bloom: 0, halation: 0, vignette: 0, grain: x.grain ?? film.params.grain!.default, grainSize: x.grainSize ?? film.params.grainSize!.default })
    } else if (drop) {
      const x = refer(chain, drop[1]!)
      swap(x, { ...x, grain: 0 })
    } else throw new Error(`cannot read the suggestion "${rest}"`)
  }
  if (move) {
    const [x, y] = move
    out = out.filter((s) => s !== x)
    out.splice(out.indexOf(y), 0, x)
  }
  return out
}

describe("every fix an ordering error offers", () => {
  // The shipped stages whose place depends on their params, or which read the G-buffer, at the params that move them.
  const subjects: Raw[] = [
    { type: "film" },
    { type: "film", grain: 0 },
    { type: "film", bloom: 0, halation: 0, vignette: 0 },
    { type: "film", grain: 0.2 },
    { type: "paper" },
    { type: "paper", shadow: 0, edge: 0, fiber: 0 },
    { type: "paper", layers: "solid" },
    { type: "riso" },
    { type: "riso", offset: 0, rotate: 0, grain: 0, screen: "none" },
  ]
  // Each registered stage's example and the single stages of its fuzz chains, where they validate alone.
  // Built in the tests: the fixture stages register in beforeAll.
  const others = () =>
    allStages()
      .flatMap((d) => [d.example as Raw, ...Object.values(d.fuzz ?? {}).flatMap((c) => c.filter((s) => s.type === d.type) as Raw[])])
      .filter((s) => styled([s]).errors.length === 0)
  it("covers film, paper and riso against every registered stage", () => {
    expect(new Set(others().map((s) => s.type))).toEqual(new Set(allStages().map((d) => d.type).filter((t) => t !== "broken")))
  })
  it("leaves a chain in order, with no error the chain did not already have", () => {
    const bad: string[] = []
    let tried = 0
    const pairs = [...subjects, ...others()].flatMap((o) => subjects.flatMap((f) => [[f, o], [o, f]]))
    for (const chain of pairs) {
      const before = styled(chain).errors
      for (const e of before) {
        const m = ORDER_ERROR.exec(e)
        if (!m) continue
        for (const advice of m[3]!.split(", or ")) {
          tried++
          let after: string[]
          try {
            after = styled(apply(chain, advice)).errors
          } catch (x) {
            after = [String((x as Error).message)]
          }
          // Two noise sources do not depend on order: a chain that had them may keep them. Nor does a chain
          // over the raster budget come under it by moving its stages (riso's widest with a blooming film).
          const left = after.filter((a) => !(NOISE_ERROR.test(a) && before.some((b) => NOISE_ERROR.test(b))) && !(BUDGET_ERROR.test(a) && overBudget(chain)))
          if (left.length) bad.push(`${JSON.stringify(chain)}: "${advice}" -> ${left.join(" | ")}`)
        }
      }
    }
    expect(tried).toBeGreaterThan(20)
    expect(bad).toEqual([])
  })
})
