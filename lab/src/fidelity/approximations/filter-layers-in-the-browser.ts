import type { LabApproximation } from "../types"

export default {
  id: "filter-layers-in-the-browser",
  what: "The duotone, pixelate and outline layers are SVG filters, run by the browser that rasterizes the scene. The exported WebP is baked by the browser that exports it; another browser (Firefox, Safari) can place an outline's anti-aliased edge or a pixel cell's sample a pixel apart. The lab page sizes pixel cells to the stage's output, the export to the file it draws, so the same spec has about the same cells in design px at every size (each cell rounded to whole output pixels, at least 2, which a small preview can make larger than the spec asks).",
} satisfies LabApproximation
