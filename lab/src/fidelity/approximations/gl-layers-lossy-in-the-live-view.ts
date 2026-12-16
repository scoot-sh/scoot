import type { LabApproximation } from "../types"

export default {
  id: "gl-layers-lossy-in-the-live-view",
  what: "The live lab embeds each shader, terrain3d and scene3d bitmap in the scene's SVG as a WebP at quality 0.95, whose 4:2:0 chroma softens a sharp color edge by a few ΔE00 (up to about 10 on a lit rim or a groove). The lab's export bakes the same embed, so the file scoot loads carries the same softening and lab and native match. The engine's harness can instead draw each layer straight from its read-back pixels (scripts/bake.cjs compositeRaster); scripts/gl-determinism.cjs checks that the two look alike.",
} satisfies LabApproximation
