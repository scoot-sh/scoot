import type { LabApproximation } from "../types"

export default {
  id: "notification-text-controls",
  what: "Natively a notification's other control characters (a bell, an escape) are dropped when the notification arrives (bus/notify.rs) and a body's mark-up is parsed into styled runs (markup.rs); the lab hands the browser the sample text as written. The center's lab body is text, so a sample with mark-up in the center would show its tags; the card's body is HTML and draws them as styles. U+2028 and U+2029 are not line breaks in either.",
} satisfies LabApproximation
