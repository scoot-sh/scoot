import type { GapEffect } from "../types"

export default {
  id: "gradient-ring",
  title: "Gradient focus ring",
  description:
    "A two-color angled gradient on the focused window's ring (Omarchy 33ccff→00ff99 at 45°). Rings are one solid color.",
  cost: "cheap",
  cheaperPath: "Per-pixel lerp on the ring strips only; static, redrawn on focus change.",
  tokens: ["lab.ring-gradient"],
  surfaces: ["windows"],
  rendered: true,
} satisfies GapEffect
