import type { LabApproximation } from "../types"

export default {
  id: "addon-wallpaper-fill",
  what: "An add-on look (../addons/looks/: evergreen) wears a photo whose licence is not free, so the published lab carries none of its wallpaper files and draws the look over its `[wallpaper] fill` (evergreen: #dfdfdf, the snow's mean grey). Natively, with the add-on installed, scootbg shows the photo. A local run with SCOOT_LAB_UNFREE=1 loads the photo and matches native; the chrome, ring, bar, popups and lock are the same either way, and the lock's scrim solves over the fill instead of the snow, which differ by a few levels of grey. The look picker lists the shipped catalog, as a default install does; natively an installed add-on is listed beside it.",
} satisfies LabApproximation
