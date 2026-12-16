import type { LabApproximation } from "../types"

export default {
  id: "chrome-fade-window-shadow",
  what: "The lab's window shadows take the incoming look's [effects] shadow with the clients, at the transition's midpoint; natively scoot swaps the window shadow when it reloads the look, at the start, and does not fade it.",
} satisfies LabApproximation
