import type { LabApproximation } from "../types"

export default {
  id: "window-shadow-falloff",
  what: "The windows' shadow is a CSS box-shadow blur (a Gaussian, sigma half the blur); scoot draws the smoothstep fit scootui's shadows use for the same blur (decorations/shadow.rs), measuring the shadow's own corner from a circular arc. The two differ by at most 0.029 of the preset's strength, so by at most 3 levels of 255 for soft and 4 for deep and glow, largest in the faint outer falloff, where the CSS blur also runs a few pixels past scoot's reach (about 3 levels at deep's edge, none past 1.4 times the blur). Natively a window smaller than its two corner tiles plus the offset (twice the corner radius, plus 4 px tall at soft) casts none; the lab's strip never makes one that small.",
} satisfies LabApproximation
