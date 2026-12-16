import type { GapEffect } from "../types"

export default {
  id: "notify-origin",
  title: "Source-aware notifications (scoot signature)",
  description:
    "A tiny strip glyph in the card header marks which column the sender's window is in; clicking the card scrolls the strip there. scootnotify does not know window placement.",
  cost: "free",
  cheaperPath:
    "Match the sender (app id or pid) to a window over scoot's IPC once per notification; the glyph is three to six rects; the click is an existing focus-window IPC call.",
  tokens: ["lab.notify-origin"],
  surfaces: ["notifications"],
  rendered: true,
} satisfies GapEffect
