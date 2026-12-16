import type { LabApproximation } from "../types"

export default {
  id: "toast-motion",
  what: "The native toast slides in and out by moving its layer surface's margin 12 px toward the edge on the look's motion, and with `motion = \"none\"` it appears at rest and vanishes at the deadline. The lab draws it at rest (the screenshots are of the held state) and does not animate the entrance.",
} satisfies LabApproximation
