import type { GapEffect } from "../types"

export default {
  id: "color-emoji",
  title: "Color emoji",
  description:
    "Emoji drawn in color in notification text (Hokum shows them). scootui rasterizes outlines with ab_glyph: no COLR/CBDT path and no emoji font in the chain.",
  cost: "moderate",
  cheaperPath:
    "Rasterize at notify time only (never per frame) through a COLRv0 layer walk or a CBDT bitmap lookup, cached in the glyph cache; the cost is code size (an emoji font mapping) more than CPU.",
  tokens: ["lab.color-emoji"],
  surfaces: ["notifications"],
  rendered: true,
} satisfies GapEffect
