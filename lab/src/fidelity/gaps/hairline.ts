import type { GapEffect } from "../types"

export default {
  id: "hairline",
  title: "Alpha hairlines",
  description:
    "A 1 px border in foreground at a low alpha (Linear 8%, Cursor 10%). scootui colors are opaque #rrggbb; popup frames are a solid `dim` line.",
  cost: "cheap",
  cheaperPath: "Blend only the perimeter pixels; precompute the mixed color once per surface.",
  tokens: ["lab.hairline"],
  surfaces: ["bar", "popups", "launcher", "notifications"],
  rendered: true,
} satisfies GapEffect
