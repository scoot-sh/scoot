import type { GapEffect } from "../types"

export default {
  id: "grain",
  title: "Film grain",
  description: "A faint noise overlay to hide gradient banding. No noise primitive.",
  cost: "cheap",
  cheaperPath: "Bake it into the wallpaper (scootbg) or tile a pre-generated 64x64 texture.",
  tokens: ["lab.grain"],
  surfaces: ["wallpaper"],
  rendered: true,
} satisfies GapEffect
