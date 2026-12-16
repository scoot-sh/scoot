import type { GapEffect } from "../types"

export default {
  id: "letter-spacing",
  title: "Tracking",
  description:
    "Negative or positive letter-spacing on shell text. Only the notifier title has `title.spacing`.",
  cost: "free",
  cheaperPath: "A fixed advance delta at layout (draw_tracked already exists).",
  tokens: ["lab.tracking"],
  surfaces: ["bar", "launcher", "notifications"],
  rendered: true,
} satisfies GapEffect
