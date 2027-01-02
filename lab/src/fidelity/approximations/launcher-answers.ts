import type { LabApproximation } from "../types"

export default {
  id: "launcher-answers",
  what: "The lab's launcher answers plain sums only (+ - * / ^, brackets, percentages), and not one that is still being typed; scootlaunch also answers units, functions and unfinished sums. Return closes the lab's panel without copying. The row is the same: the = tile, the answer, and what Return does, small at its end.",
} satisfies LabApproximation
