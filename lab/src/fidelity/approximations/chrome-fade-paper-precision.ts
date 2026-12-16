import type { LabApproximation } from "../types"

export default {
  id: "chrome-fade-paper-precision",
  what: "The lab rounds the mixed background to a hex color at each step of a chrome cross-fade before the ink rule measures contrast against it; scoot and scootbar keep it unrounded. The two pick a different end for an ink only where its two ends read exactly as well on that step's background, which no eye sees.",
} satisfies LabApproximation
