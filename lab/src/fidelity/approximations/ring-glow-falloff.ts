import type { LabApproximation } from "../types"

export default {
  id: "ring-glow-falloff",
  what: "The focused ring's glow is a CSS box-shadow blur (a Gaussian, sigma 6 px); scoot draws the smoothstep fit scootui's shadows use for the same blur, and measures a corner's distance to a circular arc. The two differ by at most 0.03 of the bloom's coverage, so at the shipped strength (0.35) by at most 2 levels of 255, largest at its faint outer end, where the CSS blur also runs a few pixels past scoot's 13 px. A #rrggbbaa ring's glow is its straight RGB at a float alpha here; scoot rounds the premultiplied ring and each shaded pixel to whole bytes, about one level more.",
} satisfies LabApproximation
