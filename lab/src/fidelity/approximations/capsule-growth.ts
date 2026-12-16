import type { LabApproximation } from "../types"

export default {
  id: "capsule-growth",
  what: "The lab draws a progress card as the capsule and the result as the full card, but does not animate between them: natively, with the look's motion on, the pill's ghost fades while the full card fades in at the pill's width and unfolds from the pill's height to its own (downward under a top anchor, upward under a bottom one; nothing is scaled), and with motion = none it snaps. The capsule's one row, ring, buttons, close and source map match; the lab's ring is an SVG arc where native samples an annulus, same shape.",
} satisfies LabApproximation
