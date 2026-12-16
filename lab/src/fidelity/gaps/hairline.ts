import type { GapEffect } from "../types"

export default {
  id: "hairline",
  title: "Alpha hairlines",
  description:
    "A 1 px border in foreground at a low alpha (Linear 8%, Cursor 10%). Native popups already draw one: every bar popup and tooltip frame is the state ladder's hairline (foreground at 26/255, or a look's `[state]` hairline) with its lit top row, as scootnotify's cards are; the gap is the lab's tunable alpha on the bar and launcher.",
  cost: "cheap",
  cheaperPath: "Blend only the perimeter pixels; precompute the mixed color once per surface.",
  tokens: ["lab.hairline"],
  surfaces: ["bar", "popups", "launcher", "notifications"],
  rendered: true,
} satisfies GapEffect
