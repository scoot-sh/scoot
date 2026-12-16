import type { LabApproximation } from "../types"

export default {
  id: "grooves-at-the-bake-size",
  what: "A grooves layer (the groove sun) fades each groove to its mean where its pitch passes 4 output px, so the lab draws it for the page's own output size. scoot loads the exported file (1920 px wide, or 2560 or 3840 when asked), scaled to the output by scootbg (lanczos3): on an output larger than the file the finest grooves the lab still shows are already an even tint in it, and on a smaller one the scaling averages grooves the lab would have faded. The disc, its label, track gaps and bow-tie sheen match at every size (scripts/grooves-alias.cjs checks it).",
} satisfies LabApproximation
