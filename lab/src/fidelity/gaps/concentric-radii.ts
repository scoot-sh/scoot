import type { GapEffect } from "../types"

export default {
  id: "concentric-radii",
  title: "Concentric radii",
  description:
    "Nested shapes take the outer radius minus the inset (launcher field and rows, notification icons), so curves run parallel. scootlaunch uses min(radius, row/2) for its highlight.",
  cost: "free",
  cheaperPath: "region::inner_radius(outer, inset) = outer.saturating_sub(inset) at each nested shape.",
  tokens: ["lab.concentric"],
  surfaces: ["launcher", "notifications"],
  rendered: true,
} satisfies GapEffect
