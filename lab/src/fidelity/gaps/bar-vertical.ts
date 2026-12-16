import type { GapEffect } from "../types"

export default {
  id: "bar-vertical",
  title: "Vertical rail",
  description: "A bar on the left or right edge. scootbar anchors top or bottom only.",
  cost: "free",
  tokens: ["lab.bar-edge"],
  surfaces: ["bar"],
  rendered: false,
} satisfies GapEffect
