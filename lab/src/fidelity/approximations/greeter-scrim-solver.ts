import type { LabApproximation } from "../types"

export default {
  id: "greeter-scrim-solver",
  what: "The lab bakes the scrim at the brief's fixed alphas; native would also run the scrim solver (raise the text side until foreground reaches 4.5:1 at the worst sample, cap 0.8), so on a bright photo native's scrim can be darker than the lab's.",
} satisfies LabApproximation
