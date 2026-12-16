import type { GapEffect } from "../types"

export default {
  id: "display-font",
  title: "Second display face",
  description:
    "A different family for the bar clock or the launcher heading (EB Garamond, Fraunces). The bar has one font chain.",
  cost: "free",
  cheaperPath: "Another cached face per module; the glyph cache already bounds memory.",
  tokens: ["lab.display-font"],
  surfaces: ["bar"],
  rendered: true,
} satisfies GapEffect
