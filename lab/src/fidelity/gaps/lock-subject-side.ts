import type { GapEffect } from "../types"

export default {
  id: "lock-subject-side",
  title: "A photo leaves the lock text on the left",
  description:
    "scootlock's editorial column sits in the third opposite the wallpaper's subject (https://linear.app/yackey-labs/document/scootlock-visual-spec-558ee2f78234, \"Where the subject is\"): the look's own [apps.scootlock] text-side, else the composition of the scene beside the worn wallpaper image, else the left. Native resolves that at render time (scoot look apply, scoot_look::scene::text_side) into greet.toml's text-side, so a photo set over the look with scootbg set keeps the look's side; the spec (and the lab with this gap on) gives a photo, whose subject is unknown, the left. Natively there is also one side for every output, the look's, where the spec lets an output with its own wallpaper take its own.",
  cost: "cheap",
  cheaperPath: "scootbg already knows each output's source: one more column in its lockscreen index (the look's own picture or not) for scootlock to read.",
  tokens: [],
  surfaces: ["lock"],
  rendered: true,
} satisfies GapEffect
