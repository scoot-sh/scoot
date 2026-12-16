import type { GapEffect } from "../types"

export default {
  id: "notify-header-card",
  title: "Notification card extras",
  description:
    "The Wash card is native (2026-11-29): the tile and its halo, the wash, the 600 title, the 44 px image, the lit edge, the contact shadow, the meta line and the hover lift with its close button. On a touch-capable seat the close box is drawn on every card without hover; the lab models no touch input, so it shows the hover state only. Left: color emoji (gap:color-emoji); the image, a CSS gradient placeholder in the lab and the decoded picture natively; the card motions, which are native but not mocked in the lab (a new card grows out of the bar's bell where the bar reports it on the stack's output and edge, else it enters by its look style; a dismissed card slides to the edge; an expired one shrinks and fades back toward the bell, under its position at the stack's edge, else it glides up); and the bell's flashes, native but not mocked: the badge takes the arriving app's color for 2 s on an arrival, and again when a card lands in the bell (the badge keeps the count while the card flies). The token is kept for old lab files; it changes nothing now.",
  cost: "cheap",
  cheaperPath:
    "The image is one decode per notification and a rounded blit by corner coverage (Corners::coverage_at, blend_premultiplied), about 2k pixels a paint. The lit edge is one row per card. The second shadow layer roughly doubles the shadow's paint (measured 230 µs per stack paint for deep).",
  tokens: ["lab.notify-card"],
  surfaces: ["notifications"],
  rendered: true,
} satisfies GapEffect
