import type { GapEffect } from "../types"

export default {
  id: "focus-dim",
  title: "Dim unfocused windows",
  description: "Lower the brightness of unfocused windows. The compositor draws client buffers unmodified.",
  cost: "moderate",
  cheaperPath: "A solid OVER rect per unfocused window, redrawn only on focus change.",
  tokens: ["lab.unfocused-dim"],
  surfaces: ["windows"],
  rendered: true,
} satisfies GapEffect
