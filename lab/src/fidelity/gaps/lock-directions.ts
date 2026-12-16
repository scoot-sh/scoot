import type { GapEffect } from "../types"

export default {
  id: "lock-directions",
  title: "Card and column lock directions",
  description:
    "The two directions kept for comparison beside editorial and hero: card (direction A, the user stack on a frosted panel) and column (the lock as one column of the strip). scootlock draws editorial and hero only; natively the lab draws either as editorial.",
  cost: "cheap",
  cheaperPath: "The panel is scootui's rounded fill at the frosted tint over the same baked backdrop; only layout.rs grows.",
  tokens: [],
  surfaces: ["lock"],
  rendered: true,
} satisfies GapEffect
