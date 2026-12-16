import type { GapEffect } from "../types"

export default {
  id: "window-glass",
  title: "Baked glass under translucent windows",
  description:
    "Translucent terminals and app panels show a blurred copy of the wallpaper instead of the sharp one. Exact for tiled windows, which never overlap and only ever cover wallpaper; a floating window over another falls back to plain alpha. Natively foot's alpha already blends over the sharp wallpaper.",
  cost: "cheap",
  cheaperPath:
    "The same pre-blurred product as wallpaper-preblur (blurred once per wallpaper set on scootbg's worker), composited under each translucent tiled window instead of the sharp wallpaper: the per-frame blend is the one foot's alpha already pays, so it costs nothing extra per frame.",
  tokens: ["lab.window-glass", "lab.window-glass-alpha", "lab.glass-blur"],
  surfaces: ["windows"],
  rendered: true,
} satisfies GapEffect
