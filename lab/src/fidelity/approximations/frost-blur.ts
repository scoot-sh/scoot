import type { LabApproximation } from "../types"

export default {
  id: "frost-blur",
  what: "The lab frosts with CSS blur(σ) over the full-resolution wallpaper; scootui area-averages scootbg's copy to at most 480 px wide and approximates the same Gaussian with three box passes, then samples it bilinearly. The two agree to a few levels on any wallpaper; the native picture is a touch softer at small blurs.",
} satisfies LabApproximation
