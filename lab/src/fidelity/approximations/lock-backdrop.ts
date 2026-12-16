import type { LabApproximation } from "../types"

export default {
  id: "lock-backdrop",
  what: "The lock's backdrop is the browser's CSS blur of the full-size wallpaper (sigma 3.1 % of the output width, as scootbg's 320 px picture scaled up); scootlock scales the small picture scootbg wrote. The scrim solver samples a 320 px canvas copy blurred the same way, so its alpha can differ from native by one 13/255 step at most. The lab's solver judges the inks over the scrim alone; scootlock's also composites the glow under them and samples the measured clock ink, so over a bright accent native can take one step more. A photo the page cannot read (cross-origin) keeps the base alpha.",
} satisfies LabApproximation
