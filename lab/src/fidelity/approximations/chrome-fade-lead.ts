import type { LabApproximation } from "../types"

export default {
  id: "chrome-fade-lead",
  what: "The lab's chrome cross-fade leads some transitions (the bar fades ahead of a curtain); scoot and scootbar fade the ring and the bar over the wallpaper's whole duration and curve, from the moment scoot reloads the look, so natively the chrome can land slightly before a wallpaper that is still decoding.",
} satisfies LabApproximation
