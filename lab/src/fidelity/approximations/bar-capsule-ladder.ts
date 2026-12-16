import type { LabApproximation } from "../types"

export default {
  id: "bar-capsule-ladder",
  what: "A capsule bar's hairline and lit top edge (bar.shape islands or island, a look with [state]) are drawn by the lab's own hairline and top-highlight effects (lab.hairline, lab.highlight), not from the look's [state] ladder, as for the bar's popups: the lab does not read [state] yet. Native draws them only from [state], 1 device pixel wide, the lit row faded across the corners.",
} satisfies LabApproximation
