import type { GapEffect } from "../types"

export default {
  id: "launcher-hints",
  title: "Launcher hint footer",
  description:
    "A footer bar with key hints and per-row shortcut chips (Raycast, Linear Cmd-K). Rows are icon + name only.",
  cost: "free",
  tokens: ["lab.launcher-hints"],
  surfaces: ["launcher"],
  rendered: true,
} satisfies GapEffect
