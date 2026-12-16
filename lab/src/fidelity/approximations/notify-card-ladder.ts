import type { LabApproximation } from "../types"

export default {
  id: "notify-card-ladder",
  what: "A look's [state] ladder reaches the notification cards natively: notify.toml carries the hairline, state-hover and state-selected tints; the card's ring and hover fills paint the hairline and hover tints, and the first button paints the selected alpha over the app color. The lab does not model [state] yet, so its cards draw the default foreground ladder, as the bar's popups do above. No shipped look sets [state], so the default previews match.",
} satisfies LabApproximation
