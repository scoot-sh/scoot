import type { LabApproximation } from "../types"

export default {
  id: "auth-backdrop-blur",
  what: "The auth kit's backdrop is the look's wallpaper under a CSS blur (28 px over a box 60 px past each edge); natively it is scootbg's blurred copy (at most 320 px on its long side) upscaled once with bilinear and Repeat::Pad. Both are soft enough that no text sits on detail; the scrim solver samples the lab's own blur, so its alpha can differ from the native bake's by a step.",
} satisfies LabApproximation
