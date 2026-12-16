import type { GapEffect } from "../types"

export default {
  id: "backdrop-blur",
  title: "Frosted glass (live, and on the bar and launcher)",
  description:
    "Blur what is live behind the bar, the launcher and the bar's popups. Native frosting is the notification cards and center over the baked, blurred wallpaper (effects.backdrop = \"frosted\"); nothing blurs live content. The launcher's panel and the bar's popups are still flat alpha; the look picker (scootlaunch --looks) is already frosted, from scootbg's blurred lock picture rather than the new scootbg-NAME.backdrop copy.",
  cost: "expensive",
  cheaperPath:
    "The launcher and the bar's popups adopt scootui::frost as the cards did (the same baked wallpaper, a few lines each); live blur of windows stays out on the CPU tier.",
  tokens: ["lab.glass", "lab.glass-blur"],
  surfaces: ["bar", "launcher", "popups"],
  rendered: true,
} satisfies GapEffect
