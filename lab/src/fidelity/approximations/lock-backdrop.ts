import type { LabApproximation } from "../types"

export default {
  id: "lock-backdrop",
  what: "The lock's backdrop is the browser's CSS blur of the full-size wallpaper (sigma 3.1 % of the output width, as scootbg's 320 px picture scaled up); scootlock scales the small picture scootbg wrote. The scrim solver samples a 320 px canvas copy blurred the same way, so its alpha can differ from native by one 13/255 step at most. The lab looks at every pixel of that small picture, native at every eighth pixel of the output (and at the last row and column). Both solvers judge the inks over the scrim and the glow; scootlock samples the measured clock ink, the lab the estimated one, so at the clock's far edge native can take one step more. With no picture the lab keeps the base alpha and the glow, where scootlock takes the glow from a look with no contrast to spare. A photo the page cannot read (cross-origin) keeps the base alpha.",
} satisfies LabApproximation
