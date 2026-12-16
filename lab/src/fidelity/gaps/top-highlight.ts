import type { GapEffect } from "../types"

export default {
  id: "top-highlight",
  title: "Top-edge highlight",
  description:
    "A 1 px inner row of white at 6-22% along the top edge of floating surfaces (Tahoe specular edge, Linear stack-low). Needs an inner-edge paint primitive.",
  cost: "cheap",
  cheaperPath: "One row per surface through the existing gradient code, faded at the corners.",
  tokens: ["lab.highlight"],
  surfaces: ["bar", "launcher", "notifications", "popups"],
  rendered: true,
} satisfies GapEffect
