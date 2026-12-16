import type { GapEffect } from "../types"

export default {
  id: "alpha-states",
  title: "Alpha state ladder",
  description:
    "Hover, selected and pressed as foreground at an alpha (Omarchy 0.04/0.08/0.18) instead of the accent fill. Config colors carry no alpha.",
  cost: "free",
  cheaperPath: "One blend per state rect; resolve the blended color once at load.",
  tokens: ["lab.state-alpha"],
  surfaces: ["launcher", "popups"],
  rendered: true,
} satisfies GapEffect
