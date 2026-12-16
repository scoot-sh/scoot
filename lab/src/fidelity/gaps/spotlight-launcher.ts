import type { GapEffect } from "../types"

export default {
  id: "spotlight-launcher",
  title: "Spotlight-style launcher",
  description:
    "The launcher in the upper third of the output with a large search field (1.4x the row text, a search glyph), rows below. scootlaunch centers the panel and draws the field like a row.",
  cost: "free",
  cheaperPath: "Layout constants in scootlaunch (field height and font size, panel top): no new drawing.",
  tokens: ["lab.launcher-style"],
  surfaces: ["launcher"],
  rendered: true,
} satisfies GapEffect
