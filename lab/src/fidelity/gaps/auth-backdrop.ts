import type { GapEffect } from "../types"

export default {
  id: "auth-backdrop",
  title: "Auth: scrim and glow baked into the backdrop",
  description:
    "Over scootbg's blurred picture: a background scrim strongest behind the text column (dark 140/255 to 64/255, light 77/255 to 26/255, held to 36 % across and falling linearly to 72 %) whose text-side alpha a solver raises in 13/255 steps until foreground reads 4.5:1 at the worst sample, at both ends of the glow's dither (cap 204/255, then high contrast's 217/255; then held to where the text ends; a look that needs more loses the bloom, draws the colon and the hint in full foreground, and starts again without it, up to 255/255), and an accent bloom behind the clock (51/255 dark, 28/255 light, 1.3 times the clock's width, a soft shoulder then a long tail). High contrast: a flat 217/255 scrim, no glow. All the rows a message may take under the field count, said or not, so the scrim does not move when one comes; a hint is drawn at 86 % where that reads 4.5:1 and in full foreground where not. Native on the lock and the login screen: both bake all of it once per output (blood/scootui/draw/bake.blood). Still lab-only: the auth kit's own sheet judges the text column it draws, not the rows a longer message would take.",
  cost: "cheap",
  cheaperPath: "One pass over the persistent backdrop buffer at bake time (per wallpaper and output), nothing per frame.",
  tokens: [],
  surfaces: ["greeter"],
  rendered: true,
} satisfies GapEffect
