import type { LabApproximation } from "../types"

export default {
  id: "transition-half-size-play",
  what: "A playing transition is blended at half size and scaled up (a frozen frame, lab.transition with t, is full size); scootbg draws every frame at the output's size.",
} satisfies LabApproximation
