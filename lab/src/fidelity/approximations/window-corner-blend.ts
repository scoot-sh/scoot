import type { LabApproximation } from "../types"

export default {
  id: "window-corner-blend",
  what: "Window corners are anti-aliased in both, blended differently. The lab clips the window with CSS border-radius and draws its ring as a box-shadow spread, which the browser clips out of the same rounded box, so on the corner's edge pixels a little of what lies behind shows between the two: measured in headless Chromium at scale 1, up to 64 levels of 255 under an opaque 2 px ring and about 15 under a 24 % 1 px edge, on a few pixels per corner. scoot blends the window's edge exactly toward the ring, and under a translucent ring toward the ring over what lies behind. One native case stays jagged: on pixman, a client buffer with no alpha channel (Xrgb8888: most opaque wl_shm clients, Xwayland) at full alpha under a translucent ring takes the smooth cut, its edge pixels at least half covered drawn whole and the rest left to the ring (rounded/blend.rs draws_at_alpha); the lab's windows draw as the alpha-channel case. A window with no ring gets the lab's circular staircase, where scoot's follows corner_profile.",
} satisfies LabApproximation
