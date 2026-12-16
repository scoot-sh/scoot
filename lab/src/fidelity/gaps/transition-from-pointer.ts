import type { GapEffect } from "../types"

export default {
  id: "transition-from-pointer",
  title: "Grow and bloom from the pointer",
  description:
    "A lab-only mock (lab.transition with an origin in px): a grow or bloom that opens where the pointer rests, so a look picked from the bar's menu opens from the menu. scootbg's grow and bloom take a fixed `position` (fractions of the output); it does not know where the pointer is, so scoot would have to resolve `position = \"pointer\"` when it hands the change over.",
  cost: "cheap",
  cheaperPath: "scoot reads its own pointer once per change and sends it as the position: no per-frame cost.",
  tokens: [],
  surfaces: ["wallpaper"],
  rendered: true,
} satisfies GapEffect
