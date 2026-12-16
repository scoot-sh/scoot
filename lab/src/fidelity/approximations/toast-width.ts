import type { LabApproximation } from "../types"

export default {
  id: "toast-width",
  what: "The compositor toast is a fixed 14 em wide in the lab; natively the surface is the text plus its 16 px pad and 10 px source dot, never under 14 em and never over 420 px (a longer line is ellipsized at layout). The default 'Screenshot copied' and 'Volume 49%' fit under the floor, so the default picture matches; a long reload warning or a custom source differs.",
} satisfies LabApproximation
