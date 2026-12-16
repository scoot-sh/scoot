import type { LabApproximation } from "../types"

export default {
  id: "film-grain-at-preview-size",
  what: "The film style stage's grain is hashed per cell of grainSize design px, the same cells at every output size, so the 2560x1440 bake scootbg loads and a 1920-wide lab view show the same grain. A lab preview whose pixel is wider than a cell (under 1920 / grainSize px wide: 1600 at the default 1.2) cannot draw a cell smaller than a pixel, so it samples one cell per pixel and its grain looks coarser and stronger than the bake's. Bloom, halation and the vignette scale with the output and match.",
} satisfies LabApproximation
