import type { LabApproximation } from "../types"

export default {
  id: "toast-states",
  what: "The lab's toast is always the volume source: it says `Volume`, infers `(muted)` from `osdValue === 0`, and enters with a fixed `translateY(-12px)`. Natively the label comes from the request's `source` (brightness, microphone, or a custom source labelled `Value`), the mute note from its `muted` flag (a muted sink at 49 % says so), and the entrance from the look's motion (`motion = \"none\"` moves nothing). The default Afterglow picture with the volume at 49 % matches; a non-default source or a muted level above zero differs.",
} satisfies LabApproximation
