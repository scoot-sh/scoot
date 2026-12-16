import type { GapEffect } from "../types"

export default {
  id: "launcher-scrim",
  title: "Scrim behind the launcher",
  description: "Dim the desktop behind an open launcher (Omarchy bg@0.5). scootlaunch is a bare panel.",
  cost: "moderate",
  cheaperPath: "One full-output OVER at open (1-2 ms at 1080p in pixman), static after that.",
  tokens: ["lab.scrim"],
  surfaces: ["launcher"],
  rendered: true,
} satisfies GapEffect
