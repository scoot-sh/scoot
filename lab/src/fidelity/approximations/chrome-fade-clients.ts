import type { LabApproximation } from "../types"

export default {
  id: "chrome-fade-clients",
  what: "The lab flips client app colors (terminal, editor) once at the transition's midpoint; natively `scoot look apply` signals them at apply time, so they change at the start.",
} satisfies LabApproximation
