import type { GapEffect } from "../types"

export default {
  id: "hover-transition",
  title: "Hover and press transitions",
  description:
    "Tweened color changes on hover. scootui swaps colors instantly; only surface entrances and the launcher highlight animate.",
  cost: "cheap",
  tokens: ["lab.transitions"],
  surfaces: ["bar", "launcher", "popups"],
  rendered: true,
} satisfies GapEffect
