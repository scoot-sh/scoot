import type { GapEffect } from "../types"

export default {
  id: "wallpaper-parallax",
  title: "Wallpaper parallax (scoot signature)",
  description:
    "The wallpaper slides at a fraction (about 0.15x) of the column scroll, so the strip feels like it moves over a world. The compositor draws scootbg's buffer fixed.",
  cost: "cheap",
  cheaperPath:
    "An integer-offset blit of a wallpaper rendered a little wider than the output (no scaling, no filtering), only while the strip scrolls, which already repaints the output.",
  tokens: ["lab.parallax"],
  surfaces: ["wallpaper"],
  rendered: true,
} satisfies GapEffect
