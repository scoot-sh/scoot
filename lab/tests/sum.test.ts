import { expect, it } from "vitest"
import { sum } from "../src/scene/sum"

it("answers the sums that scootlaunch answers, and nothing else", () => {
  const cases: [string, string | null][] = [
    ["2+3*4", "14"],
    ["(2 + 3) * 4 =", "20"],
    ["0.1+0.2", "0.3"],
    ["-2^2", "-4"],
    ["2^3^2", "512"],
    ["200 + 15%", "230"],
    ["20%*50", "10"],
    ["1/0", null],
    ["2+", null],
    ["7", null],
    ["-7", null],
    ["fire", null],
    ["a+1", null],
  ]
  for (const [text, want] of cases) expect([text, sum(text)]).toEqual([text, want])
})
