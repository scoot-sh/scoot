import type { GapEffect } from "../types"

export default {
  id: "wallpaper-preblur",
  title: "Baked glass under the bar",
  description:
    "The bar shows a blurred copy of the wallpaper behind its fill. Exact for a layer-shell bar with an exclusive zone, which only ever covers wallpaper (polish-gaps §3.1). scootbg already blurs each output for the lock screen; this is a higher-resolution second product.",
  cost: "cheap",
  cheaperPath:
    "Baked once per wallpaper set on scootbg's worker (~5-15 ms), mmapped by the bar and painted opaque under its fill: the bar commits Xrgb8888 again, so per frame it costs less than today's flat translucency.",
  tokens: ["lab.glass"],
  surfaces: ["bar"],
  rendered: true,
} satisfies GapEffect
