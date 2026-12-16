import type { LabApproximation } from "../types"

export default {
  id: "paper-at-preview-size",
  what: "The paper style stage's shadow, cut-edge highlight and fiber are in design px, so the 2560x1440 bake scootbg loads and a 1920-wide lab view show the same paper. A lab preview under 1920 px wide draws a design px smaller than a pixel: its edge highlight is one output px (wider than one design px there) and its fiber, about 2 design px across, is sampled once a pixel, so both look coarser than in the bake. The shadow scales with the output and matches.",
} satisfies LabApproximation
