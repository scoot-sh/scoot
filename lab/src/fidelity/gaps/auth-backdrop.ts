import type { GapEffect } from "../types"

export default {
  id: "auth-backdrop",
  title: "Auth: scrim and glow baked into the backdrop",
  description:
    "Over scootbg's blurred picture: a background scrim strongest behind the text column (dark 140/255 to 64/255, light 77/255 to 26/255, held to 36 % across and falling linearly to 72 %) whose text-side alpha a solver raises in 13/255 steps until foreground reads 4.5:1 at the worst sample (cap 204/255, then high contrast's 217/255), and an accent bloom behind the clock (51/255 dark, 28/255 light, 1.3 times the clock's width, a soft shoulder then a long tail). High contrast: a flat 217/255 scrim, no glow. Native on the lock screen: scootlock bakes all of it once per output (crates/scootui/src/auth_screen/bake.rs, the numbers in scootui::surface::auth). Still lab-only for the greeter, which has no native client yet.",
  cost: "cheap",
  cheaperPath: "One pass over the persistent backdrop buffer at bake time (per wallpaper and output), nothing per frame.",
  tokens: [],
  surfaces: ["greeter"],
  rendered: true,
} satisfies GapEffect
