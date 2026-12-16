import type { LabApproximation } from "../types"

export default {
  id: "picker-backdrop",
  what: "The picker's backdrop is the wallpaper under a CSS blur; scootlaunch upscales scootbg's pre-blurred lock picture (a blur made once per wallpaper change, by a different kernel) and draws the plain surface fill, opaque, until that picture exists. Where it exists, both sit under the same tint, which the 4.5:1 rule sizes against the worst pixel of the sharp wallpaper, so the text holds either way; the blur's grain differs.",
} satisfies LabApproximation
