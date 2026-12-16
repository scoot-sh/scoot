import type { LabApproximation } from "../types"

export default {
  id: "toast-size",
  what: "The volume/brightness toast is a fixed 14 em wide in the lab; natively the popup is sized to its text plus the 13 em minimum (close to 14 em for the volume/brightness values, and wider rather than clipped for a muted microphone line). Both draw the same surface, text row and slider widget; the lab positions it from the volume module's measured rect (the bar's right end when the module is not placed), the same anchor the native popup is given.",
} satisfies LabApproximation
