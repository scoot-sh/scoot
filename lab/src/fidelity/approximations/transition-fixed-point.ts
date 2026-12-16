import type { LabApproximation } from "../types"

export default {
  id: "transition-fixed-point",
  what: "A wallpaper transition blends in floats here; scootbg holds the arrival field in 1/65535ths and the smoothstep in a 256-entry table, and lerps whole bytes. A channel can differ by 1 in the soft front; the field, the feather and the glow are the same math (src/transition/field.ts against crates/scootbg/src/transition/field.rs).",
} satisfies LabApproximation
