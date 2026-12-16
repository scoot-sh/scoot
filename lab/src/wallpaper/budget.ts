// The scene's cost ceilings, in a module that imports nothing, so the help
// text of a primitive or style stage can quote them without an import cycle
// (spec.ts and chain/validate.ts import those modules, and enforce these).

/** Estimated raster cost, in full-canvas filter passes (see cost.ts): eight full-canvas blurs and the canvas fit. */
export const RASTER_BUDGET = 8.5

export const STYLE_LIMITS = {
  /** Stages in a chain. */
  styles: 6,
  /** Shader passes after merging (point-wise stages merge into the pass before them). */
  stylePasses: 12,
} as const
