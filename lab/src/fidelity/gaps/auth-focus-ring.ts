import type { GapEffect } from "../types"

export default {
  id: "auth-focus-ring",
  title: "Auth: the password field's ring bloom",
  description:
    "The two-tone ring itself is native (scootui's FocusRing: 2 px of accent at a 2 px offset with the control's fill in the gap, a 1 px background halo at 60 %, 3 px under high contrast). Still lab-only: the password field's soft 6 px bloom of the ring's color at 35 % outside it (lab.ring-glow), and its fade in and out.",
  cost: "cheap",
  cheaperPath: "The bloom is a small blur of the ring cached per focus change and per scale.",
  tokens: [],
  surfaces: ["lock", "greeter"],
  rendered: true,
} satisfies GapEffect
