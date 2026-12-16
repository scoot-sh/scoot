import type { LabApproximation } from "../types"

export default {
  id: "style-chain-bake-only",
  what: "A scene's style chain (its top-level `style` stages) runs over the raster only: the live SVG preview omits it, and the raster the lab paints and the baked WebP include it. Like a GL layer, the WebP is baked in headless Chromium's SwiftShader; the lab on a real GPU can differ from it by a level here and there.",
} satisfies LabApproximation
