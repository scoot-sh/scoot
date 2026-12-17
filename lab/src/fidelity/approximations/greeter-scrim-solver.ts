import type { LabApproximation } from "../types"

export default {
  id: "greeter-scrim-solver",
  what: "Lab mode bakes the greeter's scrim at the brief's fixed alphas. The native login screen runs the lock's scrim solver, which raises the text side until the text reads, so on a bright photo its scrim can be darker; scoot-native mode runs the same solver (lock-backdrop).",
} satisfies LabApproximation
