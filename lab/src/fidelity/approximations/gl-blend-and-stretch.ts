import type { LabApproximation } from "../types"

export default {
  id: "gl-blend-and-stretch",
  what: "A shader layer with blend add is composited with the browser's mix-blend-mode plus-lighter, and one with resolution 0.5 or 0.25 is stretched over the output by the browser's image filter. The shipped WebP is baked in headless Chromium, which the live lab in Chromium matches (scripts/gl-determinism.cjs checks the add composite there); another browser's filter can differ by a level at soft edges, and one without plus-lighter paints an add layer over the scene instead of adding it. A water mirror reflects an add layer with the same blend.",
} satisfies LabApproximation
