import type { LabApproximation } from "../types"

export default {
  id: "continuous-ring-offset",
  what: "Around a continuous (squircle) corner the lab's ring is the browser's box-shadow spread around corner-shape: squircle, which scales the curve: measured in headless Chromium, a 12 px ring is about 14 px thick across the corner's diagonal. scoot paints the true offset of the window's curve, one thickness all the way round (rounded/mask.rs). At the 1 to 3 px rings the looks use, the difference is about half a pixel at most.",
} satisfies LabApproximation
