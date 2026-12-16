import type { GapEffect } from "../types"

export default {
  id: "surface-levels",
  title: "Surface ladder",
  description:
    "Two or three surface steps (bar, cards, launcher, inputs) a few L* apart. The look schema has one `surface` role.",
  cost: "free",
  cheaperPath: "Opaque fills; a schema change in scoot-look and the shell fragments only.",
  tokens: ["lab.surface-2", "lab.surface-3"],
  surfaces: ["launcher", "notifications", "popups"],
  rendered: true,
} satisfies GapEffect
